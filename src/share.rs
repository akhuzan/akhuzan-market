//! Pictures for shared links (spec §5.16): one for every item, shop, buying agent and want, and for
//! any other page, in the reader's language. A chat app shows the wide one (1200×630) beside the
//! link; the tall one (1080×1440) carries a QR code, for places that show no links.
//!
//! The left of a picture is photographs and a quiet strip of tiles made from the site's mark; which
//! tiles stand there follows from the thing's own id, so an address always has the same picture.
//! The words come from the published data alone. Everything is drawn here as SVG and turned into a
//! JPEG with the fonts in `fonts_dir`; without fonts there are no pictures and the pages fall back
//! to the photograph or avatar they had.

use anyhow::{anyhow, Context, Result};
use axum::extract::{Path as UrlPath, RawQuery, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use icu_segmenter::{options::WordBreakInvariantOptions, WordSegmenter};
use resvg::{tiny_skia, usvg};
use serde::Serialize;
use serde_json::{json, Value};
use skrifa::raw::TableProvider;
use skrifa::MetadataProvider;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use crate::app::App;
use crate::consts;
use crate::error::{ApiError, ApiResult};

/// Changes with the way pictures are drawn, so that old files are not served for new ones.
const DRAWN: u32 = 1;
/// At most this many files are kept; the oldest quarter goes when there are more.
const KEPT: usize = 4000;
const SITE: &str = "akhuzanmarket.xyz";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Item,
    Shop,
    Agent,
    Want,
    Page,
}

impl Kind {
    pub fn of(s: &str) -> Option<Kind> {
        Some(match s {
            "item" => Kind::Item,
            "shop" => Kind::Shop,
            "agent" => Kind::Agent,
            "want" => Kind::Want,
            "page" => Kind::Page,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Item => "item",
            Kind::Shop => "shop",
            Kind::Agent => "agent",
            Kind::Want => "want",
            Kind::Page => "page",
        }
    }
}

/// What a picture says. Everything drawn follows from this, so its hash names the file.
#[derive(Clone, Debug, Serialize)]
pub struct Face {
    pub kind: Kind,
    pub id: String,
    pub lang: &'static str,
    pub name: String,
    /// The price or the budget, and what stands after it.
    pub big: Option<(String, String)>,
    pub facts: Vec<String>,
    /// File names under the pictures' directory.
    pub pics: Vec<String>,
    pub avatar: Option<String>,
    /// The colour behind an initial, as the pages choose it.
    pub hue: &'static str,
    /// An agent's platforms.
    pub words: Vec<String>,
    /// The page the picture is of, from the site's root.
    pub path: String,
}

impl Face {
    /// The line under the picture in a chat: what it is and what it costs.
    pub fn say(&self) -> String {
        let t = say(self.lang);
        match (&self.big, self.kind) {
            (Some((n, u)), Kind::Want) => {
                format!("{}{}{} · {}", t.want, if self.lang == "zh" { "：" } else { ": " }, self.name, join_unit(n, u))
            }
            (Some((n, u)), _) => format!("{} · {}", self.name, join_unit(n, u)),
            _ => self.name.clone(),
        }
    }

    pub fn tag(&self) -> String {
        let bytes = serde_json::to_vec(&(DRAWN, self)).unwrap_or_default();
        crate::crypto::hex_encode(&crate::crypto::sha256(&bytes))[..16].to_string()
    }

    /// The address of the picture, from the site's root.
    pub fn url(&self, tall: bool) -> String {
        format!(
            "/share/{}/{}.{}{}.jpg?v={}",
            self.kind.name(),
            self.id,
            self.lang,
            if tall { ".poster" } else { "" },
            self.tag()
        )
    }
}

fn join_unit(n: &str, u: &str) -> String {
    if u.is_empty() {
        n.to_string()
    } else {
        format!("{n} {u}")
    }
}

// ------------------------------------------------------------------ words

/// The fixed words of the pictures and of a shared link.
pub struct Say {
    /// The line that goes with every shared link.
    pub look: &'static str,
    foot: &'static str,
    scan: &'static str,
    want: &'static str,
    held: &'static str,
    digital: &'static str,
    abroad: &'static str,
    shop: &'static str,
    within: &'static str,
    open_price: &'static str,
    first: &'static str,
    from: fn(&str) -> String,
    sale: fn(usize) -> String,
    scope: [&'static str; 3],
    fee: fn(&str, Option<&str>) -> String,
    sends: fn(usize) -> String,
    home_only: &'static str,
    ship_to: fn(&str) -> String,
    offers: fn(u64) -> String,
    /// The front page and the page that invites to open a shop: a name and two facts.
    home: [&'static str; 3],
    open: [&'static str; 3],
}

fn s_if(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub fn say(lang: &str) -> &'static Say {
    static ZH: Say = Say {
        look: "来看一看：圣山市场的分享链接",
        foot: "圣山市场 · USDC 担保交易",
        scan: "扫码查看",
        want: "求购",
        held: "货款由合约托管，收货后放款",
        digital: "数字商品",
        abroad: "可寄海外",
        shop: "店铺",
        within: "USDC 以内",
        open_price: "价格面议",
        first: "等候第一家报价",
        from: |p| format!("{p}发货"),
        sale: |n| format!("{n} 件在售"),
        scope: ["国内代购", "跨境代购", "国内与跨境代购"],
        fee: |p, m| m.map_or(format!("加价 {p}%"), |m| format!("加价 {p}%，最低 {m} 元")),
        sends: |n| format!("寄往 {n} 个国家和地区"),
        home_only: "寄往中国境内",
        ship_to: |p| format!("收货地 {p}"),
        offers: |n| format!("已有 {n} 家报价"),
        home: ["用 USDC 买中国的东西", "找代购买淘宝、京东上的商品", "货款由合约托管，收货后放款"],
        open: ["在圣山市场开店", "卖给世界各地的买家，收 USDC", "不收上架费和佣金"],
    };
    static EN: Say = Say {
        look: "Take a look: a link shared from Akhuzan Market",
        foot: "Akhuzan Market · USDC escrow",
        scan: "Scan to view",
        want: "Wanted",
        held: "Paid out after you receive it",
        digital: "Digital item",
        abroad: "Ships abroad",
        shop: "Shop",
        within: "USDC at most",
        open_price: "Open to offers",
        first: "No offers yet",
        from: |p| format!("From {p}"),
        sale: |n| s_if(n, "item on sale", "items on sale"),
        scope: ["Buying agent in China", "Cross-border buying agent", "Buying agent, China and abroad"],
        fee: |p, m| m.map_or(format!("{p}% fee"), |m| format!("{p}% fee, min. {m} CNY")),
        sends: |n| format!("Ships to {}", s_if(n, "country or region", "countries and regions")),
        home_only: "Ships within mainland China",
        ship_to: |p| format!("Ship to {p}"),
        offers: |n| s_if(n as usize, "offer so far", "offers so far"),
        home: [
            "Buy from China with USDC",
            "Agents buy on Taobao and JD for you",
            "Paid out after you receive it",
        ],
        open: ["Open your shop", "Sell to buyers anywhere, get paid in USDC", "No listing fee, no commission"],
    };
    static ES: Say = Say {
        look: "Échale un vistazo: enlace compartido de Akhuzan Market",
        foot: "Akhuzan Market · Depósito en USDC",
        scan: "Escanea para ver",
        want: "Se busca",
        held: "Se paga cuando lo recibes",
        digital: "Artículo digital",
        abroad: "Envío internacional",
        shop: "Tienda",
        within: "USDC como máximo",
        open_price: "Precio a convenir",
        first: "Aún sin ofertas",
        from: |p| format!("Sale de {p}"),
        sale: |n| s_if(n, "artículo a la venta", "artículos a la venta"),
        scope: [
            "Agente de compras en China",
            "Agente de compras internacional",
            "Agente en China e internacional",
        ],
        fee: |p, m| m.map_or(format!("Comisión del {p} %"), |m| format!("Comisión {p} %, mín. {m} CNY")),
        sends: |n| format!("Envía a {}", s_if(n, "país o región", "países y regiones")),
        home_only: "Envía dentro de China continental",
        ship_to: |p| format!("Destino: {p}"),
        offers: |n| s_if(n as usize, "oferta recibida", "ofertas recibidas"),
        home: ["Compra en China con USDC", "Agentes que compran en Taobao y JD", "Se paga cuando lo recibes"],
        open: [
            "Abre tu tienda",
            "Vende a todo el mundo y cobra en USDC",
            "Sin tarifa de publicación ni comisión",
        ],
    };
    static FR: Say = Say {
        look: "Jetez un œil : un lien partagé depuis Akhuzan Market",
        foot: "Akhuzan Market · USDC sous séquestre",
        scan: "Scannez pour voir",
        want: "Recherché",
        held: "Payé après votre réception",
        digital: "Article numérique",
        abroad: "Livraison internationale",
        shop: "Boutique",
        within: "USDC au plus",
        open_price: "Prix à discuter",
        first: "Pas encore d’offre",
        from: |p| format!("Expédié de {p}"),
        sale: |n| s_if(n, "article en vente", "articles en vente"),
        scope: ["Agent d’achat en Chine", "Agent d’achat international", "Agent en Chine et international"],
        fee: |p, m| m.map_or(format!("Commission de {p} %"), |m| format!("Commission {p} %, min. {m} CNY")),
        sends: |n| format!("Livre dans {}", s_if(n, "pays ou région", "pays et régions")),
        home_only: "Livre en Chine continentale",
        ship_to: |p| format!("Destination : {p}"),
        offers: |n| s_if(n as usize, "offre reçue", "offres reçues"),
        home: [
            "Achetez en Chine avec des USDC",
            "Des agents achètent pour vous sur Taobao et JD",
            "Payé après votre réception",
        ],
        open: [
            "Ouvrez votre boutique",
            "Vendez dans le monde entier, payé en USDC",
            "Ni frais d’annonce ni commission",
        ],
    };
    static ID: Say = Say {
        look: "Coba lihat: tautan yang dibagikan dari Akhuzan Market",
        foot: "Akhuzan Market · Rekber USDC",
        scan: "Pindai untuk melihat",
        want: "Dicari",
        held: "Dibayarkan setelah Anda terima",
        digital: "Barang digital",
        abroad: "Kirim ke luar negeri",
        shop: "Toko",
        within: "USDC paling banyak",
        open_price: "Harga bisa dibicarakan",
        first: "Belum ada penawaran",
        from: |p| format!("Dikirim dari {p}"),
        sale: |n| format!("{n} barang dijual"),
        scope: ["Agen beli di Tiongkok", "Agen beli lintas negara", "Agen di Tiongkok dan lintas negara"],
        fee: |p, m| m.map_or(format!("Biaya {p}%"), |m| format!("Biaya {p}%, min. {m} CNY")),
        sends: |n| format!("Kirim ke {n} negara dan wilayah"),
        home_only: "Kirim di Tiongkok daratan",
        ship_to: |p| format!("Tujuan: {p}"),
        offers: |n| format!("{n} penawaran masuk"),
        home: [
            "Beli dari Tiongkok dengan USDC",
            "Agen membelikan di Taobao dan JD",
            "Dibayarkan setelah Anda terima",
        ],
        open: ["Buka toko Anda", "Jual ke mana saja dan terima USDC", "Tanpa biaya tayang dan komisi"],
    };
    static AR: Say = Say {
        look: "ألقِ نظرة: رابط من سوق أخوزان",
        foot: "سوق أخوزان · ضمان بعملة USDC",
        scan: "امسح للعرض",
        want: "مطلوب",
        held: "يُدفع للبائع بعد استلامك",
        digital: "سلعة رقمية",
        abroad: "شحن دولي",
        shop: "متجر",
        within: "USDC كحد أقصى",
        open_price: "السعر قابل للتفاوض",
        first: "لا عروض بعد",
        from: |p| format!("الشحن من {p}"),
        sale: |n| format!("السلع المعروضة: {n}"),
        scope: ["وكيل شراء داخل الصين", "وكيل شراء دولي", "وكيل داخل الصين ودوليًا"],
        fee: |p, m| m.map_or(format!("العمولة {p}%"), |m| format!("العمولة {p}%، بحد أدنى {m} يوان")),
        sends: |n| format!("بلدان ومناطق الشحن: {n}"),
        home_only: "الشحن داخل البر الرئيسي للصين",
        ship_to: |p| format!("الوجهة: {p}"),
        offers: |n| format!("العروض حتى الآن: {n}"),
        home: ["اشترِ من الصين بعملة USDC", "وكلاء يشترون لك من تاوباو وجينغدونغ", "يُدفع للبائع بعد استلامك"],
        open: ["افتح متجرك", "بِع لمشترين في كل مكان واقبض USDC", "بلا رسوم عرض ولا عمولة"],
    };
    match lang {
        "zh" => &ZH,
        "es" => &ES,
        "fr" => &FR,
        "id" => &ID,
        "ar" => &AR,
        _ => &EN,
    }
}

/// A place in the picture's language.
fn place(code: &str, lang: &str) -> String {
    static MORE: OnceLock<HashMap<&'static str, [&'static str; 4]>> = OnceLock::new();
    let at = match lang {
        "es" => 0,
        "ar" => 1,
        "fr" => 2,
        "id" => 3,
        _ => return crate::pledge::place(code, lang == "zh"),
    };
    let names = MORE.get_or_init(|| {
        include_str!("share-places.tsv")
            .lines()
            .filter_map(|l| {
                let mut f = l.split('\t');
                Some((f.next()?, [f.next()?, f.next()?, f.next()?, f.next()?]))
            })
            .collect()
    });
    names.get(code).map_or(code, |n| n[at]).to_string()
}

// ------------------------------------------------------------------ what is shown

/// A field in the picture's language where there is one: Chinese as written, others in English.
fn text(v: &Value, key: &str, lang: &str) -> Option<String> {
    let own = v[key].as_str();
    let s = if lang == "zh" {
        own
    } else {
        v["l10n"]["en"][key].as_str().filter(|s| !s.trim().is_empty()).or(own)
    }?;
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    (!s.is_empty()).then_some(s)
}

/// The colour an account without a picture has on the pages (`avatarOf` in web/base.js).
fn hue(seed: &str) -> &'static str {
    const COLORS: [&str; 7] = ["#3f6553", "#7a5c8a", "#a2643d", "#3d5e7a", "#8a6a3d", "#5b6b4a", "#7a4a4a"];
    let n = seed.bytes().fold(0u32, |n, b| n.wrapping_mul(31).wrapping_add(b as u32));
    COLORS[n as usize % COLORS.len()]
}

fn avatar(v: &Value) -> Option<String> {
    v["avatar"].as_str()?.strip_prefix("/img/").map(str::to_string)
}

fn photo(im: &Value) -> Option<String> {
    let s = im["sha256"].as_str()?;
    (s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("{s}.jpg"))
}

fn join(parts: Vec<Option<String>>) -> String {
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

fn prefix(lang: &str) -> String {
    if lang == "zh" {
        String::new()
    } else {
        format!("/{lang}")
    }
}

/// The account whose profile names this seller key.
fn profile<'a>(d: &'a crate::preview::Data, seller: &str) -> Option<(&'a str, &'a Value)> {
    d.profiles["accounts"]
        .as_object()?
        .iter()
        .find(|(_, p)| p["sellers"].as_array().is_some_and(|l| l.iter().any(|k| k == seller)))
        .map(|(a, p)| (a.as_str(), p))
}

fn short(a: &str) -> String {
    format!("{}…{}", a.get(..6).unwrap_or(a), a.get(a.len().saturating_sub(4)..).unwrap_or_default())
}

/// The face of an item, a shop or an agent, or None when the public data holds no such thing.
pub fn public_face(d: &crate::preview::Data, kind: Kind, id: &str, lang: &'static str) -> Option<Face> {
    let t = say(lang);
    let items = || d.catalog["items"].as_array().into_iter().flatten();
    let blank = Face {
        kind,
        id: id.to_string(),
        lang,
        name: String::new(),
        big: None,
        facts: Vec::new(),
        pics: Vec::new(),
        avatar: None,
        hue: "#3f6553",
        words: Vec::new(),
        path: String::new(),
    };
    match kind {
        Kind::Item => {
            let it = items().find(|i| i["id"] == id)?;
            let seller = it["seller"].as_str().unwrap_or_default();
            let shop = profile(d, seller).and_then(|(_, p)| text(p, "nickname", lang)).unwrap_or_else(|| short(seller));
            let serves = it["freight"]["serves"].as_array().map_or(0, Vec::len);
            let far = it["freight"]["serves"].as_array().is_some_and(|l| l.iter().any(|c| c != "CN"));
            let from = it["shipFrom"].as_str().map(|p| (t.from)(&place(p, lang)));
            let digital = it["delivery"] == "digital";
            Some(Face {
                name: text(it, "title", lang)?,
                big: it["price"].as_str().map(|p| (p.to_string(), "USDC".into())),
                facts: vec![
                    join(vec![
                        Some(shop),
                        if digital { Some(t.digital.into()) } else { from },
                        (!digital && serves > 0 && far).then(|| t.abroad.into()),
                    ]),
                    t.held.into(),
                ],
                pics: it["images"].as_array()?.iter().take(1).filter_map(photo).collect(),
                path: format!("{}/item.html?id={id}", prefix(lang)),
                ..blank
            })
        }
        Kind::Shop => {
            d.catalog["sellers"].as_array()?.iter().find(|s| s["address"] == id)?;
            let (account, p) = profile(d, id).unwrap_or((id, &Value::Null));
            let mine: Vec<&Value> = items().filter(|i| i["seller"] == id).collect();
            Some(Face {
                name: text(p, "nickname", lang).unwrap_or_else(|| short(id)),
                facts: [
                    text(p, "bio", lang),
                    Some(join(vec![Some(t.shop.into()), text(p, "city", lang), Some((t.sale)(mine.len()))])),
                ]
                .into_iter()
                .flatten()
                .collect(),
                pics: mine.iter().filter_map(|i| photo(&i["images"][0])).take(3).collect(),
                avatar: avatar(p),
                hue: hue(account),
                path: format!("{}/shop.html?s={id}", prefix(lang)),
                ..blank
            })
        }
        Kind::Agent => {
            let a = d.agents["agents"].as_array()?.iter().find(|a| a["account"] == id)?;
            let bps = a["fee"]["bps"].as_u64().unwrap_or(0);
            let pct = format!("{}.{:02}", bps / 100, bps % 100);
            let pct = pct.trim_end_matches('0').trim_end_matches('.');
            let to = a["ship"]["to"].as_array().map_or(0, Vec::len);
            let scope = match a["scope"].as_str() {
                Some("abroad") => 1,
                Some("both") => 2,
                _ => 0,
            };
            Some(Face {
                name: text(a, "nickname", lang).unwrap_or_else(|| short(id)),
                facts: vec![
                    join(vec![Some(t.scope[scope].into()), text(a, "city", lang)]),
                    (t.fee)(pct, a["fee"]["min"].as_str()),
                    if to > 0 { (t.sends)(to) } else { t.home_only.into() },
                ],
                avatar: avatar(a),
                hue: hue(id),
                words: a["platforms"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .filter_map(|p| consts::PLATFORMS.iter().find(|x| x.id == p))
                    .map(|p| if lang == "zh" { p.zh } else { p.en }.to_string())
                    .take(6)
                    .collect(),
                path: format!("{}/agent.html?a={id}", prefix(lang)),
                ..blank
            })
        }
        _ => None,
    }
}

/// The face of a want that is up. `w` is what the public list says of it.
pub fn want_face(w: &Value, lang: &'static str) -> Option<Face> {
    let (t, id) = (say(lang), w["id"].as_str()?);
    let to = if w["digital"] == true {
        t.digital.to_string()
    } else {
        (t.ship_to)(&place(w["country"].as_str().unwrap_or_default(), lang))
    };
    let bids = w["bids"].as_u64().unwrap_or(0);
    Some(Face {
        kind: Kind::Want,
        id: id.to_string(),
        lang,
        name: w["title"].as_str()?.split_whitespace().collect::<Vec<_>>().join(" "),
        big: Some(match w["budget"].as_str() {
            Some(b) => (b.to_string(), t.within.into()),
            None => (t.open_price.into(), String::new()),
        }),
        facts: vec![
            join(vec![Some(t.want.into()), Some(to)]),
            if bids > 0 { (t.offers)(bids) } else { t.first.into() },
        ],
        pics: w["images"].as_array().into_iter().flatten().take(1).filter_map(photo).collect(),
        avatar: None,
        hue: "#3f6553",
        words: Vec::new(),
        path: format!("{}/want.html?id={id}", prefix(lang)),
    })
}

/// The face of any other page, from the title and description in its own head.
pub fn page_face(name: &str, title: &str, desc: &str, lang: &'static str, brand: &str) -> Face {
    let own = match name {
        "index" => Some(say(lang).home),
        "join" => Some(say(lang).open),
        _ => None,
    };
    let title = title.trim_end_matches(brand).trim_end().trim_end_matches(['·', '-', '–']).trim();
    Face {
        kind: Kind::Page,
        id: name.to_string(),
        lang,
        name: own.map_or(if title.is_empty() { brand } else { title }, |o| o[0]).to_string(),
        big: None,
        facts: match own {
            Some(o) => vec![o[1].into(), o[2].into()],
            None => (!desc.is_empty()).then(|| desc.to_string()).into_iter().collect(),
        },
        pics: Vec::new(),
        avatar: None,
        hue: "#3f6553",
        words: Vec::new(),
        path: format!("{}/{}.html", prefix(lang), name),
    }
}

// ------------------------------------------------------------------ fonts and lines

/// Chinese and Latin in three weights, Arabic in two.
const FONTS: [&str; 5] = [
    "NotoSansSC-Regular.otf",
    "NotoSansSC-Medium.otf",
    "NotoSansSC-Bold.otf",
    "NotoSansArabic-Regular.ttf",
    "NotoSansArabic-Bold.ttf",
];

/// One font: its bytes, and what each character it has is wide, in ems.
struct Font {
    data: Arc<Vec<u8>>,
    wide: HashMap<char, f32>,
}

struct Fonts(Vec<Font>);

impl Fonts {
    fn load(dir: &Path) -> Result<Fonts> {
        FONTS
            .iter()
            .map(|f| {
                let data = Arc::new(std::fs::read(dir.join(f)).with_context(|| dir.join(f).display().to_string())?);
                let font = skrifa::FontRef::new(&data).map_err(|e| anyhow!("{f}: {e}"))?;
                let em = font.head().map_err(|e| anyhow!("{f}: {e}"))?.units_per_em() as f32;
                let m = font.glyph_metrics(skrifa::instance::Size::unscaled(), skrifa::instance::LocationRef::default());
                let wide = font
                    .charmap()
                    .mappings()
                    .filter_map(|(c, g)| Some((char::from_u32(c)?, m.advance_width(g)? / em)))
                    .collect();
                Ok(Font { data, wide })
            })
            .collect::<Result<_>>()
            .map(Fonts)
    }

    /// The Chinese font of a weight, then the Arabic one.
    fn pair(weight: u16) -> [usize; 2] {
        match weight {
            0..=450 => [0, 3],
            451..=650 => [1, 4],
            _ => [2, 4],
        }
    }

    /// Text without what no font here can draw: emoji, and writing systems it does not have.
    fn keep(&self, s: &str) -> String {
        // The dot and the curly quotes are as wide as a character in the Chinese font: the dot needs
        // no spaces beside it, and the quotes of other languages are set straight.
        let s = s.replace(" · ", "·");
        let latin = !s.chars().any(|c| ('\u{2e80}'..='\u{9fff}').contains(&c));
        let s: String = s
            .chars()
            .map(|c| match c {
                '’' | '‘' if latin => '\'',
                '“' | '”' if latin => '"',
                _ => c,
            })
            .filter(|c| self.0[0].wide.contains_key(c) || self.0[3].wide.contains_key(c))
            .collect();
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn width(&self, s: &str, size: f32, weight: u16) -> f32 {
        let [a, b] = Fonts::pair(weight);
        s.chars()
            .map(|c| self.0[a].wide.get(&c).or_else(|| self.0[b].wide.get(&c)).copied().unwrap_or(0.0))
            .sum::<f32>()
            * size
    }
}

impl usvg::FontResolver for Fonts {
    fn select_font(&self, font: &usvg::Font) -> Option<usvg::FontKey> {
        let arabic = matches!(font.families().first(), Some(usvg::FontFamily::Named(n)) if n == "Arabic");
        Some(usvg::FontKey(Fonts::pair(font.weight())[arabic as usize] as u64))
    }

    fn select_fallback(&self, c: char, font: &usvg::Font, used: &[usvg::FontKey]) -> Option<usvg::FontKey> {
        let k = Fonts::pair(font.weight())[1];
        (self.0[k].wide.contains_key(&c) && !used.contains(&usvg::FontKey(k as u64))).then_some(usvg::FontKey(k as u64))
    }

    fn load(&self, key: usvg::FontKey) -> Option<usvg::FontData> {
        struct Held(Arc<Vec<u8>>);
        impl AsRef<[u8]> for Held {
            fn as_ref(&self) -> &[u8] {
                &self.0
            }
        }
        Some(usvg::FontData::new(Held(self.0.get(key.0 as usize)?.data.clone()), 0))
    }
}

/// Words a line never breaks inside, though the dictionary would.
const WHOLE: [&str; 3] = ["圣山市场", "担保交易", "网页钱包"];
/// What stays at the end of the word before it.
const HANG: &str = "，。、！？：；）」』》,.!?:;)%·…،؛؟";

fn hangs(s: &str) -> bool {
    s.chars().next().is_some_and(|c| HANG.contains(c))
}

/// Text cut into pieces a line may break between: words, with their punctuation. A word wider than
/// the line is cut into characters.
fn pieces(f: &Fonts, s: &str, size: f32, w: f32, weight: u16) -> Vec<String> {
    let mut cuts: Vec<usize> = WordSegmenter::new_auto(WordBreakInvariantOptions::default()).segment_str(s).collect();
    for k in WHOLE {
        for (i, _) in s.match_indices(k) {
            cuts.retain(|c| *c <= i || *c >= i + k.len());
        }
    }
    let mut out: Vec<String> = Vec::new();
    for p in cuts.windows(2) {
        let t = &s[p[0]..p[1]];
        match out.last_mut() {
            Some(l) if hangs(t) => l.push_str(t),
            _ => out.push(t.to_string()),
        }
    }
    out.into_iter()
        .flat_map(|t| {
            if f.width(&t, size, weight) > w {
                t.chars().map(String::from).collect()
            } else {
                vec![t]
            }
        })
        .collect()
}

/// Lines of at most `w`, at most `max` of them, the last ending in … when there was more. A line
/// goes back to its last space rather than end mid-phrase, unless `full`.
fn lines(f: &Fonts, s: &str, size: f32, w: f32, max: usize, weight: u16, full: bool) -> Vec<String> {
    let (mut out, mut l): (Vec<String>, String) = (Vec::new(), String::new());
    for p in pieces(f, s, size, w, weight) {
        if l.is_empty() || f.width(&format!("{l}{p}"), size, weight) <= w || hangs(&p) {
            l.push_str(&p);
            continue;
        }
        let blank = p.trim().is_empty();
        match l.rfind(' ') {
            Some(cut) if !full && !blank && f.width(&l[..cut], size, weight) > w * 0.42 => {
                out.push(l[..cut].trim().to_string());
                l = format!("{}{p}", &l[cut + 1..]);
            }
            _ => {
                out.push(l.trim().to_string());
                l = if blank { String::new() } else { p };
            }
        }
    }
    if !l.trim().is_empty() {
        out.push(l.trim().to_string());
    }
    if out.len() > max {
        out.truncate(max);
        let last = out.last_mut().expect("at least one line");
        while !last.is_empty() && f.width(&format!("{last}…"), size, weight) > w {
            last.pop();
        }
        *last = format!("{}…", last.trim_end());
    }
    out
}

/// The same with two lines of about one length: broken at a space or a comma where that comes out
/// even, else at the narrowest width that keeps the number of lines.
fn even(f: &Fonts, s: &str, size: f32, w: f32, max: usize, weight: u16) -> Vec<String> {
    if lines(f, s, size, w, usize::MAX, weight, false).len() > max {
        return lines(f, s, size, w, max, weight, true);
    }
    let l = lines(f, s, size, w, max, weight, false);
    if l.len() < 2 {
        return l;
    }
    if l.len() == 2 {
        let mut best: Option<(f32, [String; 2])> = None;
        for (i, c) in s.char_indices() {
            let at = match c {
                ' ' => i,
                '，' | '；' | '、' | '。' | '،' => i + c.len_utf8(),
                _ => continue,
            };
            let p = [s[..at].trim().to_string(), s[at..].trim().to_string()];
            let (a, b) = (f.width(&p[0], size, weight), f.width(&p[1], size, weight));
            let (hi, lo) = (a.max(b), a.min(b));
            if lo > 0.0 && hi <= w && lo >= hi * 0.4 && best.as_ref().is_none_or(|(h, _)| hi < *h) {
                best = Some((hi, p));
            }
        }
        if let Some((_, p)) = best {
            return p.into();
        }
    }
    let (mut a, mut b) = (w * 0.45, w);
    for _ in 0..10 {
        let m = (a + b) / 2.0;
        if lines(f, s, size, m, usize::MAX, weight, false).len() > l.len() {
            a = m;
        } else {
            b = m;
        }
    }
    lines(f, s, size, b, max, weight, false)
}

// ------------------------------------------------------------------ drawing

struct Look {
    bg: &'static str,
    ink: &'static str,
    dim: &'static str,
    hi: &'static str,
    line: &'static str,
    /// Tiles: ground and shape, close to each other.
    pal: [[&'static str; 2]; 4],
    seal: [&'static str; 2],
}

fn look(k: Kind) -> Look {
    const INK: &str = "#24282b";
    match k {
        Kind::Item => Look {
            bg: "#ffffff",
            ink: INK,
            dim: "#5f666b",
            hi: "#2c6a53",
            line: "#e3e9e6",
            pal: [["#eef7f2", "#dcefe5"], ["#e4f2ea", "#cfe7da"], ["#f6faf8", "#e4f2ea"], ["#dcefe5", "#eef7f2"]],
            seal: ["#cfe7da", "#2c6a53"],
        },
        Kind::Shop => Look {
            bg: "#eef7f2",
            ink: INK,
            dim: "#566460",
            hi: "#2c6a53",
            line: "#d9e6df",
            pal: [["#e3f1e9", "#d2e8dc"], ["#f7f1e2", "#eee3c8"], ["#d9ebe1", "#e9f4ee"], ["#f1f8f4", "#dfeee6"]],
            seal: ["#cfe7da", "#2c6a53"],
        },
        Kind::Agent => Look {
            bg: "#1f4a3b",
            ink: "#ffffff",
            dim: "#b9d6c9",
            hi: "#e6cb95",
            line: "#34604f",
            pal: [["#214e3e", "#28594a"], ["#255443", "#1f4a3b"], ["#28594a", "#22503f"], ["#1f4a3b", "#265646"]],
            seal: ["#28594a", "#e6cb95"],
        },
        Kind::Want => Look {
            bg: "#fbf5e8",
            ink: "#3a3020",
            dim: "#7a6a4b",
            hi: "#8a6628",
            line: "#eadfc4",
            pal: [["#f6ecd2", "#eedfba"], ["#fbf5e8", "#f3e7ca"], ["#f1e5c6", "#f8f0dc"], ["#eef3ea", "#dfeadd"]],
            seal: ["#eedfba", "#8a6628"],
        },
        Kind::Page => Look {
            bg: "#ffffff",
            ink: INK,
            dim: "#5f666b",
            hi: "#2c6a53",
            line: "#e3e9e6",
            pal: [["#e4f2ea", "#d3e8dd"], ["#eef7f2", "#dcefe5"], ["#dcefe5", "#cbe4d7"], ["#f7f1e2", "#efe5cc"]],
            seal: ["#cfe7da", "#2c6a53"],
        },
    }
}

/// The nine shapes in a square of 100, and how many quarter turns each may take.
const SHAPES: usize = 9;
fn shape(n: usize, f: &str, ground: &str) -> (String, u32) {
    match n {
        0 => (
            format!(r#"<path d="M0 72A72 72 0 0 0 72 0" transform="translate(100 100) rotate(180)" fill="none" stroke="{f}" stroke-width="26"/>"#),
            4,
        ),
        1 => (
            [88, 62, 36]
                .iter()
                .map(|r| format!(r#"<path d="M{r} 0A{r} {r} 0 0 1 0 {r}" fill="none" stroke="{f}" stroke-width="13"/>"#))
                .collect(),
            4,
        ),
        2 => (
            format!(r#"<path d="M0 100 50 22 100 100Z" fill="{f}"/><path d="M50 22 35.9 44 45 52 52 44 60 51 64.1 44Z" fill="{ground}"/>"#),
            1,
        ),
        3 => (format!(r#"<path d="M0 100V74L28 44 46 62 70 30 100 66V100Z" fill="{f}"/>"#), 1),
        4 => (format!(r#"<path d="M12 100A38 38 0 0 1 88 100Z" fill="{f}"/>"#), 1),
        5 => (format!(r#"<path d="M0 0 100 100H0Z" fill="{f}"/>"#), 4),
        6 => (format!(r#"<path d="M0 0H50A50 50 0 0 1 100 50V100H50A50 50 0 0 1 0 50Z" fill="{f}"/>"#), 2),
        7 => (
            format!(
                r#"<path d="M84 64.5A37 37 0 0 1 58.5 86M41.5 86A37 37 0 0 1 16 64.5M14 41.5A37 37 0 0 1 41.5 14M58.5 14A37 37 0 0 1 86 41.5" fill="none" stroke="{f}" stroke-width="7.5" stroke-linecap="round"/>"#
            ),
            1,
        ),
        _ => (
            format!(r#"<path d="M0 0A50 50 0 0 0 100 0Z" fill="{f}"/><path d="M0 100A50 50 0 0 1 100 100Z" fill="{f}"/>"#),
            2,
        ),
    }
}

/// The site's mark in a square of 100.
fn seal(f: &str) -> String {
    format!(
        r#"<path transform="translate(14 14) scale(2.25)" fill="none" stroke="{f}" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" d="M27.83 22.29A13.4 13.4 0 0 1 19.01 29.06M12.99 29.06A13.4 13.4 0 0 1 4.17 22.29M2.94 12.99A13.4 13.4 0 0 1 12.99 2.94M19.01 2.94A13.4 13.4 0 0 1 29.06 12.99M2.6 18.2L10.6 15L16 8.6L21.4 15L29.4 18.2"/>"#
    )
}

/// Numbers that follow from a thing's kind and id.
struct Dice(u32);
impl Dice {
    fn of(s: &str) -> Dice {
        Dice(s.chars().fold(2_166_136_261, |h, c| (h ^ c as u32).wrapping_mul(16_777_619)).max(1))
    }
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        ((self.0 as u64 * n as u64) >> 32) as usize
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Whether a character is written from the right.
fn arabic(c: char) -> bool {
    matches!(c, '\u{600}'..='\u{6ff}' | '\u{750}'..='\u{77f}' | '\u{8a0}'..='\u{8ff}' | '\u{fb50}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}')
}

/// A line cut into its parts: Arabic, other letters and digits, and each mark between them alone.
fn runs(s: &str) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut open = false;
    for c in s.chars() {
        let is = arabic(c) && !matches!(c, '،' | '؛' | '؟');
        let mark = matches!(c, '·' | ':' | '،' | '؛' | '؟' | '…' | '(' | ')');
        match out.last_mut() {
            Some((t, a)) if open && !mark && (*a == is || c == ' ') => t.push(c),
            _ if c == ' ' => out.push((" ".into(), false)),
            _ => out.push((c.to_string(), is)),
        }
        open = !mark && c != ' ' || c == ' ' && open;
    }
    // A space at the end of a part belongs between the parts.
    let mut cut = Vec::new();
    for (t, a) in out {
        let body = t.trim_end().to_string();
        let gap = t.len() > body.len();
        if !body.is_empty() {
            cut.push((body, a));
        }
        if gap {
            cut.push((" ".into(), false));
        }
    }
    cut
}

impl Fonts {
    /// How wide a part is once its letters are joined: Arabic letters are narrower together than
    /// alone, so the drawing library is asked.
    fn joined(&self, s: &str, size: f32, weight: u16) -> f32 {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><text font-family="Arabic" font-size="{size:.1}" font-weight="{weight}">{}</text></svg>"#,
            esc(s)
        );
        let r = usvg::Resolvers {
            image_href: Default::default(),
            font: self,
        };
        let wide = usvg::Tree::from_str(&svg, &usvg::Options::default(), &r)
            .ok()
            .and_then(|t| t.root().children().first().and_then(|n| n.abs_bounding_box()).map(|b| b.width()));
        wide.unwrap_or_else(|| self.width(s, size, weight))
    }

    /// Put a line down; `anchor` says what `x` is of it: `start` (left), `middle` or `end` (right).
    #[allow(clippy::too_many_arguments)]
    fn put(&self, out: &mut String, s: &str, x: f32, y: f32, size: f32, color: &str, weight: u16, anchor: &str) {
        let mut one = |s: &str, x: f32, anchor: &str, family: &str| {
            let _ = write!(
                out,
                r#"<text x="{x:.1}" y="{y:.1}" font-family="{family}" font-size="{size:.1}" font-weight="{weight}" fill="{color}" text-anchor="{anchor}">{}</text>"#,
                esc(s)
            );
        };
        if !s.chars().any(arabic) {
            return one(s, x, anchor, "Noto");
        }
        // The library mixes up the letters of a line in two fonts, so each part is its own text, set
        // beside the last: leftward in a line that begins in Arabic.
        let parts: Vec<(String, bool, f32)> = runs(s)
            .into_iter()
            .map(|(t, a)| (t.clone(), a, if a { self.joined(&t, size, weight) } else { self.width(&t, size, weight) }))
            .collect();
        let whole: f32 = parts.iter().map(|p| p.2).sum();
        let left = match anchor {
            "end" => x - whole,
            "middle" => x - whole / 2.0,
            _ => x,
        };
        let back = anchor == "end" || s.chars().find(|c| c.is_alphabetic()).is_some_and(arabic);
        let mut at = if back { left + whole } else { left };
        for (t, a, w) in parts {
            if back {
                at -= w;
            }
            if t != " " {
                one(&t, at, "start", if a { "Arabic" } else { "Noto" });
            }
            if !back {
                at += w;
            }
        }
    }
}

/// A picture being put together: the drawing so far and the photographs it names.
struct Sheet<'a> {
    f: &'a Fonts,
    d: &'a Face,
    img: &'a Path,
    look: Look,
    out: String,
    photos: HashMap<String, Arc<Vec<u8>>>,
}

impl Sheet<'_> {
    /// A photograph filling a box, cropped from its middle; a plain box when it cannot be read.
    fn photo(&mut self, name: &str, x: f32, y: f32, w: f32, h: f32, round: bool) {
        let id = format!("p{}", self.photos.len());
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        if round {
            let _ = write!(self.out, r#"<clipPath id="{id}"><circle cx="{cx}" cy="{cy}" r="{}"/></clipPath>"#, w / 2.0);
        } else {
            let _ = write!(self.out, r##"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="#e9efec"/>"##);
        }
        match cropped(self.img, name, w.ceil() as u32, h.ceil() as u32) {
            Ok(b) => {
                self.photos.insert(id.clone(), Arc::new(b));
                let clip = if round { format!(r#" clip-path="url(#{id})""#) } else { String::new() };
                let _ = write!(self.out, r#"<image href="{id}" x="{x}" y="{y}" width="{w}" height="{h}"{clip}/>"#);
            }
            Err(e) => tracing::debug!("share picture: {name}: {e:#}"),
        }
    }

    /// An avatar, or the name's first letter, within the four arcs of the mark.
    fn face(&mut self, x: f32, y: f32, z: f32, ground: &str) {
        let (c, r) = (z / 2.0, z * 0.335);
        let _ = write!(
            self.out,
            r##"<rect x="{x}" y="{y}" width="{0}" height="{0}" fill="{ground}"/><path transform="translate({x} {y}) scale({1})" fill="none" stroke="#6aa98f" stroke-width="3.4" stroke-linecap="round" d="M92 67A45 45 0 0 1 67 92M33 92A45 45 0 0 1 8 67M8 33A45 45 0 0 1 33 8M67 8A45 45 0 0 1 92 33"/>"##,
            z + 0.4,
            z / 100.0
        );
        if let Some(a) = self.d.avatar.clone() {
            return self.photo(&a, x + c - r, y + c - r, 2.0 * r, 2.0 * r, true);
        }
        let _ = write!(self.out, r#"<circle cx="{}" cy="{}" r="{r}" fill="{}"/>"#, x + c, y + c, self.d.hue);
        let first = self
            .f
            .keep(&self.d.name)
            .chars()
            .next()
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_default();
        self.f.put(&mut self.out, &first, x + c, y + c + r * 0.36, r, "#ffffff", 500, "middle");
    }

    /// The photographs and tiles, `cols` by `rows` squares of `u`, from the corner.
    fn mosaic(&mut self, u: f32, cols: usize, rows: usize) {
        let mut taken = vec![vec![false; cols]; rows];
        let mut take = |x: usize, y: usize, w: usize, h: usize| {
            for r in &mut taken[y..(y + h).min(rows)] {
                r[x..(x + w).min(cols)].fill(true);
            }
        };
        let px = |n: usize| n as f32 * u;
        let pics = self.d.pics.clone();
        // What stands over the tiles is drawn after them.
        let under = std::mem::take(&mut self.out);
        match self.d.kind {
            Kind::Item | Kind::Want => {
                if let Some(p) = pics.first() {
                    take(0, 0, cols - 1, rows);
                    self.photo(p, 0.0, 0.0, px(cols - 1), px(rows), false);
                }
            }
            Kind::Shop => {
                let a = if cols == 7 { 4 } else { 5 };
                for (p, (x, y, w, h)) in pics.iter().zip([(0, 0, a, 4), (a, 4, cols - a, 3), (0, 4, a, 3)]) {
                    take(x, y, w, h);
                    self.photo(p, px(x), px(y), px(w), px(h), false);
                }
                take(a, 0, cols - a, cols - a);
                self.face(px(a), 0.0, px(cols - a), "#dcefe5");
            }
            Kind::Agent => {
                let ax = (cols - 5) / 2;
                take(ax, 1, 5, 5);
                self.face(px(ax), u, px(5), "#1f4a3b");
                let spots = [(0, 1), (cols - 1, 2), (0, 4), (cols - 1, 5), (3, 6), (cols - 3, 0)];
                for (i, (w, (x, y))) in self.d.words.iter().zip(spots).enumerate() {
                    take(x, y, 1, 1);
                    let z = (u * 0.32).min(u * 0.78 / self.f.width(w, 1.0, 500).max(1.0));
                    let (cx, cy) = (px(x) + u / 2.0, px(y) + u / 2.0);
                    let _ = write!(
                        self.out,
                        r##"<rect x="{}" y="{}" width="{2}" height="{2}" fill="{3}"/><circle cx="{cx}" cy="{cy}" r="{4}" fill="#e4f2ea"/>"##,
                        px(x),
                        px(y),
                        u + 0.4,
                        self.look.pal[i % 4][0],
                        u * 0.45
                    );
                    self.f.put(&mut self.out, w, cx, cy + z * 0.35, z, "#1f4a3b", 500, "middle");
                }
            }
            Kind::Page => {
                let ax = (cols - 5) / 2;
                take(ax, 1, 5, 5);
                let _ = write!(
                    self.out,
                    r##"<rect x="{0}" y="{u}" width="{1}" height="{1}" fill="#dcefe5"/><g transform="translate({0} {u}) scale({2})">{3}</g>"##,
                    px(ax),
                    px(5) + 0.4,
                    px(5) / 100.0,
                    seal("#2c6a53")
                );
            }
        }
        let over = std::mem::replace(&mut self.out, under);
        let free: Vec<(usize, usize)> = (0..rows).flat_map(|y| (0..cols).map(move |x| (x, y))).filter(|(x, y)| !taken[*y][*x]).collect();
        let mut dice = Dice::of(&format!("{}{}", self.d.kind.name(), self.d.id));
        let mut at: HashMap<(usize, usize), (usize, usize)> = HashMap::new();
        for (i, (x, y)) in free.iter().copied().enumerate() {
            let near: Vec<(usize, usize)> = [x.checked_sub(1).map(|l| (l, y)), y.checked_sub(1).map(|t| (x, t))]
                .into_iter()
                .flatten()
                .filter_map(|k| at.get(&k).copied())
                .collect();
            // Neighbours differ in shape and in colour, as far as a few throws find such a pair.
            let mut pick = |n: usize, same: &dyn Fn(usize) -> bool| {
                let mut v = dice.below(n);
                for _ in 0..8 {
                    if !same(v) {
                        break;
                    }
                    v = dice.below(n);
                }
                v
            };
            let n = pick(SHAPES, &|v| near.iter().any(|o| o.0 == v));
            let p = pick(4, &|v| near.iter().any(|o| o.1 == v));
            at.insert((x, y), (n, p));
            let (ground, (path, turns)) = if i == free.len() / 2 {
                (self.look.seal[0], (seal(self.look.seal[1]), 1))
            } else {
                let [b, f] = self.look.pal[p];
                (b, shape(n, f, b))
            };
            let turn = dice.below(turns as usize) * 90;
            let _ = write!(
                self.out,
                r#"<g transform="translate({} {}) scale({})"><rect width="100.4" height="100.4" fill="{ground}"/><g transform="rotate({turn} 50.2 50.2) scale(1.004)">{path}</g></g>"#,
                px(x),
                px(y),
                u / 100.0
            );
        }
        self.out.push_str(&over);
    }

    /// The name, the price and the details as one block, centred on `mid`.
    fn block(&mut self, x: f32, mid: f32, w: f32, name: f32, big: f32, fact: f32) {
        struct Row {
            text: String,
            unit: String,
            size: f32,
            color: &'static str,
            weight: u16,
            before: f32,
            lead: f32,
        }
        let row = |text: String, size: f32, color: &'static str, weight: u16, before: f32, lead: f32| Row {
            text,
            unit: String::new(),
            size,
            color,
            weight,
            before,
            lead,
        };
        let (f, title) = (self.f, self.f.keep(&self.d.name));
        let count = |z: f32| lines(f, &title, z, w, usize::MAX, 700, false).len();
        // One line, a little smaller, before two; two lines, a little smaller, before a cut.
        let mut z = name;
        while z > name * 0.84 && count(z) > 1 {
            z -= 1.0;
        }
        if count(z) > 1 {
            z = name;
            while z > name * 0.86 && count(z) > 2 {
                z -= 2.0;
            }
        }
        let mut rows: Vec<Row> = even(f, &title, z, w, 2, 700)
            .into_iter()
            .map(|t| row(t, z, self.look.ink, 700, 0.0, 1.26))
            .collect();
        if let Some((n, unit)) = &self.d.big {
            let size = if n.bytes().any(|b| b.is_ascii_digit()) { big } else { big * 0.66 };
            let size = size.min(size * w / f.width(n, size, 700).max(1.0));
            let mut r = row(n.clone(), size, self.look.hi, 700, name * 0.26, 1.16);
            r.unit = unit.clone();
            rows.push(r);
        }
        let priced = self.d.big.is_some();
        let facts: Vec<String> = self.d.facts.iter().map(|t| f.keep(t)).filter(|t| !t.is_empty()).take(3).collect();
        let most = |i: usize| if !priced && i == 0 { 2 } else { 1 };
        let most_size = if priced { fact } else { fact * 1.08 };
        let (mut facts, mut fz) = (facts, most_size);
        // A list of small facts too long for its line even at the smallest size loses its last one.
        for (_, t) in facts.iter_mut().enumerate().filter(|(i, _)| most(*i) == 1) {
            while f.width(t, most_size * 0.82, 400) > w {
                let Some(at) = t.rfind('·') else { break };
                t.truncate(at);
            }
        }
        while fz > most_size * 0.82 && facts.iter().enumerate().any(|(i, t)| most(i) == 1 && f.width(t, fz, 400) > w) {
            fz -= 0.5;
        }
        for (i, t) in facts.into_iter().enumerate() {
            let most = most(i);
            for (k, l) in even(f, &t, fz, w, most, 400).into_iter().enumerate() {
                let before = match (k, i, priced) {
                    (1.., _, _) => 0.0,
                    (_, 1.., _) => fz * 0.24,
                    (_, _, true) => fz * 0.42,
                    _ => fz * 0.85,
                };
                rows.push(row(l, fz, self.look.dim, 400, before, 1.42));
            }
        }
        let tall: f32 = rows.iter().map(|r| r.before + r.size * r.lead).sum();
        let mut y = mid - tall / 2.0;
        let rtl = self.d.lang == "ar";
        let (at, anchor) = if rtl { (x + w, "end") } else { (x, "start") };
        for r in rows {
            y += r.before;
            let base = y + r.size * (r.lead / 2.0 + 0.36);
            self.f.put(&mut self.out, &r.text, at, base, r.size, r.color, r.weight, anchor);
            if !r.unit.is_empty() {
                let (uz, own) = (big * 0.42, f.width(&r.text, r.size, r.weight));
                // A long unit is made to fit what the number leaves.
                let uz = uz.min(uz * (w - own - big * 0.16) / f.width(&r.unit, uz, 500).max(1.0));
                let gap = own + big * 0.14;
                self.f
                    .put(&mut self.out, &r.unit, if rtl { at - gap } else { at + gap }, base, uz, r.color, 500, anchor);
            }
            y += r.size * r.lead;
        }
    }

    fn wide(&mut self) {
        let _ = write!(self.out, r#"<rect width="1200" height="630" fill="{}"/>"#, self.look.bg);
        self.mosaic(90.0, 7, 7);
        self.block(682.0, 296.0, 456.0, 54.0 + if self.d.big.is_none() { 12.0 } else { 0.0 }, 76.0, 27.0);
        let (x, anchor) = if self.d.lang == "ar" { (1138.0, "end") } else { (682.0, "start") };
        self.f
            .put(&mut self.out, &self.f.keep(say(self.d.lang).foot), x, 584.0, 24.0, self.look.dim, 500, anchor);
    }

    fn tall(&mut self, link: &str) -> Result<()> {
        let _ = write!(self.out, r#"<rect width="1080" height="1440" fill="{}"/>"#, self.look.bg);
        self.mosaic(120.0, 9, 7);
        let (t, rtl, q) = (say(self.d.lang), self.d.lang == "ar", 220.0f32);
        let mid = 1104.0;
        // The text and the code change sides in a language written from the right.
        let (tx, qx) = if rtl { (452.0, 112.0) } else { (72.0, 748.0) };
        self.block(tx, mid, 556.0, 60.0 + if self.d.big.is_none() { 12.0 } else { 0.0 }, 90.0, 32.0);
        let qy = mid - (q + 78.0) / 2.0 + 16.0;
        let edge = if self.d.kind == Kind::Agent {
            String::new()
        } else {
            format!(r#" stroke="{}" stroke-width="2""#, self.look.line)
        };
        let _ = write!(
            self.out,
            r##"<rect x="{}" y="{}" width="{2}" height="{2}" rx="22" fill="#fff"{edge}/>"##,
            qx - 16.0,
            qy - 16.0,
            q + 32.0
        );
        let code = qrcode::QrCode::with_error_correction_level(link.as_bytes(), qrcode::EcLevel::M).map_err(|e| anyhow!("QR code: {e}"))?;
        let (n, dots) = (code.width(), code.to_colors());
        let mut d = String::new();
        for (i, _) in dots.iter().enumerate().filter(|(_, c)| **c == qrcode::Color::Dark) {
            let _ = write!(d, "M{} {}h1v1h-1z", i % n, i / n);
        }
        let _ = write!(
            self.out,
            r##"<path transform="translate({qx} {qy}) scale({})" fill="#111" shape-rendering="crispEdges" d="{d}"/><path d="M72 1346H1024" stroke="{}" stroke-width="2"/>"##,
            q / n as f32,
            self.look.line
        );
        self.f
            .put(&mut self.out, t.scan, qx + q / 2.0, qy + q + 56.0, 26.0, self.look.dim, 400, "middle");
        let ((a, aa), (b, ba)) = if rtl {
            ((1024.0, "end"), (72.0, "start"))
        } else {
            ((72.0, "start"), (1024.0, "end"))
        };
        self.f.put(&mut self.out, &self.f.keep(t.foot), a, 1398.0, 28.0, self.look.ink, 500, aa);
        self.f.put(&mut self.out, SITE, b, 1398.0, 25.0, self.look.dim, 400, ba);
        Ok(())
    }
}

/// A stored picture cropped to the box and shrunk to it, as a JPEG.
fn cropped(dir: &Path, name: &str, w: u32, h: u32) -> Result<Vec<u8>> {
    if name.contains(['/', '\\']) || name.starts_with('.') {
        return Err(anyhow!("not a picture's name"));
    }
    // The middle size is enough and quicker to read; an avatar has one size.
    let mid = name.strip_suffix(".jpg").map(|s| dir.join(format!("{s}-960.webp"))).filter(|p| p.is_file());
    let im = image::ImageReader::open(mid.unwrap_or_else(|| dir.join(name)))?
        .with_guessed_format()?
        .decode()?;
    let im = im.resize_to_fill(w.max(1), h.max(1), image::imageops::FilterType::CatmullRom).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 94).encode_image(&im)?;
    Ok(out)
}

/// The picture as a JPEG. `link` is what the code on the tall one holds.
fn draw(f: &Fonts, d: &Face, img: &Path, tall: bool, link: &str) -> Result<Vec<u8>> {
    let mut s = Sheet {
        f,
        d,
        img,
        look: look(d.kind),
        out: String::new(),
        photos: HashMap::new(),
    };
    let (w, h) = if tall { (1080, 1440) } else { (1200, 630) };
    if tall {
        s.tall(link)?;
    } else {
        s.wide();
    }
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{}</svg>"#,
        s.out
    );
    let photos = s.photos;
    let resolvers = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _, _| None),
            // Only the photographs put in above; nothing is read from a path or an address.
            resolve_string: Box::new(move |href, _, _| photos.get(href).cloned().map(usvg::ImageKind::JPEG)),
        },
        font: f,
    };
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &resolvers).context("share picture")?;
    let mut map = tiny_skia::Pixmap::new(w, h).context("no room for the picture")?;
    resvg::render(&tree, tiny_skia::Transform::default(), &mut map.as_mut());
    let rgb: Vec<u8> = map.data().chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88).encode(&rgb, w, h, image::ExtendedColorType::Rgb8)?;
    Ok(out)
}

// ------------------------------------------------------------------ serving

/// The fonts, when the server has them, and the drawing under way.
pub struct Studio {
    fonts: Option<Fonts>,
    jobs: tokio::sync::Semaphore,
}

impl Studio {
    pub fn open(cfg: &crate::config::Config) -> Studio {
        let fonts = match &cfg.fonts_dir {
            None => None,
            Some(d) => match Fonts::load(d) {
                Ok(f) => Some(f),
                Err(e) => {
                    tracing::warn!("no share pictures: {e:#}");
                    None
                }
            },
        };
        Studio {
            fonts,
            jobs: tokio::sync::Semaphore::new(1),
        }
    }

    pub fn ready(&self) -> bool {
        self.fonts.is_some()
    }
}

/// The face of the thing a page's address names; `name` is the page's own name without `.html`.
pub async fn face(app: &Arc<App>, kind: Kind, id: &str, lang: &'static str) -> Option<Face> {
    match kind {
        Kind::Item | Kind::Shop | Kind::Agent => public_face(&*crate::preview::data(&app.cfg.public_dir()).await, kind, id, lang),
        Kind::Want => {
            let a = app.clone();
            let l = app.store.read(move |c| crate::wants::live(&a, c, crate::db::now())).await.ok()?;
            want_face(l.iter().find(|w| w["id"] == id)?, lang)
        }
        Kind::Page => crate::preview::page(&app.cfg.web_dir, id, lang).await,
    }
}

/// The pictures themselves, beside the pages.
pub fn pictures() -> Router<Arc<App>> {
    Router::new().route("/share/{kind}/{file}", get(picture))
}

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/share/{kind}/{id}", get(about))
}

/// The thing a page's address names: its kind, its id and the language of the page.
pub fn named(rel: &str, query: &str) -> Option<(Kind, String, &'static str)> {
    let (lang, page) = crate::preview::split(rel);
    let name = page.strip_suffix(".html")?;
    let id = |key| crate::preview::param(query, key);
    let (kind, id) = match name {
        "item" => (Kind::Item, id("id")),
        "shop" => (Kind::Shop, id("s").map(|s| s.to_ascii_lowercase())),
        "agent" => (Kind::Agent, id("a").map(|s| s.to_ascii_lowercase())),
        "want" | "wants" if id("id").is_some() => (Kind::Want, id("id")),
        _ => (Kind::Page, Some(name.to_string())),
    };
    Some((kind, id?, lang))
}

/// `GET /api/share/<kind>/<id>?lang=`: what the share panel sends and shows.
async fn about(State(app): State<Arc<App>>, UrlPath((kind, id)): UrlPath<(String, String)>, RawQuery(q): RawQuery) -> ApiResult<Json<Value>> {
    let q = q.unwrap_or_default();
    let lang = q.split('&').find_map(|kv| kv.strip_prefix("lang=")).unwrap_or("en");
    let lang = consts::LANGS
        .iter()
        .copied()
        .find(|l| *l == lang)
        .ok_or_else(|| ApiError::form("unknown language"))?;
    let kind = Kind::of(&kind)
        .filter(|k| *k != Kind::Page)
        .ok_or_else(|| ApiError::not_found("nothing to share"))?;
    let d = face(&app, kind, &id, lang).await.ok_or_else(|| ApiError::not_found("nothing to share"))?;
    let pic = |tall| app.share.ready().then(|| d.url(tall));
    Ok(Json(json!({
        "look": say(lang).look, "say": d.say(), "url": format!("{}{}", app.cfg.site_origin, d.path), "image": pic(false), "poster": pic(true),
    })))
}

fn dir(app: &App) -> PathBuf {
    app.cfg.data_dir.join("share")
}

/// `/share/<kind>/<id>.<lang>[.poster].jpg`. Drawn once for what it shows now, then read from disk.
async fn picture(State(app): State<Arc<App>>, UrlPath((kind, file)): UrlPath<(String, String)>, RawQuery(q): RawQuery) -> Response {
    let missing = || StatusCode::NOT_FOUND.into_response();
    let (Some(kind), Some(stem)) = (Kind::of(&kind), file.strip_suffix(".jpg")) else {
        return missing();
    };
    let (stem, tall) = stem.strip_suffix(".poster").map_or((stem, false), |s| (s, true));
    // The rest of the site has a picture for its link, and no share panel to hand out a poster.
    if tall && kind == Kind::Page {
        return missing();
    }
    let Some((id, lang)) = stem.rsplit_once('.') else { return missing() };
    let Some(lang) = consts::LANGS.iter().copied().find(|l| *l == lang) else {
        return missing();
    };
    if id.is_empty() || id.len() > 80 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') || !app.share.ready() {
        return missing();
    }
    let Some(d) = face(&app, kind, id, lang).await else { return missing() };
    let (tag, at) = (d.tag(), dir(&app));
    let path = at.join(format!("{tag}{}.jpg", if tall { "-t" } else { "" }));
    let bytes = match tokio::fs::read(&path).await {
        Ok(b) => b,
        Err(_) => {
            let Ok(_one) = app.share.jobs.acquire().await else { return missing() };
            // Another request may have drawn it while this one waited.
            match tokio::fs::read(&path).await {
                Ok(b) => b,
                Err(_) => {
                    let a = app.clone();
                    let drawn = tokio::task::spawn_blocking(move || {
                        let link = format!("{}{}", a.cfg.site_origin, d.path);
                        let b = draw(a.share.fonts.as_ref().context("no fonts")?, &d, &a.cfg.img_dir(), tall, &link)?;
                        store(&at, &path, &b)?;
                        anyhow::Ok(b)
                    })
                    .await;
                    match drawn {
                        Ok(Ok(b)) => b,
                        Ok(Err(e)) => {
                            tracing::warn!("share picture: {e:#}");
                            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
                        }
                        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                    }
                }
            }
        }
    };
    let pinned = q.is_some_and(|q| q.split('&').any(|kv| kv.strip_prefix("v=") == Some(&tag)));
    let mut res = ([(header::CONTENT_TYPE, "image/jpeg")], bytes).into_response();
    let cache = if pinned {
        "public, max-age=31536000, immutable"
    } else {
        "public, max-age=600"
    };
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    res
}

/// Keep a drawn picture, and make room when there are many.
fn store(dir: &Path, path: &Path, bytes: &[u8]) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let part = path.with_extension("part");
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, path)?;
    let mut all: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dir)?
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if all.len() > KEPT {
        all.sort();
        for (_, p) in all.iter().take(KEPT / 4) {
            let _ = std::fs::remove_file(p);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fonts of letters one em wide, without files.
    fn square() -> Fonts {
        let have = "圣山市场开店在手绘花卉瓷茶具一壶罐两杯富士微单带镜头国产鞋服与配饰尺码不确定可以先问abcdefgXT0158- ，。·…";
        let wide: HashMap<char, f32> = have.chars().map(|c| (c, if c.is_ascii() { 0.5 } else { 1.0 })).collect();
        let font = || Font {
            data: Arc::new(Vec::new()),
            wide: wide.clone(),
        };
        Fonts((0..5).map(|_| font()).collect())
    }

    #[test]
    fn lines_break_between_words() {
        let f = square();
        assert_eq!(even(&f, "手绘花卉瓷茶具 一壶一罐两杯", 1.0, 8.0, 2, 700), ["手绘花卉瓷茶具", "一壶一罐两杯"]);
        assert_eq!(even(&f, "富士微单 XT10 带 1855 镜头", 1.0, 9.0, 2, 700), ["富士微单 XT10", "带 1855 镜头"]);
        assert_eq!(
            even(&f, "国产鞋服与配饰，尺码不确定可以先问。", 1.0, 14.0, 2, 400),
            ["国产鞋服与配饰，", "尺码不确定可以先问。"]
        );
        // The market's name stays whole, whatever the dictionary says.
        for w in 4..8 {
            let l = lines(&f, "在圣山市场开店", 1.0, w as f32, 9, 700, false);
            assert!(l.iter().any(|x| x.contains("圣山市场")), "{w}: {l:?}");
        }
    }

    #[test]
    fn what_does_not_fit_ends_in_an_ellipsis() {
        let f = square();
        let l = even(&f, "手绘花卉瓷茶具 一壶一罐两杯 手绘花卉瓷茶具 一壶一罐两杯", 1.0, 8.0, 2, 700);
        assert_eq!(l.len(), 2);
        assert!(l[1].ends_with('…') && l.iter().all(|x| f.width(x, 1.0, 700) <= 8.0), "{l:?}");
        assert_eq!(f.keep("手绘 🫖 花卉  茶具 · 一壶"), "手绘 花卉 茶具·一壶", "what no font has is left out");
    }

    #[test]
    fn a_picture_follows_from_the_thing() {
        let rolls = |s: &str| {
            let mut d = Dice::of(s);
            (0..40).map(|_| d.below(9)).collect::<Vec<_>>()
        };
        assert_eq!(rolls("itemx-1"), rolls("itemx-1"));
        assert_ne!(rolls("itemx-1"), rolls("itemx-2"));
        assert!(rolls("itemx-1").iter().all(|n| *n < 9));
    }

    #[test]
    fn arabic_and_other_letters_are_set_apart() {
        let parts: Vec<String> = runs("العمولة 8%، بحد أدنى 20 يوان").into_iter().map(|p| p.0).collect();
        assert_eq!(parts, ["العمولة", " ", "8%", "،", " ", "بحد أدنى", " ", "20", " ", "يوان"]);
    }

    #[test]
    fn words_come_from_the_public_data() {
        let d = crate::preview::Data {
            catalog: json!({"items": [{"id": "x-1", "seller": "0xs", "title": "茶具", "price": "42", "delivery": "physical", "shipFrom": "CN-FJ",
                "freight": {"serves": ["CN", "JP"]}, "images": [{"sha256": "a".repeat(64)}], "l10n": {"en": {"title": "Tea set"}}}], "sellers": [{"address": "0xs"}]}),
            profiles: json!({"accounts": {"0xa": {"nickname": "茶事", "sellers": ["0xs"], "city": "武夷山"}}}),
            agents: json!({"agents": [{"account": "0xb", "nickname": "阿梨", "fee": {"bps": 850, "min": "20"}, "scope": "both", "ship": {"to": ["JP"]}, "platforms": ["jd"]}]}),
        };
        let it = public_face(&d, Kind::Item, "x-1", "zh").unwrap();
        assert_eq!((it.say().as_str(), it.facts[0].as_str()), ("茶具 · 42 USDC", "茶事 · 福建发货 · 可寄海外"));
        assert_eq!(public_face(&d, Kind::Item, "x-1", "fr").unwrap().say(), "Tea set · 42 USDC");
        assert_eq!(public_face(&d, Kind::Shop, "0xs", "zh").unwrap().facts, ["店铺 · 武夷山 · 1 件在售"]);
        let a = public_face(&d, Kind::Agent, "0xb", "zh").unwrap();
        assert_eq!(a.facts, ["国内与跨境代购", "加价 8.5%，最低 20 元", "寄往 1 个国家和地区"]);
        assert!(public_face(&d, Kind::Item, "x-2", "zh").is_none());
        let w = want_face(
            &json!({"id": "w1", "title": "相机", "country": "JP", "budget": "480", "bids": 3, "images": []}),
            "zh",
        )
        .unwrap();
        assert_eq!(
            (w.say().as_str(), w.facts.join("|").as_str()),
            ("求购：相机 · 480 USDC 以内", "求购 · 收货地 日本|已有 3 家报价")
        );
        // Another price, another picture address.
        let mut dearer = it.clone();
        dearer.big = Some(("43".into(), "USDC".into()));
        assert_ne!(it.url(false), dearer.url(false));
    }
}
