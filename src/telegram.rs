//! The market's Telegram bot (spec §5.6.2): what the site's pages show anyone, by keys and
//! commands, or by asking the AI in the visitor's own words; and, for a chat linked to an
//! account, its orders and what waits for it. It signs nothing and moves nothing: whatever
//! needs that is a key to the page where it is done.
//!
//! A chat is kept under an encrypted number (`seal_chat`), so that the database alone does not
//! say whose it is. Of a chat that is not linked, only its language, whether it agreed to the AI
//! and the question under way are kept.

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::app::App;
use crate::bot_words::{w, wf};
use crate::config::Telegram;
use crate::consts::{lang_of, page_in, platform_of, LANGS};
use crate::crypto::{derive, hex_decode, hex_encode, sha256};
use crate::db;
use crate::error::ApiError;

/// Messages a chat may send in a minute.
const PER_MINUTE: u32 = 30;
/// Agents in one message, and orders to choose from.
const AGENTS_PAGE: usize = 5;
const PICK_MAX: usize = 5;
/// An unlinked chat is forgotten this long after its last word.
const KEEP: i64 = 90 * 86_400;
/// Turns of the AI chat sent along, and how old they may be.
const TALK: usize = 12;
const TALK_AGE: i64 = 86_400;

// ---------------------------------------------------------------- the chat's number, encrypted

/// The same number always seals to the same text, so a chat can be looked up; without the
/// server's secret the text says nothing.
pub fn seal_chat(secret: &[u8; 32], chat: i64) -> String {
    let (auth, pad) = (
        derive(secret, "akhuzan.market telegram chat tag"),
        derive(secret, "akhuzan.market telegram chat pad"),
    );
    let n = chat.to_be_bytes();
    let tag = &sha256(&[&auth[..], &n].concat())[..16];
    let mask = sha256(&[&pad[..], tag].concat());
    let body: Vec<u8> = n.iter().zip(mask).map(|(a, b)| a ^ b).collect();
    format!("t{}", hex_encode(&[tag, &body[..]].concat()))
}

pub fn open_chat(secret: &[u8; 32], sealed: &str) -> Option<i64> {
    let b = hex_decode(sealed.strip_prefix('t')?)?;
    let (tag, body) = (b.get(..16)?, b.get(16..24)?);
    let mask = sha256(&[&derive(secret, "akhuzan.market telegram chat pad")[..], tag].concat());
    let n: Vec<u8> = body.iter().zip(mask).map(|(a, b)| a ^ b).collect();
    let chat = i64::from_be_bytes(n.try_into().ok()?);
    (seal_chat(secret, chat) == sealed).then_some(chat)
}

/// Links made before the numbers were sealed.
pub fn seal_old(c: &Connection, secret: &[u8; 32]) -> rusqlite::Result<()> {
    let old: Vec<(String, i64)> = c
        .prepare("SELECT account, chat FROM telegram_links WHERE typeof(chat) = 'integer'")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (account, chat) in old {
        c.execute(
            "UPDATE telegram_links SET chat = ? WHERE account = ?",
            params![seal_chat(secret, chat), account],
        )?;
    }
    Ok(())
}

// ---------------------------------------------------------------- messages

#[derive(Clone, Debug)]
enum To {
    Data(String),
    Url(String),
}

type Key = (String, To);

fn data(text: &str, d: &str) -> Key {
    (text.to_string(), To::Data(d.to_string()))
}

/// A message: HTML text, rows of keys, and a picture by its address on the site.
#[derive(Clone, Debug, Default)]
pub struct Msg {
    text: String,
    keys: Vec<Vec<Key>>,
    photo: Option<String>,
}

impl Msg {
    fn of(text: impl Into<String>) -> Msg {
        Msg {
            text: text.into(),
            ..Msg::default()
        }
    }
    fn row(mut self, keys: Vec<Key>) -> Msg {
        self.keys.push(keys);
        self
    }
    fn markup(&self) -> Value {
        let rows: Vec<Vec<Value>> = self
            .keys
            .iter()
            .map(|r| {
                r.iter()
                    .map(|(t, to)| match to {
                        To::Data(d) => json!({"text": t, "callback_data": d}),
                        To::Url(u) => json!({"text": t, "url": u}),
                    })
                    .collect()
            })
            .collect();
        json!({"inline_keyboard": rows})
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[derive(Debug)]
pub enum BotError {
    /// Telegram answered with this HTTP status.
    Refused(u16),
    Other(String),
}

impl std::fmt::Display for BotError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BotError::Refused(s) => write!(f, "HTTP {s}"),
            BotError::Other(m) => f.write_str(m),
        }
    }
}

/// One call of the Bot API. The token is part of the address, so no error carries the address.
async fn call(http: &reqwest::Client, t: &Telegram, method: &str, body: &Value) -> Result<Value, BotError> {
    let res = http
        .post(format!("{}/bot{}/{method}", t.api, t.token))
        .json(body)
        .send()
        .await
        .map_err(|e| BotError::Other(e.without_url().to_string()))?;
    let status = res.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(BotError::Refused(status));
    }
    let v: Value = res.json().await.map_err(|e| BotError::Other(e.without_url().to_string()))?;
    if v["ok"] != true {
        return Err(BotError::Other("the Bot API answered ok: false".into()));
    }
    Ok(v["result"].clone())
}

async fn send(http: &reqwest::Client, t: &Telegram, chat: i64, m: &Msg) -> Result<(), BotError> {
    if let Some(p) = &m.photo {
        let body = json!({"chat_id": chat, "photo": p, "caption": m.text, "parse_mode": "HTML", "reply_markup": m.markup()});
        match call(http, t, "sendPhoto", &body).await {
            Ok(_) => return Ok(()),
            // The picture could not be fetched: the words stand without it.
            Err(BotError::Refused(400)) => {}
            Err(e) => return Err(e),
        }
    }
    let mut body = json!({"chat_id": chat, "text": m.text, "parse_mode": "HTML", "link_preview_options": {"is_disabled": true}});
    if !m.keys.is_empty() {
        body["reply_markup"] = m.markup();
    }
    call(http, t, "sendMessage", &body).await.map(|_| ())
}

/// A message under which a key was pressed, changed in place. One with a picture cannot become
/// one without, so those are sent anew.
async fn edit(http: &reqwest::Client, t: &Telegram, chat: i64, id: i64, m: &Msg) -> Result<(), BotError> {
    let (method, body) = match &m.photo {
        Some(p) => (
            "editMessageMedia",
            json!({"chat_id": chat, "message_id": id, "reply_markup": m.markup(), "media": {"type": "photo", "media": p, "caption": m.text, "parse_mode": "HTML"}}),
        ),
        None => (
            "editMessageText",
            json!({"chat_id": chat, "message_id": id, "text": m.text, "parse_mode": "HTML", "link_preview_options": {"is_disabled": true}, "reply_markup": m.markup()}),
        ),
    };
    match call(http, t, method, &body).await {
        Ok(_) => Ok(()),
        Err(BotError::Refused(400)) => send(http, t, chat, m).await,
        Err(e) => Err(e),
    }
}

// ---------------------------------------------------------------- what the bot shows

fn site(app: &App, lang: &str, page: &str) -> To {
    To::Url(format!("{}{}", app.cfg.site_origin, page_in(lang, page)))
}

fn picture(app: &App, sha: &Value) -> Option<String> {
    Some(format!("{}/img/{}.jpg", app.cfg.site_origin, sha.as_str()?))
}

fn market(lang: &str) -> &'static str {
    match lang {
        "zh" => "圣山市场",
        "ar" => "سوق أخوزان",
        _ => "Akhuzan Market",
    }
}

fn home(app: &App, lang: &str) -> Msg {
    let mut text = format!(
        "<b>{}</b>\n{}",
        market(lang),
        w(if crate::help::offered(app) { "hello" } else { "hello-keys" }, lang)
    );
    if !app.cfg.trading {
        text.push_str(&format!("\n\n{}", w("closed", lang)));
    }
    let mut m = Msg::of(text);
    // The AI first and across the whole row: it does all the rest, asked in plain words.
    if crate::help::offered(app) {
        m = m.row(vec![data(&format!("✦ {}", w("ai", lang)), "m:ask")]);
    }
    m.row(vec![data(w("order", lang), "m:order"), data(w("agents", lang), "m:agents")])
        .row(vec![data(w("search", lang), "m:search"), data(w("my", lang), "m:my")])
        .row(vec![data(w("settings", lang), "m:set"), data(w("language", lang), "m:lang")])
}

/// The language keys, each in its own language, two to a row.
const LANG_KEYS: [(&str, &str); 6] = [
    ("zh", "中文"),
    ("en", "English"),
    ("es", "Español"),
    ("ar", "العربية"),
    ("fr", "Français"),
    ("id", "Indonesia"),
];

fn languages(lang: &str) -> Msg {
    let mut m = Msg::of(w("pick-lang", lang));
    for r in LANG_KEYS.chunks(2) {
        m = m.row(
            r.iter()
                .map(|(l, n)| data(&if *l == lang { format!("✓ {n}") } else { n.to_string() }, &format!("lang:{l}")))
                .collect(),
        );
    }
    m.row(vec![data(w("menu", lang), "m:home")])
}

/// A span in days, hours or minutes, rounded down.
fn span(lang: &str, secs: i64) -> String {
    if lang == "ar" {
        // One, two, three to ten, and more, each with a form of its own.
        let (n, [one, two, few, many]) = match secs {
            s if s >= 2 * 86_400 => (s / 86_400, ["يوم واحد", "يومان", "أيام", "يومًا"]),
            s if s >= 3_600 => (s / 3_600, ["ساعة واحدة", "ساعتان", "ساعات", "ساعة"]),
            s => ((s / 60).max(1), ["دقيقة واحدة", "دقيقتان", "دقائق", "دقيقة"]),
        };
        return match n {
            1 => one.to_string(),
            2 => two.to_string(),
            3..=10 => format!("{n} {few}"),
            _ => format!("{n} {many}"),
        };
    }
    match secs {
        s if s >= 2 * 86_400 => wf("days", lang, s / 86_400),
        s if s >= 3_600 => wf("hours", lang, s / 3_600),
        s => wf("minutes", lang, (s / 60).max(1)),
    }
}

fn due(lang: &str, at: &Value, now: i64) -> Option<String> {
    let s = db::parse_iso(at.as_str()?)? - now;
    Some(if s > 0 {
        wf("left", lang, span(lang, s))
    } else {
        w("over", lang).to_string()
    })
}

/// A name in its own writing direction, inside words written from right to left.
fn apart(lang: &str, s: &str) -> String {
    if lang == "ar" {
        format!("\u{2068}{s}\u{2069}")
    } else {
        s.to_string()
    }
}

/// An amount that stays in one piece inside words written from right to left.
fn usdc(lang: &str, n: &str) -> String {
    if lang == "ar" {
        format!("\u{2066}{n} USDC\u{2069}")
    } else {
        format!("{n} USDC")
    }
}

/// The catalog's entry of the item an order is for.
fn item_of<'a>(snap: Option<&'a crate::derive::Snapshot>, o: &Value) -> Option<&'a Value> {
    snap?.catalog["items"].as_array()?.iter().find(|i| i["id"] == o["item"])
}

/// What the order is for: as the shop translated it, when the item is still listed.
fn title(app: &App, o: &Value, lang: &str) -> String {
    let snap = app.market.snapshot();
    let name = item_of(snap.as_deref(), o)
        .filter(|_| lang != "zh")
        .and_then(|i| i["l10n"]["en"]["title"].as_str())
        .or(o["title"].as_str());
    match name.filter(|t| !t.is_empty()) {
        Some(t) if o["hidden"] != true => t.chars().take(120).collect(),
        _ => w("private", lang).to_string(),
    }
}

fn state(o: &Value, lang: &str) -> String {
    let pct = crate::num::price(&o["refundBps"].as_u64().unwrap_or(0).to_string(), 2);
    let k = match o["status"].as_str().unwrap_or_default() {
        "closed" if o["lapseCause"] == "resigned" => "st-left".to_string(),
        "closed" if o["resignCause"].is_string() => format!("st-{}", o["resignCause"].as_str().unwrap_or_default()),
        "closed" => format!("st-{}", o["outcome"].as_str().unwrap_or("released")),
        s => format!("st-{s}"),
    };
    wf(&k, lang, pct)
}

fn deadline(o: &Value, lang: &str, now: i64) -> Option<String> {
    match o["status"].as_str() {
        Some("opened") => Some(format!("{} · {}", w("deliver-by", lang), due(lang, &o["deliverBy"], now)?)),
        Some("delivered") => Some(format!("{} · {}", w("confirm-by", lang), due(lang, &o["confirmBy"], now)?)),
        _ => None,
    }
}

/// An order's card (`lookup::card`): picture, name, shop, price, state, progress, deadline. No codes.
fn order_card(app: &App, lang: &str, o: &Value, shop: Option<&str>, ask: bool) -> Msg {
    let now = db::now();
    let usdc = |x: f64| usdc(lang, &((x * 1e6).round() / 1e6).to_string());
    let mut l = vec![format!("<b>{}</b>", esc(&title(app, o, lang)))];
    let price = o["price"].as_str().unwrap_or("0");
    l.push(
        [shop.map(esc), Some(self::usdc(lang, price))]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · "),
    );
    l.push(String::new());
    l.push(format!("<b>{}</b>", state(o, lang)));
    l.extend(deadline(o, lang, now));
    let closed = o["status"] == "closed";
    if let (true, Some(b), Ok(p)) = (closed, o["refundBps"].as_u64().filter(|b| *b > 0 && *b < 10_000), price.parse::<f64>()) {
        let back = p * b as f64 / 10_000.0;
        l.push(format!("{}\n{}", wf("to-buyer", lang, usdc(back)), wf("to-seller", lang, usdc(p - back))));
    }
    if !ask && o["stages"].as_u64().unwrap_or(1) <= 1 && (!closed || o["outcome"] == "released") {
        let snap = app.market.snapshot();
        let item = item_of(snap.as_deref(), o);
        let digital = item.is_some_and(|i| i["delivery"] == "digital");
        l.push(String::new());
        l.push(progress(o, lang, digital));
    }
    let id = o["chain"].as_u64().unwrap_or(0);
    let chain = app.cfg.chain(id);
    if let Some(c) = chain {
        l.push(format!("\n<i>{}</i>", esc(if lang == "zh" { &c.name_zh } else { &c.name })));
    }
    let addr = o["order"].as_str().unwrap_or_default();
    let mut m = Msg::of(l.join("\n"));
    m.photo = picture(app, &o["image"]);
    if ask {
        return m.row(vec![data(w("this-one", lang), &format!("oy:{addr}"))]);
    }
    let mut keys = vec![(w("see-order", lang).to_string(), site(app, lang, "orders.html"))];
    if let Some(c) = chain {
        keys.push((w("contract", lang).to_string(), To::Url(format!("{}/address/{addr}", c.explorer))));
    }
    m.row(keys)
}

/// `● 付款 ─ ● 开案 ─ ○ 发货 …`: how far the order has come, from the chain and the seller's steps.
fn progress(o: &Value, lang: &str, digital: bool) -> String {
    let had = |k: &str| o["events"].as_array().is_some_and(|l| l.iter().any(|e| e["k"] == k));
    let step = |names: &[&str]| {
        o["steps"]
            .as_array()
            .is_some_and(|l| l.iter().any(|s| s["step"].as_str().is_some_and(|x| names.contains(&x))))
    };
    let received = step(&["received"]);
    let done = o["outcome"] == "released";
    let shipped = received || had("delivered") || step(&["shipped", "sent", "customs"]);
    let mut all = vec![("s-paid", true), ("s-opened", had("opened"))];
    if digital {
        all.push(("s-handed", had("delivered") || done));
    } else {
        all.extend([("s-shipped", shipped || done), ("s-received", received || done)]);
    }
    all.push(("s-done", done));
    all.iter()
        .map(|(k, on)| format!("{} {}", if *on { "●" } else { "○" }, w(k, lang)))
        .collect::<Vec<_>>()
        .join("  ")
}

/// The name a shop goes by, from the account its newest posting names.
async fn shop_name(app: &Arc<App>, seller: &str) -> Option<String> {
    let snap = app.market.snapshot();
    let account = snap.as_ref().and_then(|s| s.named_by(seller)).unwrap_or(seller).to_string();
    let a = app
        .store
        .read(move |c| Ok::<_, anyhow::Error>(crate::accounts::load(c, &account)?))
        .await
        .ok()??;
    Some(a.nickname).filter(|n| !n.is_empty())
}

async fn order_msg(app: &Arc<App>, lang: &str, card: &Value, ask: bool) -> Msg {
    let shop = shop_name(app, card["seller"].as_str().unwrap_or_default()).await;
    order_card(app, lang, card, shop.as_deref(), ask)
}

/// The orders a number names: one is shown, several are listed to choose from.
async fn orders(app: &Arc<App>, lang: &str, number: &str) -> Msg {
    let back = vec![data(w("menu", lang), "m:home")];
    let found = match crate::lookup::cards(app, number).await {
        Ok(l) => l,
        Err(_) => return Msg::of(w("ai-fail", lang)).row(back),
    };
    match found.as_slice() {
        [] => Msg::of(w("no-order", lang)).row(back),
        [one] => order_msg(app, lang, one, false).await,
        many => {
            let mut m = Msg::of(wf("which-order", lang, many.len()));
            for o in many.iter().take(PICK_MAX) {
                let t = format!(
                    "{} · {} · {}",
                    title(app, o, lang),
                    usdc(lang, o["price"].as_str().unwrap_or("0")),
                    state(o, lang)
                );
                m = m.row(vec![data(
                    &t.chars().take(60).collect::<String>(),
                    &format!("o:{}", o["order"].as_str().unwrap_or_default()),
                )]);
            }
            m.row(back)
        }
    }
}

// ---------------------------------------------------------------- places, agents, goods

/// Places with a key of their own, by what each language calls them.
const PLACES: [(&str, [&str; 6]); 14] = [
    (
        "CN",
        [
            "中国境内",
            "Mainland China",
            "China continental",
            "البر الصيني",
            "Chine continentale",
            "Tiongkok",
        ],
    ),
    ("HK", ["香港", "Hong Kong", "Hong Kong", "هونغ كونغ", "Hong Kong", "Hong Kong"]),
    ("TW", ["台湾", "Taiwan", "Taiwán", "تايوان", "Taïwan", "Taiwan"]),
    ("JP", ["日本", "Japan", "Japón", "اليابان", "Japon", "Jepang"]),
    ("SG", ["新加坡", "Singapore", "Singapur", "سنغافورة", "Singapour", "Singapura"]),
    (
        "US",
        ["美国", "United States", "Estados Unidos", "الولايات المتحدة", "États-Unis", "Amerika Serikat"],
    ),
    ("CA", ["加拿大", "Canada", "Canadá", "كندا", "Canada", "Kanada"]),
    (
        "GB",
        ["英国", "United Kingdom", "Reino Unido", "المملكة المتحدة", "Royaume-Uni", "Britania Raya"],
    ),
    ("DE", ["德国", "Germany", "Alemania", "ألمانيا", "Allemagne", "Jerman"]),
    ("FR", ["法国", "France", "Francia", "فرنسا", "France", "Prancis"]),
    ("ES", ["西班牙", "Spain", "España", "إسبانيا", "Espagne", "Spanyol"]),
    ("AU", ["澳大利亚", "Australia", "Australia", "أستراليا", "Australie", "Australia"]),
    ("AE", ["阿联酋", "UAE", "Emiratos Árabes", "الإمارات", "Émirats arabes unis", "Uni Emirat Arab"]),
    ("ID", ["印度尼西亚", "Indonesia", "Indonesia", "إندونيسيا", "Indonésie", "Indonesia"]),
];

fn place_name(cc: &str, lang: &str) -> String {
    let k = LANGS.iter().position(|l| *l == lang).unwrap_or(1);
    if let Some((_, t)) = PLACES.iter().find(|p| p.0 == cc) {
        return t[k].to_string();
    }
    let table = include_str!("place-names.tsv");
    let row = table.lines().find(|l| l.split('\t').next() == Some(cc));
    row.and_then(|l| l.split('\t').nth(if lang == "zh" { 1 } else { 2 })).unwrap_or(cc).to_string()
}

/// A place by its code or its name.
pub fn place_of(s: &str) -> Option<String> {
    let s = s.trim().to_lowercase();
    if s.is_empty() {
        return None;
    }
    if let Some((cc, _)) = PLACES.iter().find(|(c, t)| c.to_lowercase() == s || t.iter().any(|n| n.to_lowercase() == s)) {
        return Some(cc.to_string());
    }
    if matches!(s.as_str(), "中国" | "china" | "中国境内" | "境内" | "中国大陆" | "大陆" | "国内") {
        return Some("CN".into());
    }
    let hit = include_str!("place-names.tsv").lines().find_map(|l| {
        let mut f = l.split('\t');
        let cc = f.next()?;
        (cc.to_lowercase() == s || f.any(|n| n.to_lowercase() == s)).then(|| cc.to_string())
    });
    hit.filter(|c| crate::consts::country_ok(c))
}

fn places(lang: &str, link: Option<&str>) -> Msg {
    let head = link
        .and_then(platform_of)
        .map(|p| format!("<b>{}</b>\n", wf("link-of", lang, if lang == "zh" { p.zh } else { p.en })))
        .unwrap_or_default();
    let mut m = Msg::of(format!("{head}{}\n<i>{}</i>", w("ship-where", lang), w("other-place", lang)));
    for r in PLACES.chunks(2) {
        m = m.row(r.iter().map(|(cc, _)| data(&place_name(cc, lang), &format!("to:{cc}"))).collect());
    }
    m.row(vec![data(w("menu", lang), "m:home")])
}

fn percent(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// The page where a buying request is written, with the goods' link and the place filled in.
/// They are behind the `#`: the browser keeps them to itself.
fn request_page(app: &App, lang: &str, link: Option<&str>, cc: Option<&str>) -> Key {
    let mut h = Vec::new();
    if let Some(l) = link.filter(|l| !l.is_empty()) {
        h.push(format!("link={}", percent(l)));
    }
    if let Some(c) = cc {
        h.push(format!("to={c}"));
    }
    let hash = if h.is_empty() { String::new() } else { format!("#{}", h.join("&")) };
    (w("fill-request", lang).to_string(), site(app, lang, &format!("request.html{hash}")))
}

/// The agents that send to a place, in the site's own order.
fn agents_for(app: &App, cc: &str) -> Vec<Value> {
    let index = crate::ranking::index(app);
    let now = db::now() * 1000;
    let day = crate::ranking::day_of(now);
    let ctx = crate::rank::AgentCtx {
        day: &day,
        now,
        platforms: &[],
        country: Some(cc),
        scope: None,
        follow: &[],
        hist: &[],
    };
    let all: Value = std::fs::read(app.cfg.public_dir().join("agents.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    let by: HashMap<&str, &Value> = all["agents"]
        .as_array()
        .map(|l| l.iter().filter_map(|a| Some((a["account"].as_str()?, a))).collect())
        .unwrap_or_default();
    crate::rank::rank_agents(&index.agents, &ctx)
        .iter()
        .filter_map(|a| by.get(a.account.as_str()).map(|v| (*v).clone()))
        .filter(|a| a["paused"] != true)
        .collect()
}

fn local<'a>(v: &'a Value, k: &str, lang: &str) -> &'a str {
    let en = (lang != "zh").then(|| v["l10n"]["en"][k].as_str()).flatten();
    en.or(v[k].as_str()).unwrap_or_default()
}

fn fee_of(a: &Value) -> Option<String> {
    Some(format!("{}%", crate::num::price(&a["fee"]["bps"].as_u64()?.to_string(), 2)))
}

fn platforms_of(a: &Value, lang: &str) -> String {
    let ids: Vec<&str> = a["platforms"]
        .as_array()
        .map(|l| l.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let names: Vec<&str> = crate::consts::PLATFORMS
        .iter()
        .filter(|p| ids.contains(&p.id))
        .map(|p| if lang == "zh" { p.zh } else { p.en })
        .take(6)
        .collect();
    names.join(if lang == "zh" { "、" } else { ", " })
}

fn agents(app: &App, lang: &str, cc: &str, link: Option<&str>) -> Msg {
    let l = agents_for(app, cc);
    let place = place_name(cc, lang);
    if l.is_empty() {
        return Msg::of(format!("<b>{}</b>\n{}", esc(&place), w("agents-0", lang)))
            .row(vec![(w("want", lang).to_string(), site(app, lang, &format!("agents.html?to={cc}")))])
            .row(vec![data(w("menu", lang), "m:home")]);
    }
    let mut text = format!("<b>{}</b>\n{}", esc(&place), wf("agents-n", lang, l.len()));
    let mut m = Msg::default();
    for a in l.iter().take(AGENTS_PAGE) {
        let name = local(a, "nickname", lang);
        let line = [
            Some(local(a, "city", lang).to_string()).filter(|c| !c.is_empty()),
            fee_of(a).map(|f| wf("fee", lang, f)),
            Some(platforms_of(a, lang)).filter(|p| !p.is_empty()),
        ];
        text.push_str(&format!(
            "\n\n<b>{}</b>\n{}",
            esc(name),
            esc(&line.into_iter().flatten().collect::<Vec<_>>().join(" · "))
        ));
        m = m.row(vec![(
            name.chars().take(40).collect(),
            site(app, lang, &format!("agent.html?a={}", a["account"].as_str().unwrap_or_default())),
        )]);
    }
    m.text = text;
    if l.len() > AGENTS_PAGE {
        m = m.row(vec![(w("all-agents", lang).to_string(), site(app, lang, &format!("agents.html?to={cc}")))]);
    }
    m.row(vec![request_page(app, lang, link, Some(cc))]).row(vec![data(w("menu", lang), "m:home")])
}

/// The catalog's goods that answer a query and are sent as a parcel, best first.
fn goods_for(app: &App, lang: &str, query: &str) -> Vec<Value> {
    let index = crate::ranking::index(app);
    let now = db::now() * 1000;
    let day = crate::ranking::day_of(now);
    let all: Vec<&crate::rank::Item> = index.items(if lang == "zh" { "zh" } else { "en" }).iter().collect();
    let ctx = crate::rank::Ctx {
        mode: crate::rank::Mode::Local,
        hist: &[],
        now,
        day: &day,
        query,
    };
    let catalog: Value = std::fs::read(app.cfg.public_dir().join("catalog.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    let stock: Value = std::fs::read(app.cfg.public_dir().join("stock.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    let by: HashMap<&str, &Value> = catalog["items"]
        .as_array()
        .map(|l| l.iter().filter_map(|i| Some((i["id"].as_str()?, i))).collect())
        .unwrap_or_default();
    crate::rank::rank(&all, &ctx)
        .iter()
        .filter_map(|i| by.get(i.id.as_str()).map(|v| (*v).clone()))
        // Telegram has its own rules for digital goods: the bot offers none.
        .filter(|i| i["delivery"] != "digital" && !crate::stock::sold_out(i, &stock))
        .collect()
}

fn price_of(i: &Value, lang: &str) -> String {
    let (a, b) = (i["price"].as_str().unwrap_or("0"), i["priceTo"].as_str().unwrap_or_default());
    if b.is_empty() || a == b {
        usdc(lang, a)
    } else {
        usdc(lang, &format!("{a}–{b}"))
    }
}

async fn goods(app: &Arc<App>, lang: &str, query: &str, page: usize) -> Msg {
    let l = goods_for(app, lang, query);
    let back = vec![data(w("menu", lang), "m:home")];
    let Some(i) = l.get(page).or(l.first()) else {
        return Msg::of(w("goods-0", lang)).row(vec![request_page(app, lang, None, None)]).row(back);
    };
    let page = if page < l.len() { page } else { 0 };
    let shop = shop_name(app, i["seller"].as_str().unwrap_or_default()).await;
    let line = [shop.map(|s| esc(&s)), Some(price_of(i, lang))]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    let mut m = Msg::of(format!("<b>{}</b>\n{line}", esc(local(i, "title", lang))));
    m.photo = picture(app, &i["images"][0]["sha256"]);
    m = m.row(vec![(
        w("see-goods", lang).to_string(),
        site(app, lang, &format!("item.html?id={}", i["id"].as_str().unwrap_or_default())),
    )]);
    if l.len() > 1 {
        let n = l.len();
        m = m.row(vec![
            data("‹", &format!("g:{}", (page + n - 1) % n)),
            data(&format!("{} / {n}", page + 1), &format!("g:{page}")),
            data("›", &format!("g:{}", (page + 1) % n)),
        ]);
    }
    m.row(back)
}

// ---------------------------------------------------------------- a linked account's own

/// What waits for the account and its orders under way. Shown to the chat alone; the AI is
/// told only that it was shown.
async fn mine(app: &Arc<App>, lang: &str, account: &str) -> Result<Msg, ApiError> {
    let me = account.to_string();
    let now_on = app.market.snapshot();
    let (held, sellers, asked, unread, paid) = app
        .store
        .read(move |c| {
            let mut held = crate::proofs::proven_of(c, &me)?;
            held.extend(crate::accounts::buyers_of(c, &me)?);
            if crate::proofs::holds(c, &me, &me)? {
                held.push(me.clone());
            }
            let mut sellers = crate::accounts::sellers_of(c, &me)?;
            if let Some(s) = &now_on {
                sellers.extend(crate::accounts::left_keys(c, s, &me)?);
            }
            type Asked = (String, i64, String, String, Option<i64>);
            let asked: Vec<Asked> = c
                .prepare(
                    "SELECT number, conversation, buyer, agent, declined_at FROM requests WHERE buyer = ?1 OR agent = ?1 ORDER BY created_at DESC LIMIT 200",
                )?
                .query_map([&me], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let unread: i64 = c.query_row(
                "SELECT COUNT(*) FROM messages m JOIN conversations c ON c.id = m.conversation
                 WHERE (c.buyer = ?1 OR c.seller = ?1) AND m.sender != ?1 AND m.read_at IS NULL",
                [&me],
                |r| r.get(0),
            )?;
            let paid = crate::receipts::waiting(c, &me, db::now())?;
            Ok::<_, ApiError>((held, sellers, asked, unread, paid))
        })
        .await?;
    let now = db::now();
    let mut todo: Vec<(i64, String)> = Vec::new();
    let mut open: Vec<String> = Vec::new();
    let mut keys: Vec<Vec<Key>> = Vec::new();
    let mut orders = Vec::new();
    for (who, l) in [("buyer", &held), ("seller", &sellers)] {
        if !l.is_empty() {
            orders.extend(crate::lookup::of_parties(app, who, l).await?.into_iter().map(|o| (who, o)));
        }
    }
    let conv_of = |page: &str, id: i64| site(app, lang, &format!("{page}#c={id}"));
    for (who, o) in &orders {
        if o["status"] == "closed" {
            continue;
        }
        let (name, left) = (apart(lang, &esc(&title(app, o, lang))), |k: &str| {
            db::parse_iso(o[k].as_str().unwrap_or_default()).map(|t| t - now)
        });
        match (*who, o["status"].as_str().unwrap_or_default()) {
            ("buyer", "delivered") => {
                let s = left("confirmBy").unwrap_or(i64::MAX);
                let when = if s == i64::MAX {
                    String::new()
                } else {
                    format!(" · {}", due(lang, &o["confirmBy"], now).unwrap_or_default())
                };
                todo.push((s, format!("{name} · {}{when}", w("t-confirm", lang))));
            }
            ("seller", "opened") => {
                if let Some(s) = left("deliverBy") {
                    todo.push((
                        s,
                        format!("{name} · {} · {}", w("t-deliver", lang), due(lang, &o["deliverBy"], now).unwrap_or_default()),
                    ));
                }
            }
            _ => {}
        }
        if open.len() < 10 {
            open.push(format!("{name} · {}", state(o, lang)));
        }
    }
    // Quotes waiting to be paid, and requests waiting for a quote.
    let (live, snap) = (app.market.live(), app.market.snapshot());
    let postings = live.as_ref().map(|l| &l.snap).or(snap.as_deref()).map(|s| s.postings.as_slice()).unwrap_or(&[]);
    // As the site's own page has it (`market::quotes`): a key the agent has unlinked quotes no
    // more, and a quote whose receipt is in is paid.
    let mine: Vec<(String, String, u64, String)> = postings
        .iter()
        .filter(|v| v.quote.as_deref().is_some_and(|n| asked.iter().any(|a| a.0 == n)))
        .filter_map(|v| Some((v.account.clone()?, v.seller.clone(), v.chain, v.terms_hash.clone())))
        .collect();
    let (unlinked, given) = app
        .store
        .read(move |c| {
            let mut unlinked = std::collections::HashSet::new();
            for (a, k, ..) in &mine {
                if a != k && !crate::accounts::bound(c, a, k)? {
                    unlinked.insert(k.clone());
                }
            }
            let terms: Vec<_> = mine.into_iter().map(|m| (m.2, m.3)).collect();
            Ok::<_, ApiError>((unlinked, crate::receipts::paid_terms(c, &terms)?))
        })
        .await?;
    let payable = |q: &crate::derive::PostingView| !unlinked.contains(&q.seller) && !given.contains(&(q.chain, q.terms_hash.clone()));
    let mut to_quote = 0;
    for (number, conv, buyer, agent, declined) in &asked {
        let quotes: Vec<_> = postings
            .iter()
            .filter(|v| v.quote.as_deref() == Some(number) && v.account.as_deref() == Some(agent))
            .collect();
        if buyer == account {
            if let Some(q) = quotes
                .iter()
                .find(|q| q.on_sale && !q.stopped && payable(q) && !orders.iter().any(|(_, o)| o["terms"] == q.terms_hash.as_str()))
            {
                let name = if q.hidden || q.title.is_empty() {
                    w("private", lang).to_string()
                } else {
                    q.title.chars().take(60).collect()
                };
                todo.push((i64::MAX - 1, format!("{} · {}", apart(lang, &esc(&name)), w("t-pay", lang))));
                if keys.len() < 3 {
                    keys.push(vec![(w("see-quote", lang).to_string(), conv_of("messages.html", *conv))]);
                }
            }
        } else if quotes.is_empty() && declined.is_none() {
            to_quote += 1;
        }
    }
    let count = |k: &str, n: i64| (n > 0).then(|| (i64::MAX, wf(k, lang, n)));
    todo.extend(
        [count("t-quote", to_quote), count("t-open", paid), count("t-unread", unread)]
            .into_iter()
            .flatten(),
    );
    todo.sort_by_key(|t| t.0);
    let list = |l: Vec<String>, none: &str| {
        if l.is_empty() {
            w(none, lang).to_string()
        } else {
            l.iter()
                .map(|x| format!("{}• {x}", if lang == "ar" { "\u{200f}" } else { "" }))
                .collect::<Vec<_>>()
                .join("\n")
        }
    };
    let mut text = format!(
        "<b>{}</b>\n{}\n\n<b>{}</b>\n{}",
        w("todo", lang),
        list(todo.into_iter().take(12).map(|t| t.1).collect(), "todo-0"),
        w("open-orders", lang),
        list(open, "orders-0")
    );
    if held.is_empty() {
        text.push_str(&format!("\n\n<i>{}</i>", w("need-proof", lang)));
        keys.push(vec![(w("go-proof", lang).to_string(), site(app, lang, "me.html#security"))]);
    }
    keys.push(vec![
        (w("see-order", lang).to_string(), site(app, lang, "orders.html")),
        (w("open-msgs", lang).to_string(), site(app, lang, "messages.html")),
    ]);
    if !sellers.is_empty() {
        keys.push(vec![(w("open-sorders", lang).to_string(), site(app, lang, "seller-orders.html"))]);
    }
    keys.push(vec![data(w("menu", lang), "m:home")]);
    Ok(Msg { text, keys, photo: None })
}

fn ask_link(app: &App, lang: &str) -> Msg {
    Msg::of(w("need-link", lang))
        .row(vec![(w("go-link", lang).to_string(), site(app, lang, "me.html#notify"))])
        .row(vec![data(w("menu", lang), "m:home")])
}

// ---------------------------------------------------------------- notices

/// A notice, with the key to the page it is about.
pub async fn notice(app: &App, http: &reqwest::Client, t: &Telegram, chat: i64, lang: &str, words: &str, link: &str) -> Result<(), BotError> {
    let k = match link.split(['#', '?']).next().unwrap_or_default() {
        "orders.html" => "see-order",
        "seller-orders.html" => "open-sorders",
        "messages.html" | "seller-messages.html" | "desk.html" => "open-msgs",
        _ => "open-site",
    };
    send(http, t, chat, &Msg::of(esc(words)).row(vec![(w(k, lang).to_string(), site(app, lang, link))])).await
}

// ---------------------------------------------------------------- what is kept of a chat

/// A chat as it stands.
#[derive(Clone, Debug, Default)]
struct Chat {
    id: i64,
    /// Its number, sealed.
    key: String,
    /// The account it is linked to.
    account: Option<String>,
    lang: &'static str,
    /// It agreed to what the AI does with its words.
    agreed: bool,
    /// It is talking to the AI: whatever it writes goes there.
    ai: bool,
    /// What the next words are: `order`, `search`, `place`, or nothing.
    wait: String,
    /// The link, query or words the wait is about.
    body: String,
}

fn load(app: &App, c: &Connection, id: i64, told: &str) -> Result<Chat> {
    let key = seal_chat(&app.cfg.secret, id);
    let link: Option<(String, String)> = c
        .query_row("SELECT account, lang FROM telegram_links WHERE chat = ?", [&key], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?;
    type Row = (String, bool, bool, String, Option<Vec<u8>>, Option<Vec<u8>>);
    let row: Option<Row> = c
        .query_row("SELECT lang, agreed, ai, wait, nonce, body FROM telegram_chats WHERE chat = ?", [&key], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
        })
        .optional()?;
    // The language chosen; else Telegram's own of the sender (`es-419`, `zh-hans`), when the
    // site has it; else English.
    let own = lang_of(told.split(['-', '_']).next().unwrap_or("en")).unwrap_or("en");
    let lang = link
        .as_ref()
        .map(|l| l.1.as_str())
        .or(row.as_ref().map(|r| r.0.as_str()).filter(|l| !l.is_empty()))
        .and_then(lang_of)
        .unwrap_or(own);
    let mut chat = Chat {
        id,
        account: link.map(|l| l.0),
        lang,
        ..Chat::default()
    };
    if let Some((_, agreed, ai, wait, nonce, body)) = row {
        (chat.agreed, chat.ai, chat.wait) = (agreed, ai, wait);
        if let (Some(n), Some(b)) = (nonce, body) {
            chat.body = String::from_utf8(app.records.open(&format!("telegram:{key}"), &n, &b)?).unwrap_or_default();
        }
    }
    chat.key = key;
    Ok(chat)
}

fn save(app: &App, c: &Connection, chat: &Chat, picked: bool, now: i64) -> Result<()> {
    let sealed = match chat.body.is_empty() {
        true => None,
        false => Some(app.records.seal(&format!("telegram:{}", chat.key), chat.body.as_bytes())?),
    };
    let (nonce, body) = sealed.map(|s| (Some(s.nonce.to_vec()), Some(s.body))).unwrap_or_default();
    c.execute(
        "INSERT INTO telegram_chats (chat, lang, agreed, ai, wait, nonce, body, seen_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
         ON CONFLICT (chat) DO UPDATE SET lang = CASE WHEN ?9 THEN ?2 ELSE lang END, agreed = ?3, ai = ?4, wait = ?5, nonce = ?6, body = ?7, seen_at = ?8",
        params![
            chat.key,
            if picked { chat.lang } else { "" },
            chat.agreed,
            chat.ai,
            chat.wait,
            nonce,
            body,
            now,
            picked
        ],
    )?;
    if picked {
        c.execute("UPDATE telegram_links SET lang = ? WHERE chat = ?", params![chat.lang, chat.key])?;
    }
    Ok(())
}

pub fn sweep(c: &Connection, now: i64) -> rusqlite::Result<()> {
    c.execute(
        "DELETE FROM telegram_chats WHERE seen_at <= ? AND chat NOT IN (SELECT chat FROM telegram_links)",
        [now - KEEP],
    )?;
    Ok(())
}

/// The number the AI's record of this chat goes by (`asked`).
fn talk_of(app: &App, key: &str) -> String {
    let k = derive(&app.cfg.secret, "akhuzan.market telegram ai chat");
    hex_encode(&sha256(&[&k[..], key.as_bytes()].concat())[..16])
}

/// Link the chat to the account a one-time code was made for.
fn link(c: &mut Connection, chat: &mut Chat, code: &str, now: i64) -> Result<bool> {
    let tx = c.transaction()?;
    let found: Option<(String, String)> = tx
        .query_row(
            "SELECT account, lang FROM telegram_codes WHERE code = ? AND expires_at > ?",
            params![code, now],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((account, lang)) = found else { return Ok(false) };
    tx.execute("DELETE FROM telegram_codes WHERE code = ?", [code])?;
    // One chat for an account, one account for a chat.
    tx.execute("DELETE FROM telegram_links WHERE chat = ? OR account = ?", params![chat.key, account])?;
    tx.execute(
        "INSERT INTO telegram_links (account, chat, lang, created_at) VALUES (?,?,?,?)",
        params![account, chat.key, lang, now],
    )?;
    tx.commit()?;
    chat.lang = lang_of(&lang).unwrap_or("en");
    chat.account = Some(account);
    Ok(true)
}

// ---------------------------------------------------------------- settings

async fn settings(app: &Arc<App>, chat: &Chat) -> Msg {
    let lang = chat.lang;
    let mut m = Msg::of(format!("<b>{}</b>", w("s-title", lang)));
    if let Some(a) = chat.account.clone() {
        let off = app
            .store
            .read(move |c| Ok::<_, anyhow::Error>(crate::notify::off(c, &a)?))
            .await
            .unwrap_or_default();
        m.text.push_str(&format!("\n{}", w("s-notices", lang)));
        for r in crate::notify::KINDS.chunks(1) {
            m = m.row(
                r.iter()
                    .map(|k| {
                        let on = !off.iter().any(|x| x == k);
                        data(&format!("{} {}", if on { "✓" } else { "○" }, w(&format!("n-{k}"), lang)), &format!("n:{k}"))
                    })
                    .collect(),
            );
        }
    } else {
        m = m.row(vec![(w("go-link", lang).to_string(), site(app, lang, "me.html#notify"))]);
    }
    m = m.row(vec![data(w("language", lang), "m:lang")]);
    if chat.agreed {
        m = m
            .row(vec![data(w("clear", lang), "ai:clear")])
            .row(vec![data(w("ai-withdraw", lang), "ai:off")]);
    }
    if chat.account.is_some() {
        m = m.row(vec![data(w("unlink", lang), "m:stop")]);
    }
    m.row(vec![data(w("delete", lang), "del:ask")]).row(vec![data(w("menu", lang), "m:home")])
}

// ---------------------------------------------------------------- the AI's tools here

/// Who the AI is answering in the bot.
#[derive(Clone, Debug)]
pub struct Seat {
    key: String,
    pub account: Option<String>,
    lang: &'static str,
}

const PAGES: [(&str, &str, &str); 14] = [
    ("orders", "orders.html", "see-order"),
    ("messages", "messages.html", "open-msgs"),
    ("seller_orders", "seller-orders.html", "open-sorders"),
    ("parcels", "parcels.html", "p-parcels"),
    ("notifications", "me.html#notify", "p-notify"),
    ("security", "me.html#security", "p-security"),
    ("sell", "sell.html", "p-sell"),
    ("become_agent", "seller-agent.html", "p-agent"),
    ("fees", "fees.html", "p-fees"),
    ("buyer_guide", "start.html", "p-start"),
    ("seller_guide", "seller-start.html", "p-seller-start"),
    ("promote", "promote.html", "p-promote"),
    ("rulings", "rulings.html", "p-rulings"),
    ("support", "support.html", "human"),
];

pub fn tools() -> Vec<Value> {
    let pages: Vec<&str> = PAGES.iter().map(|p| p.0).collect();
    let kinds = crate::notify::KINDS;
    let obj = |req: &[&str], props: Value| json!({"type": "object", "additionalProperties": false, "required": req, "properties": props});
    vec![
        json!({"name": "search_goods", "description": "Search the goods listed on this site and show them to the user with pictures.",
            "input_schema": obj(&["query"], json!({"query": {"type": "string", "description": "a few words, best in Chinese or English"}}))}),
        json!({"name": "find_agents", "description": "Show the user the buying agents who ship to a place.",
            "input_schema": obj(&["country"], json!({"country": {"type": "string", "description": "ISO 3166-1 alpha-2 code; CN for mainland China"}, "link": {"type": "string", "description": "the goods' link, when the user gave one"}}))}),
        json!({"name": "make_request", "description": "Give the user a key that opens the buying request page with the link and place filled in.",
            "input_schema": obj(&[], json!({"link": {"type": "string"}, "country": {"type": "string"}}))}),
        json!({"name": "my_orders", "description": "Show the user what waits for them and their orders in progress. You are not told the contents.", "input_schema": obj(&[], json!({}))}),
        json!({"name": "set_language", "description": "Change the language of the bot's own messages and notices.",
            "input_schema": obj(&["language"], json!({"language": {"type": "string", "enum": LANGS}}))}),
        json!({"name": "set_notices", "description": "Switch kinds of notices on or off for the linked account: messages; trade (requests and quotes); orders (progress); due (deadlines); watch (saved goods and followed shops).",
            "input_schema": obj(&["kinds", "on"], json!({"kinds": {"type": "array", "items": {"type": "string", "enum": kinds}}, "on": {"type": "boolean"}}))}),
        json!({"name": "open_page", "description": "Give the user a key that opens a page of the site.",
            "input_schema": obj(&["page"], json!({"page": {"type": "string", "enum": pages}}))}),
    ]
}

/// Do one of `tools`: what the model is told, whether it went wrong, what the chat is shown.
/// The model learns what anyone can read on the site; of the account's own things it learns
/// only that they were shown.
pub async fn run_tool(app: &Arc<App>, seat: &Seat, name: &str, input: &Value) -> Option<(Value, bool, Vec<Value>)> {
    let s = |k: &str| input[k].as_str().map(str::trim).filter(|x| !x.is_empty()).map(str::to_string);
    let place = |k: &str| s(k).and_then(|c| place_of(&c));
    let link = || s("link").filter(|l| l.len() <= 1000 && crate::consts::link_host(l).is_some());
    let no = |m: &str| Some((json!(m), true, Vec::new()));
    Some(match name {
        "search_goods" => {
            let q: String = s("query")?.chars().take(60).collect();
            let l = goods_for(app, seat.lang, &q);
            let top: Vec<Value> = l
                .iter()
                .take(5)
                .map(|i| json!({"title": local(i, "title", seat.lang), "price": price_of(i, "en")}))
                .collect();
            let show = if l.is_empty() { vec![] } else { vec![json!({"show": "goods", "query": q})] };
            (json!({"found": l.len(), "first": top}), false, show)
        }
        "find_agents" => {
            let Some(cc) = place("country") else { return no("no such country code") };
            let l = agents_for(app, &cc);
            let top: Vec<Value> = l
                .iter()
                .take(AGENTS_PAGE)
                .map(|a| json!({"name": local(a, "nickname", seat.lang), "fee": fee_of(a), "platforms": a["platforms"]}))
                .collect();
            (
                json!({"place": place_name(&cc, seat.lang), "found": l.len(), "first": top}),
                false,
                vec![json!({"show": "agents", "country": cc, "link": link()})],
            )
        }
        "make_request" => match place("country").filter(|cc| agents_for(app, cc).is_empty()) {
            // A request goes to agents chosen on its page: with none, it cannot be sent.
            Some(cc) => (
                json!("no agent ships there, so a request cannot be sent; shown a key to be told when one does"),
                false,
                vec![json!({"show": "agents", "country": cc})],
            ),
            None => (
                json!("shown"),
                false,
                vec![json!({"show": "request", "country": place("country"), "link": link()})],
            ),
        },
        "my_orders" => match seat.account {
            Some(_) => (json!("shown to the user"), false, vec![json!({"show": "mine"})]),
            None => (
                json!("this chat is not linked to an account yet; the key to link it is shown"),
                false,
                vec![json!({"show": "link"})],
            ),
        },
        "set_language" => {
            let Some(l) = s("language").and_then(|l| lang_of(&l)) else {
                return no("no such language");
            };
            let key = seat.key.clone();
            let done = app
                .store
                .write(move |c| {
                    c.execute("UPDATE telegram_chats SET lang = ? WHERE chat = ?", params![l, key])?;
                    c.execute("UPDATE telegram_links SET lang = ? WHERE chat = ?", params![l, key])?;
                    Ok::<_, ApiError>(())
                })
                .await;
            (json!(if done.is_ok() { "done" } else { "it could not be saved" }), done.is_err(), Vec::new())
        }
        "set_notices" => {
            let Some(a) = seat.account.clone() else {
                return Some((
                    json!("this chat is not linked to an account yet; the key to link it is shown"),
                    false,
                    vec![json!({"show": "link"})],
                ));
            };
            let kinds: Vec<String> = input["kinds"].as_array()?.iter().filter_map(|k| k.as_str().map(str::to_string)).collect();
            let on = input["on"].as_bool()?;
            let done = app
                .store
                .write(move |c| {
                    for k in &kinds {
                        crate::notify::switch(c, &a, k, on)?;
                    }
                    Ok::<_, ApiError>(())
                })
                .await;
            (json!(if done.is_ok() { "done" } else { "it could not be saved" }), done.is_err(), Vec::new())
        }
        "open_page" => {
            let page = s("page")?;
            if !PAGES.iter().any(|p| p.0 == page) {
                return no("no such page");
            }
            (json!("shown"), false, vec![json!({"show": "page", "page": page})])
        }
        _ => return None,
    })
}

/// What a tool left to show, as a message.
async fn shown(app: &Arc<App>, chat: &Chat, x: &Value, ask: bool) -> Option<Msg> {
    let (lang, s) = (chat.lang, |k: &str| x[k].as_str());
    Some(match s("show") {
        None => order_msg(app, lang, x, ask).await,
        Some("goods") => goods(app, lang, s("query")?, 0).await,
        Some("agents") => agents(app, lang, s("country")?, s("link")),
        Some("request") => {
            Msg::of(w(if s("link").is_some() { "request-link" } else { "request-new" }, lang)).row(vec![request_page(app, lang, s("link"), s("country"))])
        }
        Some("mine") => mine(app, lang, chat.account.as_deref()?).await.ok()?,
        Some("link") => ask_link(app, lang),
        Some("page") => {
            let p = PAGES.iter().find(|p| Some(p.0) == s("page"))?;
            Msg::of(w(p.2, lang)).row(vec![(w("open-site", lang).to_string(), site(app, lang, p.1))])
        }
        Some(_) => return None,
    })
}

// ---------------------------------------------------------------- the conversation

struct Bot {
    app: Arc<App>,
    http: reqwest::Client,
    t: Telegram,
    /// One update of a chat at a time, in order.
    turns: Mutex<HashMap<i64, Arc<tokio::sync::Mutex<()>>>>,
    /// Messages of a chat in the minute that began then.
    had: Mutex<HashMap<i64, (i64, u32)>>,
}

enum Out {
    Send(Msg),
    /// In place of the message the key was under.
    Edit(Msg),
    /// A notice over the chat, for the key pressed.
    Toast(&'static str),
}

impl Bot {
    /// Whether the chat has written too much this minute; Some(true) the first time it is told.
    fn busy(&self, chat: i64, now: i64) -> Option<bool> {
        let mut had = self.had.lock().unwrap_or_else(|e| e.into_inner());
        if had.len() > 10_000 {
            had.retain(|_, h| h.0 > now - 60);
        }
        let h = had.entry(chat).or_insert((now, 0));
        if h.0 <= now - 60 {
            *h = (now, 0);
        }
        h.1 += 1;
        (h.1 > PER_MINUTE).then_some(h.1 == PER_MINUTE + 1)
    }

    async fn keep(&self, chat: &Chat, picked: bool) -> Result<()> {
        let (app, chat) = (self.app.clone(), chat.clone());
        self.app.store.write(move |c| save(&app, c, &chat, picked, db::now())).await
    }

    async fn say(&self, chat: i64, m: &Msg) {
        if let Err(e) = send(&self.http, &self.t, chat, m).await {
            tracing::warn!("telegram: {e}");
        }
    }

    /// Ask the AI, and send what it says and what its tools show.
    async fn ask(&self, chat: &Chat, text: &str) -> Vec<Out> {
        let (app, lang) = (&self.app, chat.lang);
        let menu = data(w("menu", lang), "m:home");
        if !crate::help::offered(app) {
            return vec![Out::Send(Msg::of(w("ai-off", lang)).row(vec![menu]))];
        }
        let talk = talk_of(app, &chat.key);
        let (a, t2) = (app.clone(), talk.clone());
        let before = app
            .store
            .read(move |c| crate::asked::recent(&a, c, &t2, TALK, db::now() - TALK_AGE))
            .await
            .unwrap_or_default();
        let seat = Seat {
            key: chat.key.clone(),
            account: chat.account.clone(),
            lang,
        };
        let typing = json!({"chat_id": chat.id, "action": "typing"});
        let work = crate::help::reply(app, &chat.key, lang, before, text, talk, seat);
        tokio::pin!(work);
        // The sign lasts five seconds at Telegram.
        let mut tick = tokio::time::interval(Duration::from_millis(4500));
        let got = loop {
            tokio::select! {
                r = &mut work => break r,
                _ = tick.tick() => { let _ = call(&self.http, &self.t, "sendChatAction", &typing).await; }
            }
        };
        match got {
            Ok((said, shows)) => {
                // It may have changed the language: keys and what is shown come in the new one.
                let mut chat = chat.clone();
                let (a, id) = (app.clone(), chat.id);
                if let Ok(c) = app.store.read(move |c| load(&a, c, id, lang)).await {
                    chat = c;
                }
                let mut out = Vec::new();
                if !said.is_empty() {
                    let mut m = Msg::of(esc(&said.chars().take(3900).collect::<String>()));
                    if shows.is_empty() {
                        m = m.row(vec![
                            (w("human", chat.lang).to_string(), site(app, chat.lang, "support.html")),
                            data(w("menu", chat.lang), "m:home"),
                        ]);
                    }
                    out.push(Out::Send(m));
                }
                for (x, ask) in shows {
                    out.extend(shown(app, &chat, &x, ask).await.map(Out::Send));
                }
                out
            }
            Err(k) => vec![Out::Send(Msg::of(w(k, lang)).row(vec![menu]))],
        }
    }

    /// To the AI: at once when it agreed, else the words are kept until it does.
    async fn to_ai(&self, chat: &mut Chat, text: &str) -> Vec<Out> {
        let lang = chat.lang;
        if !crate::help::offered(&self.app) {
            return vec![Out::Send(Msg::of(w("ai-off", lang)).row(vec![data(w("menu", lang), "m:home")]))];
        }
        chat.wait.clear();
        if !chat.agreed {
            chat.body = text.to_string();
            return vec![Out::Send(
                Msg::of(w("consent", lang)).row(vec![data(w("refuse", lang), "m:home"), data(w("agree", lang), "ai:yes")]),
            )];
        }
        chat.ai = true;
        chat.body.clear();
        if text.is_empty() {
            return vec![Out::Send(Msg::of(w("ai-on", lang)).row(vec![data(w("menu", lang), "m:home")]))];
        }
        // Saved first: a tool may change the chat's language while the answer is written.
        let _ = self.keep(chat, false).await;
        self.ask(chat, text).await
    }

    async fn written(&self, chat: &mut Chat, text: &str) -> Vec<Out> {
        let (app, lang) = (&self.app, chat.lang);
        let one = |m: Msg| vec![Out::Send(m)];
        let menu = || vec![data(w("menu", lang), "m:home")];
        let (cmd, rest) = match text.strip_prefix('/') {
            Some(t) => {
                let (c, r) = t.split_once(char::is_whitespace).unwrap_or((t, ""));
                (c.split('@').next().unwrap_or(c).to_lowercase(), r.trim().to_string())
            }
            None => (String::new(), text.to_string()),
        };
        // A command starts afresh.
        if !cmd.is_empty() {
            chat.wait.clear();
        }
        match cmd.as_str() {
            "start" if !rest.is_empty() => {
                let (mut c2, now) = (chat.clone(), db::now());
                let done = app.store.write(move |c| Ok::<_, anyhow::Error>((link(c, &mut c2, &rest, now)?, c2))).await;
                match done {
                    Ok((true, c)) => {
                        *chat = c;
                        let hello = Msg::of(w("linked", chat.lang));
                        vec![Out::Send(hello), Out::Send(languages(chat.lang)), Out::Send(home(app, chat.lang))]
                    }
                    Ok((false, _)) => vec![Out::Send(Msg::of(w("stale", lang))), Out::Send(home(app, lang))],
                    Err(e) => {
                        tracing::warn!("telegram: {e:#}");
                        one(Msg::of(w("ai-fail", lang)))
                    }
                }
            }
            "start" | "menu" | "help" => {
                chat.ai = false;
                one(home(app, lang))
            }
            "language" => one(languages(lang)),
            "settings" => one(settings(app, chat).await),
            "stop" => self.unlink(chat).await,
            "my" => one(self.my(chat).await),
            "ask" => self.to_ai(chat, &rest).await,
            "order" if rest.is_empty() => {
                chat.wait = "order".into();
                one(Msg::of(w("send-order", lang)).row(menu()))
            }
            "search" if rest.is_empty() => {
                chat.wait = "search".into();
                one(Msg::of(w("send-search", lang)).row(menu()))
            }
            "search" => {
                chat.body = rest.chars().take(60).collect();
                one(goods(app, lang, &chat.body, 0).await)
            }
            "agents" if rest.is_empty() => {
                (chat.wait, chat.body) = ("place".into(), String::new());
                one(places(lang, None))
            }
            // To the AI, whatever it is: it has all that the keys have.
            _ if chat.ai => self.to_ai(chat, text).await,
            _ => self.read(chat, &rest).await,
        }
    }

    /// Words outside the AI: what was asked for, or what they plainly are.
    async fn read(&self, chat: &mut Chat, text: &str) -> Vec<Out> {
        let (app, lang) = (&self.app, chat.lang);
        let one = |m: Msg| vec![Out::Send(m)];
        if let Some(n) = number_in(text) {
            chat.wait.clear();
            return one(orders(app, lang, &n).await);
        }
        if let Some(l) = link_in(text) {
            (chat.wait, chat.body) = ("place".into(), l.clone());
            return one(places(lang, Some(&l)));
        }
        match std::mem::take(&mut chat.wait).as_str() {
            "search" => {
                chat.body = text.chars().take(60).collect();
                one(goods(app, lang, &chat.body, 0).await)
            }
            "place" => match place_of(text) {
                Some(cc) => one(agents(app, lang, &cc, Some(chat.body.as_str()).filter(|b| !b.is_empty()))),
                None => {
                    chat.wait = "place".into();
                    one(Msg::of(w("no-place", lang)).row(vec![data(w("menu", lang), "m:home")]))
                }
            },
            "order" => {
                chat.wait = "order".into();
                one(Msg::of(w("send-order", lang)).row(vec![data(w("menu", lang), "m:home")]))
            }
            _ => {
                if let Some(cc) = place_of(text) {
                    chat.body.clear();
                    return one(agents(app, lang, &cc, None));
                }
                chat.body = text.chars().take(1000).collect();
                let mut m = Msg::of(w("what-to-do", lang));
                if crate::help::offered(app) {
                    m = m.row(vec![data(&format!("✦ {}", w("ai", lang)), "w:ai")]);
                }
                one(m.row(vec![data(w("search", lang), "w:search"), data(w("menu", lang), "m:home")]))
            }
        }
    }

    async fn my(&self, chat: &Chat) -> Msg {
        match &chat.account {
            None => ask_link(&self.app, chat.lang),
            Some(a) => mine(&self.app, chat.lang, a).await.unwrap_or_else(|_| Msg::of(w("ai-fail", chat.lang))),
        }
    }

    async fn unlink(&self, chat: &mut Chat) -> Vec<Out> {
        let key = chat.key.clone();
        let gone = self
            .app
            .store
            .write(move |c| Ok::<_, anyhow::Error>(c.execute("DELETE FROM telegram_links WHERE chat = ?", [key])?))
            .await;
        if gone.is_err() {
            return vec![Out::Send(Msg::of(w("ai-fail", chat.lang)))];
        }
        chat.account = None;
        vec![Out::Send(Msg::of(w("stopped", chat.lang)).row(vec![data(w("menu", chat.lang), "m:home")]))]
    }

    async fn forget_talk(&self, chat: &Chat) -> Result<()> {
        let (app, talk) = (self.app.clone(), talk_of(&self.app, &chat.key));
        self.app
            .store
            .write(move |c| crate::asked::forget(&app, c, &talk))
            .await
            .map_err(|e| anyhow::anyhow!("{e:?}"))
    }

    async fn pressed(&self, chat: &mut Chat, d: &str) -> Vec<Out> {
        let (app, lang) = (self.app.clone(), chat.lang);
        let menu = || vec![data(w("menu", lang), "m:home")];
        let (what, arg) = d.split_once(':').unwrap_or((d, ""));
        match (what, arg) {
            ("m", "home") => {
                (chat.ai, chat.wait, chat.body) = (false, String::new(), String::new());
                vec![Out::Send(home(&app, lang))]
            }
            ("m", "ask") => self.to_ai(chat, "").await,
            ("w", "ai") => {
                let t = std::mem::take(&mut chat.body);
                self.to_ai(chat, &t).await
            }
            ("w", "search") => vec![Out::Send(goods(&app, lang, &chat.body.chars().take(60).collect::<String>(), 0).await)],
            ("m", "order") => {
                (chat.wait, chat.ai) = ("order".into(), false);
                vec![Out::Send(Msg::of(w("send-order", lang)).row(menu()))]
            }
            ("m", "search") => {
                (chat.wait, chat.ai) = ("search".into(), false);
                vec![Out::Send(Msg::of(w("send-search", lang)).row(menu()))]
            }
            ("m", "agents") => {
                (chat.wait, chat.body, chat.ai) = ("place".into(), String::new(), false);
                vec![Out::Send(places(lang, None))]
            }
            ("m", "my") => vec![Out::Send(self.my(chat).await)],
            ("m", "set") => vec![Out::Send(settings(&app, chat).await)],
            ("m", "lang") => vec![Out::Send(languages(lang))],
            ("m", "stop") => self.unlink(chat).await,
            ("lang", l) => {
                let Some(l) = LANG_KEYS.iter().find(|k| k.0 == l).map(|k| k.0) else {
                    return Vec::new();
                };
                chat.lang = l;
                if self.keep(chat, true).await.is_err() {
                    return vec![Out::Toast(w("ai-fail", lang))];
                }
                vec![Out::Toast(w("lang-now", l)), Out::Edit(languages(l)), Out::Send(home(&app, l))]
            }
            ("to", cc) if crate::consts::country_ok(cc) || cc == "CN" => {
                let link = Some(chat.body.clone()).filter(|b| chat.wait == "place" && !b.is_empty());
                chat.wait.clear();
                vec![Out::Send(agents(&app, lang, cc, link.as_deref()))]
            }
            ("g", n) => vec![Out::Edit(goods(&app, lang, &chat.body, n.parse().unwrap_or(0)).await)],
            ("o", a) if a.len() == 42 => vec![Out::Send(orders(&app, lang, a).await)],
            ("oy", a) if a.len() == 42 => self.to_ai(chat, &wf("it-is", lang, a)).await,
            ("ai", "yes") => {
                chat.agreed = true;
                let t = std::mem::take(&mut chat.body);
                self.to_ai(chat, &t).await
            }
            ("ai", "clear") => match self.forget_talk(chat).await {
                Ok(()) => vec![Out::Toast(w("cleared", lang))],
                Err(_) => vec![Out::Toast(w("ai-fail", lang))],
            },
            ("ai", "off") => {
                if self.forget_talk(chat).await.is_err() {
                    return vec![Out::Toast(w("ai-fail", lang))];
                }
                (chat.agreed, chat.ai) = (false, false);
                chat.body.clear();
                vec![Out::Toast(w("ai-withdrawn", lang)), Out::Edit(settings(&app, chat).await)]
            }
            ("n", k) => {
                let Some(a) = chat.account.clone() else {
                    return vec![Out::Send(ask_link(&app, lang))];
                };
                let (k, sure) = k.strip_suffix('!').map(|k| (k, true)).unwrap_or((k, false));
                let (a2, k2) = (a.clone(), k.to_string());
                let off = app
                    .store
                    .read(move |c| Ok::<_, anyhow::Error>(crate::notify::off(c, &a2)?))
                    .await
                    .unwrap_or_default();
                let on = off.contains(&k2);
                if k == "due" && !on && !sure {
                    return vec![Out::Send(
                        Msg::of(w("due-sure", lang)).row(vec![data(w("cancel", lang), "m:set"), data(w("due-off", lang), "n:due!")]),
                    )];
                }
                let done = app.store.write(move |c| Ok::<_, anyhow::Error>(crate::notify::switch(c, &a, &k2, on)?)).await;
                if done.is_err() {
                    return vec![Out::Toast(w("ai-fail", lang))];
                }
                vec![Out::Edit(settings(&app, chat).await)]
            }
            ("del", "ask") => vec![Out::Send(
                Msg::of(w("delete-sure", lang)).row(vec![data(w("cancel", lang), "m:set"), data(w("delete-yes", lang), "del:yes")]),
            )],
            _ => Vec::new(),
        }
    }

    /// Everything kept of the chat goes: the link, its language, the consent, the AI chat.
    async fn delete(&self, chat: &Chat) -> bool {
        let key = chat.key.clone();
        if self.forget_talk(chat).await.is_err() {
            return false;
        }
        let gone = self.app.store.write(move |c| {
            c.execute("DELETE FROM telegram_links WHERE chat = ?", [&key])?;
            c.execute("DELETE FROM telegram_chats WHERE chat = ?", [&key])?;
            Ok::<_, anyhow::Error>(())
        });
        gone.await.is_ok()
    }

    async fn update(&self, u: Value) {
        let press = &u["callback_query"];
        let m = if press.is_object() { &press["message"] } else { &u["message"] };
        let Some(id) = m["chat"]["id"].as_i64() else { return };
        // Only a private chat with one person: a group's words are nobody's own.
        if m["chat"]["type"] != "private" {
            return;
        }
        let lock = {
            let mut t = self.turns.lock().unwrap_or_else(|e| e.into_inner());
            if t.len() > 5_000 {
                t.retain(|_, l| Arc::strong_count(l) > 1);
            }
            t.entry(id).or_default().clone()
        };
        let _turn = lock.lock().await;
        let from = if press.is_object() { &press["from"] } else { &m["from"] };
        let (told, now) = (from["language_code"].as_str().unwrap_or("en").to_string(), db::now());
        let app = self.app.clone();
        let mut chat = match self.app.store.read(move |c| load(&app, c, id, &told)).await {
            Ok(c) => c,
            Err(e) => return tracing::warn!("telegram: {e:#}"),
        };
        if let Some(first) = self.busy(id, now) {
            if first {
                self.say(id, &Msg::of(w("slow", chat.lang))).await;
            }
            return;
        }
        let was = chat.lang;
        let out = if let Some(d) = press["data"].as_str() {
            if d == "del:yes" {
                let done = self.delete(&chat).await;
                self.toast(press, None).await;
                return self.say(id, &Msg::of(w(if done { "deleted" } else { "ai-fail" }, was))).await;
            }
            // Telegram wants to hear at once that the press arrived; a language key's notice waits.
            if !d.starts_with("lang:") && !d.starts_with("ai:") && !d.starts_with("n:") {
                self.toast(press, None).await;
            }
            self.pressed(&mut chat, d).await
        } else if let Some(t) = m["text"].as_str().or(m["caption"].as_str()) {
            let t = crate::messages::clean_text(t);
            if t.is_empty() {
                return;
            }
            self.written(&mut chat, &t).await
        } else {
            return;
        };
        // The AI may have changed the chat's language meanwhile: `keep` leaves it alone.
        if let Err(e) = self.keep(&chat, false).await {
            tracing::warn!("telegram: {e:#}");
        }
        if press.is_object() {
            let note = out.iter().find_map(|o| if let Out::Toast(t) = o { Some(*t) } else { None });
            let late = press["data"]
                .as_str()
                .is_some_and(|d| d.starts_with("lang:") || d.starts_with("ai:") || d.starts_with("n:"));
            if late {
                self.toast(press, note).await;
            }
        }
        for o in out {
            let done = match (&o, m["message_id"].as_i64()) {
                (Out::Send(m), _) | (Out::Edit(m), None) => send(&self.http, &self.t, id, m).await,
                (Out::Edit(m), Some(under)) => edit(&self.http, &self.t, id, under, m).await,
                (Out::Toast(_), _) => Ok(()),
            };
            if let Err(e) = done {
                tracing::warn!("telegram: {e}");
            }
        }
    }

    async fn toast(&self, press: &Value, text: Option<&str>) {
        let mut body = json!({"callback_query_id": press["id"]});
        if let Some(t) = text {
            body["text"] = json!(t);
        }
        if let Err(e) = call(&self.http, &self.t, "answerCallbackQuery", &body).await {
            tracing::warn!("telegram answerCallbackQuery: {e}");
        }
    }
}

/// `0x` and 40 or 64 digits somewhere in the words (a block explorer's address counts).
fn number_in(text: &str) -> Option<String> {
    let t = text.to_ascii_lowercase();
    t.match_indices("0x").find_map(|(i, _)| {
        let h: String = t[i + 2..].chars().take_while(char::is_ascii_hexdigit).collect();
        matches!(h.len(), 40 | 64).then(|| format!("0x{h}"))
    })
}

/// A shop platform's link somewhere in the words, as shared from its app.
fn link_in(text: &str) -> Option<String> {
    let i = text.find("https://").or_else(|| text.find("http://"))?;
    let l: String = text[i..]
        .chars()
        .take_while(|c| !c.is_whitespace() && !"\"'<>，。、）)】」".contains(*c))
        .take(1000)
        .collect();
    platform_of(&l).filter(|p| p.id != "other").map(|_| l)
}

/// The bot's menu of commands, for each language Telegram may be set to; English for the rest.
async fn menu(http: &reqwest::Client, t: &Telegram, ai: bool) {
    let list = |l: &str| {
        let mut c = vec![
            ("menu", "c-menu"),
            ("ask", "ai"),
            ("order", "order"),
            ("agents", "agents"),
            ("search", "search"),
        ];
        c.extend([("my", "my"), ("settings", "settings"), ("language", "language"), ("stop", "unlink")]);
        c.retain(|x| ai || x.0 != "ask");
        c.iter().map(|(c, k)| json!({"command": c, "description": w(k, l)})).collect::<Vec<_>>()
    };
    for l in std::iter::once("").chain(LANGS) {
        let mut body = json!({"scope": {"type": "all_private_chats"}, "commands": list(if l.is_empty() { "en" } else { l })});
        if !l.is_empty() {
            body["language_code"] = json!(l);
        }
        if let Err(e) = call(http, t, "setMyCommands", &body).await {
            return tracing::warn!("telegram setMyCommands: {e}");
        }
    }
}

/// Read the bot's updates by long polling, for as long as the server runs.
pub async fn run(app: Arc<App>) {
    let Some(t) = app.cfg.notify.telegram.clone() else { return };
    let Ok(http) = crate::notify::client(40) else { return };
    menu(&http, &t, app.cfg.ai.is_some()).await;
    let bot = Arc::new(Bot {
        app,
        http,
        t,
        turns: Mutex::default(),
        had: Mutex::default(),
    });
    let mut offset: i64 = 0;
    loop {
        let ask = json!({"timeout": 25, "offset": offset, "allowed_updates": ["message", "callback_query"]});
        let updates = match call(&bot.http, &bot.t, "getUpdates", &ask).await {
            Ok(v) => v.as_array().cloned().unwrap_or_default(),
            Err(e) => {
                tracing::warn!("telegram getUpdates: {e}");
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            }
        };
        for u in updates {
            if let Some(id) = u["update_id"].as_i64() {
                offset = offset.max(id + 1);
            }
            // An answer of the AI takes seconds: one chat does not hold up another.
            let b = bot.clone();
            tokio::spawn(async move { b.update(u).await });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chat_s_number_is_sealed() {
        let (a, b) = ([1u8; 32], [2u8; 32]);
        for n in [42i64, -100_123, i64::MAX] {
            let s = seal_chat(&a, n);
            assert_eq!((open_chat(&a, &s), open_chat(&b, &s)), (Some(n), None));
            assert!(s == seal_chat(&a, n) && s != seal_chat(&b, n) && !s.contains(&n.to_string()));
        }
        assert_eq!(open_chat(&a, "42"), None);
    }

    #[test]
    fn a_span_in_words() {
        for (s, w) in [
            (2 * 86_400, "يومان"),
            (6 * 86_400 + 5, "6 أيام"),
            (12 * 86_400, "12 يومًا"),
            (3 * 3_600, "3 ساعات"),
            (30, "دقيقة واحدة"),
        ] {
            assert_eq!(span("ar", s), w);
        }
        assert_eq!((span("zh", 47 * 3_600), span("en", 5 * 86_400)), ("47 小时".to_string(), "5 d".to_string()));
    }

    #[test]
    fn words_say_what_they_are() {
        let a = "0x3E5a4a407c63849c2b148974357cd4e2daff0100";
        assert_eq!(number_in(&format!("看 https://basescan.org/address/{a}#x")), Some(a.to_lowercase()));
        assert_eq!(number_in("0x1234"), None);
        let jd = "https://item.jd.com/100012043978.html";
        assert_eq!(link_in(&format!("【京东】{jd} 「耳机」")).as_deref(), Some(jd));
        assert_eq!(link_in("https://example.org/x"), None);
        for (s, cc) in [
            ("德国", "DE"),
            ("germany", "DE"),
            ("España", "ES"),
            ("de", "DE"),
            ("中国", "CN"),
            ("葡萄牙", "PT"),
            ("Alemania", "DE"),
        ] {
            assert_eq!(place_of(s).as_deref(), Some(cc), "{s}");
        }
        assert_eq!(place_of("怎么付款"), None);
        assert_eq!(percent("a b/ü"), "a%20b%2F%C3%BC");
    }
}
