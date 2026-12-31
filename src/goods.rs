//! A listing put together from what a seller says of it: the drafts Eravon imports, each with its
//! goods text, market block and delivery note, and the package that carries them (spec §5.7). The
//! sell page and an AI app both hand in the same description, so one set of rules writes both.
//!
//! Nothing here signs or publishes: the package is a file, and Eravon is where its owner looks it
//! over and puts it on chain.

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

use crate::consts;
use crate::listing::{self, money_ok, part_title, Rate, OPTION_NAME_MAX, OPTION_VALUES_MAX, OPTION_VALUE_MAX, PARTS_MAX};
use crate::pledge::{self, Declared};

/// Characters of an item's name.
pub const NAME_MAX: usize = 60;
pub const PICTURES_MAX: usize = 9;
pub const EVERY: &str = "*";
pub const DAY: u64 = 86_400;
const REFS: &str = "```eravon.goods-refs/1";
const BLOCK: &str = "```akhuzan.market/1";

// ---------------------------------------------------------------- what the seller says

/// An amount written as a string or a number, in its one form: no padding, no trailing zeros.
fn amount<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(s) => tidy(&s),
        Value::Number(n) => tidy(&n.to_string()),
        Value::Null => String::new(),
        _ => return Err(serde::de::Error::custom("an amount is a decimal such as \"12.5\"")),
    })
}

fn tidy(s: &str) -> String {
    let s = s.trim();
    match s.split_once('.') {
        Some((a, b)) if !b.is_empty() && s.bytes().all(|c| c.is_ascii_digit() || c == b'.') => {
            let b = b.trim_end_matches('0');
            if b.is_empty() {
                a.to_string()
            } else {
                format!("{a}.{b}")
            }
        }
        _ => s.to_string(),
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Goods {
    pub name: String,
    pub description: String,
    /// `home/kitchen`.
    pub category: String,
    /// SHA-256 of pictures already on this site, the cover first.
    pub pictures: Vec<String>,
    /// Said for goods delivered as files or text; absent for goods that are sent.
    pub digital: Option<Digital>,
    /// The seller's own words after the public terms in the delivery note.
    pub note: String,
    pub ship_from: String,
    pub shipping: Vec<Sending>,
    /// Places in no tier: `no` or `ask`.
    pub elsewhere: String,
    /// Who pays import duties: `buyer` or `paid` (in the price).
    pub duty: String,
    /// When the seller pays them: how the import taxes were reckoned and when, in their own words.
    pub duty_note: String,
    #[serde(deserialize_with = "amount")]
    pub price: String,
    /// Pieces left; null: not counted.
    pub stock: Option<u64>,
    pub options: Vec<Choice>,
    pub variants: Vec<Variant>,
    pub phases: Vec<Phase>,
    pub deliver_within: String,
    pub confirm_within: String,
    pub open_within: String,
    pub refunds: Vec<Refund>,
    pub chains: Vec<u64>,
    /// Goods bought for the buyer on another platform.
    pub source: Option<Source>,
    pub proofs: Vec<String>,
    /// The buyer may ask, before a ruling, that only its hash be published.
    pub private_ruling: Option<bool>,
    pub referrer: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Digital {
    pub contents: String,
    pub format: String,
    pub licence: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sending {
    pub to: Vec<String>,
    #[serde(deserialize_with = "amount")]
    pub freight: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Choice {
    pub name: String,
    pub values: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Variant {
    pub values: Vec<String>,
    #[serde(deserialize_with = "amount")]
    pub price: String,
    pub stock: Option<u64>,
    /// Which of `pictures` shows it, from 1.
    pub picture: Option<usize>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Phase {
    pub name: String,
    #[serde(deserialize_with = "amount")]
    pub price: String,
    pub deliver_within: String,
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Refund {
    pub percent: f64,
    pub when: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Source {
    pub url: String,
    /// The listed price in yuan.
    #[serde(deserialize_with = "amount")]
    pub price: String,
}

/// What a buying agent adds when it answers a request.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Quote {
    pub request: String,
    /// Which of the request's items this quote is for, from 1.
    pub covers: Vec<usize>,
    /// Abroad: `goods` (the goods alone), `all` (goods and freight at one price) or `freight`
    /// (a packed parcel).
    pub stage: String,
    /// `all`: the freight inside the price, in yuan.
    #[serde(deserialize_with = "amount")]
    pub freight: String,
    /// Grams: `all`, what the freight was reckoned on; `freight`, what the packed parcel weighs.
    pub weight: Option<u32>,
    /// `freight`: the box, in centimetres.
    pub box_cm: Vec<f64>,
    pub duty_paid: bool,
    /// `goods`: what its freight will be charged at; left out, the first row of the agent's table
    /// for the destination.
    pub rate: Option<Rate>,
    pub rate_until: String,
    pub storage_days: Option<u32>,
    pub parcel: String,
}

/// What is not right, and where.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub field: String,
    pub say: String,
}

// ---------------------------------------------------------------- what the site knows

/// A quote's request as the site holds it.
#[derive(Clone, Debug, Default)]
pub struct Asked {
    pub number: String,
    /// The request as it was sent: `links`, `country`, `private`.
    pub request: Value,
    /// The agent's table rows for the destination, and the days of storage it declared.
    pub rates: Vec<Rate>,
    pub storage: Option<u32>,
    pub parcel: Option<Parcel>,
}

#[derive(Clone, Debug, Default)]
pub struct Parcel {
    pub number: String,
    /// The rates its goods orders promised, and whether one has run out.
    pub rates: Vec<Rate>,
    pub lapsed: bool,
    pub grams: u32,
}

pub struct Known<'a> {
    pub account: &'a str,
    pub said: &'a Declared,
    /// The item's own code in its block: the old one of an item being changed, else a new one.
    pub item: &'a str,
    /// Orders already opened, in all and of one variant (`2.1`), when the item is changed: its
    /// limit counts them. Of a variant only while the item's options are what they were.
    pub opened: u64,
    pub opened_of: &'a dyn Fn(&str) -> u64,
    /// The item is on sale already, so a variant may be sold out.
    pub changing: bool,
    pub chains: &'a [u64],
    pub referrers: &'a [String],
    pub zh: bool,
    /// Windows may be given in minutes (rehearsal sites).
    pub minutes: bool,
    pub asked: Option<(&'a Asked, &'a Quote)>,
    /// The number of a price a buyer picked on a want: one order, for that buyer.
    pub bid: Option<&'a str>,
    pub series: &'a str,
    pub today: &'a str,
    /// The set of the shop's terms it is filled in with; and, for an item being changed, the times
    /// it has now (deliver, confirm, open), which stand where the set says nothing.
    pub house: Option<&'a crate::templates::Set>,
    pub had: Option<[Option<u64>; 3]>,
}

/// Drafts ready to be packed.
#[derive(Clone, Debug)]
pub struct Made {
    pub drafts: Vec<Value>,
    pub chains: Vec<u64>,
    /// Name in the package and SHA-256 of each picture.
    pub files: Vec<(String, String)>,
    /// What the sell page holds the postings on chain against.
    pub watch: Value,
    /// What the seller left out and the site filled in, in words.
    pub filled: Vec<String>,
    /// Only the hash of the goods text goes on chain.
    pub hidden: bool,
    pub quote: Option<String>,
}

impl Made {
    /// The goods text of each draft, as Eravon hashes it.
    pub fn texts(&self) -> Vec<String> {
        self.drafts
            .iter()
            .map(|d| {
                format!(
                    "{}\n\n{}",
                    d["name"].as_str().unwrap_or_default(),
                    d["description"].as_str().unwrap_or_default()
                )
            })
            .collect()
    }
}

// ---------------------------------------------------------------- numbers

/// Millionths of USDC.
pub fn units(v: &str) -> Option<u128> {
    let (a, b) = v.split_once('.').unwrap_or((v, ""));
    let fine = !a.is_empty() && a.len() <= 12 && b.len() <= 6 && a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit()) && (v.contains('.') == !b.is_empty());
    fine.then(|| format!("{a}{b:0<6}").parse().ok()).flatten()
}

pub fn usdc(u: u128) -> String {
    let s = format!("{u:07}");
    let (a, b) = s.split_at(s.len() - 6);
    let b = b.trim_end_matches('0');
    if b.is_empty() {
        a.to_string()
    } else {
        format!("{a}.{b}")
    }
}

fn plus(a: &str, b: &str) -> String {
    usdc(units(a).unwrap_or(0) + units(b).unwrap_or(0))
}

/// `7d`, `24h` or `30m` in seconds.
pub fn span(s: &str) -> Option<u64> {
    let s = s.trim();
    let unit = match s.chars().last()? {
        'd' => DAY,
        'h' => 3600,
        'm' => 60,
        _ => return None,
    };
    let n = &s[..s.len() - 1];
    n.parse::<u64>()
        .ok()
        .filter(|x| x.to_string() == n && *x >= 1 && *x <= 100_000)
        .map(|x| x * unit)
}

/// The same the other way round, in the largest unit that fits.
pub fn span_text(secs: u64) -> String {
    match secs {
        s if s % DAY == 0 => format!("{}d", s / DAY),
        s if s % 3600 == 0 => format!("{}h", s / 3600),
        s => format!("{}m", s.div_ceil(60)),
    }
}

/// A window in the days, hours and minutes of an Eravon draft.
pub(crate) fn lap(m: &mut Map<String, Value>, k: &str, secs: u64) {
    m.insert(k.into(), json!((secs / DAY).to_string()));
    let (h, n) = (secs % DAY / 3600, secs % 3600 / 60);
    if h > 0 {
        m.insert(format!("{k}h"), json!(h.to_string()));
    }
    if n > 0 {
        m.insert(format!("{k}m"), json!(n.to_string()));
    }
}

fn land(c: &str) -> &str {
    c.split('-').next().unwrap_or_default()
}

// ---------------------------------------------------------------- the ladders a page starts from

type Rungs = &'static [(f64, &'static str)];

pub fn ladder(kind: &str, zh: bool) -> Vec<Refund> {
    let l: Rungs = match (kind, zh) {
        ("quote", true) => &[
            (0.0, "照约定交付，凭证核对无误"),
            (50.0, "货已到，约定的凭证不全"),
            (100.0, "未交付、商品与描述不符、凭证校验未通过，或货物因购货资金来路不法被追缴"),
        ],
        ("quote", false) => &[
            (0.0, "Delivered as agreed, proofs check out"),
            (50.0, "Goods arrived, promised proofs incomplete"),
            (
                100.0,
                "Not delivered, not the item, proofs do not check out, or goods seized because of where the money that bought them came from",
            ),
        ],
        ("all", true) => &[
            (0.0, "照约定送达，凭证核对无误"),
            (50.0, "送达时部分破损，或约定的凭证不全"),
            (
                100.0,
                "未送达、丢件、商品与描述不符、被海关扣留或退运、属目的国禁寄，或货物因购货资金来路不法被追缴",
            ),
        ],
        ("all", false) => &[
            (0.0, "Delivered as agreed, proofs check out"),
            (50.0, "Partly damaged on arrival, or the agreed proofs incomplete"),
            (100.0, "Not delivered, lost, not as described, held or returned by customs, barred at the destination, or seized because of how the goods were paid for"),
        ],
        ("goods", true) => &[
            (0.0, "照约定送达，凭证核对无误；或代购已按约定运价开出运费单，买家逾免费仓储期仍未付款"),
            (50.0, "送达时部分破损，或约定的凭证不全"),
            (
                100.0,
                "未送达、丢件、商品与描述不符、被海关扣留或退运、属目的国禁寄，或货物因购货资金来路不法被追缴",
            ),
        ],
        ("goods", false) => &[
            (0.0, "Delivered as agreed, proofs check out; or the freight order was opened at the agreed rate and the buyer left it unpaid past the free storage"),
            (50.0, "Partly damaged on arrival, or the agreed proofs incomplete"),
            (100.0, "Not delivered, lost, not as described, held or returned by customs, barred at the destination, or seized because of how the goods were paid for"),
        ],
        ("freight", true) => &[
            (0.0, "照约定寄出并送达"),
            (50.0, "送达时部分破损"),
            (100.0, "丢件、全损、被海关扣留或退运，或属目的国禁寄"),
        ],
        ("freight", false) => &[
            (0.0, "Sent and delivered as agreed"),
            (50.0, "Partly damaged on arrival"),
            (100.0, "Lost, destroyed, held or returned by customs, or barred at the destination"),
        ],
        (_, true) => &[
            (0.0, "照商品说明交付"),
            (30.0, "轻微瑕疵，不影响使用"),
            (100.0, "未交付或商品与描述不符"),
        ],
        (_, false) => &[
            (0.0, "Delivered as described"),
            (30.0, "Minor flaw, still usable"),
            (100.0, "Not delivered or not as described"),
        ],
    };
    l.iter()
        .map(|(p, w)| Refund {
            percent: *p,
            when: w.to_string(),
        })
        .collect()
}

// ---------------------------------------------------------------- putting it together

struct Faults(Vec<Problem>);

impl Faults {
    fn add(&mut self, field: &str, say: impl Into<String>) {
        self.0.push(Problem {
            field: field.into(),
            say: say.into(),
        });
    }
}

struct Row {
    values: Vec<String>,
    picks: Vec<usize>,
    price: String,
    stock: Option<u64>,
    picture: Option<usize>,
}

/// The digital goods' delivery note: what, in which form, under which licence.
const DIGITAL: [[&str; 3]; 2] = [["内容：", "格式：", "授权范围："], ["Contents: ", "Format: ", "Licence: "]];

fn digital_note(d: &Digital, zh: bool) -> String {
    [&d.contents, &d.format, &d.licence]
        .iter()
        .zip(DIGITAL[usize::from(!zh)])
        .filter(|(v, _)| !v.trim().is_empty())
        .map(|(v, k)| format!("{k}{}", v.trim()))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The same read back from a delivery note; words in no such line go into the contents.
pub(crate) fn digital_of(note: &str) -> Digital {
    let mut got = [String::new(), String::new(), String::new()];
    let mut at = 0;
    for l in note.split('\n') {
        let hit = (0..3).find_map(|i| DIGITAL.iter().find_map(|k| l.strip_prefix(k[i])).map(|rest| (i, rest)));
        match hit {
            Some((i, rest)) => {
                at = i;
                got[i] = rest.to_string();
            }
            None => {
                if !got[at].is_empty() {
                    got[at].push('\n');
                }
                got[at].push_str(l);
            }
        }
    }
    let [contents, format, licence] = got.map(|x| x.trim().to_string());
    Digital { contents, format, licence }
}

/// The delivery note: the public terms, then the seller's own words under their heading.
pub(crate) fn note_of(terms: &str, own: &str, zh: bool) -> String {
    let own = own.trim();
    let own = (!own.is_empty()).then(|| format!("{}\n{own}", pledge::own_heading(zh)));
    [(!terms.is_empty()).then(|| terms.to_string()), own]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n\n")
}

pub const REFUNDS: &str = "2 to 16 tiers {percent, when}, each percent once, from 0 (delivered as described) to 100 (not delivered)";

/// Whether refund tiers, in order, are ones a judge can rule by.
pub fn refunds_ok(l: &[Refund]) -> bool {
    let ends = l.first().is_some_and(|r| r.percent == 0.0) && l.last().is_some_and(|r| r.percent == 100.0);
    let twice = l.windows(2).any(|w| w[0].percent == w[1].percent);
    let plain = |r: &Refund| !r.when.trim().is_empty() && (r.percent * 100.0).fract() == 0.0;
    ends && !twice && l.len() <= 16 && l.iter().all(plain)
}

fn check_text(e: &mut Faults, field: &str, s: &str) {
    if s.chars().any(listing::unsafe_char) {
        e.add(field, "it holds a control or direction-changing character");
    }
    if s.contains(BLOCK) || s.contains(REFS) {
        e.add(field, "leave the market block and the picture list out: the site writes them");
    }
}

/// The drafts of a listing, or everything that is not right about it.
pub fn compose(g: &Goods, k: &Known) -> Result<Made, Vec<Problem>> {
    let mut e = Faults(Vec::new());
    let q = k.asked;
    let abroad = q.and_then(|(a, _)| a.request["country"].as_str()).filter(|c| *c != "CN").map(str::to_string);
    let stage = match (&abroad, q) {
        (Some(_), Some((a, _))) if a.parcel.is_some() => "freight",
        (Some(_), Some((_, d))) if d.stage.is_empty() => "goods",
        (Some(_), Some((_, d))) => match d.stage.as_str() {
            "goods" => "goods",
            "all" => "all",
            _ => {
                e.add("quote.stage", "stage is goods or all; the freight of a parcel is quoted with parcel");
                "goods"
            }
        },
        _ => "",
    };
    let freight_only = stage == "freight";
    let hide = q.is_some_and(|(a, _)| a.request["private"]["goods"] == true);
    let digest = q.is_some_and(|(a, _)| a.request["private"]["ruling"] == true);

    // Which of the request's items, and where they are bought.
    let links: Vec<&Value> = match q {
        Some((a, _)) if a.parcel.is_none() => a.request["links"].as_array().map(|l| l.iter().collect()).unwrap_or_default(),
        _ => Vec::new(),
    };
    let covers: Vec<usize> = match q {
        Some((_, d)) if !links.is_empty() => {
            let l: BTreeSet<usize> = if d.covers.is_empty() {
                (1..=links.len()).collect()
            } else {
                d.covers.iter().copied().collect()
            };
            if l.iter().any(|n| *n < 1 || *n > links.len()) {
                e.add("quote.covers", format!("the request has {} items: name them from 1", links.len()));
            }
            if abroad.is_some() && l.len() > 1 && stage == "goods" && d.covers.is_empty() {
                e.add(
                    "quote.covers",
                    "sent abroad, one goods quote is for one item, so that they can be packed together later: say which (covers), and quote the others one by one",
                );
            }
            l.into_iter().filter(|n| (1..=links.len()).contains(n)).collect()
        }
        _ => Vec::new(),
    };
    let mut urls: Vec<String> = Vec::new();
    let mut open_item = false;
    for n in &covers {
        match links[n - 1]["url"].as_str() {
            Some(u) => urls.push(u.to_string()),
            None => open_item = true,
        }
    }
    if let Some(s) = g.source.as_ref().filter(|s| !s.url.is_empty()) {
        if !urls.contains(&s.url) {
            urls.insert(0, s.url.clone());
        }
    } else if open_item {
        e.add("source.url", "the buyer gave no link for this item: say where you found it");
    }
    let bought = q.is_some() && !freight_only || !urls.is_empty();
    if bought && urls.is_empty() && !open_item {
        e.add("source.url", "say where the goods are bought: a link");
    }
    if q.is_none() && urls.len() > 1 {
        urls.truncate(1);
    }
    let platform = |u: &str| consts::platform_of(u).map(|p| p.id).unwrap_or("other");
    for u in &urls {
        let web = u.starts_with("https://") || u.starts_with("http://");
        if !web || u.len() > 300 || !u.bytes().all(|b| b.is_ascii_graphic()) || consts::platform_of(u).is_none() {
            e.add("source.url", "a link is http(s), printable ASCII, at most 300 bytes");
        }
    }
    let listed = g.source.as_ref().map(|s| s.price.clone()).filter(|p| !p.is_empty() && bought);
    if listed.as_deref().is_some_and(|p| !money_ok(p)) {
        e.add("source.price", "the listed price is in yuan, with at most two decimals");
    }
    if q.is_some() && g.digital.is_some() {
        e.add("digital", "a buying agent's quote is for goods that are sent");
    }
    let digital = g.digital.as_ref().filter(|_| q.is_none());
    if digital.is_some() && bought {
        e.add("source", "digital goods are the seller's own");
    }

    // Name, words, category, pictures.
    let name = g.name.trim();
    if name.is_empty() || name.chars().count() > NAME_MAX || name.contains('\n') {
        e.add("name", format!("a name is 1 to {NAME_MAX} characters on one line"));
    }
    check_text(&mut e, "name", name);
    let description = g.description.trim();
    check_text(&mut e, "description", description);
    let (category, sub) = if freight_only {
        ("services", "shipping")
    } else {
        g.category.split_once('/').unwrap_or(("", ""))
    };
    if !consts::category_ok(category, sub) {
        e.add("category", "not a category of this market: category/subcategory, as market_info lists them");
    }
    if g.pictures.is_empty() && q.is_none() && k.bid.is_none() {
        e.add("pictures", "at least one picture");
    }
    if g.pictures.len() > PICTURES_MAX || g.pictures.iter().collect::<BTreeSet<_>>().len() != g.pictures.len() {
        e.add("pictures", format!("at most {PICTURES_MAX} pictures, each once"));
    }

    // Where it goes and what that costs.
    let from = if bought || digital.is_some() || q.is_some() {
        ""
    } else {
        g.ship_from.as_str()
    };
    if !from.is_empty() && !consts::place_ok(from) {
        e.add("ship_from", "a country by ISO 3166 (DE), or a province of China (CN-ZJ)");
    }
    let sent = digital.is_none() && q.is_none();
    let tiers: Vec<Option<&Sending>> = if sent { g.shipping.iter().map(Some).collect() } else { vec![None] };
    if sent {
        if g.shipping.is_empty() || g.shipping.len() > 3 {
            e.add("shipping", "1 to 3 tiers, each {to: [places], freight: USDC}; \"0\" is free");
        }
        let mut seen = BTreeSet::new();
        for t in &g.shipping {
            if t.to.is_empty() || t.to.iter().any(|c| c != EVERY && !consts::place_ok(c)) {
                e.add(
                    "shipping",
                    "to names countries by ISO 3166 (US), provinces of China (CN-ZJ), CN, or \"*\" for everywhere else",
                );
            }
            if t.to.iter().any(|c| !seen.insert(c.as_str())) {
                e.add("shipping", "a place is in one tier only");
            }
            if !money_ok(&t.freight) {
                e.add("shipping", "freight is USDC with at most two decimals; \"0\" is free");
            }
        }
        if !g.phases.is_empty() && g.shipping.len() > 1 {
            e.add("shipping", "an item in phases has one tier");
        }
    }
    let ask = match g.elsewhere.as_str() {
        "ask" => true,
        "" | "no" => false,
        _ => {
            e.add("elsewhere", "elsewhere is no or ask");
            false
        }
    };
    let home = if from.is_empty() { "CN" } else { land(from) };
    let leaves = g.shipping.iter().flat_map(|t| &t.to).any(|c| c == EVERY || land(c) != home);
    let duty = match g.duty.as_str() {
        _ if !sent || !leaves => None,
        "" | "buyer" => Some("buyer"),
        "paid" => Some("paid"),
        _ => {
            e.add("duty", "duty is buyer or paid");
            None
        }
    };

    // Whoever pays the import taxes looks them up and says so; the site writes no rate for them.
    let taxed = duty == Some("paid") || q.is_some_and(|(_, d)| d.duty_paid && d.stage != "goods");
    let duty_note = g.duty_note.trim();
    if taxed && !crate::listing::duty_note_ok(duty_note) {
        e.add(
            "duty_note",
            format!(
                "the import taxes are in the price: say in one line of up to {} characters where it goes, what they were reckoned on, what they include and when they were looked up",
                crate::listing::DUTY_NOTE_MAX
            ),
        );
    }

    // What is sold at which price.
    let money = |e: &mut Faults, field: &str, v: &str| {
        if units(v).is_none_or(|u| u == 0) {
            e.add(field, "a price is above 0, in USDC");
        }
    };
    let phased = !g.phases.is_empty();
    let mut rows: Vec<Row> = Vec::new();
    let mut price = g.price.clone();
    if q.is_some() && (phased || !g.options.is_empty()) {
        e.add("options", "a quote has one price: no options and no phases");
    }
    if phased {
        if !g.options.is_empty() {
            e.add("phases", "an item has options or phases, not both");
        }
        if g.phases.len() < 2 || g.phases.len() > 16 {
            e.add("phases", "2 to 16 phases");
        }
        for p in &g.phases {
            let n = p.name.trim();
            if n.is_empty() || n.contains('\n') || n.chars().count() > NAME_MAX {
                e.add("phases", "each phase has a name on one line");
            }
            money(&mut e, "phases", &p.price);
            check_text(&mut e, "phases", &format!("{}{}", p.name, p.note));
        }
        price = usdc(g.phases.iter().filter_map(|p| units(&p.price)).sum());
    }
    if g.options.is_empty() {
        if !g.variants.is_empty() {
            e.add("variants", "name the options first: options: [{name, values}]");
        }
        if !phased && !freight_only {
            money(&mut e, "price", &price);
        }
        let stock = if q.is_some() || k.bid.is_some() { Some(1) } else { g.stock };
        if stock == Some(0) {
            e.add(
                "stock",
                "there is nothing to sell: say how many pieces are left, or take the item down in Eravon",
            );
        }
        rows.push(Row {
            values: Vec::new(),
            picks: Vec::new(),
            price: price.clone(),
            stock,
            picture: None,
        });
    } else {
        let word = |s: &str, max: usize| !s.is_empty() && s == s.trim() && s.chars().count() <= max && !s.contains(['|', '=', '\n']);
        let names: BTreeSet<&str> = g.options.iter().map(|o| o.name.as_str()).collect();
        let bad = g.options.len() > 2
            || names.len() != g.options.len()
            || g.options.iter().any(|o| {
                !word(&o.name, OPTION_NAME_MAX)
                    || o.values.is_empty()
                    || o.values.len() > OPTION_VALUES_MAX
                    || o.values.iter().collect::<BTreeSet<_>>().len() != o.values.len()
                    || o.values.iter().any(|v| !word(v, OPTION_VALUE_MAX))
            });
        if bad {
            e.add("options", format!("at most 2 options, each a name (up to {OPTION_NAME_MAX} characters) and up to {OPTION_VALUES_MAX} different values (up to {OPTION_VALUE_MAX} characters), without | or ="));
        }
        for v in &g.variants {
            let picks: Vec<usize> = v
                .values
                .iter()
                .zip(&g.options)
                .filter_map(|(x, o)| o.values.iter().position(|y| y == x).map(|i| i + 1))
                .collect();
            if picks.len() != g.options.len() || v.values.len() != g.options.len() {
                e.add("variants", "each names one value of every option, in the options' order");
                continue;
            }
            if rows.iter().any(|r: &Row| r.picks == picks) {
                e.add("variants", format!("{} is named twice", v.values.join(" / ")));
                continue;
            }
            money(&mut e, "variants", &v.price);
            if v.stock == Some(0) && !k.changing {
                e.add("variants", "leave out what is not for sale; stock is from 1");
            }
            if v.picture.is_some_and(|p| p < 1 || p > g.pictures.len()) {
                e.add("variants", "picture is the number of one of the item's pictures, from 1");
            }
            rows.push(Row {
                values: v.values.clone(),
                picks,
                price: v.price.clone(),
                stock: v.stock,
                picture: v.picture,
            });
        }
        rows.sort_by(|a, b| a.picks.cmp(&b.picks));
        if rows.is_empty() {
            e.add("variants", "put at least one combination on sale: variants: [{values, price, stock}]");
        } else if rows.iter().all(|r| r.stock == Some(0)) {
            e.add("variants", "every combination is sold out: take the item down in Eravon instead");
        }
        if rows.len() * tiers.len() > PARTS_MAX {
            e.add("variants", format!("combinations times shipping tiers are at most {PARTS_MAX}"));
        }
    }
    if rows.iter().any(|r| r.stock.is_some_and(|n| n > 999_999)) {
        e.add("stock", "at most 999999 pieces");
    }

    // The quote's own part.
    let mut ship = Value::Null;
    if let (Some(to), Some((a, d))) = (&abroad, q) {
        let mut rate = Value::Null;
        let (mut storage, mut weight) = (None, None);
        match stage {
            "goods" => {
                let days = d.storage_days.or(a.storage.map(|s| s.max(consts::STORAGE_MIN))).unwrap_or(30);
                if !(consts::STORAGE_MIN..=consts::STORAGE_MAX).contains(&days) {
                    e.add("quote.storage_days", format!("{} to {} days", consts::STORAGE_MIN, consts::STORAGE_MAX));
                }
                storage = Some(days);
                let until = if d.rate_until.is_empty() {
                    day_after(k.today, i64::from(days) + 60)
                } else {
                    d.rate_until.clone()
                };
                match d.rate.clone().or_else(|| a.rates.first().cloned()) {
                    None => e.add(
                        "quote.rate",
                        "say what the freight will be charged at: {channel, first, firstPrice, step, stepPrice, volume}, grams and USDC",
                    ),
                    Some(mut r) => {
                        r.until = Some(until.clone());
                        if !r.ok() || until < day_after(k.today, i64::from(days)) {
                            e.add(
                                "quote.rate",
                                "the rate is not in order, or ends (rate_until, YYYY-MM-DD) before the free storage does",
                            );
                        }
                        rate = json!(r);
                    }
                }
            }
            "all" => {
                if !money_ok(&d.freight) {
                    e.add("quote.freight", "say the freight inside the price, in yuan");
                }
                weight = d.weight;
            }
            _ => {
                let p = a.parcel.clone().unwrap_or_default();
                let mut g_ = d.weight.unwrap_or(p.grams);
                if !d.box_cm.is_empty() {
                    if d.box_cm.len() != 3 || d.box_cm.iter().any(|x| !(*x > 0.0 && *x < 1000.0)) {
                        e.add("quote.box_cm", "the box is [length, width, height] in centimetres");
                    } else if let Some(v) = p.rates.iter().filter_map(|r| r.volume).min() {
                        g_ = g_.max((d.box_cm.iter().product::<f64>() / f64::from(v) * 1000.0).ceil() as u32);
                    }
                }
                if !(1..10_000_000).contains(&g_) {
                    e.add("quote.weight", "say what the packed parcel weighs, in grams");
                }
                weight = Some(g_);
                let due = p.rates.iter().map(|r| r.cost(g_)).max().filter(|_| !p.lapsed);
                if rows[0].price.is_empty() {
                    if let Some(c) = due {
                        rows[0].price = usdc(u128::from(c) * 10_000);
                    }
                }
                money(&mut e, "price", &rows[0].price);
                if let (Some(c), Some(u)) = (due, units(&rows[0].price)) {
                    if u > u128::from(c) * 10_000 {
                        e.add("price", format!("above the agreed rate: at most {} USDC", usdc(u128::from(c) * 10_000)));
                    }
                }
            }
        }
        ship = json!({
            "to": to, "stage": stage, "freight": if stage == "all" { json!(d.freight) } else { Value::Null }, "weight": weight,
            "dutyPaid": stage != "goods" && d.duty_paid,
            "dutyNote": (stage != "goods" && d.duty_paid).then_some(duty_note), "rate": rate, "storage": storage,
            "parcel": a.parcel.as_ref().map(|p| p.number.clone()),
        });
    }
    let proofs: Vec<&str> = if bought || freight_only {
        for p in &g.proofs {
            if !consts::PROOFS.contains(&p.as_str()) {
                e.add("proofs", format!("proofs are {}", consts::PROOFS.join(", ")));
            }
        }
        consts::PROOFS.iter().copied().filter(|p| g.proofs.iter().any(|x| x == p)).collect()
    } else {
        Vec::new()
    };
    if (bought || freight_only) && proofs.is_empty() {
        e.add("proofs", format!("promise at least one proof: {}", consts::PROOFS.join(", ")));
    }

    // Windows.
    let window = |e: &mut Faults, field: &str, v: &str, otherwise: Option<u64>| -> u64 {
        match (span(v), otherwise) {
            (Some(s), _) if s % 3600 == 0 || k.minutes => s,
            (None, Some(d)) if v.trim().is_empty() => d,
            _ => {
                e.add(field, "a time such as 7d or 24h");
                DAY
            }
        }
    };
    let far = leaves || abroad.is_some();
    let house = k.house.cloned().unwrap_or_default();
    let had = k.had.unwrap_or_default();
    let kind_of = |t: crate::templates::Times| match (digital.is_some(), far) {
        (true, _) => t.digital,
        (_, true) => t.abroad,
        _ => t.home,
    };
    let deliver = if phased {
        0
    } else {
        let otherwise = match stage {
            "goods" => ship["storage"].as_u64().map(|s| (s + 60) * DAY),
            "all" | "freight" => Some(45 * DAY),
            _ => None,
        };
        // Goods quoted alone are held until their freight is paid: their time is the storage's.
        let own = kind_of(house.deliver).filter(|_| stage != "goods");
        let unit = if digital.is_some() { 3600 } else { DAY };
        window(
            &mut e,
            "deliver_within",
            &g.deliver_within,
            own.map(|n| u64::from(n) * unit).or(had[0]).or(otherwise),
        )
    };
    let usual = if digital.is_some() {
        7
    } else if far {
        90
    } else {
        30
    };
    let confirm = window(
        &mut e,
        "confirm_within",
        &g.confirm_within,
        Some(kind_of(house.confirm).map(|n| u64::from(n) * DAY).or(had[1]).unwrap_or(usual * DAY)),
    );
    let open = window(
        &mut e,
        "open_within",
        &g.open_within,
        Some(house.open.map(|h| u64::from(h) * 3600).or(had[2]).unwrap_or(DAY)),
    );
    let mut filled: Vec<String> = Vec::new();
    if !phased && g.deliver_within.trim().is_empty() && deliver > 0 {
        filled.push(format!("deliver_within {}", span_text(deliver)));
    }
    if g.confirm_within.trim().is_empty() {
        filled.push(format!("confirm_within {}, for every place it is sent to", span_text(confirm)));
    }
    if g.open_within.trim().is_empty() {
        filled.push(format!("open_within {}", span_text(open)));
    }
    if duty.is_some() && g.duty.is_empty() {
        filled.push("duty buyer: customs duty, import VAT and clearance fees are paid by the buyer".into());
    }
    if q.is_none() && g.private_ruling.is_none() {
        filled.push("private_ruling true: the buyer may ask, before a ruling, that only its hash be published".into());
    }
    if open > 72 * 3600 {
        e.add("open_within", "at most 72h");
    }

    // Refund tiers, networks, who sent the shop here.
    let kind = if stage.is_empty() && q.is_some() { "quote" } else { stage };
    let mut refunds = if g.refunds.is_empty() { ladder(kind, k.zh) } else { g.refunds.clone() };
    refunds.sort_by(|a, b| a.percent.total_cmp(&b.percent));
    if g.refunds.is_empty() {
        let l: Vec<String> = refunds.iter().map(|r| format!("{}% {}", r.percent, r.when)).collect();
        filled.push(format!("refunds: {}", l.join("; ")));
    }
    if !refunds_ok(&refunds) {
        e.add("refunds", REFUNDS);
    }
    refunds.iter().for_each(|r| check_text(&mut e, "refunds", &r.when));
    let mut chains: Vec<u64> = if g.chains.is_empty() {
        k.chains
            .iter()
            .copied()
            .find(|c| *c == 8453)
            .or(k.chains.first().copied())
            .into_iter()
            .collect()
    } else {
        g.chains.clone()
    };
    chains.sort_unstable();
    chains.dedup();
    if g.chains.is_empty() {
        filled.push(format!("chains {chains:?}"));
    }
    if chains.is_empty() || chains.iter().any(|c| !k.chains.contains(c)) {
        e.add("chains", format!("chains of this market: {:?}", k.chains));
    }
    let referrer = (!g.referrer.is_empty() && q.is_none()).then(|| g.referrer.to_lowercase());
    if referrer.as_ref().is_some_and(|r| !k.referrers.contains(r)) {
        e.add("referrer", "not a referrer of this market");
    }
    let own_note = match digital {
        Some(d) => {
            if d.contents.trim().is_empty() {
                e.add("digital.contents", "say what the buyer receives");
            }
            check_text(&mut e, "digital", &format!("{}{}{}", d.contents, d.format, d.licence));
            digital_note(d, k.zh)
        }
        None => g.note.trim().to_string(),
    };
    check_text(&mut e, "note", &g.note);
    if digital.is_none() && !freight_only && !k.said.shop.as_ref().is_some_and(crate::shop::Terms::timed) {
        e.add(
            "return_terms",
            "the shop's return policy comes first: set_return_terms with the days for the return address, for sending back and for checking (ask the seller for each)",
        );
    }
    if q.is_some() && k.said.agent.is_none() {
        e.add("quote", "this account has not declared as a buying agent: declare_agent first");
    }
    if !e.0.is_empty() {
        return Err(e.0);
    }

    // The block of one combination at one tier, line by line as the market reads it.
    let options: Vec<String> = g.options.iter().map(|o| format!("option {}={}", o.name, o.values.join("|"))).collect();
    let many = !g.options.is_empty() || tiers.len() > 1;
    let id_of = |r: &Row, i: usize| {
        let p: Vec<String> = r.picks.iter().map(usize::to_string).collect();
        format!("{}-{}", if p.is_empty() { "0".into() } else { p.join(".") }, i + 1)
    };
    let all: Vec<String> = (0..tiers.len())
        .flat_map(|i| rows.iter().map(move |r| (i, r)))
        .map(|(i, r)| id_of(r, i))
        .collect();
    let opened = |r: &Row| {
        if r.picks.is_empty() {
            k.opened
        } else {
            (k.opened_of)(id_of(r, 0).trim_end_matches("-1"))
        }
    };
    let block = |r: &Row, i: usize| -> String {
        let t = tiers[i];
        let mut l: Vec<String> = vec![BLOCK.into(), format!("item {}", k.item), format!("category {category}/{sub}")];
        if !from.is_empty() {
            l.push(format!("ship-from {from}"));
        }
        if digital.is_some() {
            l.push("delivery digital".into());
        }
        l.push(format!("account {}", k.account));
        l.extend(referrer.iter().map(|r| format!("referrer {r}")));
        if phased {
            l.push(format!("title {name}"));
        } else if many {
            l.push(format!("title {name}"));
            l.extend(options.iter().cloned());
            l.push(format!("part {}", id_of(r, i)));
            l.push(format!("parts {}", all.join(" ")));
            l.extend(r.picture.map(|p| format!("pic {p}")));
        }
        if let Some(t) = t {
            l.push(format!("serves {}", t.to.join(" ")));
            if t.freight != "0" {
                l.push(format!("postage {}", t.freight));
            }
            if ask {
                l.push("elsewhere ask".into());
            }
            l.extend(duty.map(|d| format!("duty {d}")));
            if duty == Some("paid") {
                l.push(format!("duty-note {duty_note}"));
            }
        }
        l.extend(r.stock.map(|n| format!("limit {}", n + opened(r))));
        if bought {
            l.extend(urls.iter().map(|u| format!("source {} {u}", platform(u))));
            l.extend(listed.iter().map(|p| format!("source-price {p}")));
        }
        if !proofs.is_empty() {
            l.push(format!("proof {}", proofs.join(" ")));
        }
        match q {
            Some((a, _)) => {
                l.push(format!("quote {}", a.number));
                if digest && !hide {
                    l.push("ruling digest".into());
                }
            }
            None if g.private_ruling != Some(false) => l.push("ruling ask".into()),
            None => {}
        }
        l.extend(k.bid.map(|n| format!("quote {n}")));
        if links.len() > 1 {
            l.push(format!("covers {}", covers.iter().map(usize::to_string).collect::<Vec<_>>().join(" ")));
        }
        if !ship.is_null() {
            l.push(format!("ship-to {}", ship["to"].as_str().unwrap_or_default()));
            l.push(format!("stage {stage}"));
            l.extend(ship["freight"].as_str().map(|v| format!("freight {v}")));
            l.extend(ship["weight"].as_u64().map(|v| format!("weight {v}")));
            if ship["dutyPaid"] == true {
                l.push("duty paid".into());
                l.push(format!("duty-note {duty_note}"));
            }
            if let Ok(r) = serde_json::from_value::<Rate>(ship["rate"].clone()) {
                l.push(format!("rate {} {} {} {} {}", r.channel, r.first, r.first_price, r.step, r.step_price));
                l.push(format!("rate-until {}", r.until.unwrap_or_default()));
                l.extend(r.volume.map(|v| format!("volume {v}")));
                l.push(format!("storage {}", ship["storage"].as_u64().unwrap_or_default()));
            }
            l.extend(ship["parcel"].as_str().map(|v| format!("parcel {v}")));
        }
        l.push("```".into());
        l.join("\n")
    };

    let files: Vec<(String, String)> = g.pictures.iter().enumerate().map(|(i, s)| (format!("img-{}.jpg", i + 1), s.clone())).collect();
    let refs = if files.is_empty() {
        String::new()
    } else {
        let l: Vec<String> = files.iter().map(|(n, s)| format!("image {s} {n}")).collect();
        format!("\n\n{REFS}\n{}\n```", l.join("\n"))
    };
    let mut base = Map::new();
    base.insert(
        "ladder".into(),
        json!(refunds
            .iter()
            .map(|r| json!({"name": r.when.trim(), "pct": r.percent.to_string()}))
            .collect::<Vec<_>>()),
    );
    lap(&mut base, "t2", confirm);
    base.insert("openWindow".into(), json!(open));
    let words = if description.is_empty() {
        String::new()
    } else {
        format!("{description}\n\n")
    };
    let mut drafts: Vec<Value> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut parts: Vec<Value> = Vec::new();
    if phased {
        let blk = block(&rows[0], 0);
        for (i, p) in g.phases.iter().enumerate() {
            let within = window(&mut e, "phases", &p.deliver_within, None);
            let mut d = base.clone();
            d.insert("name".into(), json!(format!("{name} · {}", p.name.trim())));
            d.insert("key".into(), json!(format!("{}.p{}", k.item, i + 1)));
            d.insert("group".into(), json!(k.item));
            // The first phase carries the words and the pictures; the others name the item.
            let text = if i == 0 { format!("{words}{blk}{refs}") } else { blk.clone() };
            d.insert("description".into(), json!(text));
            d.insert("price".into(), json!(p.price));
            lap(&mut d, "t1", within);
            d.insert("seriesId".into(), json!(k.series));
            d.insert("stage".into(), json!((i + 1).to_string()));
            d.insert("stages".into(), json!(g.phases.len().to_string()));
            if i == 0 {
                d.insert("buyerMayOpen".into(), json!(false));
            }
            if let Some(n) = rows[0].stock {
                d.insert("limitOrders".into(), json!(true));
                d.insert("maxOrders".into(), json!(n));
            }
            notes.push(p.note.trim().to_string());
            drafts.push(Value::Object(d));
        }
    } else {
        for (i, t) in tiers.iter().enumerate() {
            // One sold out stays named in `parts` and is not put on sale again.
            for r in rows.iter().filter(|r| r.stock != Some(0)) {
                let values: Vec<&str> = r.values.iter().map(String::as_str).collect();
                let title = if many {
                    part_title(name, &values, t.map(|t| t.freight.as_str()), !k.zh)
                } else {
                    name.to_string()
                };
                let price = t.map_or_else(|| r.price.clone(), |t| plus(&r.price, &t.freight));
                let mut d = base.clone();
                d.insert("name".into(), json!(title));
                d.insert(
                    "key".into(),
                    json!(if q.is_some() || k.bid.is_some() {
                        k.item.to_string()
                    } else {
                        format!("{}.{}", k.item, id_of(r, i))
                    }),
                );
                d.insert("group".into(), json!(k.item));
                if digital.is_some() {
                    d.insert("digital".into(), json!(true));
                }
                d.insert("description".into(), json!(format!("{words}{}{refs}", block(r, i))));
                d.insert("price".into(), json!(price));
                lap(&mut d, "t1", deliver);
                d.insert("buyerMayOpen".into(), json!(false));
                if let Some(n) = r.stock {
                    d.insert("limitOrders".into(), json!(true));
                    d.insert("maxOrders".into(), json!(n));
                }
                parts.push(json!({
                    "id": id_of(r, i), "title": title, "price": price, "serves": t.map(|t| t.to.clone()), "postage": t.map(|t| t.freight.clone()),
                    "limit": r.stock.map(|n| n + opened(r)),
                }));
                notes.push(own_note.clone());
                drafts.push(Value::Object(d));
            }
        }
    }

    // The public terms of each, as the market writes them from its block, and the site's own
    // reading of every text before anybody signs it.
    for (d, own) in drafts.iter_mut().zip(&notes) {
        let text = format!(
            "{}\n\n{}",
            d["name"].as_str().unwrap_or_default(),
            d["description"].as_str().unwrap_or_default()
        );
        let b = match listing::market_block(&text) {
            Ok(b) => b,
            Err(_) => {
                e.add(
                    "listing",
                    "the listing does not read back as the market writes it; shorten the name or the options",
                );
                break;
            }
        };
        if hide {
            // The terms go into the goods text, which only the two sides and the judge read.
            let agreed = note_of(&pledge::held(&b, k.said, k.zh), own, k.zh);
            let was = d["description"].as_str().unwrap_or_default();
            let at = was.rfind(&format!("{BLOCK}\n")).unwrap_or(0);
            d["description"] = json!(format!("{}{agreed}\n\n{}", &was[..at], &was[at..]));
            d["deliveryNote"] = json!(crate::originals::CLAUSES[usize::from(!k.zh)]);
            d["goodsPrivate"] = json!(true);
        } else {
            d["deliveryNote"] = json!(note_of(&pledge::text(&b, k.said, k.zh), own, k.zh));
        }
    }
    if !e.0.is_empty() {
        return Err(e.0);
    }
    for (p, d) in parts.iter_mut().zip(&drafts) {
        p["notes"] = d["deliveryNote"].clone();
    }
    let said = drafts[0]["description"].as_str().unwrap_or_default();
    let shown = if hide {
        said[..said.rfind(&format!("{BLOCK}\n")).unwrap_or(0)].trim()
    } else {
        description
    };
    let number = q.map(|(a, _)| a.number.clone()).or(k.bid.map(str::to_string));
    let watch = json!({
        "name": name, "description": shown, "deliveryNotes": if phased { Value::Null } else { drafts[0]["deliveryNote"].clone() },
        "images": g.pictures, "price": if phased { json!(price) } else { parts[0]["price"].clone() }, "deliverySeconds": deliver, "confirmSeconds": confirm,
        "tiers": refunds.iter().map(|r| json!({"pct": r.percent, "when": r.when.trim()})).collect::<Vec<_>>(),
        "phases": phased.then(|| g.phases.iter().zip(&drafts).map(|(p, d)| json!({
            "name": d["name"], "price": p.price, "seconds": span(&p.deliver_within), "notes": d["deliveryNote"],
        })).collect::<Vec<_>>()),
        "duty": duty, "dutyNote": (duty == Some("paid")).then_some(duty_note), "freight": if phased { tiers[0].map(|t| json!({"serves": t.to, "postage": t.freight})) } else { None },
        "parts": (!phased).then_some(parts), "all": (many && !phased).then_some(all), "options": (!g.options.is_empty()).then(|| json!(g.options)),
        "category": category, "sub": sub, "openWindowSeconds": open, "buyerMayOpen": false, "shipFrom": from,
        "deliveryKind": if digital.is_some() { "digital" } else { "physical" }, "referrer": referrer.clone().unwrap_or_default(),
        "limit": if phased { rows[0].stock } else { None }, "chains": chains,
        "source": if bought {
            let mut s = json!({"platform": platform(&urls[0]), "url": urls[0], "price": listed});
            if urls.len() > 1 {
                s["more"] = json!(urls[1..].iter().map(|u| json!({"platform": platform(u), "url": u})).collect::<Vec<_>>());
            }
            s
        } else { Value::Null },
        "proofs": proofs, "quote": number, "ship": ship,
    });
    Ok(Made {
        drafts,
        chains,
        files,
        watch,
        filled,
        hidden: hide,
        quote: number,
    })
}

/// `YYYY-MM-DD`, so many days on.
pub fn day_after(day: &str, n: i64) -> String {
    crate::db::parse_iso(&format!("{day}T00:00:00Z"))
        .map(|t| crate::db::iso(t + n * 86_400)[..10].to_string())
        .unwrap_or_default()
}
