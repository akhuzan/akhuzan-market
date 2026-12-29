//! Returns and partial refunds between the two sides of an order (spec §5.14). A return: the buyer
//! asks, the seller gives an address in the case messages, the buyer sends the goods, the seller
//! has them and refunds. A partial refund: one side names a share of the price, the other agrees,
//! and the seller sends that settlement in Eravon.
//!
//! What is kept here moves no money and decides nothing: the refund is the seller's own act in
//! Eravon, and where the two do not agree the judge rules on the terms and the case messages.
//! The site keeps the times, tells each side what is due, and says when the other let it pass.

use axum::extract::{Path, State};
use axum::routing::{post, put};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;

use crate::app::App;
use crate::auth::Actor;
use crate::db::{self, iso};
use crate::derive::Snapshot;
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::messages::{clean_text, sender_bytes};
use crate::parcels::{asked, name_order, Named};
use crate::pledge::{Promise, COVENANT};

/// Reasons a buyer picks from: what is wrong with the goods, a change of mind, and its own words.
pub const FAULTS: [&str; 6] = ["wrong", "broken", "differs", "missing", "quality", "fake"];
pub const MINDS: [&str; 2] = ["unwanted", "size"];
pub const OTHER: &str = "other";
const NOTE_MAX: usize = 300;
const NUMBER_MAX: usize = 40;
const LINK_MAX: usize = 300;
/// Times one order may be asked about.
const PER_ORDER: i64 = 5;
const DAY: i64 = 86_400;

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/returns", post(ask)).route("/returns/{id}", put(act))
}

/// The length of a day in the three times above: a rehearsal's is shorter.
fn day(app: &App) -> i64 {
    app.cfg.rehearsal.as_ref().map(|r| r.return_day).unwrap_or(DAY)
}

/// How long each step may take, in seconds, and from when at the earliest. Without a dispute the
/// days are the order's own terms; in one they are the covenant's, counted from the dispute for
/// what was still open then.
#[derive(Clone, Copy, Debug)]
pub struct Pace {
    give: i64,
    send: i64,
    check: i64,
    from: i64,
}

impl Pace {
    fn of(app: &App, p: &Promise, disputed: Option<i64>) -> Pace {
        let (give, send, check) = if disputed.is_some() { COVENANT } else { (p.give, p.send, p.check) };
        let d = |n: u32| i64::from(n) * day(app);
        Pace {
            give: d(give),
            send: d(send),
            check: d(check),
            from: disputed.unwrap_or(0),
        }
    }

    fn end(&self, since: i64, take: i64) -> i64 {
        since.max(self.from) + take
    }
}

/// When an order still in dispute was brought to it.
pub fn disputed_at(o: &crate::derive::Order) -> Option<i64> {
    o.events.iter().find(|e| e.k == "disputed").map(|e| e.time).filter(|_| o.status == "disputed")
}

/// One return as kept, its words still sealed.
#[derive(Clone, Debug)]
struct Row {
    id: i64,
    room: i64,
    buyer: String,
    seller: String,
    reason: String,
    platform: bool,
    asked: i64,
    declined: Option<i64>,
    given: Option<i64>,
    sent: Option<i64>,
    got: Option<i64>,
    ended: Option<i64>,
    /// Part of the price back and nothing returned.
    part: bool,
    /// The share of the price to refund, in hundredths of a percent, and when it was named.
    offer: Option<(i64, i64)>,
    /// The share is the buyer's own: the seller answers it.
    own: bool,
    /// The share the other side agreed to, and when. It holds for the offer standing at that share.
    agreed: Option<(i64, i64)>,
    sender: String,
    sealed_at: i64,
    nonce: Vec<u8>,
    body: Vec<u8>,
}

const COLS: &str =
    "id, conversation, buyer, seller, reason, platform, asked_at, declined_at, given_at, sent_at, got_at, ended_at, sender, sealed_at, nonce, body, offer_bps, offered_at, agreed_bps, agreed_at, part, offer_own";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Row> {
    Ok(Row {
        id: r.get(0)?,
        room: r.get(1)?,
        buyer: r.get(2)?,
        seller: r.get(3)?,
        reason: r.get(4)?,
        platform: r.get(5)?,
        asked: r.get(6)?,
        declined: r.get(7)?,
        given: r.get(8)?,
        sent: r.get(9)?,
        got: r.get(10)?,
        ended: r.get(11)?,
        sender: r.get(12)?,
        sealed_at: r.get(13)?,
        nonce: r.get(14)?,
        body: r.get(15)?,
        offer: r.get::<_, Option<i64>>(16)?.zip(r.get(17)?),
        agreed: r.get::<_, Option<i64>>(18)?.zip(r.get(19)?),
        part: r.get(20)?,
        own: r.get(21)?,
    })
}

impl Row {
    /// Where it stands, and when the side whose turn it is has to have acted. `late`: the buyer
    /// let the time to send pass, which closes it.
    fn stands(&self, now: i64, p: &Pace) -> (&'static str, Option<i64>) {
        if self.declined.is_some() {
            // Turned down before anything was sent; or, once it was, what came back is not right.
            return (if self.sent.is_some() { "objected" } else { "declined" }, None);
        }
        if self.ended.is_some() {
            return ("ended", None);
        }
        if let Some((_, at)) = self.offer {
            return match self.agreed_at() {
                Some(t) => ("settle", Some(p.end(t, p.check))),
                None if self.own => ("asked", Some(p.end(at, p.give))),
                None => ("bid", None),
            };
        }
        match (self.got, self.sent, self.given) {
            (Some(t), _, _) => ("got", Some(p.end(t, p.check))),
            (_, Some(_), _) => ("sent", None),
            (_, _, Some(t)) if now > p.end(t, p.send) => ("late", None),
            (_, _, Some(t)) => ("given", Some(p.end(t, p.send))),
            _ => ("asked", Some(p.end(self.asked, p.give))),
        }
    }

    /// When the share standing was agreed to.
    fn agreed_at(&self) -> Option<i64> {
        let (share, at) = self.agreed?;
        self.offer.filter(|(b, _)| *b == share).map(|_| at)
    }

    fn open(&self, now: i64, p: &Pace) -> bool {
        !matches!(self.stands(now, p).0, "declined" | "objected" | "ended" | "late")
    }
}

fn latest(c: &Connection, chain: u64, address: &str) -> rusqlite::Result<Option<Row>> {
    c.prepare_cached(&format!("SELECT {COLS} FROM returns WHERE chain = ? AND address = ? ORDER BY id DESC LIMIT 1"))?
        .query_row(params![chain as i64, address], row)
        .optional()
}

fn words(app: &App, r: &Row) -> ApiResult<Value> {
    let text = app.cipher.open(r.room, &sender_bytes(&r.sender)?, r.sealed_at, &r.nonce, &r.body)?;
    Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
}

/// Whether the seller may turn a return down: it promised none without a reason, or the days it
/// promised had passed when the buyer asked. Until it reports the parcel received, nobody can
/// say they have.
fn may_decline(days: u32, received: Option<i64>, asked: i64) -> bool {
    days == 0 || received.is_some_and(|t| asked > t + i64::from(days) * DAY)
}

fn received_at(c: &Connection, chain: u64, address: &str) -> rusqlite::Result<Option<i64>> {
    c.prepare_cached("SELECT at FROM order_steps WHERE chain = ? AND address = ? AND step = 'received'")?
        .query_row(params![chain as i64, address], |r| r.get(0))
        .optional()
}

/// A settlement the seller has posted on the board under an order's case.
#[derive(Clone, Copy)]
pub struct Settlement {
    pub bps: i64,
    pub at: i64,
    /// Until when the buyer may accept it.
    pub until: i64,
}

impl Settlement {
    pub fn json(&self) -> Value {
        json!({"bps": self.bps, "at": iso(self.at), "until": iso(self.until)})
    }
}

/// The newest settlement of an order that still runs, at the share named or at any. Anyone may post
/// under a case, so only the seller's key counts, or the one that followed it.
pub fn settlement(c: &Connection, chain: u64, address: &str, bps: Option<i64>, now: i64) -> rusqlite::Result<Option<Settlement>> {
    let mut st = c.prepare_cached(
        "SELECT p.document, p.time FROM opened o JOIN postings p ON p.chain = o.chain AND p.key = o.case_id
         WHERE o.chain = ?1 AND o.instance = ?2
           AND (p.poster = o.seller OR p.poster IN (SELECT new FROM key_lineage WHERE old = o.seller))
         ORDER BY p.time DESC, p.block DESC, p.log_index DESC",
    )?;
    let mut rows = st.query(params![chain as i64, address])?;
    while let Some(r) = rows.next()? {
        let (doc, at): (Vec<u8>, i64) = (r.get(0)?, r.get(1)?);
        let Ok(v) = serde_json::from_slice::<Value>(&doc) else { continue };
        let (share, until) = (v["buyerBps"].as_i64(), v["expiry"].as_i64().unwrap_or(0));
        if v["v"] != "eravon.settle/1" || v["instance"] != address || until <= now {
            continue;
        }
        if let Some(share) = share.filter(|s| bps.is_none_or(|b| b == *s)) {
            return Ok(Some(Settlement { bps: share, at, until }));
        }
    }
    Ok(None)
}

/// The settlement that waits for the buyer, whichever way the two came to it. One posted before the
/// last step of a return still open here has been overtaken by it.
pub fn awaiting(app: &App, c: &Connection, chain: u64, address: &str, p: &Promise, disputed: Option<i64>) -> rusqlite::Result<Option<Settlement>> {
    let now = db::now();
    let open = latest(c, chain, address)?.filter(|r| r.open(now, &Pace::of(app, p, disputed)));
    let Some(r) = open else { return settlement(c, chain, address, None, now) };
    // Agreed on here: the one at that share, posted before the buyer said yes or after.
    if let (Some(_), Some((bps, _))) = (r.agreed_at(), r.offer) {
        return settlement(c, chain, address, Some(bps), now);
    }
    let since = [Some(r.asked), r.given, r.sent, r.got, r.offer.map(|o| o.1)].into_iter().flatten().max();
    Ok(settlement(c, chain, address, None, now)?.filter(|s| since.is_none_or(|t| s.at >= t)))
}

/// The order's newest return as its two sides see it, or null.
pub fn json_of(app: &App, c: &Connection, chain: u64, address: &str, p: &Promise, disputed: Option<i64>) -> ApiResult<Value> {
    let Some(r) = latest(c, chain, address)? else { return Ok(Value::Null) };
    let now = db::now();
    let (phase, due) = r.stands(now, &Pace::of(app, p, disputed));
    let sent = match (phase, r.offer) {
        ("settle", Some((bps, _))) => settlement(c, chain, address, Some(bps), now)?,
        _ => None,
    };
    // Once the seller has posted it, the buyer's acceptance is all that is waited for.
    let due = due.filter(|_| sent.is_none());
    let w = words(app, &r)?;
    Ok(json!({
        "id": r.id, "part": r.part, "phase": phase, "due": due.map(iso), "over": due.is_some_and(|t| now > t),
        "reason": r.reason, "note": w["note"], "platform": r.platform, "why": w["why"], "number": w["number"], "link": w["link"],
        "askedAt": iso(r.asked), "declinedAt": r.declined.map(iso), "givenAt": r.given.map(iso), "sentAt": r.sent.map(iso),
        "gotAt": r.got.map(iso), "endedAt": r.ended.map(iso),
        "offer": r.offer.map(|(bps, at)| json!({"bps": bps, "at": iso(at), "own": r.own, "agreedAt": r.agreed_at().map(iso)})),
        "settlement": sent.map(|s| s.json()),
        "canDecline": phase == "asked" && (r.part || may_decline(p.days, received_at(c, chain, address)?, r.asked)),
    }))
}

/// Where the two sides stand on a share of an order in dispute, for the judge: `settling` once both
/// agreed to it, `overdue` when the days to settle it have passed since, `offered` while the buyer
/// has not agreed to the seller's, `asked` while the seller has not to the buyer's; none otherwise.
pub fn talks(app: &App, c: &Connection, chain: u64, address: &str, disputed: i64) -> rusqlite::Result<Value> {
    let now = db::now();
    let p = Pace::of(app, &Promise::default(), Some(disputed));
    // One the seller posted in Eravon without a request here is an offer all the same.
    let posted = || {
        Ok::<_, rusqlite::Error>(
            settlement(c, chain, address, None, now)?.map_or(Value::Null, |s| json!({"state": "offered", "bps": s.bps, "agreedAt": null, "by": null})),
        )
    };
    let Some(r) = latest(c, chain, address)? else { return posted() };
    let by = r.agreed_at().map(|t| p.end(t, p.check));
    let state = match (r.stands(now, &p).0, r.offer) {
        ("settle", Some((bps, _))) if by.is_some_and(|t| now > t) && settlement(c, chain, address, Some(bps), now)?.is_none() => "overdue",
        ("settle", _) => "settling",
        ("bid", _) => "offered",
        ("asked", Some(_)) => "asked",
        _ => return posted(),
    };
    Ok(json!({"state": state, "bps": r.offer.map(|(b, _)| b), "agreedAt": r.agreed_at().map(iso), "by": by.map(iso)}))
}

/// The two accounts of an order: its request's, or for goods from the catalog the account that
/// has shown the buyer address to be its own.
fn sides(c: &Connection, n: &Named, me: &str) -> ApiResult<(i64, String)> {
    if let Some(number) = &n.number {
        let a = asked(c, number, &n.account)?;
        return Ok((a.id, a.buyer));
    }
    if crate::proofs::holds(c, me, &n.buyer)? {
        return Ok((0, me.to_string()));
    }
    Err(ApiError::forbidden(
        "only the order's buyer asks for a return; show that the buyer address is yours first",
    ))
}

/// What the buyer of an order is offered to ask for as it stands: `back`, the goods returned for a
/// refund; `part`, a share of the price and nothing returned. A dispute is itself the request for
/// a return (the covenant's section 9, item 11), so what is left to ask for in one is a share.
pub fn offered(kind: &str, status: &str, confirm_by: Option<i64>, now: i64) -> Vec<&'static str> {
    let mut out = Vec::new();
    if kind == "freight" {
        return out;
    }
    if kind != "digital" && status == "delivered" && confirm_by.is_some_and(|t| now < t) {
        out.push("back");
    }
    if matches!(status, "delivered" | "disputed") {
        out.push("part");
    }
    out
}

/// The same, with what the two have under way: nothing more while a request is open.
pub fn left_to_ask(
    app: &App,
    c: &Connection,
    chain: u64,
    address: &str,
    disputed: Option<i64>,
    p: &Promise,
    offered: Vec<&'static str>,
) -> rusqlite::Result<Vec<&'static str>> {
    let open = latest(c, chain, address)?.is_some_and(|r| r.open(db::now(), &Pace::of(app, p, disputed)));
    Ok(if open { Vec::new() } else { offered })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AskReq {
    chain: u64,
    order: String,
    reason: String,
    #[serde(default)]
    note: String,
    /// Straight back to the platform's shop the goods were bought from.
    #[serde(default)]
    platform: bool,
    /// Nothing sent back: the share of the price to refund, in hundredths of a percent.
    #[serde(default)]
    bps: Option<i64>,
}

async fn ask(State(app): State<Arc<App>>, Actor(auth): Actor, JsonBody(req): JsonBody<AskReq>) -> ApiResult<Json<Value>> {
    let n = name_order(&app, req.chain, &req.order)?;
    let part = req.bps.is_some();
    if n.kind == "freight" || (n.kind == "digital" && !part) {
        return Err(ApiError::form("only goods can be sent back; name a share in bps for a partial refund"));
    }
    if req.bps.is_some_and(|b| !(1..=10_000).contains(&b)) || (part && req.platform) {
        return Err(ApiError::form("bps is 1 to 10000, and nothing is sent back with it"));
    }
    let known = FAULTS.iter().chain(&MINDS).any(|r| *r == req.reason) || req.reason == OTHER;
    let note = note_of(&req.note)?;
    if !known || (req.reason == OTHER && note.is_empty()) {
        return Err(ApiError::form(format!(
            "reason is one of {}, {} or other; other says what it is in note",
            FAULTS.join(", "),
            MINDS.join(", ")
        )));
    }
    if req.platform && !n.promise.platform {
        return Err(ApiError::form("this order's terms do not take goods back at the platform"));
    }
    let now = db::now();
    // A settlement stays open to the two sides until the case closes; the rest ends with the time
    // to confirm. The steps of a return may be put down in a dispute as well.
    let open = offered(&n.kind, n.status, n.confirm_by, now).contains(&if part { "part" } else { "back" }) || (n.status == "disputed" && !part);
    if !open {
        return Err(ApiError::form(
            "a return is asked for after the delivery and before the time to confirm runs out",
        ));
    }
    let (a, me, d) = (app.clone(), auth.address.clone(), Pace::of(&app, &n.promise, n.disputed));
    let sender = auth.address_bytes()?;
    let out = app
        .store
        .write(move |c| {
            let (room, buyer) = sides(c, &n, &me)?;
            if buyer != me {
                return Err(ApiError::forbidden("only the order's buyer asks for a return"));
            }
            let tx = c.transaction()?;
            if let Some(r) = latest(&tx, n.chain, &n.address)? {
                if r.open(now, &d) {
                    return Err(ApiError::form("a return is already under way on this order"));
                }
                if r.stands(now, &d).0 == "late" {
                    tx.execute("UPDATE returns SET ended_at = ? WHERE id = ?", params![now, r.id])?;
                }
            }
            let asked: i64 = tx.query_row(
                "SELECT COUNT(*) FROM returns WHERE chain = ? AND address = ?",
                params![n.chain as i64, n.address],
                |r| r.get(0),
            )?;
            if asked >= PER_ORDER {
                return Err(ApiError::form(format!("an order takes at most {PER_ORDER} requests for a return")));
            }
            let sealed = a.cipher.seal(room, &sender, now, &json!({"note": note}).to_string())?;
            tx.execute(
                "INSERT INTO returns (chain, address, conversation, buyer, seller, reason, platform, asked_at, sender, sealed_at, nonce, body, part, offer_bps, offered_at, offer_own) VALUES (?,?,?,?,?,?,?,?8,?4,?8,?9,?10,?11,?12,CASE WHEN ?11 THEN ?8 END,?11)",
                params![n.chain as i64, n.address, room, me, n.account, req.reason, req.platform, now, &sealed.nonce[..], sealed.body, part, req.bps],
            )?;
            let id = tx.last_insert_rowid();
            tell(&tx, id, if part { "part" } else { "asked" }, &n.account, false, now)?;
            let out = json_of(&a, &tx, n.chain, &n.address, &n.promise, n.disputed)?;
            tx.commit()?;
            Ok::<_, ApiError>(out)
        })
        .await?;
    Ok(Json(json!({"return": out})))
}

fn note_of(s: &str) -> ApiResult<String> {
    let s = clean_text(s);
    if s.chars().count() > NOTE_MAX {
        return Err(ApiError::form(format!("note is at most {NOTE_MAX} characters")));
    }
    Ok(s)
}

/// Leave one side a notice about the return, once per thing told; what follows a colon sets one
/// telling apart from another of its kind.
fn tell(c: &Connection, id: i64, what: &str, to: &str, buyer: bool, now: i64) -> rusqlite::Result<bool> {
    let page = if buyer { "orders.html" } else { "seller-orders.html" };
    crate::notify::queue(
        c,
        &format!("rt:{id}:{what}"),
        to,
        &format!("return-{}", what.split(':').next().unwrap_or(what)),
        page,
        now,
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ActReq {
    /// The seller's `decline`, `given`, `got`, `offer`, `object`; the buyer's `sent`, `cancel`; and
    /// `agree`, from the side whose answer the share awaits.
    #[serde(rename = "do")]
    what: String,
    /// Why it is turned down, or what is wrong with what came back.
    #[serde(default)]
    note: String,
    /// The tracking number and page, with `sent`.
    #[serde(default)]
    number: String,
    #[serde(default)]
    link: String,
    /// With `given`: whether the address given is the platform's shop.
    #[serde(default)]
    platform: Option<bool>,
    /// With `offer`: the share of the price to refund, in hundredths of a percent. With `agree`:
    /// the share the buyer saw, which has to be the one offered.
    #[serde(default)]
    bps: Option<i64>,
}

async fn act(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<i64>, JsonBody(req): JsonBody<ActReq>) -> ApiResult<Json<Value>> {
    let none = || ApiError::not_found("no such return of yours");
    let me = auth.address.clone();
    let (chain, address, r): (u64, String, Row) = {
        let me = me.clone();
        app.store
            .read(move |c| {
                let at: Option<(i64, String)> = c
                    .query_row("SELECT chain, address FROM returns WHERE id = ?", [id], |r| Ok((r.get(0)?, r.get(1)?)))
                    .optional()?;
                let Some((chain, address)) = at else { return Err(none()) };
                let r = latest(c, chain as u64, &address)?
                    .filter(|r| r.id == id && (r.buyer == me || r.seller == me))
                    .ok_or_else(none)?;
                Ok::<_, ApiError>((chain as u64, address, r))
            })
            .await?
    };
    let n = name_order(&app, chain, &address)?;
    if n.closed {
        return Err(ApiError::form("the order is closed"));
    }
    let note = note_of(&req.note)?;
    let number = req.number.trim().to_string();
    let link = req.link.trim().to_string();
    if number.len() > NUMBER_MAX || !number.bytes().all(|b| b.is_ascii_graphic() || b == b' ') {
        return Err(ApiError::form(format!("number is at most {NUMBER_MAX} characters of printable ASCII")));
    }
    let web = link.starts_with("https://") || link.starts_with("http://");
    if !link.is_empty() && !(web && link.len() <= LINK_MAX && link.bytes().all(|b| b.is_ascii_graphic())) {
        return Err(ApiError::form(format!("link is an http(s) link of printable ASCII, at most {LINK_MAX} bytes")));
    }
    let (a, d, sender) = (app.clone(), Pace::of(&app, &n.promise, n.disputed), auth.address_bytes()?);
    let out = app
        .store
        .write(move |c| {
            let now = db::now();
            let tx = c.transaction()?;
            // Read again inside the write: the other side may just have acted.
            let r = latest(&tx, chain, &address)?.filter(|x| x.id == r.id).ok_or_else(none)?;
            let (phase, _) = r.stands(now, &d);
            let seller = r.seller == me;
            let turn = |ok: bool, m: &str| if ok { Ok(()) } else { Err(ApiError::form(m.to_string())) };
            let mut w = words(&a, &r)?;
            let (col, to, buyer) = match (req.what.as_str(), seller) {
                ("decline", true) => {
                    turn(phase == "asked", "only a return just asked for can be turned down")?;
                    turn(
                        r.part || may_decline(n.promise.days, received_at(&tx, chain, &address)?, r.asked),
                        "these terms promise returns without a reason and the days have not passed: give an address",
                    )?;
                    turn(!note.is_empty(), "say why in note")?;
                    w["why"] = json!(note);
                    ("declined_at", &r.buyer, true)
                }
                ("object", true) => {
                    turn(matches!(phase, "sent" | "got"), "an objection is about goods that came back")?;
                    turn(!note.is_empty(), "say what is wrong in note")?;
                    w["why"] = json!(note);
                    ("declined_at", &r.buyer, true)
                }
                ("given", true) => {
                    turn(phase == "asked" && !r.part, "the address is given once, after the buyer asks for a return")?;
                    if let Some(p) = req.platform {
                        turn(!p || n.promise.platform, "this order's terms do not take goods back at the platform")?;
                        tx.execute("UPDATE returns SET platform = ? WHERE id = ?", params![p, r.id])?;
                    }
                    ("given_at", &r.buyer, true)
                }
                ("got", true) => {
                    turn(phase == "sent", "the goods are received after the buyer sent them")?;
                    ("got_at", &r.buyer, true)
                }
                ("offer", true) => {
                    turn(
                        matches!(phase, "got" | "bid") || (r.part && phase == "asked"),
                        "a share is offered after the goods came back, or in answer to the buyer's",
                    )?;
                    let bps = req.bps.filter(|b| (1..10_000).contains(b));
                    turn(bps.is_some(), "bps is 1 to 9999; the whole price is refunded in Eravon")?;
                    turn(r.offer.map(|(b, _)| b) != bps, "this share already stands")?;
                    tx.execute(
                        "UPDATE returns SET offer_bps = ?, offered_at = ?, offer_own = 0 WHERE id = ?",
                        params![bps, now, r.id],
                    )?;
                    // Each new share is told, so its notice carries the share.
                    tell(&tx, r.id, &format!("offer:{}", bps.unwrap_or(0)), &r.buyer, true, now)?;
                    let out = json_of(&a, &tx, chain, &address, &n.promise, n.disputed)?;
                    tx.commit()?;
                    return Ok(out);
                }
                ("agree", _) => {
                    turn(
                        phase == if seller { "asked" } else { "bid" } && r.offer.is_some(),
                        "there is no share to agree to",
                    )?;
                    let share = r.offer.map(|(b, _)| b);
                    turn(req.bps == share, "bps is the share now standing; it has changed, read the order again")?;
                    tx.execute("UPDATE returns SET agreed_bps = ?, agreed_at = ? WHERE id = ?", params![share, now, r.id])?;
                    let (to, what) = if seller { (&r.buyer, "accept") } else { (&r.seller, "agree") };
                    tell(&tx, r.id, what, to, seller, now)?;
                    let out = json_of(&a, &tx, chain, &address, &n.promise, n.disputed)?;
                    tx.commit()?;
                    return Ok(out);
                }
                ("sent", false) => {
                    turn(
                        matches!(phase, "given" | "sent"),
                        "the goods are sent after the seller gave an address, within its days",
                    )?;
                    turn(!number.is_empty(), "number is the tracking number")?;
                    w["number"] = json!(number);
                    w["link"] = json!(link);
                    ("sent_at", &r.seller, false)
                }
                ("cancel", false) => {
                    turn(
                        matches!(phase, "asked" | "given") || (r.part && phase == "bid"),
                        "goods already sent are not called back, nor a share both agreed to",
                    )?;
                    ("ended_at", &r.seller, false)
                }
                _ => {
                    return Err(ApiError::form(
                        "do is decline, given, got, offer or object from the seller, sent or cancel from the buyer, agree from either",
                    ))
                }
            };
            let sealed = a.cipher.seal(r.room, &sender, now, &w.to_string())?;
            // A corrected tracking number keeps the day the goods were sent.
            tx.execute(
                &format!("UPDATE returns SET {col} = COALESCE({col}, ?1), sender = ?2, sealed_at = ?1, nonce = ?3, body = ?4 WHERE id = ?5"),
                params![now, me, &sealed.nonce[..], sealed.body, r.id],
            )?;
            tell(&tx, r.id, if req.what == "cancel" { "cancelled" } else { &req.what }, to, buyer, now)?;
            let out = json_of(&a, &tx, chain, &address, &n.promise, n.disputed)?;
            tx.commit()?;
            Ok::<_, ApiError>(out)
        })
        .await?;
    Ok(Json(json!({"return": out})))
}

/// Seconds left to confirm at which a buyer with a return under way is told, the least first.
const WINDOW: [(i64, &str); 3] = [(DAY, "window1"), (3 * DAY, "window3"), (7 * DAY, "window7")];

/// What is due and what was let pass, told once each; a return ends with its order.
pub fn pass(app: &App, c: &Connection, snap: &Snapshot, now: i64) -> anyhow::Result<usize> {
    let open: Vec<(u64, String, Row)> = c
        .prepare(&format!(
            "SELECT {COLS}, chain, address FROM returns WHERE ended_at IS NULL AND declined_at IS NULL"
        ))?
        .query_map([], |r| Ok((r.get::<_, i64>(22)? as u64, r.get(23)?, row(r)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if open.is_empty() {
        return Ok(0);
    }
    let orders: HashMap<(u64, &str), &crate::derive::Order> = snap.orders.iter().map(|o| ((o.chain, o.instance.as_str()), o)).collect();
    let d = day(app);
    let mut n = 0;
    for (chain, address, r) in open {
        let Some(o) = orders.get(&(chain, address.as_str())) else { continue };
        if o.status == "closed" {
            let at = o.events.iter().find(|e| e.k == "closed").map(|e| e.time).unwrap_or(now);
            c.execute("UPDATE returns SET ended_at = ? WHERE id = ?", params![at, r.id])?;
            continue;
        }
        let promise = snap
            .postings
            .iter()
            .find(|v| v.chain == chain && v.terms_hash == o.terms_hash)
            .map(|v| v.promise)
            .unwrap_or_default();
        let (phase, due) = r.stands(now, &Pace::of(app, &promise, disputed_at(o)));
        let left = due.map(|t| t - now);
        let soon = left.is_some_and(|l| (0..=d).contains(&l));
        let over = left.is_some_and(|l| l < 0);
        n += match (phase, soon, over) {
            // Already before the judge: nothing left to advise.
            (_, _, true) if o.status == "disputed" => false,
            // The seller has posted the settlement: it is late with nothing.
            ("settle", true, _) | ("settle", _, true) if settlement(c, chain, &address, r.offer.map(|(b, _)| b), now)?.is_some() => false,
            ("asked", true, _) if r.part => tell(c, r.id, "answer-due", &r.seller, false, now)?,
            ("asked", _, true) if r.part => tell(c, r.id, "no-answer", &r.buyer, true, now)?,
            ("settle", true, _) => tell(c, r.id, "settle-due", &r.seller, false, now)?,
            ("settle", _, true) => tell(c, r.id, "no-settle", &r.buyer, true, now)?,
            ("asked", true, _) => tell(c, r.id, "address-due", &r.seller, false, now)?,
            ("asked", _, true) => tell(c, r.id, "no-address", &r.buyer, true, now)?,
            ("given", true, _) => tell(c, r.id, "send-due", &r.buyer, true, now)?,
            ("late", _, _) => tell(c, r.id, "lapsed", &r.seller, false, now)?,
            ("got", true, _) => tell(c, r.id, "refund-due", &r.seller, false, now)?,
            ("got", _, true) => tell(c, r.id, "no-refund", &r.buyer, true, now)?,
            _ => false,
        } as usize;
        // The time to confirm runs on whatever the two are doing.
        if o.status == "delivered" && phase != "late" {
            if let Some(l) = confirm_end(o).map(|t| t - now).filter(|l| *l > 0) {
                if let Some((_, what)) = WINDOW.iter().find(|(t, _)| l <= *t) {
                    n += tell(c, r.id, what, &r.buyer, true, now)? as usize;
                }
            }
        }
    }
    Ok(n)
}

/// The order's delivery time and the end of its confirmation window, when it has them.
pub fn confirm_end(o: &crate::derive::Order) -> Option<i64> {
    o.events.iter().find(|e| e.k == "delivered").map(|e| e.time + o.confirm_window as i64)
}
