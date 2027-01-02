//! The catalog, the orders and the per-posting review states, derived from the stored chain
//! records, the moderation table and the pictures on the server (spec §三, §四, §十).
//!
//! `derive` is a pure function of `Inputs`: the server and `verify` both run it, and the
//! same inputs give byte-identical catalogs.

use anyhow::Result;
use rusqlite::Connection;
use serde_json::{json, Map, Value};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::config::Config;
use crate::consts::{self, topic};
use crate::db::iso;
use crate::listing::{self, Listing, MarketBlock, Posting};
use crate::num;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head {
    pub block: u64,
    pub time: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenedRow {
    pub chain: u64,
    pub block: u64,
    pub log_index: u64,
    pub tx: String,
    pub instance: String,
    pub case_id: String,
    pub seller: String,
    pub buyer: String,
    pub amount: String,
    pub terms_hash: String,
    pub time: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstLog {
    pub block: u64,
    pub log_index: u64,
    pub tx: String,
    pub topic0: String,
    pub data: String,
    pub time: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewRow {
    pub key: String,
    pub seller: String,
    /// The item id (`<16 hex>-<item>`).
    pub item: String,
    pub status: String,
    pub codes: Vec<String>,
    pub note: String,
    pub at: i64,
}

/// Everything the derivation reads.
#[derive(Clone, Default)]
pub struct Inputs {
    pub heads: BTreeMap<u64, Head>,
    pub postings: Vec<Posting>,
    /// (chain, seller, termsHash) of every Revoked log.
    pub revoked: HashSet<(u64, String, String)>,
    pub opened: Vec<OpenedRow>,
    /// Orders that ended without a case, in log order.
    pub unopened: Vec<Unopened>,
    /// Instance logs by (chain, instance), in log order.
    pub logs: HashMap<(u64, String), Vec<InstLog>>,
    /// Whether an instance's runtime code is the standard's; absent until read.
    pub code_ok: HashMap<(u64, String), bool>,
    pub reviews: HashMap<String, ReviewRow>,
    /// Item pictures on the server: sha256 (no 0x) to width and height.
    pub images: HashMap<String, (u32, u32)>,
    /// Buyer reviews by item id, each in the catalog's shape.
    pub buyer_reviews: BTreeMap<String, Vec<Value>>,
    /// Addresses the market has stopped showing: seller keys and accounts (spec §5.4).
    pub stops: BTreeSet<String>,
    /// Registered referrers the guild has declared for (spec §十二); the configured ones are
    /// in the config.
    pub referrers: Vec<crate::config::Referrer>,
    /// Every seller key each account has ever named, by account.
    pub keys: HashMap<String, BTreeSet<String>>,
    /// Goods texts of private quotes; none when deriving from the chains alone, and nothing
    /// public depends on them.
    pub originals: crate::originals::Originals,
}

/// An order that ended before its case opened: taken back by its buyer (cause 4), or paid back
/// once the time to open had run out or the listing was taken down (cause 2).
#[derive(Clone, Debug)]
pub struct Unopened {
    pub chain: u64,
    pub tx: String,
    pub instance: String,
    pub case_id: String,
    pub terms_hash: String,
    pub buyer: String,
    pub cause: u64,
    /// Whether money went back with it.
    pub paid: bool,
    pub time: i64,
}

/// Buyer reviews by item id (spec §七), in the catalog's shape, oldest first. Reviews the
/// operator removed are left out.
pub fn load_buyer_reviews(c: &Connection) -> Result<BTreeMap<String, Vec<Value>>> {
    let mut out: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut st =
        c.prepare("SELECT chain, instance, item, author, text, amount, at, images FROM buyer_reviews WHERE removed_at IS NULL ORDER BY at, chain, instance")?;
    for r in st.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, i64>(6)?,
            r.get::<_, String>(7)?,
        ))
    })? {
        let (chain, order, item, author, text, amount, at, images) = r?;
        let images: Vec<&str> = images.split(' ').filter(|s| !s.is_empty()).collect();
        out.entry(item)
            .or_default()
            .push(json!({"order": order, "chain": chain, "author": author, "text": text, "at": iso(at), "amount": amount, "images": images}));
    }
    Ok(out)
}

/// Orders (chain, instance) that carry the buyer's review, removed ones included: an order is
/// reviewed once.
/// Pictures the standing reviews carry: kept from pruning.
pub fn review_images(c: &Connection) -> Result<HashSet<String>> {
    let mut st = c.prepare("SELECT images FROM buyer_reviews WHERE removed_at IS NULL AND images <> ''")?;
    let mut out = HashSet::new();
    for r in st.query_map([], |r| r.get::<_, String>(0))? {
        out.extend(r?.split(' ').filter(|s| !s.is_empty()).map(str::to_string));
    }
    Ok(out)
}

pub fn reviewed_orders(c: &Connection) -> Result<HashSet<(u64, String)>> {
    let mut st = c.prepare("SELECT chain, instance FROM buyer_reviews")?;
    let rows = st
        .query_map([], |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<HashSet<_>>>()?;
    Ok(rows)
}

/// Read every input from the database, all as of one moment: rows stored between two readings
/// would stand above the heads read first, and be counted a second time from the chain's tip.
pub fn load(c: &Connection) -> Result<Inputs> {
    let _moment = c.unchecked_transaction()?;
    let mut inp = Inputs::default();
    let mut st = c.prepare("SELECT chain, indexed, time FROM chain_heads")?;
    for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64, r.get::<_, i64>(2)?)))? {
        let (chain, block, time) = r?;
        inp.heads.insert(chain, Head { block, time });
    }
    let mut st = c.prepare("SELECT chain, block, log_index, tx, poster, key, hash, document, time FROM postings ORDER BY chain, block, log_index")?;
    for r in st.query_map([], |r| {
        Ok(Posting {
            chain: r.get::<_, i64>(0)? as u64,
            block: r.get::<_, i64>(1)? as u64,
            log_index: r.get::<_, i64>(2)? as u64,
            tx: r.get(3)?,
            poster: r.get(4)?,
            key: r.get(5)?,
            hash: r.get(6)?,
            document: r.get(7)?,
            time: r.get(8)?,
        })
    })? {
        inp.postings.push(r?);
    }
    let mut st = c.prepare("SELECT chain, seller, terms_hash FROM revocations")?;
    for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)? as u64, r.get(1)?, r.get(2)?)))? {
        inp.revoked.insert(r?);
    }
    let mut st = c.prepare(
        "SELECT chain, block, log_index, tx, instance, case_id, seller, buyer, amount, terms_hash, time FROM opened ORDER BY chain, block, log_index",
    )?;
    for r in st.query_map([], |r| {
        Ok(OpenedRow {
            chain: r.get::<_, i64>(0)? as u64,
            block: r.get::<_, i64>(1)? as u64,
            log_index: r.get::<_, i64>(2)? as u64,
            tx: r.get(3)?,
            instance: r.get(4)?,
            case_id: r.get(5)?,
            seller: r.get(6)?,
            buyer: r.get(7)?,
            amount: r.get(8)?,
            terms_hash: r.get(9)?,
            time: r.get(10)?,
        })
    })? {
        inp.opened.push(r?);
    }
    let mut st =
        c.prepare("SELECT chain, tx, instance, case_id, terms_hash, buyer, cause, paid, time FROM unopened WHERE state = 1 ORDER BY chain, block, log_index")?;
    for r in st.query_map([], |r| {
        Ok(Unopened {
            chain: r.get::<_, i64>(0)? as u64,
            tx: r.get(1)?,
            instance: r.get(2)?,
            case_id: r.get(3)?,
            terms_hash: r.get(4)?,
            buyer: r.get(5)?,
            cause: r.get::<_, i64>(6)? as u64,
            paid: r.get(7)?,
            time: r.get(8)?,
        })
    })? {
        inp.unopened.push(r?);
    }
    let mut st = c.prepare("SELECT chain, instance, block, log_index, tx, topic0, data, time FROM instance_logs ORDER BY chain, block, log_index")?;
    for r in st.query_map([], |r| {
        Ok((
            (r.get::<_, i64>(0)? as u64, r.get::<_, String>(1)?),
            InstLog {
                block: r.get::<_, i64>(2)? as u64,
                log_index: r.get::<_, i64>(3)? as u64,
                tx: r.get(4)?,
                topic0: r.get(5)?,
                data: r.get(6)?,
                time: r.get(7)?,
            },
        ))
    })? {
        let (k, l) = r?;
        inp.logs.entry(k).or_default().push(l);
    }
    let mut st = c.prepare("SELECT chain, address, code_ok FROM instances WHERE code_ok IS NOT NULL")?;
    for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, String>(1)?, r.get::<_, bool>(2)?)))? {
        let (chain, a, ok) = r?;
        inp.code_ok.insert((chain, a), ok);
    }
    inp.reviews = load_reviews(c)?;
    let mut st = c.prepare("SELECT sha, w, h FROM images")?;
    for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?, r.get::<_, u32>(2)?)))? {
        let (sha, w, h) = r?;
        inp.images.insert(sha, (w, h));
    }
    inp.buyer_reviews = load_buyer_reviews(c)?;
    inp.stops = crate::agents::stops(c)?;
    inp.referrers = crate::referrers::listed(c)?;
    let mut st = c.prepare("SELECT account, seller FROM account_keys")?;
    for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (account, seller) = r?;
        inp.keys.entry(account).or_default().insert(seller);
    }
    Ok(inp)
}

pub fn load_reviews(c: &Connection) -> Result<HashMap<String, ReviewRow>> {
    let mut out = HashMap::new();
    let mut st = c.prepare("SELECT key, seller, item, status, codes, note, at FROM reviews")?;
    for r in st.query_map([], |r| {
        let codes: String = r.get(4)?;
        Ok(ReviewRow {
            key: r.get(0)?,
            seller: r.get(1)?,
            item: r.get(2)?,
            status: r.get(3)?,
            codes: codes.split(',').filter(|s| !s.is_empty()).map(str::to_string).collect(),
            note: r.get(5)?,
            at: r.get(6)?,
        })
    })? {
        let row = r?;
        out.insert(row.key.clone(), row);
    }
    Ok(out)
}

/// `<first 16 hex of the seller key>-<item>`.
pub fn item_id(seller: &str, item: &str) -> String {
    format!("{}-{item}", seller.get(2..18).unwrap_or(""))
}

/// The item number the test admission gives a posting without a market block.
fn test_item(l: &Listing) -> String {
    match &l.series {
        Some(s) => format!("s{}", &s.id[2..14]),
        None => format!("t{}", &l.terms_hash[2..14]),
    }
}

/// One listing record (spec §3.1): a posting that passes all eight rules, or one the test
/// admission takes in.
#[derive(Clone, Debug)]
pub struct Rec {
    pub l: Listing,
    pub item: String,
    pub id: String,
    pub block: Option<MarketBlock>,
    pub admitted: bool,
    pub key: String,
    /// Part of its item (same series as the item's newest first stage).
    pub kept: bool,
    pub on_sale: bool,
    /// On sale and passed review: shown in the catalog.
    pub shown: bool,
    /// Taken down by its seller, and otherwise fit to show: unexpired, not superseded, passed
    /// review, not stopped. An item whose order limit is used up stays in the catalog through
    /// these, marked sold out (spec §3.2).
    pub taken: bool,
}

/// What /api/seller/<key>/listings shows for one posting.
#[derive(Clone, Debug)]
pub struct PostingView {
    pub seller: String,
    pub item: Option<String>,
    pub chain: u64,
    pub terms_hash: String,
    pub title: String,
    pub time: i64,
    pub block: u64,
    pub log_index: u64,
    pub on_sale: bool,
    pub result: String,
    pub codes: Vec<String>,
    pub note: String,
    pub at: Option<i64>,
    /// The market account the posting's block names.
    pub account: Option<String>,
    /// The request a quote answers (spec §二); None for a posting meant for the catalog.
    pub quote: Option<String>,
    /// The block's source, the proofs it promises and what they amount to.
    pub source: Value,
    pub proofs: Vec<String>,
    pub assurance: &'static str,
    /// Where a quote sends the goods abroad (spec §二), or null.
    pub ship: Value,
    /// Who pays the import taxes of a shop's price sent abroad, and its note on them, or null.
    pub taxes: Value,
    /// Its seller key, or the account it sells for, is on the stop list.
    pub stopped: bool,
    /// The last moment it takes orders.
    pub expiry: i64,
    pub amount: String,
    /// The vault the deposit of an order under it comes out of.
    pub fund: String,
    /// Delivered in messages, not sent as a parcel.
    pub digital: bool,
    /// The combination it sells, and the item's own title, for an item in several.
    pub part: Option<String>,
    pub item_title: String,
    pub image: Option<String>,
    /// A private quote: what it sells is for its two parties (spec §5.5.1).
    pub hidden: bool,
    /// The market block's own item number; a private quote's `item` is made from its terms.
    pub own_item: Option<String>,
    /// The account a quote names without having named the seller key back: anyone can post a
    /// quote in an agent's name, so it answers nothing (`account` stays None) until the account
    /// links the key.
    pub claims: Option<String>,
    pub goods_sha: String,
    /// How the judgment is to be published: `digest`, or `ask` when the seller leaves it to
    /// the buyer; None when the terms say nothing.
    pub ruling: Option<&'static str>,
    /// What its terms promise of returns (spec §5.14).
    pub promise: crate::pledge::Promise,
}

/// What a private quote's public form leaves out, taken from the fields in full.
fn withhold(v: &mut Value) {
    for (k, blank) in [
        ("title", json!("")),
        ("itemTitle", json!("")),
        ("image", Value::Null),
        ("source", Value::Null),
        ("proofs", json!([])),
        ("assurance", json!("own")),
        ("ship", Value::Null),
        ("taxes", Value::Null),
        ("account", Value::Null),
        ("digital", json!(false)),
        ("part", Value::Null),
    ] {
        if v.get(k).is_some() {
            v[k] = blank;
        }
    }
    // That it answers a request, and not which.
    v["quote"] = json!(true);
}

impl PostingView {
    /// For anyone: a private quote without what it sells.
    pub fn to_json(&self) -> Value {
        let mut v = self.full_json();
        if self.hidden {
            withhold(&mut v);
        }
        v
    }

    /// For the two parties of a private quote.
    pub fn full_json(&self) -> Value {
        json!({
            "hidden": self.hidden, "goodsSha": self.goods_sha, "ruling": self.ruling,
            "item": self.item, "chain": self.chain, "termsHash": self.terms_hash, "title": self.title,
            "postedAt": iso(self.time), "onSale": self.on_sale, "account": self.account,
            "quote": self.quote, "source": self.source, "proofs": self.proofs, "assurance": self.assurance, "ship": self.ship, "taxes": self.taxes, "stopped": self.stopped,
            "expiry": iso(self.expiry), "price": num::price(&self.amount, consts::DECIMALS), "part": self.part, "digital": self.digital, "itemTitle": self.item_title, "image": self.image,
            "review": {"result": self.result, "codes": self.codes, "note": self.note, "at": self.at.map(iso)},
        })
    }
}

#[derive(Clone, Debug)]
pub struct Event {
    pub k: &'static str,
    pub time: i64,
    pub tx: String,
    /// Of a `resigned` event, which of the three it was (`unjudged`).
    pub cause: Option<&'static str>,
}

/// The blocks a draw has: the chain serves the hash of a block for no longer.
const DRAW_BLOCKS: u64 = 256;

/// What a `Resigned` log tells of, by its form (the standard's s10): a judge who had the case left
/// it (1, 2), a judge offered it turned it down (0), or the case closed for want of one (3). The
/// last is a draw nobody made in time where no judge was ever asked and the first draw's block was
/// past: that draw is armed as the case opens.
fn unjudged(form: u64, asked: bool, since_opened: u64) -> &'static str {
    match form {
        1 | 2 => "resigned",
        3 if !asked && since_opened > DRAW_BLOCKS => "undrawn",
        _ => "declined",
    }
}

/// A `Ruled` log: the rung decided and the id of the judgment entry anchored in the same
/// transaction (sha256 of the entry's bytes, which the transaction carries).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ruling {
    pub rung: u64,
    pub entry_id: String,
    pub tx: String,
    pub time: i64,
    pub block: u64,
}

/// One market order (spec §四).
#[derive(Clone, Debug)]
pub struct Order {
    pub chain: u64,
    pub instance: String,
    pub case_id: String,
    pub item: String,
    pub title: String,
    pub image: Option<String>,
    pub stage: u64,
    pub stages: u64,
    pub seller: String,
    pub buyer: String,
    pub amount: String,
    pub terms_hash: String,
    pub status: &'static str,
    pub outcome: Option<&'static str>,
    pub refund_bps: Option<u64>,
    pub refund_cause: Option<u64>,
    /// Why an order lapsed: `resigned` when the judge left the seat, `silent` when no ruling
    /// came in its time.
    pub lapse_cause: Option<&'static str>,
    /// Why an order closed without a judge (`unjudged`): `resigned`, `declined` or `undrawn`.
    pub resign_cause: Option<&'static str>,
    pub disputed: bool,
    pub closed_tx: Option<String>,
    pub closed_at: Option<i64>,
    /// What the terminal credited to the judge (`Closed`'s `judgePaid`: the standby premium
    /// and the buyer's fee where it earned them), in the token's units.
    pub judge_paid: Option<u128>,
    /// The judge's ruling, when there is one.
    pub ruling: Option<Ruling>,
    pub events: Vec<Event>,
    /// The phase a released order leads to: its number, payment link and opening window.
    pub next_stage: Option<(u64, String, u64)>,
    pub delivery_window: u64,
    pub confirm_window: u64,
    /// Goods that are sent: the buyer has an address to give once a judge has the case. A private
    /// quote is a buying agent's, whose goods are.
    pub sent: bool,
    /// Opened under a quote: the item has no page in the catalog.
    pub quote: bool,
    /// The listing's source and the proofs it promises (spec §二).
    pub source: Value,
    pub proofs: Vec<String>,
    pub assurance: &'static str,
    pub ship: Value,
    /// A private quote's order: what it sells is for its two parties (spec §5.5.1).
    pub hidden: bool,
    pub goods_sha: String,
    /// As in `PostingView`.
    pub digest: Option<&'static str>,
    /// Names the history the instance's views were read at: changes with every new log.
    pub sig: String,
}

impl Order {
    /// How it closed, as the notices name it: a judge who left the seat is told as such, not as a
    /// ruling that never came, and a case no judge had is not told as one a judge left.
    pub fn closed_how(&self) -> Option<&'static str> {
        self.resign_cause.or(self.lapse_cause.filter(|c| *c == "resigned")).or(self.outcome)
    }

    /// How it stands, for a line that names it: what the pages word a status from.
    pub fn state_json(&self) -> Value {
        json!({"status": self.status, "outcome": self.outcome, "refundBps": self.refund_bps, "refundCause": self.refund_cause, "lapseCause": self.lapse_cause, "resignCause": self.resign_cause})
    }

    /// For anyone: a private order without what was bought.
    pub fn to_json(&self, deliver_by: Option<i64>, confirm_by: Option<i64>, reviewed: bool) -> Value {
        let mut v = self.full_json(deliver_by, confirm_by, reviewed);
        if self.hidden {
            withhold(&mut v);
        }
        v
    }

    /// For the two parties of a private order, and for the judge once it is in dispute.
    pub fn full_json(&self, deliver_by: Option<i64>, confirm_by: Option<i64>, reviewed: bool) -> Value {
        let events: Vec<Value> = self
            .events
            .iter()
            .map(|e| {
                if e.cause.is_some() {
                    json!({"k": e.k, "at": iso(e.time), "tx": e.tx, "cause": e.cause})
                } else {
                    json!({"k": e.k, "at": iso(e.time), "tx": e.tx})
                }
            })
            .collect();
        json!({
            "order": self.instance, "chain": self.chain, "caseId": self.case_id, "item": self.item, "title": self.title,
            "image": self.image, "stage": self.stage, "stages": self.stages, "seller": self.seller, "buyer": self.buyer,
            "amount": self.amount, "price": num::price(&self.amount, consts::DECIMALS), "termsHash": self.terms_hash,
            "status": self.status, "outcome": self.outcome, "refundBps": self.refund_bps, "refundCause": self.refund_cause, "lapseCause": self.lapse_cause, "resignCause": self.resign_cause,
            "deliverBy": deliver_by.map(iso), "confirmBy": confirm_by.map(iso),
            "events": events, "reviewed": reviewed,
            "ruling": self.ruling.as_ref().map(|r| json!({"rung": r.rung, "entryId": r.entry_id, "tx": r.tx, "at": iso(r.time)})),
            "nextStage": self.next_stage.as_ref().map(|(s, l, w)| json!({"stage": s, "payLink": l, "openWindow": w})),
            "quote": self.quote, "source": self.source, "proofs": self.proofs, "assurance": self.assurance, "ship": self.ship,
            "hidden": self.hidden, "goodsSha": self.goods_sha, "digest": self.digest,
        })
    }
}

/// A public item's row for the `items` table (consultations need it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemRow {
    pub id: String,
    pub seller: String,
    pub account: Option<String>,
    pub title: String,
    pub image_sha: Option<String>,
}

pub struct Snapshot {
    /// Every configured chain has an indexed head.
    pub ready: bool,
    pub catalog: Value,
    pub item_rows: Vec<ItemRow>,
    pub records: Vec<Rec>,
    /// Newest first.
    pub postings: Vec<PostingView>,
    pub orders: Vec<Order>,
    /// Orders that ended without a case, closed and refunded, with whether money went back. Their
    /// buyers see them; they count for nothing else.
    pub unopened: Vec<(Order, bool)>,
    /// Review rows the moderation table does not have yet.
    pub new_reviews: Vec<ReviewRow>,
    /// The referrers listed when this was derived (spec §十二).
    pub referrers: Vec<crate::config::Referrer>,
}

impl Snapshot {
    /// The account a seller key names in the newest of its postings that name one, on sale or
    /// not: the half of a shop that only the key's owner can write.
    pub fn named_by(&self, seller: &str) -> Option<&str> {
        self.records
            .iter()
            .filter(|r| r.l.seller == seller)
            .filter_map(|r| Some((&r.l, r.block.as_ref()?.account.as_deref()?)))
            .max_by(|(a, _), (b, _)| newer(a, b))
            .map(|(_, account)| account)
    }
}

/// `a` is newer than `b` among versions of one item (spec §3.3): later posting time; at the
/// same time the smaller chain id; on one chain the later log.
fn newer(a: &Listing, b: &Listing) -> Ordering {
    a.time
        .cmp(&b.time)
        .then_with(|| b.chain.cmp(&a.chain))
        .then_with(|| (a.block, a.log_index).cmp(&(b.block, b.log_index)))
}

fn newest(recs: &[Rec], idx: impl Iterator<Item = usize>) -> Option<usize> {
    idx.max_by(|x, y| newer(&recs[*x].l, &recs[*y].l))
}

/// The combination a record sells; None for an item sold in one form.
fn part_id(r: &Rec) -> Option<&str> {
    r.block.as_ref().and_then(|b| b.part.as_ref()).map(|p| p.id.as_str())
}

/// Whether a record sells the item in the shape given: its own title and options.
fn offers(r: &Rec, shape: Option<&listing::Part>) -> bool {
    match (r.block.as_ref().and_then(|b| b.part.as_ref()), shape) {
        (Some(p), Some(s)) => p.same_item(s),
        (None, None) => true,
        _ => false,
    }
}

/// Whether the item as `o` states it still offers what `r` sells.
fn lists(o: &Rec, r: &Rec) -> bool {
    let part = |x: &Rec| x.block.as_ref().and_then(|b| b.part.clone());
    match (part(o), part(r)) {
        (Some(a), Some(b)) => a.same_item(&b) && a.all.contains(&b.id),
        _ => false,
    }
}

/// The review decision stands; a record the test admission took in passes until the
/// operator decides otherwise.
fn passed(inp: &Inputs, r: &Rec) -> bool {
    match inp.reviews.get(&r.key) {
        Some(v) => v.status == "pass",
        None => r.admitted,
    }
}

fn present_images(inp: &Inputs, l: &Listing) -> Vec<Value> {
    let mut seen = HashSet::new();
    l.refs
        .images
        .iter()
        .filter(|i| seen.insert(i.sha256.clone()))
        .filter_map(|i| {
            inp.images
                .get(&i.sha256)
                .map(|(w, h)| json!({"sha256": i.sha256, "name": i.name, "w": w, "h": h}))
        })
        .collect()
}

/// Topic0 of each instance event to the order event name it shows as (None: not shown).
fn event_names() -> HashMap<String, Option<&'static str>> {
    let names = [
        Some("delivered"),
        Some("confirmed"),
        Some("disputed"),
        Some("settled"),
        Some("ruled"),
        Some("resigned"),
        Some("lapsed"),
        Some("refunded"),
        Some("closed"),
        None,
        None,
    ];
    consts::INSTANCE_EVENTS.iter().zip(names).map(|(sig, n)| (topic(sig), n)).collect()
}

const OUTCOMES: [&str; 6] = ["refunded", "released", "settled", "ruled", "resigned", "lapsed"];

/// The account a posting speaks for, and the one it names in vain. A catalog posting shows the
/// account it names, as its page says whether the two are linked; a quote stands in a private
/// conversation as the agent's own word, so its key must be one the agent has named.
fn speaks(inp: &Inputs, seller: &str, b: Option<&MarketBlock>, hidden: bool) -> (Option<String>, Option<String>) {
    let Some(a) = b.and_then(|b| b.account.clone()) else { return (None, None) };
    let quote = hidden || b.is_some_and(|b| b.quote.is_some());
    if !quote || a == seller || inp.keys.get(&a).is_some_and(|k| k.contains(seller)) {
        (Some(a), None)
    } else {
        (None, Some(a))
    }
}

/// How the judgment is to be published, as the terms say it.
/// The returns a posting promises: a private quote's terms are inside its goods text.
fn promise_of(l: &listing::Listing) -> crate::pledge::Promise {
    let text = if l.hidden { &l.goods } else { &l.delivery };
    crate::pledge::promise(text.as_deref().unwrap_or_default())
}

fn ruling_of(hidden: bool, b: Option<&MarketBlock>) -> Option<&'static str> {
    if hidden {
        return Some("digest");
    }
    b.and_then(|b| b.ruling)
}

fn build_order(o: &OpenedRow, r: &Rec, logs: &[InstLog], names: &HashMap<String, Option<&'static str>>, inp: &Inputs) -> Order {
    let mut events = vec![Event {
        k: "opened",
        time: o.time,
        tx: o.tx.clone(),
        cause: None,
    }];
    let (mut delivered, mut disputed, mut closed) = (false, false, None);
    let (mut cause, mut agreed, mut left) = (None, None, false);
    let mut ruling = None;
    let (seated, mut asked, mut without) = (topic(consts::SEATED), false, None);
    for l in logs {
        asked |= l.topic0 == seated;
        let Some(Some(k)) = names.get(&l.topic0) else { continue };
        let words = num::words(&l.data).unwrap_or_default();
        match *k {
            "delivered" => delivered = true,
            "disputed" => disputed = true,
            "refunded" => cause = words.first().and_then(num::word_u64),
            // Form 0 is an offer declined: another judge may be drawn. The others leave the seat.
            "resigned" => {
                let form = words.get(1).and_then(num::word_u64).unwrap_or_default();
                left = form > 0;
                without = Some(unjudged(form, asked, l.block.saturating_sub(o.block)));
            }
            "settled" | "lapsed" => agreed = words.first().and_then(num::word_u64),
            "ruled" => {
                ruling = words.first().and_then(num::word_u64).zip(words.get(1)).map(|(rung, id)| Ruling {
                    rung,
                    entry_id: num::word_hex(id),
                    tx: l.tx.clone(),
                    time: l.time,
                    block: l.block,
                })
            }
            "closed" => closed = Some((words, l.tx.clone(), l.time)),
            _ => {}
        }
        events.push(Event {
            k,
            time: l.time,
            tx: l.tx.clone(),
            cause: without.filter(|_| *k == "resigned"),
        });
    }
    let (status, outcome, refund_bps, closed_tx, closed_at) = match &closed {
        Some((w, tx, at)) => {
            let outcome = w.first().and_then(num::word_u64).and_then(|t| OUTCOMES.get(t as usize).copied());
            // The share of the price that went back, as the case fixed it. Not `Closed`'s
            // buyerPaid over the price: the litigation fee returned to the buyer is in there too.
            let bps = match outcome {
                Some("refunded" | "resigned") => Some(10_000),
                Some("released") => Some(0),
                Some("settled" | "lapsed") => agreed,
                Some("ruled") => ruling.as_ref().and_then(|x: &Ruling| r.l.tiers.get(x.rung as usize)).map(|t| t.buyer_bps),
                _ => None,
            };
            ("closed", outcome, bps, Some(tx.clone()), Some(*at))
        }
        None if disputed => ("disputed", None, None, None, None),
        None if delivered => ("delivered", None, None, None, None),
        None => ("opened", None, None, None, None),
    };
    let last = logs.last().map(|l| (l.block, l.log_index)).unwrap_or((o.block, o.log_index));
    let judge_paid = closed.as_ref().and_then(|(w, _, _)| w.get(3).and_then(num::word_u128));
    Order {
        chain: o.chain,
        instance: o.instance.clone(),
        case_id: o.case_id.clone(),
        item: r.id.clone(),
        title: r.l.title.clone(),
        image: r
            .block
            .as_ref()
            .and_then(|b| b.part.as_ref()?.pic)
            .and_then(|n| r.l.refs.images.get(n - 1))
            .into_iter()
            .chain(r.l.refs.images.iter())
            .find(|i| inp.images.contains_key(&i.sha256))
            .map(|i| i.sha256.clone()),
        stage: r.l.stage(),
        stages: r.l.stages(),
        seller: o.seller.clone(),
        buyer: o.buyer.clone(),
        amount: o.amount.clone(),
        terms_hash: o.terms_hash.clone(),
        status,
        outcome,
        refund_bps,
        refund_cause: if outcome == Some("refunded") { cause } else { None },
        lapse_cause: (outcome == Some("lapsed")).then_some(if left { "resigned" } else { "silent" }),
        resign_cause: without.filter(|_| outcome == Some("resigned")),
        disputed,
        closed_tx,
        closed_at,
        judge_paid,
        ruling,
        events,
        next_stage: None,
        delivery_window: r.l.delivery_window,
        confirm_window: r.l.confirm_window,
        sent: r.l.hidden || r.block.as_ref().is_some_and(|b| b.physical()),
        quote: r.l.hidden || r.block.as_ref().is_some_and(|b| b.quote.is_some()),
        source: r.block.as_ref().map(|b| b.source_json()).unwrap_or(Value::Null),
        proofs: r.block.as_ref().map(|b| b.proofs.clone()).unwrap_or_default(),
        assurance: r.block.as_ref().map(|b| b.assurance()).unwrap_or("own"),
        ship: r.block.as_ref().map(|b| b.ship_json()).unwrap_or(Value::Null),
        hidden: r.l.hidden,
        goods_sha: r.l.goods_sha.clone(),
        digest: ruling_of(r.l.hidden, r.block.as_ref()),
        sig: format!("{}:{}:{}", logs.len(), last.0, last.1),
    }
}

/// One combination of an item as the catalog shows it.
struct Offered {
    id: String,
    amount: String,
    sold_out: bool,
    json: Value,
}

/// An order that came off: paid out, settled or ruled, and not all of it sent back.
pub fn done_deal(o: &Order) -> bool {
    matches!(o.outcome, Some("released" | "settled" | "ruled")) && o.refund_bps != Some(10_000)
}

/// The combinations an item is sold in now, in the order its newest posting lists them: each
/// at its price on the first chain that has it, with its listing on every chain. One whose
/// order limit is used up and that Eravon has taken down stays, without a payment link.
fn parts_of(cfg: &Config, recs: &[Rec], idxs: &[usize], shape: &listing::Part, opened: &HashMap<usize, u64>) -> Vec<Offered> {
    let mut out = Vec::new();
    for id in &shape.all {
        let mine: Vec<usize> = idxs
            .iter()
            .copied()
            .filter(|&i| recs[i].kept && part_id(&recs[i]) == Some(id.as_str()) && offers(&recs[i], Some(shape)))
            .collect();
        let count: u64 = mine.iter().map(|i| opened.get(i).copied().unwrap_or(0)).sum();
        let Some(newest_i) = newest(recs, mine.iter().copied()) else { continue };
        let limit = recs[newest_i].block.as_ref().and_then(|b| b.limit);
        let on_show = mine.iter().any(|&i| recs[i].shown);
        let sold_out = !on_show && limit.is_some_and(|max| count >= max) && mine.iter().any(|&i| recs[i].taken);
        let on: Vec<&Rec> = cfg
            .chains
            .iter()
            .filter_map(|c| mine.iter().map(|&i| &recs[i]).find(|r| r.l.chain == c.id && (r.shown || (sold_out && r.taken))))
            .collect();
        let Some(first) = on.first() else { continue };
        let Some(b) = first.block.as_ref() else { continue };
        let Some(p) = b.part.as_ref() else { continue };
        // Orders opened for this variant, in any freight tier and under any version, taken down or
        // not: the tiers draw on the same pieces, and a tier that sold the last one leaves the catalog.
        let of_option: u64 = idxs
            .iter()
            .filter(|&&i| recs[i].kept)
            .filter(|&&i| {
                let q = recs[i].block.as_ref().and_then(|b| b.part.as_ref());
                q.is_some_and(|q| q.same_variant(p))
            })
            .map(|i| opened.get(i).copied().unwrap_or(0))
            .sum();
        let mut listings: Vec<&&Rec> = on.iter().collect();
        listings.sort_by_key(|x| x.l.chain);
        let listings: Vec<Value> = listings
            .iter()
            .map(|x| {
                json!({
                    "chain": x.l.chain, "termsHash": x.l.terms_hash, "hash": x.l.hash, "tx": x.l.tx, "block": x.l.block,
                    "logIndex": x.l.log_index, "postedAt": iso(x.l.time), "expiry": iso(x.l.expiry as i64), "fund": x.l.fund,
                    "docs": docs_json(&x.l), "amount": x.l.amount, "payLink": if sold_out { Value::Null } else { json!(x.l.pay_link()) },
                })
            })
            .collect();
        out.push(Offered {
            id: id.clone(),
            amount: first.l.amount.clone(),
            sold_out,
            json: json!({
                "id": id, "option": p.option(), "picks": p.picks, "tier": p.tier, "title": first.l.title,
                "price": num::price(&first.l.amount, consts::DECIMALS), "amount": first.l.amount,
                "freight": b.freight.as_ref().map(|f| f.json()), "pic": p.pic,
                "limit": limit.map(|max| json!({"max": max, "opened": count, "left": max.saturating_sub(count)})),
                "opened": count, "optionOpened": of_option, "soldOut": sold_out, "listings": listings,
            }),
        });
    }
    out
}

/// SHA-256 of one posting's two texts, whole as they are in its terms: the goods text with its
/// market block and the hash of every picture, the delivery text with its window line.
fn docs_json(l: &crate::listing::Listing) -> Value {
    json!({"goods": l.goods_sha, "delivery": l.delivery_sha})
}

pub fn chain_json(c: &crate::config::Chain) -> Value {
    json!({
        "id": c.id, "key": c.key, "name": c.name, "nameZh": c.name_zh, "short": c.short, "shortZh": c.short_zh,
        "explorer": c.explorer, "usdc": c.usdc,
    })
}

fn categories_json() -> Value {
    Value::Array(
        consts::CATEGORIES
            .iter()
            .map(|c| {
                let subs: Vec<Value> = c.subs.iter().map(|(id, zh, en)| json!({"id": id, "zh": zh, "en": en})).collect();
                json!({"id": c.id, "zh": c.zh, "en": c.en, "subs": subs})
            })
            .collect(),
    )
}

/// The platforms a seller may name as a source, in matching order (spec §二).
pub fn platforms_json() -> Value {
    Value::Array(
        consts::PLATFORMS
            .iter()
            .map(|p| json!({"id": p.id, "zh": p.zh, "en": p.en, "hosts": p.hosts, "shops": p.shops}))
            .collect(),
    )
}

/// Every listed referrer: the configured ones, then the registered ones the guild has
/// declared for (an address in both is the configured one).
pub fn referrers_of(cfg: &Config, inp: &Inputs) -> Vec<crate::config::Referrer> {
    let mut all = cfg.referrers.clone();
    for r in &inp.referrers {
        if !all.iter().any(|x| x.address == r.address) {
            all.push(r.clone());
        }
    }
    all
}

fn referrers_json(listed: &[crate::config::Referrer]) -> Value {
    let mut rs: Vec<&crate::config::Referrer> = listed.iter().collect();
    rs.sort_by(|a, b| a.address.cmp(&b.address));
    Value::Array(
        rs.iter()
            .map(|r| {
                let ds: Vec<Value> = r
                    .declarations
                    .iter()
                    .map(|d| json!({"chain": d.chain, "id": d.id, "bps": d.bps, "clientDays": d.client_days, "from": d.from, "until": d.until}))
                    .collect();
                json!({"address": r.address, "name": r.name, "declarations": ds})
            })
            .collect(),
    )
}

/// Run the derivation.
pub fn derive(cfg: &Config, inp: &Inputs) -> Snapshot {
    let listed_referrers = referrers_of(cfg, inp);
    let ready = !cfg.chains.is_empty() && cfg.chains.iter().all(|c| inp.heads.contains_key(&c.id));
    let mut recs: Vec<Rec> = Vec::new();
    let mut views: Vec<PostingView> = Vec::new();
    let mut seen = HashSet::new();
    let mut postings: Vec<&Posting> = inp.postings.iter().collect();
    postings.sort_by_key(|p| (p.chain, p.block, p.log_index));
    for p in postings {
        let Some(ch) = cfg.chain(p.chain) else { continue };
        let Ok(mut l) = listing::read(p, &ch.usdc, &cfg.guild.address) else {
            continue;
        };
        l.reveal(&inp.originals);
        // A document posted again keeps the position of its first posting (eravon.link/1 §2.7).
        if !seen.insert((p.chain, l.terms_hash.clone())) {
            continue;
        }
        let codes = l.codes();
        let (item, block, admitted) = match (&l.market, codes.is_empty()) {
            // A private quote goes by its terms, whether or not its text is held here.
            (m, true) if l.hidden => (format!("h{}", &l.terms_hash[2..14]), m.as_ref().ok().cloned(), false),
            (Ok(b), true) => (b.item.clone(), Some(b.clone()), false),
            _ if cfg.admit_unmarked && l.only_unmarked() => (test_item(&l), None, true),
            _ => {
                let (account, claims) = speaks(inp, &l.seller, l.market.as_ref().ok(), l.hidden);
                views.push(PostingView {
                    seller: l.seller.clone(),
                    item: l.market.as_ref().ok().filter(|_| !l.hidden).map(|b| item_id(&l.seller, &b.item)),
                    chain: l.chain,
                    terms_hash: l.terms_hash.clone(),
                    title: l.title.clone(),
                    time: l.time,
                    block: l.block,
                    log_index: l.log_index,
                    on_sale: false,
                    result: "invalid".into(),
                    codes: codes.iter().map(|c| c.to_string()).collect(),
                    note: String::new(),
                    at: None,
                    account,
                    claims,
                    quote: l.market.as_ref().ok().and_then(|b| b.quote.clone()),
                    source: l.market.as_ref().ok().map(|b| b.source_json()).unwrap_or(Value::Null),
                    proofs: l.market.as_ref().ok().map(|b| b.proofs.clone()).unwrap_or_default(),
                    assurance: l.market.as_ref().ok().map(|b| b.assurance()).unwrap_or("own"),
                    ship: l.market.as_ref().ok().map(|b| b.ship_json()).unwrap_or(Value::Null),
                    taxes: l.market.as_ref().ok().map(|b| b.taxes_json()).unwrap_or(Value::Null),
                    expiry: l.expiry as i64,
                    amount: l.amount.clone(),
                    fund: l.fund.clone(),
                    digital: l.market.as_ref().is_ok_and(|b| b.digital),
                    part: None,
                    item_title: l.title.clone(),
                    image: None,
                    hidden: l.hidden,
                    own_item: l.market.as_ref().ok().map(|b| b.item.clone()),
                    goods_sha: l.goods_sha.clone(),
                    ruling: ruling_of(l.hidden, l.market.as_ref().ok()),
                    promise: promise_of(&l),
                    stopped: inp.stops.contains(&l.seller) || l.market.as_ref().ok().and_then(|b| b.account.as_ref()).is_some_and(|a| inp.stops.contains(a)),
                });
                continue;
            }
        };
        let id = item_id(&l.seller, &item);
        let key = l.review_key(&item);
        recs.push(Rec {
            l,
            item,
            id,
            block,
            admitted,
            key,
            kept: false,
            on_sale: false,
            shown: false,
            taken: false,
        });
    }

    // Group into items and decide which versions are on sale.
    let mut groups: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    for (i, r) in recs.iter().enumerate() {
        groups.entry((r.l.seller.clone(), r.item.clone())).or_default().push(i);
    }
    for idxs in groups.values() {
        let reference = newest(&recs, idxs.iter().copied().filter(|i| recs[*i].l.stage() == 1));
        let want = reference.map(|r| (recs[r].l.series.as_ref().map(|s| s.id.clone()), recs[r].l.stages()));
        for &i in idxs {
            recs[i].kept = match &want {
                Some(w) => (recs[i].l.series.as_ref().map(|s| s.id.clone()), recs[i].l.stages()) == *w,
                None => true,
            };
        }
        for &i in idxs {
            let r = &recs[i];
            let Some(head) = inp.heads.get(&r.l.chain) else { continue };
            // Combinations of one item stand side by side; each is replaced by a later posting of
            // the same one. The chain's newest posting says which there are: one it does not
            // list, or one under other options, is no longer offered.
            let mine = part_id(r);
            let superseded = idxs.iter().any(|&j| {
                let o = &recs[j];
                let later = o.kept && o.l.chain == r.l.chain && o.l.stage() == r.l.stage() && (o.l.block, o.l.log_index) > (r.l.block, r.l.log_index);
                later && (part_id(o) == mine || !lists(o, r))
            });
            let standing = r.kept && !superseded && r.l.expiry as i64 > head.time;
            let revoked = inp.revoked.contains(&(r.l.chain, r.l.seller.clone(), r.l.terms_hash.clone()));
            let live = standing && !revoked;
            // A stopped seller key, or a key selling for a stopped account, shows nothing.
            let stopped = inp.stops.contains(&r.l.seller) || r.block.as_ref().and_then(|b| b.account.as_ref()).is_some_and(|a| inp.stops.contains(a));
            let fit = passed(inp, r) && !stopped;
            recs[i].on_sale = live;
            recs[i].shown = live && fit;
            recs[i].taken = standing && revoked && fit;
        }
    }

    // Orders: Opened by an instance of the standard's code, under a record's terms.
    let by_terms: HashMap<(u64, &str), usize> = recs.iter().enumerate().map(|(i, r)| ((r.l.chain, r.l.terms_hash.as_str()), i)).collect();
    let names = event_names();
    let mut orders: Vec<Order> = Vec::new();
    let mut opened_count: HashMap<usize, u64> = HashMap::new();
    for o in &inp.opened {
        if inp.code_ok.get(&(o.chain, o.instance.clone())) != Some(&true) {
            continue;
        }
        let Some(&ri) = by_terms.get(&(o.chain, o.terms_hash.as_str())) else {
            continue;
        };
        // The standard lets any seller key open an instance under any terms hash; only the
        // listing's own seller, at the listing's price, makes it this listing's order.
        if o.seller != recs[ri].l.seller || o.amount != recs[ri].l.amount {
            continue;
        }
        *opened_count.entry(ri).or_default() += 1;
        let logs = inp.logs.get(&(o.chain, o.instance.clone())).map(Vec::as_slice).unwrap_or(&[]);
        orders.push(build_order(o, &recs[ri], logs, &names, inp));
    }
    // A later stage's listing may carry no picture: the order shows the item's.
    for o in orders.iter_mut().filter(|o| o.image.is_none() && !o.hidden) {
        let first = recs
            .iter()
            .filter(|r| r.l.seller == o.seller && r.id == o.item && r.l.stage() == 1)
            .max_by(|a, b| newer(&a.l, &b.l));
        o.image = first.and_then(|r| present_images(inp, &r.l).first()?["sha256"].as_str().map(str::to_string));
    }
    let mut unopened: Vec<(Order, bool)> = Vec::new();
    for u in &inp.unopened {
        let Some(&ri) = by_terms.get(&(u.chain, u.terms_hash.as_str())) else {
            continue;
        };
        // Money that came in late leaves by the same way: still the one order.
        if let Some(was) = unopened.iter_mut().find(|(o, _)| o.chain == u.chain && o.instance == u.instance) {
            was.1 |= u.paid;
            continue;
        }
        let r = &recs[ri];
        let row = OpenedRow {
            chain: u.chain,
            block: 0,
            log_index: 0,
            tx: u.tx.clone(),
            instance: u.instance.clone(),
            case_id: u.case_id.clone(),
            seller: r.l.seller.clone(),
            buyer: u.buyer.clone(),
            amount: r.l.amount.clone(),
            terms_hash: u.terms_hash.clone(),
            time: u.time,
        };
        let mut o = build_order(&row, r, &[], &names, inp);
        o.events = vec![Event {
            k: "refunded",
            time: u.time,
            tx: u.tx.clone(),
            cause: None,
        }];
        (o.status, o.outcome) = ("closed", Some("refunded"));
        (o.refund_bps, o.refund_cause) = (Some(10_000), Some(u.cause));
        (o.closed_tx, o.closed_at) = (Some(u.tx.clone()), Some(u.time));
        unopened.push((o, u.paid));
    }
    // The next stage a released order leads to, on its own chain. A stage is bought once: where a
    // case has opened for it, whatever became of that one, Eravon takes no second payment. An order
    // that ended unopened leaves it free.
    let taken: HashSet<(String, String, String, u64, u64)> = orders
        .iter()
        .filter(|o| o.stage > 1)
        .map(|o| (o.buyer.clone(), o.seller.clone(), o.item.clone(), o.stage, o.chain))
        .collect();
    let mut shown_at: HashMap<(&str, &str, u64, u64), (String, u64)> = HashMap::new();
    for r in recs.iter().filter(|r| r.shown) {
        shown_at.insert(
            (r.l.seller.as_str(), r.item.as_str(), r.l.stage(), r.l.chain),
            (r.l.pay_link(), r.l.open_window),
        );
    }
    for o in orders.iter_mut() {
        if taken.contains(&(o.buyer.clone(), o.seller.clone(), o.item.clone(), o.stage + 1, o.chain)) {
            continue;
        }
        if o.outcome == Some("released") && o.stage < o.stages {
            let Some(&ri) = by_terms.get(&(o.chain, o.terms_hash.as_str())) else {
                continue;
            };
            let r = &recs[ri];
            if let Some((link, window)) = shown_at.get(&(r.l.seller.as_str(), r.item.as_str(), o.stage + 1, o.chain)) {
                o.next_stage = Some((o.stage + 1, link.clone(), *window));
            }
        }
    }

    // An item id carries 16 hex digits of the seller key. Should two sellers still reach the
    // same id, it belongs to the seller who posted under it first; the other seller's item
    // stays out of the catalog.
    // (time, chain, block, log index) of a seller's first posting under the id, and the seller.
    type First = ((i64, u64, u64, u64), String);
    let mut owner: HashMap<String, First> = HashMap::new();
    for ((seller, _), idxs) in &groups {
        let Some(first) = idxs
            .iter()
            .map(|&i| (recs[i].l.time, recs[i].l.chain, recs[i].l.block, recs[i].l.log_index))
            .min()
        else {
            continue;
        };
        let id = recs[idxs[0]].id.clone();
        match owner.get(&id) {
            Some((t, _)) if *t <= first => {}
            _ => {
                owner.insert(id, (first, seller.clone()));
            }
        }
    }

    // Items.
    let mut items: Vec<Value> = Vec::new();
    let mut item_rows: Vec<ItemRow> = Vec::new();
    let mut public_by_seller: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for ((seller, _), idxs) in &groups {
        if owner.get(&recs[idxs[0]].id).is_some_and(|(_, s)| s != seller) {
            continue;
        }
        let Some(ri) = newest(&recs, idxs.iter().copied().filter(|i| recs[*i].l.stage() == 1 && recs[*i].kept)) else {
            continue;
        };
        // An item in several combinations is shown by the one with the lowest price on offer;
        // its words, options and pictures are the newest posting's.
        let shape = recs[ri].block.as_ref().and_then(|b| b.part.clone());
        let r = &recs[ri];
        // A quote answers one buyer's request: it is paid from the conversation it was sent
        // in and never enters the catalog (spec §二).
        if r.l.hidden || r.block.as_ref().is_some_and(|b| b.quote.is_some()) {
            continue;
        }
        // Every stage the item declares must be on show (on sale and passed review) on a
        // chain for that chain to offer the item: nothing of a stage reaches the catalog
        // before its review, and a buyer sees all the stages they are entering.
        let stages = r.l.stages();
        // Orders opened under the item's versions, whatever became of the versions since.
        let item_opened: u64 = idxs.iter().filter(|&&i| recs[i].kept).map(|i| opened_count.get(i).copied().unwrap_or(0)).sum();
        // Sold out: the seller's order limit is used up and nothing of the item is on show
        // any more (Eravon takes a full limit product down). It stays in the catalog through
        // the versions taken down, without a payment link. An item taken down with orders
        // still to take is simply gone.
        let full = r.block.as_ref().and_then(|b| b.limit).is_some_and(|max| item_opened >= max);
        let sold_out = shape.is_none() && full && !idxs.iter().any(|&i| recs[i].shown) && idxs.iter().any(|&i| recs[i].taken);
        let parts = shape.as_ref().map(|p| parts_of(cfg, &recs, idxs, p, &opened_count)).unwrap_or_default();
        let sold_out = if shape.is_some() {
            !parts.is_empty() && parts.iter().all(|p| p.sold_out)
        } else {
            sold_out
        };
        let lead = parts
            .iter()
            .filter(|p| !p.sold_out || sold_out)
            .min_by(|a, b| num::dec_cmp(&a.amount, &b.amount).then_with(|| a.id.cmp(&b.id)))
            .map(|p| p.id.clone());
        let shown_on = |stage: u64, chain: u64| {
            idxs.iter().copied().find(|&i| {
                (recs[i].shown || (sold_out && recs[i].taken))
                    && recs[i].l.stage() == stage
                    && recs[i].l.chain == chain
                    && part_id(&recs[i]) == lead.as_deref()
                    && offers(&recs[i], shape.as_ref())
            })
        };
        let chains: Vec<u64> = if stages > idxs.len() as u64 {
            Vec::new()
        } else {
            cfg.chains
                .iter()
                .map(|c| c.id)
                .filter(|c| (1..=stages).all(|st| shown_on(st, *c).is_some()))
                .collect()
        };
        let images = present_images(inp, &r.l);
        if !passed(inp, r) {
            continue;
        }
        let review = inp.reviews.get(&r.key).map(|v| v.at).unwrap_or(r.l.time);
        if chains.is_empty() || (!r.admitted && images.is_empty()) {
            continue;
        }
        let first = chains[0];
        let mut phases = Vec::new();
        let mut total = String::from("0");
        for stage in 1..=stages {
            let Some(rep) = shown_on(stage, first) else { continue };
            let p = &recs[rep].l;
            let phase = recs[rep].block.as_ref().map(|b| b.phase_title(&p.title)).unwrap_or(&p.title);
            total = num::dec_add(&total, &p.amount);
            let mut listings: Vec<&Rec> = chains.iter().filter_map(|c| shown_on(stage, *c)).map(|i| &recs[i]).collect();
            listings.sort_by_key(|x| x.l.chain);
            let listings: Vec<Value> = listings
                .iter()
                .map(|x| {
                    json!({
                        "chain": x.l.chain, "termsHash": x.l.terms_hash, "hash": x.l.hash, "tx": x.l.tx, "block": x.l.block,
                        "logIndex": x.l.log_index, "postedAt": iso(x.l.time), "expiry": iso(x.l.expiry as i64), "fund": x.l.fund,
                        "docs": docs_json(&x.l), "payLink": if sold_out { Value::Null } else { json!(x.l.pay_link()) },
                    })
                })
                .collect();
            let tiers: Vec<Value> = p
                .tiers
                .iter()
                .map(|t| json!({"buyerBps": t.buyer_bps, "feeBearer": t.fee_bearer, "note": t.note}))
                .collect();
            phases.push(json!({
                "stage": stage, "title": phase, "price": num::price(&p.amount, consts::DECIMALS), "amount": p.amount,
                "deliveryWindow": p.delivery_window, "confirmWindow": p.confirm_window, "openWindow": p.open_window,
                "buyerMayOpen": p.buyer_may_open,
                "delivery": {"onBoard": p.delivery.is_some(), "sha256": p.delivery_sha, "text": p.delivery},
                "tiers": tiers, "listings": listings,
            }));
        }
        let (category, sub, ship_from, account, limit) = match &r.block {
            Some(b) => (b.category.clone(), b.sub.clone(), b.ship_from.clone(), b.account.clone(), b.limit),
            None => ("services".to_string(), "handmade".to_string(), None, None, None),
        };
        let physical = r.block.as_ref().is_some_and(|b| b.physical());
        let (source, proofs, assurance) = match &r.block {
            Some(b) => (b.source_json(), b.proofs.clone(), b.assurance()),
            None => (Value::Null, Vec::new(), "own"),
        };
        let limit = limit
            .filter(|_| shape.is_none())
            .map(|max| json!({"max": max, "opened": item_opened, "left": max.saturating_sub(item_opened)}));
        // Only reviews of this seller's own orders (an id another seller reached carries none).
        let own: HashSet<(u64, &str)> = orders.iter().filter(|o| &o.seller == seller).map(|o| (o.chain, o.instance.as_str())).collect();
        let mut reviews: Vec<Value> = inp
            .buyer_reviews
            .get(&r.id)
            .map(|v| {
                v.iter()
                    .filter(|x| x["chain"].as_u64().zip(x["order"].as_str()).is_some_and(|k| own.contains(&k)))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        reviews.sort_by(|a, b| a["at"].as_str().cmp(&b["at"].as_str()));
        let title = r.block.as_ref().map(|b| b.item_title(&r.l.title)).unwrap_or(&r.l.title).to_string();
        item_rows.push(ItemRow {
            id: r.id.clone(),
            seller: seller.clone(),
            account,
            title: title.clone(),
            image_sha: images.first().and_then(|i| i["sha256"].as_str()).map(str::to_string),
        });
        items.push(json!({
            "id": r.id, "seller": seller, "item": r.item, "category": category, "sub": sub,
            // Goods sent from somewhere or bought for the buyer are a parcel; anything else, a digital delivery.
            "title": title, "description": r.l.description, "delivery": if physical { "physical" } else { "digital" },
            "shipFrom": ship_from, "source": source, "proofs": proofs, "assurance": assurance, "ruling": ruling_of(false, r.block.as_ref()),
            "opened": item_opened, "soldOut": sold_out,
            "price": num::price(&total, consts::DECIMALS), "currency": consts::CURRENCY,
            "priceTo": parts.iter().map(|p| &p.amount).max_by(|a, b| num::dec_cmp(a, b)).map(|a| num::price(a, consts::DECIMALS)),
            "options": shape.as_ref().map(|p| p.options.iter().map(|(n, v)| json!({"name": n, "values": v})).collect::<Vec<_>>()).unwrap_or_default(),
            "parts": parts.iter().map(|p| p.json.clone()).collect::<Vec<_>>(),
            "freight": r.block.as_ref().and_then(|b| b.freight.as_ref()).filter(|_| shape.is_none()).map(|f| f.json()),
            "elsewhere": r.block.as_ref().and_then(|b| b.freight.as_ref()).map(|f| if f.ask { "ask" } else { "no" }),
            "duty": r.block.as_ref().and_then(|b| b.freight.as_ref()).and_then(|f| f.duty.as_deref()),
            "dutyNote": r.block.as_ref().and_then(|b| b.freight.as_ref()).and_then(|f| f.duty_note.as_deref()),
            "images": images, "page": r.l.refs.page, "docs": {"goods": {"onBoard": true, "sha256": r.l.goods_sha}},
            "limit": limit, "postedAt": iso(r.l.time), "phases": phases, "chains": chains,
            "review": {"result": "pass", "at": iso(review)}, "reviews": reviews,
        }));
        public_by_seller.entry(seller.clone()).or_default().push(ri);
    }
    items.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    item_rows.sort_by(|a, b| a.id.cmp(&b.id));

    // Sellers with at least one public item.
    let mut sellers = Vec::new();
    for seller in public_by_seller.keys() {
        let mine: Vec<&Rec> = recs.iter().filter(|r| &r.l.seller == seller).collect();
        // The shop is what the newest of the seller's items in the catalog says.
        let marked = public_by_seller[seller]
            .iter()
            .map(|&i| &recs[i])
            .filter(|r| r.block.is_some())
            .max_by(|a, b| newer(&a.l, &b.l));
        let account = marked.and_then(|r| r.block.as_ref().and_then(|b| b.account.clone()));
        let referrer = marked
            .and_then(|r| r.block.as_ref().and_then(|b| b.referrer.clone()))
            .filter(|a| listed_referrers.iter().any(|x| &x.address == a));
        // The shop's record is its account's, over every key it has sold with: a key counts when
        // it named the account in a posting and the account named it back, now or before.
        let named = |k: &str, a: &str| {
            recs.iter()
                .any(|r| !r.l.hidden && r.l.seller == k && r.block.as_ref().is_some_and(|b| b.account.as_deref() == Some(a)))
        };
        let mut keys: BTreeSet<&str> = BTreeSet::from([seller.as_str()]);
        if let Some((a, all)) = account.as_deref().and_then(|a| Some((a, inp.keys.get(a)?))) {
            if all.contains(seller) {
                keys.extend(all.iter().map(String::as_str).filter(|k| named(k, a)));
            }
        }
        let since = recs.iter().filter(|r| keys.contains(r.l.seller.as_str())).map(|r| r.l.time).min().unwrap_or(0);
        let my_orders: Vec<&Order> = orders.iter().filter(|o| keys.contains(o.seller.as_str())).collect();
        let completed = my_orders.iter().filter(|o| done_deal(o)).count();
        let mut funds = Map::new();
        for c in &cfg.chains {
            let ids: BTreeSet<&str> = public_by_seller[seller].iter().map(|&i| recs[i].item.as_str()).collect();
            let newest_fund = mine
                .iter()
                .filter(|r| r.shown && r.l.chain == c.id && ids.contains(r.item.as_str()))
                .max_by(|a, b| newer(&a.l, &b.l))
                .map(|r| r.l.fund.clone());
            if let Some(f) = newest_fund {
                funds.insert(c.id.to_string(), Value::String(f));
            }
        }
        let mut disputes: Vec<&&Order> = my_orders
            .iter()
            .filter(|o| o.disputed && o.status == "closed" && o.refund_bps.is_some())
            .collect();
        disputes.sort_by(|a, b| (a.closed_at, a.chain, &a.instance).cmp(&(b.closed_at, b.chain, &b.instance)));
        let disputes: Vec<Value> = disputes
            .iter()
            .map(|o| json!({"chain": o.chain, "order": o.instance, "item": o.item, "outcome": o.outcome, "refundBps": o.refund_bps, "lapseCause": o.lapse_cause, "resignCause": o.resign_cause, "tx": o.closed_tx}))
            .collect();
        sellers.push(json!({
            "address": seller, "account": account, "keys": keys, "referrer": referrer, "since": iso(since),
            "completed": completed, "funds": funds, "disputes": disputes,
        }));
    }

    // Per-posting review states, records included.
    let mut new_reviews: Vec<ReviewRow> = Vec::new();
    let mut queued = HashSet::new();
    for r in &recs {
        let quote = r.block.as_ref().and_then(|b| b.quote.clone());
        let stored = inp.reviews.get(&r.key);
        // A quote is not shown, so it waits for no review: the judge decides when taking the case.
        if stored.is_none() && quote.is_none() && !r.l.hidden && queued.insert(r.key.clone()) {
            new_reviews.push(ReviewRow {
                key: r.key.clone(),
                seller: r.l.seller.clone(),
                item: r.id.clone(),
                status: if r.admitted { "pass".into() } else { "pending".into() },
                codes: Vec::new(),
                note: String::new(),
                at: r.l.time,
            });
        }
        let no_image = !r.admitted && r.l.stage() == 1 && present_images(inp, &r.l).is_empty();
        let (result, codes, note, at) = match stored {
            _ if r.l.hidden => ("quote".to_string(), Vec::new(), String::new(), None),
            _ if no_image && quote.is_none() => ("invalid".to_string(), vec!["M-IMAGE".to_string()], String::new(), None),
            _ if quote.is_some() => ("quote".to_string(), Vec::new(), String::new(), None),
            Some(s) => (s.status.clone(), s.codes.clone(), s.note.clone(), (s.status != "pending").then_some(s.at)),
            None if r.admitted => ("pass".to_string(), Vec::new(), String::new(), Some(r.l.time)),
            None => ("pending".to_string(), Vec::new(), String::new(), None),
        };
        let (account, claims) = speaks(inp, &r.l.seller, r.block.as_ref(), r.l.hidden);
        views.push(PostingView {
            seller: r.l.seller.clone(),
            item: Some(r.id.clone()),
            chain: r.l.chain,
            terms_hash: r.l.terms_hash.clone(),
            title: r.l.title.clone(),
            time: r.l.time,
            block: r.l.block,
            log_index: r.l.log_index,
            on_sale: r.on_sale,
            result,
            codes,
            note,
            at,
            account,
            claims,
            quote,
            source: r.block.as_ref().map(|b| b.source_json()).unwrap_or(Value::Null),
            proofs: r.block.as_ref().map(|b| b.proofs.clone()).unwrap_or_default(),
            assurance: r.block.as_ref().map(|b| b.assurance()).unwrap_or("own"),
            ship: r.block.as_ref().map(|b| b.ship_json()).unwrap_or(Value::Null),
            taxes: r.block.as_ref().map(|b| b.taxes_json()).unwrap_or(Value::Null),
            stopped: inp.stops.contains(&r.l.seller) || r.block.as_ref().and_then(|b| b.account.as_ref()).is_some_and(|a| inp.stops.contains(a)),
            expiry: r.l.expiry as i64,
            amount: r.l.amount.clone(),
            fund: r.l.fund.clone(),
            digital: r.block.as_ref().is_some_and(|b| b.digital),
            part: part_id(r).map(str::to_string),
            item_title: r.block.as_ref().map(|b| b.item_title(&r.l.title)).unwrap_or(&r.l.title).to_string(),
            image: present_images(inp, &r.l).first().and_then(|i| i["sha256"].as_str()).map(str::to_string),
            hidden: r.l.hidden,
            own_item: r.block.as_ref().map(|b| b.item.clone()),
            goods_sha: r.l.goods_sha.clone(),
            ruling: ruling_of(r.l.hidden, r.block.as_ref()),
            promise: promise_of(&r.l),
        });
    }
    views.sort_by_key(|v| std::cmp::Reverse((v.time, v.chain, v.block, v.log_index)));

    let heads: Map<String, Value> = cfg
        .chains
        .iter()
        .filter_map(|c| inp.heads.get(&c.id).map(|h| (c.id.to_string(), json!({"block": h.block, "time": iso(h.time)}))))
        .collect();
    let catalog = json!({
        "format": "akhuzan.market.catalog/1",
        "heads": heads,
        "chains": cfg.chains.iter().map(chain_json).collect::<Vec<_>>(),
        "contracts": {
            "board": consts::BOARD, "logic": consts::LOGIC, "verifier": consts::VERIFIER, "registry": consts::REGISTRY,
            "deployer": consts::DEPLOYER, "proxyCodeHash": consts::PROXY_CODE_HASH,
        },
        "guild": {"address": cfg.guild.address, "name": cfg.guild.name, "nameEn": cfg.guild.name_en},
        "categories": categories_json(),
        "platforms": platforms_json(),
        "referrers": referrers_json(&listed_referrers),
        "sellers": sellers,
        "items": items,
    });
    Snapshot {
        ready,
        catalog,
        item_rows,
        records: recs,
        postings: views,
        orders,
        unopened,
        new_reviews,
        referrers: listed_referrers,
    }
}

/// Whether a stored posting is a record (or one the test admission takes): the indexer
/// follows the orders opened under these terms.
pub fn is_record(cfg: &Config, p: &Posting) -> bool {
    let Some(ch) = cfg.chain(p.chain) else { return false };
    match listing::read(p, &ch.usdc, &cfg.guild.address) {
        Ok(l) => l.codes().is_empty() || (cfg.admit_unmarked && l.only_unmarked()),
        Err(_) => false,
    }
}
