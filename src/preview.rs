//! Link previews: what a chat app or a search engine reads from a page's head without
//! running its script.
//!
//! Every HTML page goes out with Open Graph tags (site name, title, description, address,
//! picture). The pages of one item, one shop and one buying agent get that thing's own title,
//! description and picture, read from the published data files (`catalog.json`,
//! `profiles.json`, `agents.json`) and nothing else: a preview never says what the public data
//! does not. Text written by sellers is escaped and clipped.

use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::SystemTime;
use tokio::sync::Mutex;

use crate::consts;

/// Longest description a preview carries, in characters.
const DESC_MAX: usize = 140;
/// Longest title a preview carries, in characters.
const TITLE_MAX: usize = 80;
/// The language of a page under the web root, and its name there: `ar/item.html` is `item.html`
/// in Arabic; a page at the root is in Chinese.
pub(crate) fn split(rel: &str) -> (&'static str, &str) {
    match rel.split_once('/') {
        Some((l, page)) if l != "zh" => consts::LANGS.iter().find(|x| **x == l).map_or(("zh", rel), |x| (x, page)),
        _ => ("zh", rel),
    }
}

/// The site's own picture for the page `rel`, a path under the web root: Chinese has its own, the other
/// languages share one.
pub fn site_image(rel: &str) -> &'static str {
    if split(rel).0 != "zh" {
        "en/og.png"
    } else {
        "og.png"
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Card {
    pub title: String,
    pub desc: Option<String>,
    /// A path from the site's root, e.g. `/img/<sha>.jpg`.
    pub image: Option<String>,
    /// A large picture (an item's photograph) or a small one (an avatar).
    pub large: bool,
    /// The address this card is the preview of, from the site's root.
    pub path: String,
}

/// What a chat app shows in place of the page's own words and picture (spec §5.16): what the thing
/// is and costs, the line that goes with every shared link, and the drawn picture.
pub struct Shared {
    /// None on the site's own pages, which keep their titles.
    pub title: Option<String>,
    pub look: &'static str,
    pub image: String,
}

struct Text {
    zh: String,
    en: Option<String>,
}

impl Text {
    fn of(v: &Value, key: &str) -> Option<Text> {
        let zh = v[key].as_str().filter(|s| !s.trim().is_empty())?.to_string();
        let en = v["l10n"]["en"][key].as_str().filter(|s| !s.trim().is_empty()).map(str::to_string);
        Some(Text { zh, en })
    }

    fn get(&self, en: bool) -> &str {
        match (&self.en, en) {
            (Some(e), true) => e,
            _ => &self.zh,
        }
    }
}

struct Item {
    title: Text,
    desc: Option<Text>,
    price: String,
    image: Option<String>,
}

struct Shop {
    name: Option<Text>,
    bio: Option<Text>,
    avatar: Option<String>,
}

struct Agent {
    name: Option<Text>,
    rule: Option<Text>,
    avatar: Option<String>,
    platforms: Vec<String>,
    scope: String,
}

#[derive(Default)]
struct Index {
    dir: PathBuf,
    stamps: [Option<SystemTime>; 3],
    items: HashMap<String, Item>,
    /// By seller key.
    shops: HashMap<String, Shop>,
    /// By account.
    agents: HashMap<String, Agent>,
}

static INDEX: OnceLock<Mutex<Index>> = OnceLock::new();

/// The published files as they are now, for the share pictures; read again when one changed.
#[derive(Default)]
pub struct Data {
    pub catalog: Value,
    pub profiles: Value,
    pub agents: Value,
}

type Read = (PathBuf, [Option<SystemTime>; 3], Arc<Data>);
static DATA: OnceLock<Mutex<Option<Read>>> = OnceLock::new();

pub async fn data(dir: &Path) -> Arc<Data> {
    let mut held = DATA.get_or_init(Default::default).lock().await;
    let mut now = [None; 3];
    for (i, f) in FILES.iter().enumerate() {
        now[i] = stamp(&dir.join(f)).await;
    }
    if let Some((d, at, data)) = held.as_ref() {
        if d == dir && *at == now {
            return data.clone();
        }
    }
    let data = Arc::new(Data {
        catalog: json(&dir.join(FILES[0])).await,
        profiles: json(&dir.join(FILES[1])).await,
        agents: json(&dir.join(FILES[2])).await,
    });
    *held = Some((dir.to_path_buf(), now, data.clone()));
    data
}

/// The share picture's words for a page of the site itself, from that page's own head. Pages that
/// are not for others to open have none.
pub async fn page(web_dir: &Path, name: &str, lang: &'static str) -> Option<crate::share::Face> {
    let file = if lang == "zh" {
        web_dir.join(format!("{name}.html"))
    } else {
        web_dir.join(lang).join(format!("{name}.html"))
    };
    let html = tokio::fs::read_to_string(&file).await.ok()?;
    if html.contains("name=\"robots\" content=\"noindex\"") {
        return None;
    }
    let title = unesc(between(&html, "<title>", "</title>")?.2);
    let desc = between(&html, "<meta name=\"description\" content=\"", "\">")
        .map(|d| unesc(d.2))
        .unwrap_or_default();
    Some(crate::share::page_face(
        name,
        &title,
        &desc,
        lang,
        if lang == "zh" {
            "圣山市场"
        } else if lang == "ar" {
            "سوق أخوزان"
        } else {
            "Akhuzan Market"
        },
    ))
}

fn unesc(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}
const FILES: [&str; 3] = ["catalog.json", "profiles.json", "agents.json"];

async fn stamp(p: &Path) -> Option<SystemTime> {
    tokio::fs::metadata(p).await.ok()?.modified().ok()
}

async fn json(p: &Path) -> Value {
    match tokio::fs::read(p).await {
        Ok(b) => serde_json::from_slice(&b).unwrap_or(Value::Null),
        Err(_) => Value::Null,
    }
}

fn avatar(v: &Value) -> Option<String> {
    v["avatar"].as_str().filter(|s| s.starts_with("/img/")).map(str::to_string)
}

/// Read the three files again when any of them changed.
async fn refresh(ix: &mut Index, dir: &Path) {
    let mut now = [None; 3];
    for (i, f) in FILES.iter().enumerate() {
        now[i] = stamp(&dir.join(f)).await;
    }
    if dir == ix.dir && now == ix.stamps && ix.stamps.iter().any(Option::is_some) {
        return;
    }
    let (catalog, profiles, agents) = (
        json(&dir.join(FILES[0])).await,
        json(&dir.join(FILES[1])).await,
        json(&dir.join(FILES[2])).await,
    );
    let mut next = Index {
        dir: dir.to_path_buf(),
        stamps: now,
        ..Index::default()
    };
    for it in catalog["items"].as_array().into_iter().flatten() {
        let (Some(id), Some(title)) = (it["id"].as_str(), Text::of(it, "title")) else {
            continue;
        };
        next.items.insert(
            id.to_string(),
            Item {
                title,
                desc: Text::of(it, "description"),
                price: it["price"].as_str().unwrap_or_default().to_string(),
                image: it["images"][0]["sha256"]
                    .as_str()
                    .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                    .map(|s| format!("/img/{s}.jpg")),
            },
        );
    }
    // A shop is a seller key the catalog lists; its profile is the account that names it back.
    for s in catalog["sellers"].as_array().into_iter().flatten() {
        if let Some(a) = s["address"].as_str() {
            next.shops.insert(
                a.to_string(),
                Shop {
                    name: None,
                    bio: None,
                    avatar: None,
                },
            );
        }
    }
    for p in profiles["accounts"].as_object().into_iter().flat_map(|m| m.values()) {
        for k in p["sellers"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            if let Some(shop) = next.shops.get_mut(k) {
                *shop = Shop {
                    name: Text::of(p, "nickname"),
                    bio: Text::of(p, "bio"),
                    avatar: avatar(p),
                };
            }
        }
    }
    for a in agents["agents"].as_array().into_iter().flatten() {
        let Some(account) = a["account"].as_str() else { continue };
        next.agents.insert(
            account.to_string(),
            Agent {
                name: Text::of(a, "nickname"),
                rule: Text::of(a, "rule"),
                avatar: avatar(a),
                platforms: a["platforms"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect(),
                scope: a["scope"].as_str().unwrap_or("home").to_string(),
            },
        );
    }
    *ix = next;
}

/// One line, without control characters, at most `max` characters.
fn clip(s: &str, max: usize) -> String {
    let flat: String = s.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).collect();
    if flat.chars().count() <= max {
        return flat;
    }
    let mut out: String = flat.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn short(address: &str) -> String {
    match (address.get(..6), address.len().checked_sub(4).and_then(|i| address.get(i..))) {
        (Some(a), Some(b)) if address.len() > 12 => format!("{a}…{b}"),
        _ => address.to_string(),
    }
}

/// The value of `key` in a query string, percent-decoded; None when it is not plain ASCII
/// of the kind an id or an address is made of.
pub(crate) fn param(query: &str, key: &str) -> Option<String> {
    let v = query.split('&').find_map(|kv| kv.strip_prefix(key).and_then(|r| r.strip_prefix('=')))?;
    let ok = !v.is_empty() && v.len() <= 120 && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    ok.then(|| v.to_string())
}

/// The card of one item, shop or agent page, or None when the page is none of them or names
/// nothing the public data holds. `rel` is the page's path under the web root (`item.html`,
/// `en/shop.html`).
pub async fn card(public_dir: &Path, rel: &str, query: &str) -> Option<Card> {
    let (lang, page) = split(rel);
    let en = lang != "zh";
    if !matches!(page, "item.html" | "shop.html" | "agent.html") {
        return None;
    }
    let mut ix = INDEX.get_or_init(|| Mutex::new(Index::default())).lock().await;
    refresh(&mut ix, public_dir).await;
    match page {
        "item.html" => {
            let id = param(query, "id")?;
            let it = ix.items.get(&id)?;
            let title = clip(it.title.get(en), TITLE_MAX);
            Some(Card {
                title: if it.price.is_empty() {
                    title
                } else {
                    format!("{title} · {} USDC", it.price)
                },
                desc: it.desc.as_ref().map(|d| clip(d.get(en), DESC_MAX)).filter(|d| !d.is_empty()),
                image: it.image.clone(),
                large: true,
                path: format!("/{rel}?id={id}"),
            })
        }
        "shop.html" => {
            let key = param(query, "s")?.to_ascii_lowercase();
            let s = ix.shops.get(&key)?;
            Some(Card {
                title: s.name.as_ref().map(|n| clip(n.get(en), TITLE_MAX)).unwrap_or_else(|| short(&key)),
                desc: s.bio.as_ref().map(|d| clip(d.get(en), DESC_MAX)).filter(|d| !d.is_empty()),
                image: s.avatar.clone(),
                large: false,
                path: format!("/{rel}?s={key}"),
            })
        }
        _ => {
            let account = param(query, "a")?.to_ascii_lowercase();
            let a = ix.agents.get(&account)?;
            let scope = match (a.scope.as_str(), en) {
                ("abroad", false) => "跨境代购",
                ("both", false) => "国内与跨境代购",
                (_, false) => "国内代购",
                ("abroad", true) => "Cross-border buying agent",
                ("both", true) => "Domestic and cross-border buying agent",
                (_, true) => "Domestic buying agent",
            };
            let names: Vec<&str> = a
                .platforms
                .iter()
                .filter_map(|id| consts::PLATFORMS.iter().find(|p| p.id == id))
                .map(|p| if en { p.en } else { p.zh })
                .collect();
            let (sep, lead) = if en { (", ", "Buys on ") } else { ("、", "接 ") };
            let mut desc = format!("{lead}{}", names.join(sep));
            if let Some(r) = &a.rule {
                desc.push_str(" · ");
                desc.push_str(r.get(en));
            }
            let name = a.name.as_ref().map(|n| clip(n.get(en), TITLE_MAX)).unwrap_or_else(|| short(&account));
            Some(Card {
                title: format!("{name} · {scope}"),
                desc: Some(clip(&desc, DESC_MAX)),
                image: a.avatar.clone(),
                large: false,
                path: format!("/{rel}?a={account}"),
            })
        }
    }
}

/// The card of a want's page (spec §5.15), of one that is up.
pub async fn want_card(app: &std::sync::Arc<crate::app::App>, rel: &str, query: &str) -> Option<Card> {
    let (lang, page) = split(rel);
    if page != "want.html" && page != "wants.html" {
        return None;
    }
    let id = param(query, "id")?;
    let a = app.clone();
    let l = app.store.read(move |c| crate::wants::live(&a, c, crate::db::now())).await.ok()?;
    let w = l.into_iter().find(|w| w["id"] == id.as_str())?;
    let lead = match lang {
        "zh" => "求购",
        "es" => "Se busca",
        "ar" => "مطلوب",
        "fr" => "Recherché",
        "id" => "Dicari",
        _ => "Wanted",
    };
    let title = clip(w["title"].as_str()?, TITLE_MAX);
    Some(Card {
        title: match w["budget"].as_str() {
            Some(b) => format!("{lead} · {title} · {b} USDC"),
            None => format!("{lead} · {title}"),
        },
        desc: w["note"].as_str().map(|d| clip(d, DESC_MAX)).filter(|d| !d.is_empty()),
        image: w["images"][0]["sha256"].as_str().map(|s| crate::app::App::img_url(&format!("{s}-960.webp"))),
        large: true,
        path: format!("/{rel}?id={id}"),
    })
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// The text between `open` and `close` in `html`, with the byte range of that text.
fn between<'a>(html: &'a str, open: &str, close: &str) -> Option<(usize, usize, &'a str)> {
    let a = html.find(open)? + open.len();
    let b = a + html[a..].find(close)?;
    Some((a, b, &html[a..b]))
}

/// The page with its head made a preview: the card's title and description in place of the
/// page's own when there is a card, and Open Graph tags before `</head>`. `rel` is the page's
/// path under the web root, `path` the address asked for (path and query), `image` the site's
/// own picture as an address from the site's root. A page without a `<title>` or a `</head>`
/// goes out as it is.
pub fn inject(html: &str, origin: &str, rel: &str, path: &str, image: &str, card: Option<&Card>, shared: Option<&Shared>) -> String {
    let site = match split(rel).0 {
        "zh" => "圣山市场",
        "ar" => "سوق أخوزان",
        _ => "Akhuzan Market",
    };
    let Some((ta, tb, own_title)) = between(html, "<title>", "</title>") else {
        return html.to_string();
    };
    if !html.contains("</head>") {
        return html.to_string();
    }
    const DESC_OPEN: &str = "<meta name=\"description\" content=\"";
    let own_desc = between(html, DESC_OPEN, "\"");
    // Both already escaped in the page.
    let title = match card {
        Some(c) => esc(&format!("{} · {site}", c.title)),
        None => own_title.to_string(),
    };
    let desc = match (card.and_then(|c| c.desc.as_deref()), own_desc) {
        (Some(d), _) => esc(d),
        (None, Some((_, _, d))) => d.to_string(),
        (None, None) => String::new(),
    };
    let image = shared.map(|s| s.image.as_str()).or(card.and_then(|c| c.image.as_deref())).unwrap_or(image);
    let large = shared.is_some() || card.is_none_or(|c| c.large || c.image.is_none());
    let og_title = shared.and_then(|s| s.title.as_deref()).map(esc).unwrap_or_else(|| title.clone());
    let og_desc = shared.map(|s| esc(s.look)).unwrap_or_else(|| desc.clone());
    // Told its size, a chat app shows the picture large the first time the link is sent.
    let size = if shared.is_some() {
        "<meta property=\"og:image:width\" content=\"1200\"><meta property=\"og:image:height\" content=\"630\">"
    } else {
        ""
    };
    let url = format!("{origin}{}", card.map(|c| c.path.as_str()).unwrap_or(path));
    let kind = if card.is_some_and(|c| c.large) { "product" } else { "website" };
    let tags = format!(
        "<meta property=\"og:site_name\" content=\"{site}\"><meta property=\"og:type\" content=\"{kind}\"><meta property=\"og:title\" content=\"{og_title}\"><meta property=\"og:description\" content=\"{og_desc}\"><meta property=\"og:url\" content=\"{}\"><meta property=\"og:image\" content=\"{}\">{size}<meta name=\"twitter:card\" content=\"{}\"><link rel=\"canonical\" href=\"{}\">\n",
        esc(&url),
        esc(&format!("{origin}{image}")),
        if large { "summary_large_image" } else { "summary" },
        esc(&url),
    );
    let mut out = String::with_capacity(html.len() + tags.len() + 256);
    out.push_str(&html[..ta]);
    out.push_str(&title);
    let mut rest = tb;
    if let (Some(_), Some((da, db, _))) = (card.and_then(|c| c.desc.as_ref()), own_desc) {
        if da >= tb {
            out.push_str(&html[tb..da]);
            out.push_str(&desc);
            rest = db;
        }
    }
    let tail = &html[rest..];
    let head_end = tail.find("</head>").unwrap_or(0);
    out.push_str(&tail[..head_end]);
    out.push_str(&tags);
    out.push_str(&tail[head_end..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "<!doctype html>\n<html lang=\"zh-CN\"><head><meta charset=\"utf-8\">\n<title>商品 · 圣山市场</title><meta name=\"description\" content=\"用 USDC 购买。\">\n</head><body></body></html>";

    #[test]
    fn a_page_without_a_card_keeps_its_own_words() {
        let out = inject(PAGE, "https://m.example", "list.html", "/list.html?q=x", "/og.png?v=1", None, None);
        assert!(out.contains("<title>商品 · 圣山市场</title>"));
        assert!(out.contains("<meta property=\"og:title\" content=\"商品 · 圣山市场\">"));
        assert!(out.contains("<meta property=\"og:description\" content=\"用 USDC 购买。\">"));
        assert!(out.contains("<meta property=\"og:url\" content=\"https://m.example/list.html?q=x\">"));
        assert!(out.contains("<meta property=\"og:image\" content=\"https://m.example/og.png?v=1\">"));
        assert!(out.contains("summary_large_image"));
        let en = inject(
            &PAGE.replace("圣山市场", "Akhuzan Market"),
            "https://m.example",
            "en/list.html",
            "/en/list.html",
            "/en/og.png?v=2",
            None,
            None,
        );
        assert!(en.contains("content=\"https://m.example/en/og.png?v=2\"") && en.contains("og:site_name\" content=\"Akhuzan Market\""));
    }

    #[test]
    fn a_card_takes_the_title_and_escapes_what_sellers_wrote() {
        let card = Card {
            title: "杯子 \"><script>alert(1)</script> · 18 USDC".into(),
            desc: Some("白瓷 & 手工 <b>".into()),
            image: Some("/img/ab.jpg".into()),
            large: true,
            path: "/item.html?id=x-1".into(),
        };
        let out = inject(
            PAGE,
            "https://m.example",
            "item.html",
            "/item.html?id=x-1&utm=1",
            "/og.png?v=1",
            Some(&card),
            None,
        );
        assert!(!out.contains("<script>") && !out.contains("alert(1)</script>"));
        assert!(out.contains("<title>杯子 &quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt; · 18 USDC · 圣山市场</title>"));
        assert!(out.contains("<meta name=\"description\" content=\"白瓷 &amp; 手工 &lt;b&gt;\">"));
        assert!(out.contains("og:type\" content=\"product\""));
        assert!(
            out.contains("<meta property=\"og:url\" content=\"https://m.example/item.html?id=x-1\">"),
            "the card's own address"
        );
        assert!(out.contains("<meta property=\"og:image\" content=\"https://m.example/img/ab.jpg\">"));
        assert_eq!(out.matches("</head>").count(), 1);
        // An avatar is a small picture; none at all falls back to the site's.
        let small = Card {
            image: Some("/img/a-1.webp".into()),
            large: false,
            desc: None,
            ..card.clone()
        };
        let out = inject(PAGE, "https://m.example", "shop.html", "/shop.html", "/og.png?v=1", Some(&small), None);
        assert!(out.contains("twitter:card\" content=\"summary\"") && out.contains("content=\"用 USDC 购买。\""));
        let none = Card { image: None, ..small };
        assert!(inject(PAGE, "https://m.example", "shop.html", "/shop.html", "/og.png?v=1", Some(&none), None).contains("/og.png?v=1"));
    }

    #[test]
    fn clipping_and_params() {
        assert_eq!(clip("  a\n b\u{7} ", 10), "a b");
        assert_eq!(clip(&"长".repeat(200), 5), "长长长长…");
        assert_eq!(param("x=1&id=ab-9&y", "id").as_deref(), Some("ab-9"));
        assert_eq!(param("id=a%22b", "id"), None);
        assert_eq!(param("sid=1", "id"), None);
        assert_eq!(short("0x1234567890abcdef"), "0x1234…cdef");
        assert_eq!(inject("<p>no head</p>", "o", "a.html", "/a.html", "/og.png", None, None), "<p>no head</p>");
    }

    #[tokio::test]
    async fn cards_come_from_the_public_files() {
        let d = tempfile::tempdir().unwrap();
        let sha = "ab".repeat(32);
        let key = format!("0x{}", "11".repeat(20));
        let acct = format!("0x{}", "22".repeat(20));
        std::fs::write(
            d.path().join("catalog.json"),
            serde_json::json!({"items": [{"id": "k-1", "title": "茶杯", "description": "白瓷\n200 毫升", "price": "18", "images": [{"sha256": sha}],
                "l10n": {"en": {"title": "Tea cup"}}}], "sellers": [{"address": key}]})
            .to_string(),
        )
        .unwrap();
        std::fs::write(
            d.path().join("profiles.json"),
            serde_json::json!({"accounts": {acct.clone(): {"nickname": "茶事", "bio": "岩茶", "avatar": null, "sellers": [key]}}}).to_string(),
        )
        .unwrap();
        std::fs::write(
            d.path().join("agents.json"),
            serde_json::json!({"agents": [{"account": acct, "nickname": "茶事", "rule": "标价的 8%", "platforms": ["jd", "tmall"], "scope": "both", "avatar": null}]}).to_string(),
        )
        .unwrap();
        let c = card(d.path(), "item.html", "id=k-1").await.unwrap();
        assert_eq!((c.title.as_str(), c.desc.as_deref(), c.large), ("茶杯 · 18 USDC", Some("白瓷 200 毫升"), true));
        assert_eq!(
            (c.image.as_deref(), c.path.as_str()),
            (Some(format!("/img/{sha}.jpg").as_str()), "/item.html?id=k-1")
        );
        assert_eq!(card(d.path(), "en/item.html", "id=k-1").await.unwrap().title, "Tea cup · 18 USDC");
        assert!(card(d.path(), "item.html", "id=nope").await.is_none());
        assert!(card(d.path(), "list.html", "id=k-1").await.is_none());
        let s = card(d.path(), "shop.html", &format!("s={}", key.to_uppercase().replace("0X", "0x")))
            .await
            .unwrap();
        assert_eq!((s.title.as_str(), s.desc.as_deref(), s.large), ("茶事", Some("岩茶"), false));
        let a = card(d.path(), "agent.html", &format!("a={acct}")).await.unwrap();
        assert_eq!(a.title, "茶事 · 国内与跨境代购");
        assert_eq!(a.desc.as_deref(), Some("接 京东、天猫 · 标价的 8%"));
        assert!(card(d.path(), "en/agent.html", &format!("a={acct}"))
            .await
            .unwrap()
            .title
            .ends_with("Domestic and cross-border buying agent"));
    }
}
