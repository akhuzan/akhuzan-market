//! One board posting read as an Eravon listing (spec §三 3.1), its goods text split into
//! title, description, picture references and the market block (spec §二), and the two
//! values derived from it: the payment link and the review key.

use base64::Engine;
use serde_json::{Map, Value};
use std::collections::BTreeSet;

use crate::consts;
use crate::crypto::{hex_encode, sha256};
use crate::eth::parse_address;
use crate::num;

/// A `Posted` log of the board, as stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Posting {
    pub chain: u64,
    pub block: u64,
    pub log_index: u64,
    pub tx: String,
    pub poster: String,
    /// topic2: the terms hash the seller posted under.
    pub key: String,
    /// topic3: sha256 of the document.
    pub hash: String,
    pub document: Vec<u8>,
    pub time: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tier {
    pub buyer_bps: u64,
    pub fee_bearer: u64,
    /// The rung's `note_md`, empty when it has none.
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Series {
    pub id: String,
    pub stage: u64,
    pub stages: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub sha256: String,
    pub name: String,
}

/// The `eravon.goods-refs/1` block: at most one page and the pictures, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Refs {
    pub page: Option<String>,
    pub images: Vec<Image>,
}

/// The `akhuzan.market/1` block (spec §二).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarketBlock {
    pub item: String,
    pub category: String,
    pub sub: String,
    pub ship_from: Option<String>,
    /// Delivered digitally: the block says `delivery digital`.
    pub digital: bool,
    pub account: Option<String>,
    pub referrer: Option<String>,
    pub limit: Option<u64>,
    /// Where the seller buys it on the buyer's behalf; None for the seller's own goods.
    pub source: Option<Source>,
    /// What the seller promises to hand over with it, from `consts::PROOFS`, in their order.
    pub proofs: Vec<String>,
    /// The request this posting answers: a quote for one buyer, kept out of the catalog.
    pub quote: Option<String>,
    /// Which lines of the request a quote answers, counted from 1 (`covers 1 3`); None when it
    /// does not say.
    pub covers: Option<Vec<u32>>,
    /// Where a quote sends the goods abroad, and what it covers.
    pub ship: Option<Ship>,
    /// Which of an item's variants and freight tiers this posting sells; None for an item
    /// sold in one form at one price.
    pub part: Option<Part>,
    /// The name of an item delivered in phases, which begins the first line of each phase's posting.
    pub name: Option<String>,
    /// Where the goods are sent and the freight inside the price; None when the seller does not say.
    pub freight: Option<Freight>,
    /// How a judgment is published: `ruling digest`, its hash only, agreed by both sides;
    /// `ruling ask`, the same if the buyer asks for it before the ruling.
    pub ruling: Option<&'static str>,
}

/// One combination an item is sold in (spec §二): the item's own title, its options with their
/// values, the values this posting is for, and every combination now on offer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub title: String,
    pub options: Vec<(String, Vec<String>)>,
    /// `<value>.<value>-<tier>`: 1-based places in `options`, `0` for an item without options.
    pub id: String,
    /// Those places; empty without options.
    pub picks: Vec<usize>,
    /// The freight tier, 1 to 3.
    pub tier: u32,
    pub all: Vec<String>,
    /// The picture of this combination, its 1-based place among the pictures.
    pub pic: Option<usize>,
}

impl Part {
    /// The combination without its tier: what stock is counted by.
    pub fn option(&self) -> &str {
        self.id.split('-').next().unwrap_or_default()
    }
    pub fn values(&self) -> Vec<&str> {
        self.picks
            .iter()
            .zip(&self.options)
            .filter_map(|(i, (_, v))| v.get(i - 1).map(String::as_str))
            .collect()
    }
    /// Whether two postings sell the same variant, in whatever freight tier and by whatever title.
    pub fn same_variant(&self, o: &Part) -> bool {
        self.options == o.options && self.option() == o.option()
    }
    /// Whether two postings offer the same item in the same options.
    pub fn same_item(&self, o: &Part) -> bool {
        self.title == o.title && self.options == o.options
    }
}

/// `serves`, `postage` and `elsewhere`: the places a price sends to, the freight inside it in
/// USDC, and whether a buyer elsewhere may ask; with `duty`, who pays the destination's import
/// duties: `paid` by the seller, inside the price, or by the `buyer`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Freight {
    pub serves: Vec<String>,
    pub postage: String,
    pub ask: bool,
    pub duty: Option<String>,
    /// What the seller says of the import taxes in the price: how they were reckoned and when.
    pub duty_note: Option<String>,
}

impl Freight {
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({"serves": self.serves, "postage": self.postage})
    }
}

/// The `ship-to` line of a quote and the lines that go with it (spec §二).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ship {
    pub to: String,
    pub stage: String,
    /// International freight in yuan, inside the one price of `all`.
    pub freight: Option<String>,
    /// Chargeable weight in grams.
    pub weight: Option<u32>,
    pub duty_paid: bool,
    /// What the agent says of the import taxes it pays.
    pub duty_note: Option<String>,
    /// What a goods quote promises the freight order will cost, and until when.
    pub rate: Option<Rate>,
    /// Days the goods are kept for free from the day they reach the agent's warehouse.
    pub storage: Option<u32>,
    /// The parcel a freight quote is for (spec §5.13).
    pub parcel: Option<String>,
}

/// A freight rate: the first weight and its price, each further step and its price. Weights
/// are grams, prices USDC as written. With `volume`, the chargeable weight is the larger of
/// the actual one and length × width × height (cm) / volume, in kilograms.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rate {
    pub channel: String,
    pub first: u32,
    pub first_price: String,
    pub step: u32,
    pub step_price: String,
    #[serde(default)]
    pub volume: Option<u32>,
    /// The last day it holds, `YYYY-MM-DD`; a row of the agent's table has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
}

/// The heaviest first weight or step a rate may name, in grams.
const RATE_GRAMS_MAX: u32 = 100_000;

impl Rate {
    /// Whether every part is written in its one form.
    pub fn ok(&self) -> bool {
        consts::CHANNELS.contains(&self.channel.as_str())
            && (1..=RATE_GRAMS_MAX).contains(&self.first)
            && (1..=RATE_GRAMS_MAX).contains(&self.step)
            && money_ok(&self.first_price)
            && money_ok(&self.step_price)
            && self.volume.is_none_or(|v| (1000..=20_000).contains(&v))
            && self.until.as_deref().is_none_or(day_ok)
    }

    /// What `grams` cost, in hundredths of USDC: the first weight, then every step begun.
    pub fn cost(&self, grams: u32) -> u64 {
        let steps = u64::from(grams.saturating_sub(self.first).div_ceil(self.step.max(1)));
        cents(&self.first_price) + steps * cents(&self.step_price)
    }

    /// `express 500 17 500 6.5`.
    fn read(v: &str) -> Option<Rate> {
        let w: Vec<&str> = v.split(' ').collect();
        let [channel, first, first_price, step, step_price] = w[..] else {
            return None;
        };
        let grams = |v: &str| v.parse::<u32>().ok().filter(|n| n.to_string() == v);
        Some(Rate {
            channel: channel.to_string(),
            first: grams(first)?,
            first_price: first_price.to_string(),
            step: grams(step)?,
            step_price: step_price.to_string(),
            volume: None,
            until: None,
        })
    }
}

/// Hundredths in an amount `money_ok` takes.
pub(crate) fn cents(v: &str) -> u64 {
    let (whole, frac) = v.split_once('.').unwrap_or((v, ""));
    whole.parse::<u64>().unwrap_or(0) * 100 + format!("{frac:0<2}").parse::<u64>().unwrap_or(0)
}

/// `YYYY-MM-DD`, a day that exists.
fn day_ok(v: &str) -> bool {
    v.len() == 10 && crate::db::parse_iso(&format!("{v}T00:00:00Z")).is_some()
}

/// One more link of a quote that buys several.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub platform: String,
    pub url: String,
}

/// The `source` line of a market block, with the `source-price` beside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub platform: String,
    pub url: String,
    /// The platform's own price in yuan, as written; for several links, their total.
    pub price: Option<String>,
    /// The links after the first, in the order written.
    pub more: Vec<Link>,
}

impl MarketBlock {
    /// How a buyer can check where the goods came from (spec §二): `verifiable` with an
    /// invoice or a serial number promised, `recorded` with a kept record, `sourced` with a
    /// source and neither, `own` without a source.
    /// Goods handed over as a parcel: everything the block does not mark `delivery digital`.
    pub fn physical(&self) -> bool {
        !self.digital
    }

    pub fn assurance(&self) -> &'static str {
        let has = |k: &str| self.proofs.iter().any(|p| p == k);
        match &self.source {
            None => "own",
            Some(_) if has("invoice") || has("serial") => "verifiable",
            Some(_) if has("record") => "recorded",
            Some(_) => "sourced",
        }
    }

    pub fn source_json(&self) -> serde_json::Value {
        match &self.source {
            Some(s) if s.more.is_empty() => serde_json::json!({"platform": s.platform, "url": s.url, "price": s.price}),
            Some(s) => serde_json::json!({"platform": s.platform, "url": s.url, "price": s.price,
                "more": s.more.iter().map(|l| serde_json::json!({"platform": l.platform, "url": l.url})).collect::<Vec<_>>()}),
            None => serde_json::Value::Null,
        }
    }

    pub fn ship_json(&self) -> serde_json::Value {
        match &self.ship {
            Some(s) => {
                serde_json::json!({"to": s.to, "stage": s.stage, "freight": s.freight, "weight": s.weight, "dutyPaid": s.duty_paid, "dutyNote": s.duty_note,
                                             "rate": s.rate, "storage": s.storage, "parcel": s.parcel})
            }
            None => serde_json::Value::Null,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockFault {
    /// No opening fence after the title line.
    Missing,
    /// Unclosed, a malformed line, a key twice, or a value out of form.
    Invalid,
    /// Well formed, with a category outside the table.
    Category,
}

/// A posting that passes rules 1 to 6 of spec §3.1 in everything but the settlement token
/// and the goods text being on the board; those two, the market block (rule 7) and the
/// guild (rule 8) are recorded for the machine review codes.
#[derive(Clone, Debug)]
pub struct Listing {
    pub chain: u64,
    pub block: u64,
    pub log_index: u64,
    pub tx: String,
    pub seller: String,
    pub terms_hash: String,
    pub hash: String,
    pub time: i64,
    pub token_ok: bool,
    pub amount: String,
    pub expiry: u64,
    pub delivery_window: u64,
    pub confirm_window: u64,
    pub open_window: u64,
    pub buyer_may_open: bool,
    pub fund: String,
    pub tiers: Vec<Tier>,
    pub series: Option<Series>,
    /// `goods_md`; None when the terms carry only `goodsHash`, unless `reveal` has found it.
    pub goods: Option<String>,
    /// A private quote (spec §5.5.1): the chain holds its goods text's hash only.
    pub hidden: bool,
    /// `0x` + sha256 of the goods text (or the terms' `goodsHash`).
    pub goods_sha: String,
    /// `delivery_md`; None when the terms carry only `deliveryHash`.
    pub delivery: Option<String>,
    pub delivery_sha: String,
    pub guild_ok: bool,
    /// `0x` + sha256 of the terms with what differs from chain to chain and posting to
    /// posting taken out (`content_digest`).
    pub content_sha: String,
    /// No control or direction-changing character in the goods text, the delivery text or a
    /// rung's note.
    pub text_ok: bool,
    pub market: Result<MarketBlock, BlockFault>,
    pub title: String,
    pub description: String,
    pub refs: Refs,
}

impl Listing {
    /// The machine review codes this posting earns (spec §六), in a fixed order.
    pub fn codes(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.hidden {
            // What it sells is between its two parties; the chain cannot say.
        } else if self.goods.is_none() {
            out.push("M-BLOCK");
        } else {
            match self.market {
                Err(BlockFault::Missing) | Err(BlockFault::Invalid) => out.push("M-BLOCK"),
                Err(BlockFault::Category) => out.push("M-CATEGORY"),
                Ok(_) => {}
            }
        }
        if !self.guild_ok {
            out.push("M-GUILD");
        }
        if !self.token_ok {
            out.push("M-TOKEN");
        }
        if !self.text_ok {
            out.push("M-TEXT");
        }
        // A buyer who has paid waits no longer than three days for the case to open before
        // the money is theirs to take back. A later phase opens only once the one before it has
        // ended: Eravon works its window out from that phase's own times, and the pages say how
        // long it is. The buyer can take the money back at any moment before it opens.
        if self.stage() == 1 && self.open_window > consts::OPEN_WINDOW_MAX {
            out.push("M-OPEN");
        }
        out
    }

    /// Fails only the market-specific rules 7 and 8: the shape the test admission takes.
    pub fn only_unmarked(&self) -> bool {
        self.token_ok && !self.hidden && self.goods.is_some() && self.codes().iter().all(|c| matches!(*c, "M-BLOCK" | "M-CATEGORY" | "M-GUILD"))
    }

    /// Fill in a private quote's goods from the text held for its hash. Every answer that is not
    /// for its two parties leaves them out again (`PostingView::to_json`, `Order::to_json`).
    pub fn reveal(&mut self, held: &crate::originals::Originals) {
        let Some(o) = self.hidden.then(|| held.get(&self.goods_sha)).flatten() else {
            return;
        };
        let (title, description, refs) = split_goods(&o.text);
        self.market = market_block(&o.text);
        self.goods = Some(o.text.clone());
        (self.title, self.description, self.refs) = (title, description, refs);
    }

    pub fn stage(&self) -> u64 {
        self.series.as_ref().map(|s| s.stage).unwrap_or(1)
    }
    pub fn stages(&self) -> u64 {
        self.series.as_ref().map(|s| s.stages).unwrap_or(1)
    }

    pub fn pay_link(&self) -> String {
        pay_link(self.chain, &self.hash, &self.tx)
    }

    /// Spec §六: what one review decision covers, across chains and stages.
    pub fn review_key(&self, item: &str) -> String {
        review_key(item, &self.content_sha)
    }
}

/// sha256 over the item number, a line feed and the terms' content digest.
pub fn review_key(item: &str, content_sha: &str) -> String {
    sha_hex(format!("{item}\n{content_sha}").as_bytes())
}

/// What a review decision is about: the goods and the words, not the figures. The whole terms
/// document minus the members that differ between chains and postings of the same offer
/// (`chainId`, `token`, `nonce`, `expiry`) and the price (`amount`), with the chain number
/// taken out of each guild pointer and the hash of its fee quote left out (each chain has a
/// quote of its own, and a guild may renew it), and the goods text without what tells one
/// combination of an item from another (`plain_goods`). Everything else a seller can write is
/// inside, so a version that changes any of it is a new thing to review, and one that changes
/// the price, the freight, the stock or the chain is not.
pub fn content_digest(terms: &Map<String, Value>, chain: u64) -> String {
    let mut t = terms.clone();
    for seats in ["guilds", "judges"] {
        for x in t.get_mut(seats).and_then(Value::as_array_mut).into_iter().flatten() {
            x.as_object_mut().map(|o| o.remove("quoteHash"));
        }
    }
    digest_with_quotes(&t, chain)
}

/// The digest review keys were made from up to schema 26, with the quote hashes in it: only
/// the upgrade to 27 asks for it.
pub fn digest_with_quotes(terms: &Map<String, Value>, chain: u64) -> String {
    fn unchain(v: &mut Value, prefix: &str) {
        match v {
            Value::String(s) => {
                if s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix) {
                    *s = format!("galeed:guild:*:{}", &s[prefix.len()..]);
                }
            }
            Value::Array(a) => a.iter_mut().for_each(|x| unchain(x, prefix)),
            Value::Object(o) => o.values_mut().for_each(|x| unchain(x, prefix)),
            _ => {}
        }
    }
    let mut t = terms.clone();
    for k in ["chainId", "token", "nonce", "expiry", "amount"] {
        t.remove(k);
    }
    let block = t.get("goods_md").and_then(Value::as_str).and_then(|g| market_block(g).ok());
    if let (Some(b), Some(Value::String(d))) = (&block, t.get_mut("delivery_md")) {
        *d = crate::pledge::plain_delivery(d, b);
    }
    if let Some(Value::String(g)) = t.get_mut("goods_md") {
        *g = plain_goods(g);
    }
    if let Some(g) = t.get_mut("guilds") {
        unchain(g, &format!("galeed:guild:{chain}:"));
    }
    // serde_json keeps object members sorted by name, so the bytes are fixed.
    sha_hex(&serde_json::to_vec(&Value::Object(t)).unwrap_or_default())
}

/// The market block's lines that hold figures or name one combination: price beside the
/// goods, places sent to, freight, pieces.
const FIGURES: [&str; 9] = [
    "part ",
    "parts ",
    "pic ",
    "serves ",
    "postage ",
    "elsewhere ",
    "duty ",
    "limit ",
    "source-price ",
];

/// The goods text a review reads: the item's title on the first line, the block without its
/// figures. The options stay, so a new variant is reviewed.
fn plain_goods(goods: &str) -> String {
    let Ok(b) = market_block(goods) else {
        return goods.to_string();
    };
    let lines: Vec<&str> = goods.split('\n').collect();
    let Some((open, Some(close))) = market_span(&lines) else {
        return goods.to_string();
    };
    lines
        .iter()
        .enumerate()
        .filter(|(i, l)| !(*i > open && *i < close && FIGURES.iter().any(|f| l.starts_with(f))))
        .map(|(i, l)| match &b.part {
            Some(p) if i == 0 => p.title.as_str(),
            _ => l,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A character that moves the cursor, recolours or reorders the text around it: C0 and C1
/// controls other than line feed, carriage return and tab, and the bidirectional marks,
/// embeddings, overrides and isolates.
pub fn unsafe_char(c: char) -> bool {
    (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        || matches!(c, '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// Text as a terminal can show it safely: every control character but the line feed, and
/// every invisible or direction-changing one, written out as `\u{...}`.
pub fn visible(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c != '\n'
            && (c.is_control()
                || unsafe_char(c)
                || matches!(c, '\u{180E}' | '\u{200B}'..='\u{200D}' | '\u{2028}' | '\u{2029}' | '\u{2060}'..='\u{2064}' | '\u{FEFF}'))
        {
            out.push_str(&format!("\\u{{{:x}}}", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

/// `eravon://open?e=` + unpadded base64url of the canonical link (eravon.link/1 §3).
pub fn pay_link(chain: u64, hash: &str, tx: &str) -> String {
    let doc = format!("{{\"chainId\":{chain},\"hash\":\"{hash}\",\"tx\":\"{tx}\",\"v\":\"eravon.link/1\"}}");
    format!("eravon://open?e={}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(doc.as_bytes()))
}

pub fn sha_hex(b: &[u8]) -> String {
    format!("0x{}", hex_encode(&sha256(b)))
}

fn hex32(v: &Value) -> Option<String> {
    let s = v.as_str()?.to_ascii_lowercase();
    (s.len() == 66 && s.starts_with("0x") && s[2..].bytes().all(|b| b.is_ascii_hexdigit())).then_some(s)
}

fn addr(v: Option<&Value>) -> Option<String> {
    parse_address(v?.as_str()?)
}

fn int(v: Option<&Value>) -> Option<u64> {
    v?.as_u64()
}

/// The document inside an `eravon.terms/1` text (terms/1 §2.2): exactly one opening fence,
/// a closing fence after it, nothing but empty lines outside.
pub fn terms_block(md: &str) -> Result<Map<String, Value>, &'static str> {
    let lines: Vec<&str> = md.split('\n').collect();
    let opens: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| **l == "```eravon.terms/1").map(|(i, _)| i).collect();
    let [open] = opens[..] else {
        return Err("terms: not exactly one ```eravon.terms/1 line");
    };
    let close = lines[open + 1..]
        .iter()
        .position(|l| *l == "```")
        .map(|i| open + 1 + i)
        .ok_or("terms: unclosed")?;
    if lines[..open].iter().chain(&lines[close + 1..]).any(|l| !l.is_empty()) {
        return Err("terms: text outside the fences");
    }
    match serde_json::from_str::<Value>(&lines[open + 1..close].join("\n")) {
        Ok(Value::Object(m)) => Ok(m),
        _ => Err("terms: the block is not a JSON object"),
    }
}

/// Read a posting. `Err` names the first of rules 1 to 6 (other than the token and the
/// goods text) it fails: such a posting is no listing at all.
pub fn read(p: &Posting, usdc: &str, guild: &str) -> Result<Listing, &'static str> {
    let doc: Value = serde_json::from_slice(&p.document).map_err(|_| "rule 1: not JSON")?;
    let doc = doc.as_object().ok_or("rule 1: not an object")?;
    if doc.get("v").and_then(Value::as_str) != Some("eravon.listing/1") {
        return Err("rule 1: v is not eravon.listing/1");
    }
    if sha_hex(&p.document) != p.hash {
        return Err("rule 2: sha256(document) differs from the hash topic");
    }
    if int(doc.get("chainId")) != Some(p.chain) {
        return Err("rule 3: chainId");
    }
    if addr(doc.get("logic")).as_deref() != Some(consts::LOGIC) {
        return Err("rule 3: logic");
    }
    if doc.get("proxyCodeHash").and_then(hex32).as_deref() != Some(consts::PROXY_CODE_HASH) {
        return Err("rule 3: proxyCodeHash");
    }
    let token = addr(doc.get("token")).ok_or("rule 3: token is not an address")?;
    let order = doc.get("order").and_then(Value::as_object).ok_or("rule 4: no order object")?;
    if addr(order.get("sellerKey")).as_deref() != Some(p.poster.as_str()) {
        return Err("rule 4: order.sellerKey is not the poster");
    }
    let terms = doc.get("terms").and_then(Value::as_object).ok_or("rule 4: no terms object")?;
    if terms.get("hash").and_then(hex32).as_deref() != Some(p.key.as_str()) {
        return Err("rule 4: terms.hash is not the key topic");
    }
    let md = terms.get("inline_md").and_then(Value::as_str).ok_or("rule 4: no terms.inline_md")?;
    if sha_hex(md.as_bytes()) != p.key {
        return Err("rule 4: sha256(terms.inline_md) differs from terms.hash");
    }
    let t = terms_block(md).map_err(|_| "rule 5: inline_md is not an eravon.terms/1 document")?;
    if t.get("v").and_then(Value::as_str) != Some("eravon.terms/1") {
        return Err("rule 5: terms v");
    }
    if int(t.get("chainId")) != Some(p.chain) {
        return Err("rule 5: terms chainId");
    }
    if addr(t.get("sellerKey")).as_deref() != Some(p.poster.as_str()) {
        return Err("rule 5: terms sellerKey");
    }
    let amount = t
        .get("amount")
        .and_then(Value::as_str)
        .filter(|a| num::is_dec(a) && *a != "0")
        .ok_or("rule 5: terms amount")?;
    if order.get("amount").and_then(Value::as_str) != Some(amount) {
        return Err("rule 5: order.amount differs from the terms");
    }
    if addr(t.get("token")).as_deref() != Some(token.as_str()) {
        return Err("rule 5: the terms name another token than the listing");
    }
    // The order object is the terms' numbers drawn out (eravon.link/1 §2.2); a listing whose
    // order disagrees with its terms binds to nothing, so the two must agree.
    for k in [
        "sellerPayout",
        "sellerFund",
        "deliveryWindow",
        "confirmWindow",
        "openWindow",
        "buyerMayOpen",
        "nonce",
        "expiry",
    ] {
        let (a, b) = (order.get(k), t.get(k));
        let same = match (a, b) {
            (Some(Value::String(x)), Some(Value::String(y))) => x.eq_ignore_ascii_case(y),
            (Some(x), Some(y)) => x == y,
            _ => false,
        };
        if !same {
            return Err("rule 5: the order object differs from the terms");
        }
    }
    let fund = addr(t.get("sellerFund")).ok_or("rule 5: terms sellerFund")?;
    let u32_of = |k: &str| int(t.get(k)).filter(|v| *v <= u32::MAX as u64).ok_or("rule 5: a window is not a u32");
    let (delivery_window, confirm_window, open_window) = (u32_of("deliveryWindow")?, u32_of("confirmWindow")?, u32_of("openWindow")?);
    let buyer_may_open = t.get("buyerMayOpen").and_then(Value::as_bool).ok_or("rule 5: buyerMayOpen")?;
    let expiry = int(t.get("expiry")).ok_or("rule 5: expiry")?;
    let ladder = t.get("ladder").and_then(Value::as_array).ok_or("rule 5: ladder")?;
    if !(2..=16).contains(&ladder.len()) {
        return Err("rule 5: the ladder has not 2 to 16 rungs");
    }
    let mut tiers = Vec::with_capacity(ladder.len());
    for r in ladder {
        let buyer_bps = int(r.get("buyerBps")).filter(|v| *v <= 10_000).ok_or("rule 5: a rung's buyerBps")?;
        let fee_bearer = int(r.get("feeBearer")).filter(|v| *v <= 2).ok_or("rule 5: a rung's feeBearer")?;
        let note = match r.get("note_md") {
            None => String::new(),
            Some(Value::String(s)) => s.clone(),
            Some(_) => return Err("rule 5: a rung's note_md"),
        };
        tiers.push(Tier { buyer_bps, fee_bearer, note });
    }
    let order_ladder = order.get("ladder").and_then(Value::as_array).ok_or("rule 5: order.ladder")?;
    let same_ladder = order_ladder.len() == tiers.len()
        && order_ladder
            .iter()
            .zip(&tiers)
            .all(|(o, t)| int(o.get("buyerBps")) == Some(t.buyer_bps) && int(o.get("feeBearer")) == Some(t.fee_bearer));
    if !same_ladder {
        return Err("rule 5: order.ladder differs from the terms");
    }
    let series = match t.get("series") {
        None => None,
        Some(s) => {
            let id = s.get("id").and_then(hex32).ok_or("rule 5: series.id")?;
            let stage = int(s.get("stage")).filter(|v| *v >= 1).ok_or("rule 5: series.stage")?;
            let stages = int(s.get("stages")).filter(|v| *v >= stage).ok_or("rule 5: series.stages")?;
            Some(Series { id, stage, stages })
        }
    };
    let (goods, goods_sha) = match (t.get("goods_md"), t.get("goodsHash")) {
        (Some(Value::String(g)), None) => (Some(g.clone()), sha_hex(g.as_bytes())),
        (None, Some(h)) => (None, hex32(h).ok_or("rule 5: goodsHash")?),
        _ => return Err("rule 5: not exactly one of goods_md and goodsHash"),
    };
    let (delivery, delivery_sha) = match (t.get("delivery_md"), t.get("deliveryHash")) {
        (Some(Value::String(d)), None) => (Some(d.clone()), sha_hex(d.as_bytes())),
        (None, Some(h)) => (None, hex32(h).ok_or("rule 5: deliveryHash")?),
        _ => return Err("rule 5: not exactly one of delivery_md and deliveryHash"),
    };
    let pointer = format!("galeed:guild:{}:{guild}", p.chain);
    let guild_ok = t.get("guilds").and_then(Value::as_array).is_some_and(|gs| {
        gs.iter()
            .any(|g| g.get("pointer").and_then(Value::as_str).is_some_and(|x| x.eq_ignore_ascii_case(&pointer)))
    });
    let (market, title, description, refs) = match &goods {
        Some(g) => {
            let (title, description, refs) = split_goods(g);
            (market_block(g), title, description, refs)
        }
        None => (Err(BlockFault::Missing), String::new(), String::new(), Refs::default()),
    };
    let text_ok = !goods
        .iter()
        .chain(delivery.iter())
        .map(String::as_str)
        .chain(tiers.iter().map(|t| t.note.as_str()))
        .any(|s| s.chars().any(unsafe_char));
    let hidden = goods.is_none() && series.is_none() && delivery.as_deref().is_some_and(crate::originals::private_note);
    Ok(Listing {
        hidden,
        chain: p.chain,
        block: p.block,
        log_index: p.log_index,
        tx: p.tx.clone(),
        seller: p.poster.clone(),
        terms_hash: p.key.clone(),
        hash: p.hash.clone(),
        time: p.time,
        token_ok: token == usdc,
        amount: amount.to_string(),
        expiry,
        delivery_window,
        confirm_window,
        open_window,
        buyer_may_open,
        fund,
        tiers,
        series,
        goods,
        goods_sha,
        delivery,
        delivery_sha,
        guild_ok,
        content_sha: content_digest(&t, p.chain),
        text_ok,
        market,
        title,
        description,
        refs,
    })
}

const REFS_FENCE: &str = "```eravon.goods-refs/1";

/// Eravon's reading of the picture block (eravon-goods `refs::read`): the last opening
/// fence, closed, nothing but blank lines after it, every inner line `page <url>` (once)
/// or `image <64 hex> <name>`. Anything else leaves the whole text as body and no refs.
pub fn read_refs(text: &str) -> (String, Refs) {
    let plain = || (text.to_string(), Refs::default());
    let lines: Vec<&str> = text.split('\n').collect();
    let Some(open) = lines.iter().rposition(|l| *l == REFS_FENCE) else {
        return plain();
    };
    let mut refs = Refs::default();
    let mut close = None;
    for (i, l) in lines.iter().enumerate().skip(open + 1) {
        if *l == "```" {
            close = Some(i);
            break;
        }
        if l.is_empty() {
            continue;
        }
        if let Some(rest) = l.strip_prefix("page ") {
            if refs.page.is_some() || rest.is_empty() || rest.chars().any(char::is_whitespace) {
                return plain();
            }
            refs.page = Some(rest.to_string());
        } else if let Some(rest) = l.strip_prefix("image ") {
            let Some((digest, name)) = rest.split_once(' ') else {
                return plain();
            };
            let digest_ok = digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
            if !digest_ok || name.trim().is_empty() {
                return plain();
            }
            refs.images.push(Image {
                sha256: digest.to_string(),
                name: name.to_string(),
            });
        } else {
            return plain();
        }
    }
    let Some(close) = close else {
        return plain();
    };
    if lines.iter().skip(close + 1).any(|l| !l.trim().is_empty()) {
        return plain();
    }
    (lines[..open].join("\n").trim_end().to_string(), refs)
}

/// The lines of the first market block after the title line: (opening, closing) indexes,
/// closing None when unclosed.
fn market_span(lines: &[&str]) -> Option<(usize, Option<usize>)> {
    let open = lines.iter().skip(1).position(|l| *l == consts::MARKET_FENCE)? + 1;
    let close = lines[open + 1..].iter().position(|l| *l == "```").map(|i| open + 1 + i);
    Some((open, close))
}

/// Title (the first line, trimmed), description (the rest without the market block and the
/// picture block, trimmed) and the picture references.
pub fn split_goods(goods: &str) -> (String, String, Refs) {
    let title = goods.split('\n').next().unwrap_or("").trim().to_string();
    let (body, refs) = read_refs(goods);
    let lines: Vec<&str> = body.split('\n').collect();
    let mut keep: Vec<&str> = Vec::new();
    let span = market_span(&lines).and_then(|(o, c)| c.map(|c| (o, c)));
    for (i, l) in lines.iter().enumerate().skip(1) {
        if span.is_some_and(|(o, c)| i >= o && i <= c) {
            continue;
        }
        keep.push(l);
    }
    (title, keep.join("\n").trim().to_string(), refs)
}

pub fn item_ok(s: &str) -> bool {
    (8..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Every line the market block may hold, as this version of the program knows them.
const BLOCK_KEYS: [&str; 32] = [
    "account",
    "category",
    "covers",
    "delivery",
    "duty",
    "duty-note",
    "elsewhere",
    "freight",
    "item",
    "limit",
    "option",
    "parcel",
    "part",
    "parts",
    "pic",
    "postage",
    "proof",
    "quote",
    "rate",
    "rate-until",
    "referrer",
    "ruling",
    "serves",
    "ship-from",
    "ship-to",
    "source",
    "source-price",
    "stage",
    "storage",
    "title",
    "volume",
    "weight",
];

/// Whether this version of the program reads everything the text's market block says. False when
/// a line is one it does not know or is written in a way it does not know: a newer version may.
/// A text with no block at all is read in full.
pub fn block_readable(goods: &str) -> bool {
    match market_block(goods) {
        Err(BlockFault::Missing) => true,
        Err(_) => false,
        Ok(_) => {
            let lines: Vec<&str> = goods.split('\n').collect();
            let Some((open, Some(close))) = market_span(&lines) else { return false };
            lines[open + 1..close]
                .iter()
                .filter_map(|l| l.split_once(' '))
                .all(|(k, _)| BLOCK_KEYS.contains(&k))
        }
    }
}

/// The market block of a goods text (spec §二).
pub fn market_block(goods: &str) -> Result<MarketBlock, BlockFault> {
    let lines: Vec<&str> = goods.split('\n').collect();
    let (open, close) = market_span(&lines).ok_or(BlockFault::Missing)?;
    let close = close.ok_or(BlockFault::Invalid)?;
    let mut seen = BTreeSet::new();
    let mut kv: Vec<(&str, &str)> = Vec::new();
    for l in &lines[open + 1..close] {
        if l.trim().is_empty() {
            continue;
        }
        let (k, v) = l.split_once(' ').ok_or(BlockFault::Invalid)?;
        // `source` may repeat: a quote for several links names each. So may `option`.
        if k.is_empty() || v.is_empty() || (k != "source" && k != "option" && !seen.insert(k)) {
            return Err(BlockFault::Invalid);
        }
        kv.push((k, v));
    }
    let get = |k: &str| {
        debug_assert!(BLOCK_KEYS.contains(&k), "{k} is not in BLOCK_KEYS");
        kv.iter().find(|(x, _)| *x == k).map(|(_, v)| *v)
    };
    let item = get("item").filter(|v| item_ok(v)).ok_or(BlockFault::Invalid)?;
    let (category, sub) = get("category").and_then(|v| v.split_once('/')).ok_or(BlockFault::Invalid)?;
    let ship_from = match get("ship-from") {
        Some(v) if !consts::place_ok(v) => return Err(BlockFault::Invalid),
        v => v.map(str::to_string),
    };
    let digital = match get("delivery") {
        None => false,
        Some("digital") => true,
        Some(_) => return Err(BlockFault::Invalid),
    };
    let address = |k: &str| -> Result<Option<String>, BlockFault> {
        match get(k) {
            None => Ok(None),
            Some(v) => parse_address(v).map(Some).ok_or(BlockFault::Invalid),
        }
    };
    let account = address("account")?;
    let referrer = address("referrer")?;
    let ruling = match get("ruling") {
        None => None,
        Some("digest") => Some("digest"),
        Some("ask") => Some("ask"),
        Some(_) => return Err(BlockFault::Invalid),
    };
    let limit = match get("limit") {
        None => None,
        Some(v) => {
            let ok = v.bytes().all(|b| b.is_ascii_digit()) && !v.starts_with('0');
            Some(v.parse::<u32>().ok().filter(|_| ok).ok_or(BlockFault::Invalid)? as u64)
        }
    };
    let quote = match get("quote") {
        None => None,
        Some(v) if (16..=32).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) => Some(v.to_string()),
        Some(_) => return Err(BlockFault::Invalid),
    };
    let covers = match get("covers") {
        None => None,
        Some(v) => {
            let l: Vec<u32> = v
                .split(' ')
                .map(|n| n.parse().ok().filter(|x: &u32| x.to_string() == n))
                .collect::<Option<_>>()
                .ok_or(BlockFault::Invalid)?;
            let ok = quote.is_some() && l.iter().all(|n| (1..=consts::SOURCES_MAX as u32).contains(n)) && l.windows(2).all(|w| w[0] < w[1]);
            if !ok {
                return Err(BlockFault::Invalid);
            }
            Some(l)
        }
    };
    // Links of printable ASCII to the platform named, at most 300 bytes each; more than one
    // only in a quote.
    let mut links = Vec::new();
    for (k, v) in &kv {
        if *k != "source" {
            continue;
        }
        let (platform, url) = v.split_once(' ').ok_or(BlockFault::Invalid)?;
        let ok = url.len() <= 300 && url.bytes().all(|b| b.is_ascii_graphic()) && consts::platform_of(url).is_some_and(|p| p.id == platform);
        if !ok {
            return Err(BlockFault::Invalid);
        }
        links.push(Link {
            platform: platform.to_string(),
            url: url.to_string(),
        });
    }
    if links.len() > consts::SOURCES_MAX || (links.len() > 1 && quote.is_none()) {
        return Err(BlockFault::Invalid);
    }
    let price = match get("source-price") {
        None => None,
        Some(v) if !links.is_empty() && yuan_ok(v) => Some(v.to_string()),
        Some(_) => return Err(BlockFault::Invalid),
    };
    // A quote sent abroad: the goods and freight at one price (`all`, the default), the goods
    // alone (`goods`), with the rate its freight will be charged at, or the freight of a parcel
    // once it is packed (`freight`), whose price is the freight itself.
    let ship = match get("ship-to") {
        None if ["stage", "freight", "weight", "rate", "rate-until", "volume", "storage", "parcel"]
            .iter()
            .any(|k| get(k).is_some()) =>
        {
            return Err(BlockFault::Invalid)
        }
        None => None,
        Some(to) => {
            if quote.is_none() || !consts::country_ok(to) {
                return Err(BlockFault::Invalid);
            }
            let stage = get("stage").unwrap_or("all");
            let freight = match get("freight") {
                None => None,
                Some(v) if yuan_ok(v) => Some(v.to_string()),
                Some(_) => return Err(BlockFault::Invalid),
            };
            let weight = match get("weight") {
                None => None,
                Some(v) => {
                    let ok = v.bytes().all(|b| b.is_ascii_digit()) && !v.starts_with('0') && v.len() <= 7;
                    Some(v.parse::<u32>().ok().filter(|_| ok).ok_or(BlockFault::Invalid)?)
                }
            };
            let duty_paid = match get("duty") {
                None => false,
                Some("paid") => true,
                Some(_) => return Err(BlockFault::Invalid),
            };
            let rate = match (get("rate"), get("rate-until"), get("volume")) {
                (None, None, None) => None,
                (Some(r), Some(until), volume) => {
                    let mut r = Rate::read(r).ok_or(BlockFault::Invalid)?;
                    r.until = Some(until.to_string());
                    r.volume = match volume {
                        None => None,
                        Some(v) => Some(v.parse::<u32>().ok().filter(|n| n.to_string() == v).ok_or(BlockFault::Invalid)?),
                    };
                    Some(r).filter(Rate::ok).ok_or(BlockFault::Invalid).map(Some)?
                }
                _ => return Err(BlockFault::Invalid),
            };
            let storage = match get("storage") {
                None => None,
                Some(v) => Some(
                    v.parse::<u32>()
                        .ok()
                        .filter(|n| n.to_string() == v && (consts::STORAGE_MIN..=consts::STORAGE_MAX).contains(n))
                        .ok_or(BlockFault::Invalid)?,
                ),
            };
            let parcel = match get("parcel") {
                None => None,
                Some(v) if v.len() == 20 && v.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) => Some(v.to_string()),
                Some(_) => return Err(BlockFault::Invalid),
            };
            let terms = rate.is_some() && storage.is_some();
            let bare = rate.is_none() && storage.is_none();
            let fits = match stage {
                "all" => !links.is_empty() && freight.is_some() && bare && parcel.is_none(),
                "goods" => !links.is_empty() && freight.is_none() && weight.is_none() && !duty_paid && terms && parcel.is_none(),
                "freight" => links.is_empty() && freight.is_none() && weight.is_some() && bare && parcel.is_some(),
                _ => false,
            };
            if !fits {
                return Err(BlockFault::Invalid);
            }
            Some(Ship {
                to: to.to_string(),
                stage: stage.to_string(),
                freight,
                weight,
                duty_paid,
                duty_note: duty_note(&get)?,
                rate,
                storage,
                parcel,
            })
        }
    };
    // Goods bought for the buyer, at home or sent abroad, name no origin of their own.
    if ship_from.is_some() && (!links.is_empty() || ship.is_some()) {
        return Err(BlockFault::Invalid);
    }
    // A digital delivery is sent from nowhere, bought on no platform, and sent to no country.
    if digital && (ship_from.is_some() || !links.is_empty() || ship.is_some()) {
        return Err(BlockFault::Invalid);
    }
    // Proofs come with goods bought elsewhere, or with the parcel a freight quote sends.
    let freight_only = ship.as_ref().is_some_and(|s| s.stage == "freight");
    let proofs = match get("proof") {
        None => Vec::new(),
        Some(v) => {
            let named: Vec<&str> = v.split(' ').collect();
            let distinct: BTreeSet<&str> = named.iter().copied().collect();
            if (links.is_empty() && !freight_only) || distinct.len() != named.len() || named.iter().any(|k| !consts::PROOFS.contains(k)) {
                return Err(BlockFault::Invalid);
            }
            consts::PROOFS.iter().filter(|k| distinct.contains(*k)).map(|k| k.to_string()).collect()
        }
    };
    let freight = freight_of(&get)?;
    if freight.is_some() && (digital || ship.is_some()) {
        return Err(BlockFault::Invalid);
    }
    let options: Vec<&str> = kv.iter().filter(|(k, _)| *k == "option").map(|(_, v)| *v).collect();
    let part = part_of(&get, &options, first_line(goods), freight.as_ref())?;
    if part.is_some() && quote.is_some() {
        return Err(BlockFault::Invalid);
    }
    // An item in phases names itself: each posting's first line is `<title> · <phase>`.
    let name = match get("title") {
        Some(t) if part.is_none() => {
            let fits = t == t.trim() && !t.is_empty() && t.chars().count() <= 60 && quote.is_none();
            let phase = first_line(goods).strip_prefix(t).and_then(|r| r.strip_prefix(NAME_SEP));
            if !fits || !phase.is_some_and(|p| !p.trim().is_empty()) {
                return Err(BlockFault::Invalid);
            }
            Some(t.to_string())
        }
        _ => None,
    };
    if !consts::category_ok(category, sub) {
        return Err(BlockFault::Category);
    }
    Ok(MarketBlock {
        item: item.to_string(),
        category: category.to_string(),
        sub: sub.to_string(),
        ship_from,
        digital,
        account,
        referrer,
        limit,
        source: {
            let mut it = links.into_iter();
            it.next().map(|first| Source {
                platform: first.platform,
                url: first.url,
                price,
                more: it.collect(),
            })
        },
        proofs,
        quote,
        covers,
        ship,
        part,
        name,
        freight,
        ruling,
    })
}

/// Between an item's name and the phase one posting is for.
const NAME_SEP: &str = " · ";

impl MarketBlock {
    /// Whether its price goes to a place outside the country it is sent from: then it has import
    /// taxes to speak of.
    pub fn goes_abroad(&self) -> bool {
        let land = |c: &str| c.split('-').next().unwrap_or_default().to_string();
        let home = self.ship_from.as_deref().map(land);
        self.freight
            .as_ref()
            .is_some_and(|f| f.serves.iter().any(|c| c == "*" || home.as_ref() != Some(&land(c))))
    }
    /// Who pays the import taxes of a price a shop sends abroad, and its note on them.
    pub fn taxes_json(&self) -> serde_json::Value {
        match self.freight.as_ref().filter(|f| f.duty.is_some() && self.goes_abroad()) {
            Some(f) => serde_json::json!({"duty": f.duty, "note": f.duty_note}),
            None => serde_json::Value::Null,
        }
    }
    /// The item's own title, given the posting's first line.
    pub fn item_title<'a>(&'a self, first: &'a str) -> &'a str {
        self.part.as_ref().map(|p| p.title.as_str()).or(self.name.as_deref()).unwrap_or(first)
    }
    /// What one phase is called: the first line without the item's name.
    pub fn phase_title<'a>(&self, first: &'a str) -> &'a str {
        self.name
            .as_deref()
            .and_then(|n| first.strip_prefix(n)?.strip_prefix(NAME_SEP))
            .unwrap_or(first)
    }
}

fn first_line(goods: &str) -> &str {
    goods.split('\n').next().unwrap_or_default().trim()
}

/// The lines that say where a price sends to (spec §二).
fn freight_of<'a>(get: &impl Fn(&str) -> Option<&'a str>) -> Result<Option<Freight>, BlockFault> {
    let Some(serves) = get("serves") else {
        let duty = (get("duty").is_some() || get("duty-note").is_some()) && get("ship-to").is_none();
        return if get("postage").is_some() || get("elsewhere").is_some() || duty {
            Err(BlockFault::Invalid)
        } else {
            Ok(None)
        };
    };
    let list: Vec<String> = serves.split(' ').map(str::to_string).collect();
    let distinct: BTreeSet<&String> = list.iter().collect();
    if distinct.len() != list.len() || list.iter().any(|c| c != "*" && !consts::place_ok(c)) {
        return Err(BlockFault::Invalid);
    }
    let postage = get("postage").unwrap_or("0");
    let ask = match get("elsewhere") {
        None => false,
        Some("ask") => true,
        Some(_) => return Err(BlockFault::Invalid),
    };
    if !yuan_ok(postage) || get("duty").is_some_and(|v| !["paid", "buyer"].contains(&v)) {
        return Err(BlockFault::Invalid);
    }
    Ok(Some(Freight {
        serves: list,
        postage: postage.to_string(),
        ask,
        duty: get("duty").map(str::to_string),
        duty_note: duty_note(get)?,
    }))
}

/// Characters of a seller's note on import taxes.
pub const DUTY_NOTE_MAX: usize = 200;

pub fn duty_note_ok(v: &str) -> bool {
    !v.is_empty() && v == v.trim() && v.chars().count() <= DUTY_NOTE_MAX && !v.chars().any(|c| c.is_control() || unsafe_char(c))
}

/// `duty-note`: only beside `duty paid`. A posting older than the line has none.
fn duty_note<'a>(get: &impl Fn(&str) -> Option<&'a str>) -> Result<Option<String>, BlockFault> {
    match get("duty-note") {
        None => Ok(None),
        Some(v) if get("duty") == Some("paid") && duty_note_ok(v) => Ok(Some(v.to_string())),
        Some(_) => Err(BlockFault::Invalid),
    }
}

/// Characters of an option's name and of one of its values; how many values one has.
pub const OPTION_NAME_MAX: usize = 12;
pub const OPTION_VALUE_MAX: usize = 24;
pub const OPTION_VALUES_MAX: usize = 20;
/// Combinations one item is sold in, freight tiers counted.
pub const PARTS_MAX: usize = 64;

/// What a first line adds to the item's title for one combination: its values, and the
/// freight in the price. Only these exact words, in either language, so the title line can
/// hold nothing a review of the item has not seen.
pub fn part_title(title: &str, values: &[&str], postage: Option<&str>, en: bool) -> String {
    let mut t = title.to_string();
    if !values.is_empty() {
        t.push_str(&format!(" · {}", values.join(" / ")));
    }
    if let Some(p) = postage.filter(|p| *p != "0") {
        t.push_str(&if en {
            format!(" · incl. freight {p} USDC")
        } else {
            format!(" · 含运费 {p} USDC")
        });
    }
    t
}

fn part_of<'a>(get: &impl Fn(&str) -> Option<&'a str>, options: &[&str], first: &str, freight: Option<&Freight>) -> Result<Option<Part>, BlockFault> {
    let Some(id) = get("part") else {
        return if !options.is_empty() || ["parts", "pic"].iter().any(|k| get(k).is_some()) {
            Err(BlockFault::Invalid)
        } else {
            Ok(None)
        };
    };
    let words = |v: &str, max: usize| !v.is_empty() && v == v.trim() && v.chars().count() <= max && !v.contains(['|', '=']);
    let title = get("title").filter(|t| *t == t.trim() && t.chars().count() <= 60).ok_or(BlockFault::Invalid)?;
    let mut opts: Vec<(String, Vec<String>)> = Vec::new();
    for o in options {
        let (name, values) = o.split_once('=').ok_or(BlockFault::Invalid)?;
        let values: Vec<String> = values.split('|').map(str::to_string).collect();
        let distinct: BTreeSet<&String> = values.iter().collect();
        let fine = words(name, OPTION_NAME_MAX)
            && values.len() <= OPTION_VALUES_MAX
            && distinct.len() == values.len()
            && values.iter().all(|v| words(v, OPTION_VALUE_MAX));
        if !fine || opts.iter().any(|(n, _)| n == name) {
            return Err(BlockFault::Invalid);
        }
        opts.push((name.to_string(), values));
    }
    if opts.len() > 2 {
        return Err(BlockFault::Invalid);
    }
    let read = |id: &str| -> Option<(Vec<usize>, u32)> {
        let (picks, tier) = id.split_once('-')?;
        let whole = |v: &str| v.parse::<usize>().ok().filter(|n| n.to_string() == v);
        let tier = whole(tier).filter(|t| (1..=3).contains(t))? as u32;
        if opts.is_empty() {
            return (picks == "0").then_some((Vec::new(), tier));
        }
        let picks: Vec<usize> = picks.split('.').map(whole).collect::<Option<_>>()?;
        (picks.len() == opts.len() && picks.iter().zip(&opts).all(|(p, (_, v))| (1..=v.len()).contains(p))).then_some((picks, tier))
    };
    let (picks, tier) = read(id).ok_or(BlockFault::Invalid)?;
    let all: Vec<String> = get("parts").ok_or(BlockFault::Invalid)?.split(' ').map(str::to_string).collect();
    let distinct: BTreeSet<&String> = all.iter().collect();
    if distinct.len() != all.len() || all.len() > PARTS_MAX || !all.iter().any(|p| p == id) || all.iter().any(|p| read(p).is_none()) {
        return Err(BlockFault::Invalid);
    }
    let pic = match get("pic") {
        None => None,
        Some(v) => Some(
            v.parse::<usize>()
                .ok()
                .filter(|n| n.to_string() == v && (1..=20).contains(n))
                .ok_or(BlockFault::Invalid)?,
        ),
    };
    let part = Part {
        title: title.to_string(),
        options: opts,
        id: id.to_string(),
        picks,
        tier,
        all,
        pic,
    };
    let (values, postage) = (part.values(), freight.map(|f| f.postage.as_str()));
    if ![false, true].iter().any(|en| part_title(title, &values, postage, *en) == first) {
        return Err(BlockFault::Invalid);
    }
    Ok(Some(part))
}

/// An amount with at most two decimals, written without padding: yuan, or USDC in a rate.
pub(crate) fn money_ok(v: &str) -> bool {
    yuan_ok(v)
}

/// Yuan with at most two decimals, written without padding.
fn yuan_ok(v: &str) -> bool {
    let (whole, frac) = v.split_once('.').unwrap_or((v, ""));
    (1..=9).contains(&whole.len())
        && whole.bytes().all(|b| b.is_ascii_digit())
        && (whole == "0" || !whole.starts_with('0'))
        && frac.len() <= 2
        && frac.bytes().all(|b| b.is_ascii_digit())
        && (v.contains('.') == !frac.is_empty())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    /// An item in phases carries its own name; each posting's first line is that name and its phase's.
    #[test]
    fn phases_name_the_item() {
        let goods = |first: &str, title: &str| format!("{first}\n\n```akhuzan.market/1\nitem design-01\ncategory services/design\n{title}```");
        let one = goods("样品设计 · 初稿", "title 样品设计\n");
        let b = market_block(&one).unwrap();
        assert_eq!((b.item_title("样品设计 · 初稿"), b.phase_title("样品设计 · 初稿")), ("样品设计", "初稿"));
        let old = market_block(&goods("初稿", "")).unwrap();
        assert_eq!((old.item_title("初稿"), old.phase_title("初稿")), ("初稿", "初稿"));
        for first in ["样品设计", "样品设计 · ", "别的 · 初稿"] {
            assert!(market_block(&goods(first, "title 样品设计\n")).is_err(), "{first}");
        }
    }

    /// An item in variants and freight tiers: each posting is one combination, its first line
    /// is the item's title with that combination's words and nothing else, and one review
    /// covers them all whatever the price.
    #[test]
    fn variants_and_freight() {
        let goods = |first: &str, body: &str| {
            format!("{first}\n\n帆布鞋,尺码偏大半码。\n\n```akhuzan.market/1\nitem canvas-shoe\ncategory apparel/shoes\nship-from CN-GD\n{body}\n```")
        };
        let shape = "title 帆布鞋\noption 颜色=黑色|白色\noption 尺码=41|42\nparts 1.1-1 1.2-1 2.1-1 1.1-2";
        let one = goods(
            "帆布鞋 · 白色 / 41",
            &format!("{shape}\npart 2.1-1\npic 2\nserves CN HK\nelsewhere ask\nlimit 5"),
        );
        let b = market_block(&one).unwrap();
        let p = b.part.clone().unwrap();
        assert_eq!(
            (p.title.as_str(), p.values(), p.option(), p.tier, p.pic, p.all.len()),
            ("帆布鞋", vec!["白色", "41"], "2.1", 1, Some(2), 4)
        );
        assert_eq!(
            b.freight,
            Some(Freight {
                serves: vec!["CN".into(), "HK".into()],
                postage: "0".into(),
                ask: true,
                duty: None,
                duty_note: None
            })
        );
        let two = goods(
            "帆布鞋 · 黑色 / 41 · 含运费 6 USDC",
            &format!("{shape}\npart 1.1-2\nserves JP *\npostage 6\nduty paid\nduty-note 按成交价申报，含消费税"),
        );
        let f = market_block(&two).unwrap().freight.unwrap();
        assert_eq!(
            (f.postage.as_str(), f.duty.as_deref(), f.duty_note.as_deref()),
            ("6", Some("paid"), Some("按成交价申报，含消费税"))
        );
        // A posting older than the note has none, and still reads.
        let old = market_block(&goods("帆布鞋", "serves CN JP\nduty paid")).unwrap().freight.unwrap();
        assert_eq!((old.duty.as_deref(), old.duty_note), (Some("paid"), None));
        let long = format!("serves CN JP\nduty paid\nduty-note {}", "税".repeat(201));
        assert_eq!(market_block(&goods("帆布鞋", &long)), Err(BlockFault::Invalid));
        assert!(market_block(&goods(
            "帆布鞋 · 黑色 / 41 · incl. freight 6 USDC",
            &format!("{shape}\npart 1.1-2\nserves JP *\npostage 6")
        ))
        .is_ok());
        // One item without options, in two freight tiers.
        let plain = "title 帆布鞋\nparts 0-1 0-2";
        assert!(market_block(&goods("帆布鞋", &format!("{plain}\npart 0-1\nserves CN"))).is_ok());
        for (first, body) in [
            ("帆布鞋 · 白色 / 41 · 送香烟", format!("{shape}\npart 2.1-1")),
            ("帆布鞋", format!("{shape}\npart 2.1-1")),
            ("帆布鞋 · 白色 / 42", format!("{shape}\npart 2.2-1")),
            ("帆布鞋 · 白色 / 41", format!("{shape}\npart 2.3-1")),
            ("帆布鞋 · 白色 / 41", format!("{shape}\npart 2.1-4")),
            ("帆布鞋 · 白色 / 41", format!("{shape}\npart 2.1-1\nquote 0123456789abcdef")),
            ("帆布鞋 · 白色 / 41", "title 帆布鞋\noption 颜色=黑色|白色".to_string()),
            ("帆布鞋 · 白色", "title 帆布鞋\noption 颜色=黑色|黑色\npart 1-1\nparts 1-1".to_string()),
            ("帆布鞋", "serves CN CN".to_string()),
            ("帆布鞋", "serves cn".to_string()),
            ("帆布鞋", "postage 6".to_string()),
            ("帆布鞋", "serves CN\npostage 6.001".to_string()),
            ("帆布鞋", "serves CN\nelsewhere yes".to_string()),
            ("帆布鞋", "serves CN VE\nduty yes".to_string()),
            ("帆布鞋", "duty buyer".to_string()),
            ("帆布鞋", "duty-note 含税".to_string()),
            ("帆布鞋", "serves CN JP\nduty buyer\nduty-note 含税".to_string()),
            ("帆布鞋", "serves CN JP\nduty paid\nduty-note 含税 ".to_string()),
            ("帆布鞋", "serves CN JP\nduty paid\nduty-note 含\u{202E}税".to_string()),
            ("帆布鞋", "serves CN IR".to_string()),
        ] {
            assert_eq!(market_block(&goods(first, &body)), Err(BlockFault::Invalid), "{first} {body}");
        }
        let digest = |g: &str, amount: &str| {
            let t = json!({"goods_md": g, "amount": amount, "chainId": 1, "deliveryWindow": 5});
            content_digest(t.as_object().unwrap(), 1)
        };
        let other = two.replace("\nduty paid\nduty-note 按成交价申报，含消费税", "\nduty buyer");
        assert_eq!(digest(&one, "268"), digest(&other, "300"), "another combination at another price");
        assert_ne!(digest(&two, "1"), digest(&two.replace("含消费税", "免税"), "1"), "other words on taxes");
        assert_ne!(digest(&one, "1"), digest(&one.replace("41|42", "41|42|43"), "1"), "a new variant");
        assert_ne!(digest(&one, "1"), digest(&one.replace("偏大", "偏小"), "1"), "other words");
    }

    /// The two readers of a goods text (this one and web/verify.js) agree on white space:
    /// U+FEFF is not white space, U+0085 is.
    #[test]
    fn white_space_is_unicode_white_space() {
        let sha = "ab".repeat(32);
        let with = |tail: &str| format!("标题\n\n正文\n\n```eravon.goods-refs/1\nimage {sha} a.jpg\n```\n{tail}");
        let (_, desc, refs) = split_goods(&with("\u{feff}"));
        assert!(refs.images.is_empty() && desc.ends_with('\u{feff}'));
        let (_, desc, refs) = split_goods(&with("\u{85} \n"));
        assert_eq!((desc.as_str(), refs.images.len()), ("正文", 1));
    }

    #[test]
    fn content_digest_covers_what_a_seller_writes() {
        let t = |v: Value| v.as_object().unwrap().clone();
        let base = json!({"amount": "1", "chainId": 1, "token": "0xaa", "nonce": 1, "expiry": 9, "deliveryWindow": 5,
            "guilds": [{"pointer": "galeed:guild:1:0xabc", "quoteHash": "0x01"}], "ladder": [{"buyerBps": 0, "note_md": "a"}]});
        let d = content_digest(&t(base.clone()), 1);
        // Another chain, token, nonce and expiry: the same content.
        let mut other = base.clone();
        other["chainId"] = json!(10);
        other["token"] = json!("0xbb");
        other["nonce"] = json!(7);
        other["expiry"] = json!(99);
        other["guilds"][0]["pointer"] = json!("galeed:guild:10:0xabc");
        other["guilds"][0]["quoteHash"] = json!("0x02");
        // And another price: a review is about the goods.
        other["amount"] = json!("2");
        assert_eq!(content_digest(&t(other), 10), d);
        // Anything else is new content.
        for (k, v) in [("deliveryWindow", json!(6)), ("sellerPayout", json!("0x01")), ("buyerMayOpen", json!(false))] {
            let mut c = base.clone();
            c[k] = v;
            assert_ne!(content_digest(&t(c), 1), d, "{k}");
        }
        let mut c = base.clone();
        c["ladder"][0]["note_md"] = json!("b");
        assert_ne!(content_digest(&t(c), 1), d);
        let mut c = base.clone();
        c["guilds"][0]["pointer"] = json!("galeed:guild:1:0xdef");
        assert_ne!(content_digest(&t(c), 1), d);
    }

    const H1: &str = "cee92b3792354def8ff020d77c7496d9615c3193bd7f9e12a5d508ddc01e5173";

    fn block(body: &str) -> String {
        format!("标题\n\n正文\n\n```akhuzan.market/1\n{body}\n```")
    }

    #[test]
    fn market_block_reads() {
        let b = market_block(&block(
            "item k3f9x2ab\ncategory electronics/audio\nship-from CN-SH\n\naccount 0x1111111111111111111111111111111111111111\nlimit 20\nfuture x y",
        ))
        .unwrap();
        assert_eq!(b.item, "k3f9x2ab");
        assert_eq!((b.category.as_str(), b.sub.as_str()), ("electronics", "audio"));
        assert_eq!(b.ship_from.as_deref(), Some("CN-SH"));
        assert_eq!(b.account.as_deref(), Some("0x1111111111111111111111111111111111111111"));
        assert_eq!(b.limit, Some(20));
        assert_eq!(b.referrer, None);
    }

    #[test]
    fn market_block_faults() {
        assert_eq!(market_block("标题\n正文"), Err(BlockFault::Missing));
        // The title line is never a block.
        assert_eq!(
            market_block("```akhuzan.market/1\nitem abcdefgh\ncategory books/book\n```"),
            Err(BlockFault::Missing)
        );
        assert_eq!(
            market_block("t\n```akhuzan.market/1\nitem abcdefgh\ncategory books/book"),
            Err(BlockFault::Invalid)
        );
        for body in [
            "item abcdefgh\ncategory books/book\nitem abcdefgi",
            "item abcdefgh\ncategory books/book\nfuture a\nfuture b",
            "item abcdefg\ncategory books/book",
            "item ABCDEFGH\ncategory books/book",
            "category books/book",
            "item abcdefgh",
            "item abcdefgh\ncategory books",
            "item abcdefgh\ncategory books/book\nlimit 0",
            "item abcdefgh\ncategory books/book\nlimit 012",
            "item abcdefgh\ncategory books/book\nlimit -1",
            "item abcdefgh\ncategory books/book\naccount 0x123",
            "item abcdefgh\ncategory books/book\nitem",
            "item abcdefgh\ncategory books/book\nnovalue",
        ] {
            assert_eq!(market_block(&block(body)), Err(BlockFault::Invalid), "{body}");
        }
        // Source, its price, the proofs promised and a quote's request.
        let b = market_block(&block(
            "item abcdefgh\ncategory electronics/audio\nsource jd https://item.jd.com/100012043978.html\nsource-price 1899\nproof serial waybill invoice\nquote 0123456789abcdef",
        ))
        .unwrap();
        assert!(b.physical() && b.ship_from.is_none());
        // Which lines of the request a quote answers.
        let covers = |v: &str, q: &str| {
            market_block(&block(&format!(
                "item abcdefgh\ncategory electronics/audio\nproof waybill\nsource jd https://item.jd.com/1.html\n{q}covers {v}"
            )))
        };
        assert_eq!(covers("1 3", "quote 0123456789abcdef\n").unwrap().covers, Some(vec![1, 3]));
        for (v, q) in [
            ("0", "quote 0123456789abcdef\n"),
            ("2 1", "quote 0123456789abcdef\n"),
            ("11", "quote 0123456789abcdef\n"),
            ("1", ""),
        ] {
            assert_eq!(covers(v, q), Err(BlockFault::Invalid), "{v}");
        }
        // Bought for the buyer or sent abroad: no origin line.
        for body in [
            "item abcdefgh\ncategory electronics/audio\nship-from CN-ZJ\nsource jd https://item.jd.com/1.html\nproof waybill",
            "item abcdefgh\ncategory services/shipping\nship-from CN-ZJ\nproof waybill\nquote 0123456789abcdef\nship-to US\nstage freight\nfreight 260",
        ] {
            assert_eq!(market_block(&block(body)), Err(BlockFault::Invalid), "{body}");
        }
        // Digital only when the block says so; an origin is a country or a province, or left out.
        assert!(market_block(&block("item abcdefgh\ncategory services/dev")).unwrap().physical());
        assert!(!market_block(&block("item abcdefgh\ncategory services/dev\ndelivery digital"))
            .unwrap()
            .physical());
        for from in ["CN-SH", "CN", "JP", "HK"] {
            let b = market_block(&block(&format!("item abcdefgh\ncategory books/book\nship-from {from}"))).unwrap();
            assert!(b.physical() && b.ship_from.as_deref() == Some(from));
        }
        for body in [
            "item abcdefgh\ncategory books/book\nship-from 上海",
            "item abcdefgh\ncategory books/book\nship-from CN-XX",
            "item abcdefgh\ncategory books/book\nship-from jp",
            "item abcdefgh\ncategory books/book\nship-from JPN",
            "item abcdefgh\ncategory books/book\ndelivery physical",
            "item abcdefgh\ncategory books/book\ndelivery digital\nship-from CN-SH",
            "item abcdefgh\ncategory books/book\ndelivery digital\nsource jd https://item.jd.com/1.html\nproof waybill",
        ] {
            assert_eq!(market_block(&block(body)), Err(BlockFault::Invalid), "{body}");
        }
        let src = b.source.clone().unwrap();
        assert_eq!(
            (src.platform.as_str(), src.url.as_str(), src.price.as_deref()),
            ("jd", "https://item.jd.com/100012043978.html", Some("1899"))
        );
        assert_eq!(
            (b.proofs.join(" "), b.quote.as_deref(), b.assurance()),
            ("waybill invoice serial".to_string(), Some("0123456789abcdef"), "verifiable")
        );
        let tier = |x: &str| market_block(&block(&format!("item abcdefgh\ncategory books/book{x}"))).map(|b| b.assurance());
        assert_eq!(tier(""), Ok("own"));
        assert_eq!(tier("\nsource xianyu https://www.goofish.com/item?id=1\nproof waybill record"), Ok("recorded"));
        assert_eq!(tier("\nsource other https://shop.example.cn/p/1\nproof waybill"), Ok("sourced"));
        assert_eq!(tier("\nsource other https://shop.example.cn/p/1\nsource-price 0.5"), Ok("sourced"));
        for bad in [
            "source jd https://item.taobao.com/item.htm?id=1",
            "source other https://item.jd.com/1.html",
            "source nowhere https://shop.example.cn/p/1",
            "source jd item.jd.com/1.html",
            "source jd https://item.jd.com/1.html extra",
            "source jd https://item.jd.com/商品",
            "source-price 10",
            "proof waybill",
            "source jd https://item.jd.com/1.html\nsource-price 01",
            "source jd https://item.jd.com/1.html\nsource-price 1.234",
            "source jd https://item.jd.com/1.html\nsource-price 1.",
            "source jd https://item.jd.com/1.html\nsource-price -1",
            "source jd https://item.jd.com/1.html\nproof waybill waybill",
            "source jd https://item.jd.com/1.html\nproof receipt",
            "quote short",
            "quote 0123456789ABCDEF",
        ] {
            assert_eq!(
                market_block(&block(&format!("item abcdefgh\ncategory books/book\n{bad}"))),
                Err(BlockFault::Invalid),
                "{bad}"
            );
        }
        // Quotes sent abroad: several links, and what the quote covers.
        let q = "item abcdefgh\ncategory electronics/audio\nquote 0123456789abcdef";
        let one = |x: &str| market_block(&block(&format!("{q}\n{x}")));
        let b = one("source jd https://item.jd.com/1.html\nsource weidian https://weidian.com/item.html?itemID=2\nsource-price 300.5\nship-to US\nstage goods\nrate express 500 17 500 6.5\nrate-until 2027-03-31\nvolume 6000\nstorage 30\nproof waybill").unwrap();
        let src = b.source.clone().unwrap();
        assert_eq!(
            (src.platform.as_str(), src.price.as_deref(), src.more.len(), src.more[0].platform.as_str()),
            ("jd", Some("300.5"), 1, "weidian")
        );
        assert_eq!(
            b.ship_json(),
            json!({"to": "US", "stage": "goods", "freight": null, "weight": null, "dutyPaid": false, "dutyNote": null,
                   "rate": {"channel": "express", "first": 500, "firstPrice": "17", "step": 500, "stepPrice": "6.5", "volume": 6000, "until": "2027-03-31"},
                   "storage": 30, "parcel": null})
        );
        let r = b.ship.as_ref().and_then(|s| s.rate.clone()).unwrap();
        assert_eq!([1, 500, 501, 1000, 2400].map(|g| r.cost(g)), [1700, 1700, 2350, 2350, 4300]);
        assert_eq!(
            b.source_json()["more"],
            json!([{"platform": "weidian", "url": "https://weidian.com/item.html?itemID=2"}])
        );
        let b = one("ship-to DE\nstage freight\nweight 2400\nduty paid\nduty-note 含 VAT\nparcel 0123456789abcdef0123\nproof waybill").unwrap();
        assert_eq!(
            (b.source.is_none(), b.proofs.clone(), b.assurance()),
            (true, vec!["waybill".to_string()], "own")
        );
        assert_eq!(
            b.ship_json(),
            json!({"to": "DE", "stage": "freight", "freight": null, "weight": 2400, "dutyPaid": true, "dutyNote": "含 VAT", "rate": null, "storage": null, "parcel": "0123456789abcdef0123"})
        );
        let b = one("source xianyu https://www.goofish.com/item?id=1\nship-to GB\nfreight 180.25").unwrap();
        assert_eq!(b.ship.as_ref().map(|s| (s.stage.as_str(), s.freight.as_deref())), Some(("all", Some("180.25"))));
        assert_eq!(market_block(&block(&format!("{q}\nsource jd https://item.jd.com/1.html"))).unwrap().ship, None);
        let many = (0..11)
            .map(|i| format!("source jd https://item.jd.com/{i}.html"))
            .collect::<Vec<_>>()
            .join("\n");
        for bad in [
            "source jd https://item.jd.com/1.html\nship-to US",
            "source jd https://item.jd.com/1.html\nship-to CN\nfreight 1",
            "source jd https://item.jd.com/1.html\nship-to us\nfreight 1",
            "source jd https://item.jd.com/1.html\nship-to USA\nfreight 1",
            "source jd https://item.jd.com/1.html\nship-to US\nstage goods\nrate express 500 17 500 6.5\nrate-until 2027-03-31\nstorage 30\nfreight 1",
            "source jd https://item.jd.com/1.html\nship-to US\nstage goods\nrate express 500 17 500 6.5\nrate-until 2027-03-31\nstorage 30\nweight 100",
            "source jd https://item.jd.com/1.html\nship-to US\nstage goods\nrate express 500 17 500 6.5\nrate-until 2027-03-31\nstorage 30\nduty paid",
            "source jd https://item.jd.com/1.html\nship-to US\nstage goods\nrate express 500 17 500 6.5\nrate-until 2027-03-31\nstorage 30\nparcel 0123456789abcdef0123",
            "source jd https://item.jd.com/1.html\nship-to US\nstage goods\nstorage 30",
            "source jd https://item.jd.com/1.html\nship-to US\nstage goods\nrate express 500 17 500 6.5\nstorage 30",
            "source jd https://item.jd.com/1.html\nship-to US\nstage goods\nrate express 500 17 500 6.5\nrate-until 2027-03-31",
            "source jd https://item.jd.com/1.html\nship-to US\nstage goods\nrate express 500 17 500 6.5\nrate-until 2027-03-31\nstorage 6",
            "source jd https://item.jd.com/1.html\nship-to US\nstage goods\nrate express 500 17 500 6.5\nrate-until 2027-03-31\nstorage 030",
            "source jd https://item.jd.com/1.html\nship-to US\nstage goods\nrate express 500 17 500 6.5\nrate-until 2027-02-30\nstorage 30",
            "source jd https://item.jd.com/1.html\nship-to US\nstage goods\nrate air 500 17 500 6.5\nrate-until 2027-03-31\nstorage 30",
            "source jd https://item.jd.com/1.html\nship-to US\nstage goods\nrate express 500 17 500 6.555\nrate-until 2027-03-31\nstorage 30",
            "source jd https://item.jd.com/1.html\nship-to US\nstage goods\nrate express 500 17 500\nrate-until 2027-03-31\nstorage 30",
            "source jd https://item.jd.com/1.html\nship-to US\nstage goods\nrate express 500 17 0 6.5\nrate-until 2027-03-31\nstorage 30",
            "source jd https://item.jd.com/1.html\nship-to US\nstage goods\nrate express 500 17 500 6.5\nrate-until 2027-03-31\nstorage 30\nvolume 10",
            "source jd https://item.jd.com/1.html\nship-to US\nfreight 1\nrate express 500 17 500 6.5\nrate-until 2027-03-31\nstorage 30",
            "source jd https://item.jd.com/1.html\nship-to US\nstage freight\nweight 100\nparcel 0123456789abcdef0123",
            "ship-to US\nstage freight\nweight 100",
            "ship-to US\nstage freight\nparcel 0123456789abcdef0123",
            "ship-to US\nstage freight\nweight 100\nfreight 1\nparcel 0123456789abcdef0123",
            "ship-to US\nstage ship\nweight 100\nparcel 0123456789abcdef0123",
            "ship-to US\nstage freight\nweight 0\nparcel 0123456789abcdef0123",
            "ship-to US\nstage freight\nweight 12345678\nparcel 0123456789abcdef0123",
            "ship-to US\nstage freight\nweight 100\nduty yes\nparcel 0123456789abcdef0123",
            "ship-to US\nstage freight\nweight 100\nparcel 0123456789abcdef0123g",
            "ship-to US\nstage freight\nweight 100\nparcel 0123",
            "source jd https://item.jd.com/1.html\nstorage 30",
            "source jd https://item.jd.com/1.html\nstage goods",
            "freight 1",
            &many,
        ] {
            assert_eq!(one(bad), Err(BlockFault::Invalid), "{bad}");
        }
        // Several links, and abroad, only in a quote.
        for bad in [
            "source jd https://item.jd.com/1.html\nsource jd https://item.jd.com/2.html",
            "source jd https://item.jd.com/1.html\nship-to US\nfreight 1",
        ] {
            assert_eq!(
                market_block(&block(&format!("item abcdefgh\ncategory books/book\n{bad}"))),
                Err(BlockFault::Invalid),
                "{bad}"
            );
        }
        let long = format!("item abcdefgh\ncategory books/book\nship-from {}", "长".repeat(41));
        assert_eq!(market_block(&block(&long)), Err(BlockFault::Invalid));
        assert_eq!(market_block(&block("item abcdefgh\ncategory books/audio")), Err(BlockFault::Category));
        // A malformed field outranks an unknown category.
        assert_eq!(market_block(&block("item abc\ncategory books/audio")), Err(BlockFault::Invalid));
        // Carriage returns are bytes of their line: a CRLF text has no fence.
        assert_eq!(
            market_block("t\r\n```akhuzan.market/1\r\nitem abcdefgh\r\ncategory books/book\r\n```"),
            Err(BlockFault::Missing)
        );
        // The first block counts.
        let two = "t\n```akhuzan.market/1\nitem abcdefgh\ncategory books/book\n```\n```akhuzan.market/1\nitem zzzzzzzz\ncategory books/book\n```";
        assert_eq!(market_block(two).unwrap().item, "abcdefgh");
    }

    #[test]
    fn goods_split() {
        let g = format!(
            "  海报一张 \n\n一张 A2 海报\n\n```akhuzan.market/1\nitem abcdefgh\ncategory books/book\n```\n\n第二段\n\n```eravon.goods-refs/1\npage https://a.example\nimage {H1} 正面 图.jpg\n```\n"
        );
        let (t, d, r) = split_goods(&g);
        assert_eq!(t, "海报一张");
        assert_eq!(d, "一张 A2 海报\n\n\n第二段");
        assert_eq!(r.page.as_deref(), Some("https://a.example"));
        assert_eq!(
            r.images,
            vec![Image {
                sha256: H1.into(),
                name: "正面 图.jpg".into()
            }]
        );
        // A market block after the picture block makes the picture block not the last one.
        let after = format!("t\n\n```eravon.goods-refs/1\nimage {H1} a.jpg\n```\n```akhuzan.market/1\nitem abcdefgh\ncategory books/book\n```");
        let (_, d, r) = split_goods(&after);
        assert!(r.images.is_empty());
        assert!(d.starts_with("```eravon.goods-refs/1"));
        assert_eq!(market_block(&after).unwrap().item, "abcdefgh");
        // CRLF: neither block reads, the text stays whole.
        let crlf = format!("t\r\n```eravon.goods-refs/1\r\nimage {H1} a.jpg\r\n```");
        assert!(split_goods(&crlf).2.images.is_empty());
        // An unclosed market block is left in the description.
        let (_, d, _) = split_goods("t\nx\n```akhuzan.market/1\nitem abcdefgh");
        assert_eq!(d, "x\n```akhuzan.market/1\nitem abcdefgh");
    }

    #[test]
    fn refs_like_eravon() {
        for t in [
            format!("x\n\n{REFS_FENCE}\npage https://a.example\npage https://b.example\n```"),
            format!("{REFS_FENCE}\nimage {} a.png\n```", &H1[..63]),
            format!("{REFS_FENCE}\nimage {H1}\n```"),
            format!("{REFS_FENCE}\nimage {H1}  \n```"),
            format!("{REFS_FENCE}\nlink https://a\n```"),
            format!("a\n{REFS_FENCE}\npage https://a"),
            format!("{REFS_FENCE}\npage https://a\n```\nmore"),
            format!("{REFS_FENCE}\npage https://a b\n```"),
            format!("{REFS_FENCE}\nimage {} a.png\n```", H1.to_ascii_uppercase()),
        ] {
            assert_eq!(read_refs(&t), (t.clone(), Refs::default()), "{t}");
        }
        let ok = "```eravon.goods-refs/1\n\npage https://a.example\n\n```\n\n";
        assert_eq!(read_refs(ok).1.page.as_deref(), Some("https://a.example"));
    }

    #[test]
    fn link_matches_the_sample_and_eravon() {
        // sample/gen.py builds the same canonical JSON with Python's json.dumps(sort_keys).
        let l = pay_link(
            8453,
            "0x20d29368dc2e8d3932d1aa8b1475297d07e85ba2e98172f16cfdcad9188c7a16",
            "0xa4dd4eb3768a000d2fb2b750b686b44b67b1fbbba6f93443fd909827a9853371",
        );
        assert_eq!(
            l,
            "eravon://open?e=eyJjaGFpbklkIjo4NDUzLCJoYXNoIjoiMHgyMGQyOTM2OGRjMmU4ZDM5MzJkMWFhOGIxNDc1Mjk3ZDA3ZTg1YmEyZTk4MTcyZjE2Y2ZkY2FkOTE4OGM3YTE2IiwidHgiOiIweGE0ZGQ0ZWIzNzY4YTAwMGQyZmIyYjc1MGI2ODZiNDRiNjdiMWZiYmJhNmY5MzQ0M2ZkOTA5ODI3YTk4NTMzNzEiLCJ2IjoiZXJhdm9uLmxpbmsvMSJ9"
        );
        assert_eq!(l.matches('=').count(), 1);
    }

    #[test]
    fn terms_fences() {
        assert!(terms_block("```eravon.terms/1\n{\"v\":1}\n```\n").is_ok());
        assert!(terms_block("\n```eravon.terms/1\n{}\n```").is_ok());
        assert!(terms_block("x\n```eravon.terms/1\n{}\n```").is_err());
        assert!(terms_block("```eravon.terms/1\n{}\n```\nx").is_err());
        assert!(terms_block("```eravon.terms/1\n{}\n```\n```eravon.terms/1\n").is_err());
        assert!(terms_block("```eravon.terms/1\r\n{}\r\n```").is_err());
        assert!(terms_block("```eravon.terms/1\n[]\n```").is_err());
    }
}
