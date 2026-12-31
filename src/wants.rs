//! Goods a buyer asks for in public (spec §5.15): written by the buyer, reviewed as an item is,
//! read by every shop, answered in private.
//!
//! A want shows what is asked for, to which country and at what budget; never who asks. A shop's
//! price is a card in a conversation of its own with that buyer, one a shop, seen by nobody else.
//! It goes on chain only once the buyer picked it: the card's number is what the listing carries,
//! so it is found and paid as any quote is.

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::app::App;
use crate::auth::{Actor, Visitor};
use crate::consts;
use crate::crypto::{hex_encode, random, sha256};
use crate::db::{self, iso};
use crate::derive::Snapshot;
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::goods::{units, usdc, PICTURES_MAX};
use crate::messages::clean_text;

/// Characters of what is asked for and of the words about it.
pub const TITLE_MAX: usize = 60;
pub const NOTE_MAX: usize = 1000;
pub const BID_NOTE_MAX: usize = 300;
/// Seconds a want stays up.
pub const LIFE: i64 = 30 * 86_400;
/// Wants one account may have up at a time, and write in 24 hours.
pub const OPEN_MAX: i64 = 5;
pub const DAILY: i64 = 15;
/// Shops that may answer one want, and prices one shop may put to it one after the other.
pub const BIDS_MAX: i64 = 20;
pub const TIMES_MAX: i64 = 10;
/// Prices one shop may put in 24 hours, to all wants.
pub const DAILY_BIDS: i64 = 100;
/// A want nobody answered in this long is told so once.
const QUIET: i64 = 3 * 86_400;
const QTY_MAX: u32 = 999;
const DAYS_MAX: u32 = 365;
/// Opens a conversation's `item` when it is about a want: the want and the shop follow.
pub(crate) const WANT_ITEM: &str = "want:";
pub const CONDITIONS: [&str; 3] = ["any", "new", "used"];

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/wants", get(list).post(create))
        .route("/wants/{id}", get(one).put(change))
        .route("/wants/{id}/state", post(state))
        .route("/wants/{id}/bid", put(bid).delete(unbid))
        .route("/wants/{id}/ask", post(ask))
        .route("/wants/{id}/pick", post(pick))
        .route("/me/wants", get(mine))
        .route("/me/bids", get(bids))
}

/// What the buyer says: all of it is public once it passed.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    pub title: String,
    /// CN or a country; empty for what is delivered as files or text.
    #[serde(default)]
    pub country: String,
    #[serde(default)]
    pub digital: bool,
    /// USDC for all of it with freight; empty: the shops say.
    #[serde(default)]
    pub budget: String,
    #[serde(default = "one_piece")]
    pub qty: u32,
    /// Days after paying it should have come; none: no matter.
    #[serde(default)]
    pub within: Option<u32>,
    #[serde(default = "any")]
    pub condition: String,
    /// Something like it will do.
    #[serde(default)]
    pub similar: bool,
    #[serde(default)]
    pub proofs: Vec<String>,
    #[serde(default)]
    pub links: Vec<String>,
    #[serde(default)]
    pub note: String,
    /// SHA-256 of pictures on this site, the cover first.
    #[serde(default)]
    pub pictures: Vec<String>,
    /// The language it is written in.
    #[serde(default)]
    pub lang: String,
}

fn one_piece() -> u32 {
    1
}
fn any() -> String {
    "any".into()
}

/// An amount in its one written form.
fn amount(name: &str, v: &str, zero: bool) -> ApiResult<String> {
    let v = v.trim();
    match units(v) {
        Some(u) if crate::listing::money_ok(v) && (zero || u > 0) => Ok(usdc(u)),
        _ => Err(ApiError::form(format!("{name} is an amount in USDC with at most two decimals"))),
    }
}

fn pictures_ok(l: &[String]) -> ApiResult<()> {
    let sha = |s: &String| s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if l.len() > PICTURES_MAX || !l.iter().all(sha) || l.iter().collect::<HashSet<_>>().len() != l.len() {
        return Err(ApiError::form(format!("pictures are at most {PICTURES_MAX}, each once, by their sha256")));
    }
    Ok(())
}

impl Body {
    /// The same in its one written form, or what is not right about it.
    fn checked(mut self) -> ApiResult<Body> {
        self.title = clean_text(&self.title).replace('\n', " ");
        if self.title.is_empty() || self.title.chars().count() > TITLE_MAX {
            return Err(ApiError::form(format!("title is 1 to {TITLE_MAX} characters")));
        }
        if self.digital {
            self.country = String::new();
        } else if self.country != "CN" && !consts::country_ok(&self.country) {
            return Err(ApiError::form("country is CN or two upper-case letters of ISO 3166-1; no place within it"));
        }
        if !self.budget.trim().is_empty() {
            self.budget = amount("budget", &self.budget, false)?;
        } else {
            self.budget = String::new();
        }
        if !(1..=QTY_MAX).contains(&self.qty) || self.within.is_some_and(|d| !(1..=DAYS_MAX).contains(&d)) {
            return Err(ApiError::form(format!("qty is 1 to {QTY_MAX}, within 1 to {DAYS_MAX} days")));
        }
        if !CONDITIONS.contains(&self.condition.as_str()) {
            return Err(ApiError::form("condition is any, new or used"));
        }
        if self.proofs.iter().any(|p| !consts::PROOFS.contains(&p.as_str())) {
            return Err(ApiError::form(format!("proofs are {}", consts::PROOFS.join(", "))));
        }
        self.proofs = consts::PROOFS
            .iter()
            .filter(|p| self.proofs.iter().any(|x| x == *p))
            .map(|p| p.to_string())
            .collect();
        let mut links = Vec::new();
        for l in &self.links {
            let l = l.trim().to_string();
            if l.len() > 300 || !l.bytes().all(|b| b.is_ascii_graphic()) || consts::platform_of(&l).is_none() {
                return Err(ApiError::form("links are http(s) links of printable ASCII, at most 300 bytes"));
            }
            if !links.contains(&l) {
                links.push(l);
            }
        }
        if links.len() > consts::SOURCES_MAX {
            return Err(ApiError::form(format!("at most {} links", consts::SOURCES_MAX)));
        }
        self.links = links;
        self.note = clean_text(&self.note);
        if self.note.chars().count() > NOTE_MAX {
            return Err(ApiError::form(format!("note is at most {NOTE_MAX} characters")));
        }
        pictures_ok(&self.pictures)?;
        self.lang = consts::lang_of(&self.lang).ok_or_else(|| ApiError::form(crate::notify::LANG_FORM))?.to_string();
        Ok(self)
    }

    /// What a review decision is about: the words, the links and the pictures. Another budget,
    /// number, country or time keeps it.
    fn key(&self) -> String {
        let v = json!(["akhuzan.want/1", self.title, self.note, self.links, self.pictures]);
        hex_encode(&sha256(v.to_string().as_bytes()))
    }
}

#[derive(Clone, Debug)]
pub struct Want {
    pub id: String,
    pub account: String,
    pub key: String,
    pub body: Body,
    pub created_at: i64,
    pub expires_at: i64,
    /// `found` or `withdrawn`.
    pub closed: String,
    pub picked: String,
    pub review: String,
    pub codes: String,
    pub review_note: String,
    pub reviewed_at: Option<i64>,
}

const COLUMNS: &str = "w.id, w.account, w.key, w.body, w.created_at, w.expires_at, w.closed, w.picked, r.status, r.codes, r.note, r.at
     FROM wants w LEFT JOIN want_reviews r ON r.key = w.key";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Want> {
    let body: String = r.get(3)?;
    let body = serde_json::from_str(&body).map_err(|e| rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(e)))?;
    Ok(Want {
        id: r.get(0)?,
        account: r.get(1)?,
        key: r.get(2)?,
        body,
        created_at: r.get(4)?,
        expires_at: r.get(5)?,
        closed: r.get(6)?,
        picked: r.get(7)?,
        review: r.get::<_, Option<String>>(8)?.unwrap_or_else(|| "pending".into()),
        codes: r.get::<_, Option<String>>(9)?.unwrap_or_default(),
        review_note: r.get::<_, Option<String>>(10)?.unwrap_or_default(),
        reviewed_at: r.get(11)?,
    })
}

pub fn load(c: &Connection, id: &str) -> rusqlite::Result<Option<Want>> {
    c.query_row(&format!("SELECT {COLUMNS} WHERE w.id = ?"), [id], row).optional()
}

fn no_want() -> ApiError {
    ApiError::not_found("no such request")
}

impl Want {
    /// `live`, `pending`, `rejected`, `found`, `withdrawn` or `expired`.
    pub fn state(&self, now: i64) -> &'static str {
        match (self.closed.as_str(), self.review.as_str()) {
            ("found", _) => "found",
            ("withdrawn", _) => "withdrawn",
            _ if self.expires_at <= now => "expired",
            (_, "pass") => "live",
            (_, "reject") => "rejected",
            _ => "pending",
        }
    }

    /// As anyone reads it: nothing here says whose it is.
    fn json(&self, now: i64, bids: i64, dealt: bool, sizes: &HashMap<String, (i64, i64)>) -> Value {
        let b = &self.body;
        json!({
            "id": self.id, "title": b.title, "country": b.country, "digital": b.digital,
            "budget": (!b.budget.is_empty()).then_some(&b.budget), "qty": b.qty, "within": b.within, "condition": b.condition, "similar": b.similar,
            "proofs": b.proofs, "note": b.note, "lang": b.lang,
            "links": b.links.iter().map(|l| json!({"url": l, "platform": consts::platform_of(l).map(|p| p.id)})).collect::<Vec<_>>(),
            "images": images(&b.pictures, sizes),
            "at": iso(self.created_at), "until": iso(self.expires_at), "state": self.state(now), "bids": bids, "dealt": dealt,
        })
    }
}

/// Pictures as the pages draw them, in the shape of an item's.
fn images(shas: &[String], sizes: &HashMap<String, (i64, i64)>) -> Vec<Value> {
    shas.iter()
        .filter_map(|s| sizes.get(s).map(|(w, h)| json!({"sha256": s, "name": "img.jpg", "w": w, "h": h})))
        .collect()
}

fn sizes<'a>(c: &Connection, shas: impl Iterator<Item = &'a String>) -> rusqlite::Result<HashMap<String, (i64, i64)>> {
    let mut st = c.prepare_cached("SELECT w, h FROM images WHERE sha = ?")?;
    let mut out = HashMap::new();
    for s in shas {
        if let Some(x) = st.query_row([s], |r| Ok((r.get(0)?, r.get(1)?))).optional()? {
            out.insert(s.clone(), x);
        }
    }
    Ok(out)
}

fn need_pictures(c: &Connection, shas: &[String]) -> ApiResult<()> {
    if sizes(c, shas.iter())?.len() != shas.len() {
        return Err(ApiError::form("a picture named is not on this site: hand it in first"));
    }
    Ok(())
}

/// Shops with a price standing on each want.
fn counts(c: &Connection) -> rusqlite::Result<HashMap<String, i64>> {
    c.prepare_cached("SELECT want, COUNT(*) FROM want_bids WHERE withdrawn_at IS NULL GROUP BY want")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect()
}

/// Whether an order of an Eravon address the account proved its own went through.
fn dealt(c: &Connection, done: &HashSet<&str>, account: &str) -> rusqlite::Result<bool> {
    if done.contains(account) {
        return Ok(true);
    }
    let keys: Vec<String> = c
        .prepare_cached("SELECT address FROM proven_addresses WHERE account = ?")?
        .query_map([account], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(keys.iter().any(|k| done.contains(k.as_str())))
}

fn buyers_done(snap: Option<&Snapshot>) -> HashSet<&str> {
    snap.map(|s| s.orders.iter().filter(|o| crate::derive::done_deal(o)).map(|o| o.buyer.as_str()).collect())
        .unwrap_or_default()
}

/// The sample edition's own wants, beside whatever is written there.
fn samples(app: &App) -> Vec<Value> {
    if !app.cfg.sample {
        return Vec::new();
    }
    std::fs::read(app.cfg.data_dir.join("sample").join("wants.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v["wants"].as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .map(|(i, mut v)| {
            // Always lately asked: one a day, back from now.
            let at = db::now() - (i as i64 + 1) * 86_400;
            v["at"] = json!(iso(at));
            v["until"] = json!(iso(at + LIFE));
            v
        })
        .collect()
}

/// Every want that is up, the newest first.
pub(crate) fn live(app: &App, c: &Connection, now: i64) -> ApiResult<Vec<Value>> {
    let snap = app.market.snapshot();
    let (done, bids, stops) = (buyers_done(snap.as_deref()), counts(c)?, crate::agents::stops(c)?);
    let rows: Vec<Want> = c
        .prepare(&format!(
            "SELECT {COLUMNS} WHERE w.closed = '' AND w.expires_at > ? AND r.status = 'pass' ORDER BY w.created_at DESC, w.id"
        ))?
        .query_map([now], row)?
        .collect::<rusqlite::Result<_>>()?;
    let sz = sizes(c, rows.iter().flat_map(|w| &w.body.pictures))?;
    let mut out = Vec::new();
    for w in rows.iter().filter(|w| !stops.contains(&w.account)) {
        out.push(w.json(now, bids.get(&w.id).copied().unwrap_or(0), dealt(c, &done, &w.account)?, &sz));
    }
    out.extend(samples(app));
    Ok(out)
}

async fn list(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult<Response> {
    let a = app.clone();
    let out = app.store.read(move |c| live(&a, c, db::now())).await?;
    Ok(crate::market::tagged(&headers, "wants", out))
}

/// One want. It is read by anyone once it passed, by its buyer before that; a shop that is signed
/// in also reads its own price and which conversation is about it.
async fn one(State(app): State<Arc<App>>, who: Visitor, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let me = who.0.map(|a| a.address);
    let a = app.clone();
    let out = app
        .store
        .read(move |c| {
            let now = db::now();
            let Some(w) = load(c, &id)? else {
                let v = samples(&a).into_iter().find(|v| v["id"] == id.as_str()).ok_or_else(no_want)?;
                return Ok(json!({"want": v, "mine": false, "bid": null, "conversation": null}));
            };
            let own = me.as_deref() == Some(w.account.as_str());
            if !own && (w.review != "pass" || crate::agents::stopped(c, &w.account)?) {
                return Err(no_want());
            }
            // Taken down, found or expired: for its buyer and the shops that dealt with it.
            let dealt_with = match &me {
                Some(me) => conversation(c, &w, me)?.is_some(),
                None => false,
            };
            if !own && !dealt_with && w.state(now) != "live" {
                return Err(no_want());
            }
            let snap = a.market.snapshot();
            let sz = sizes(c, w.body.pictures.iter())?;
            let v = w.json(
                now,
                counts(c)?.get(&w.id).copied().unwrap_or(0),
                dealt(c, &buyers_done(snap.as_deref()), &w.account)?,
                &sz,
            );
            let (mut said, mut conv) = (Value::Null, Value::Null);
            if let Some(me) = me.filter(|_| !own) {
                conv = json!(conversation(c, &w, &me)?);
                said = standing(&a, c, &w, &me)?.unwrap_or_default();
            }
            Ok::<_, ApiError>(json!({"want": v, "mine": own, "bid": said, "conversation": conv}))
        })
        .await?;
    Ok(Json(out))
}

fn item_of(want: &str, shop: &str) -> String {
    format!("{WANT_ITEM}{want}:{shop}")
}

fn conversation(c: &Connection, w: &Want, shop: &str) -> rusqlite::Result<Option<i64>> {
    c.query_row(
        "SELECT id FROM conversations WHERE item = ? AND buyer = ?",
        params![item_of(&w.id, shop), w.account],
        |r| r.get(0),
    )
    .optional()
}

/// What the head of a want's conversation shows, by its `item`.
pub(crate) fn head(c: &Connection, item: &str, listed: &Listed) -> ApiResult<Value> {
    let Some((id, shop)) = item.strip_prefix(WANT_ITEM).and_then(|r| r.split_once(':')) else {
        return Ok(Value::Null);
    };
    let Some(w) = load(c, id)? else {
        return Ok(json!({"id": id, "title": "", "image": null, "state": "withdrawn", "picked": false, "bid": null, "order": null}));
    };
    let bid: Option<String> = c
        .query_row(
            "SELECT number FROM want_bids WHERE want = ? AND shop = ? AND withdrawn_at IS NULL",
            params![id, shop],
            |r| r.get(0),
        )
        .optional()?;
    let order = match &bid {
        Some(n) => order_of(c, listed, n, shop)?,
        None => None,
    };
    Ok(json!({
        "id": id, "title": w.body.title, "image": w.body.pictures.first().map(|s| App::img_url(&format!("{s}-480.webp"))),
        "country": w.body.country, "budget": (!w.body.budget.is_empty()).then_some(&w.body.budget), "qty": w.body.qty, "lang": w.body.lang,
        "state": w.state(db::now()), "picked": w.closed == "found" && bid.as_ref() == Some(&w.picked), "bid": bid, "order": order,
    }))
}

/// What was listed on chain for a price or a request, by its number and the account that listed it:
/// the network, the terms, and how the case opened on them stands: `open`, `done` or `refunded`.
pub(crate) type Listed = HashMap<(String, String), Vec<(u64, String, Option<&'static str>)>>;

pub(crate) fn listed(app: &App) -> Listed {
    let (live, snap) = (app.market.live(), app.market.snapshot());
    let mut out = Listed::new();
    if let Some(s) = live.as_ref().map(|l| &l.snap).or(snap.as_deref()) {
        for v in &s.postings {
            if let (Some(n), Some(a)) = (&v.quote, &v.account) {
                let mine = s.orders.iter().filter(|o| o.chain == v.chain && o.terms_hash == v.terms_hash);
                let state = |o: &crate::derive::Order| match o.outcome {
                    Some("refunded") => "refunded",
                    _ if o.status == "closed" => "done",
                    _ => "open",
                };
                // One refunded leaves the price open again; any other says how it stands.
                let how = mine.map(state).min_by_key(|s| *s == "refunded");
                out.entry((n.clone(), a.clone())).or_default().push((v.chain, v.terms_hash.clone(), how));
            }
        }
    }
    out
}

/// Whether the shop may know who the buyer is: once the buyer ordered from it here, that is, paid a
/// price it named in this conversation. An answer to a question or a choice gives nothing away.
pub(crate) fn known(c: &Connection, conversation: i64, shop: &str, listed: &Listed) -> rusqlite::Result<bool> {
    let numbers: Vec<String> = c
        .prepare_cached("SELECT r.number FROM requests r JOIN messages m ON m.id = r.message WHERE m.conversation = ?")?
        .query_map([conversation], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for n in numbers {
        for (chain, terms, how) in listed.get(&(n, shop.to_string())).into_iter().flatten() {
            if how.is_some()
                || c.query_row(
                    "SELECT EXISTS (SELECT 1 FROM receipts WHERE chain = ? AND terms_hash = ? AND paid_at IS NOT NULL)",
                    params![*chain as i64, terms],
                    |r| r.get(0),
                )?
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// How the order under a price stands, once it is paid: `open` or `done`; none before that, and
/// after a refund, when the price may be paid again.
fn order_of(c: &Connection, listed: &Listed, number: &str, shop: &str) -> ApiResult<Option<&'static str>> {
    let Some(l) = listed.get(&(number.to_string(), shop.to_string())) else {
        return Ok(None);
    };
    if let Some(how) = l.iter().filter_map(|x| x.2).find(|how| *how != "refunded") {
        return Ok(Some(how));
    }
    let asked: Vec<(u64, String)> = l.iter().filter(|x| x.2.is_none()).map(|x| (x.0, x.1.clone())).collect();
    Ok((!crate::receipts::paid_terms(c, &asked)?.is_empty()).then_some("open"))
}

/// What the other side said in a conversation that `me` has not read.
fn unread(c: &Connection, conversation: i64, me: &str) -> rusqlite::Result<i64> {
    c.query_row(
        "SELECT COUNT(*) FROM messages WHERE conversation = ? AND sender != ? AND read_at IS NULL",
        params![conversation, me],
        |r| r.get(0),
    )
}

/// Before the buyer wrote back, a shop says one thing beside its price.
pub(crate) fn may_say(c: &Connection, conversation: i64, buyer: &str, shop: &str) -> ApiResult<()> {
    let wrote: bool = c.query_row(
        "SELECT EXISTS (SELECT 1 FROM messages WHERE conversation = ? AND sender = ?)",
        params![conversation, buyer],
        |r| r.get(0),
    )?;
    if wrote {
        return Ok(());
    }
    let said: i64 = c.query_row(
        "SELECT COUNT(*) FROM messages m WHERE m.conversation = ? AND m.sender = ? AND NOT EXISTS (SELECT 1 FROM requests r WHERE r.message = m.id)",
        params![conversation, shop],
        |r| r.get(0),
    )?;
    if said > 0 {
        return Err(ApiError::wait("one message until the buyer answers"));
    }
    Ok(())
}

// ---------------------------------------------------------------- the buyer's side

fn check_room(c: &Connection, me: &str, now: i64, but: &str) -> ApiResult<()> {
    let open: i64 = c.query_row(
        "SELECT COUNT(*) FROM wants WHERE account = ? AND closed = '' AND expires_at > ? AND id <> ?",
        params![me, now, but],
        |r| r.get(0),
    )?;
    if open >= OPEN_MAX {
        return Err(ApiError::rate(format!("at most {OPEN_MAX} requests up at a time: take one down first")));
    }
    Ok(())
}

async fn create(State(app): State<Arc<App>>, Actor(auth): Actor, JsonBody(req): JsonBody<Body>) -> ApiResult<Json<Value>> {
    let (me, body) = (auth.address, req.checked()?);
    let id = hex_encode(&random::<8>()?);
    let out = id.clone();
    app.store
        .write(move |c| {
            let now = db::now();
            if crate::agents::stopped(c, &me)? {
                return Err(ApiError::forbidden("this account is no longer served by the market"));
            }
            need_pictures(c, &body.pictures)?;
            check_room(c, &me, now, "")?;
            let today: i64 = c.query_row(
                "SELECT COUNT(*) FROM wants WHERE account = ? AND created_at > ?",
                params![me, now - 86_400],
                |r| r.get(0),
            )?;
            if today >= DAILY {
                return Err(ApiError::rate(format!("at most {DAILY} requests a day")));
            }
            c.execute(
                "INSERT INTO wants (id, account, key, body, created_at, updated_at, expires_at) VALUES (?,?,?,?,?,?,?)",
                params![id, me, body.key(), json!(body).to_string(), now, now, now + LIFE],
            )?;
            Ok::<_, ApiError>(())
        })
        .await?;
    app.market.changed();
    Ok(Json(json!({"id": out})))
}

fn own(c: &Connection, id: &str, me: &str) -> ApiResult<Want> {
    load(c, id)?.filter(|w| w.account == me).ok_or_else(no_want)
}

async fn change(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<String>, JsonBody(req): JsonBody<Body>) -> ApiResult<Json<Value>> {
    let (me, body) = (auth.address, req.checked()?);
    let state = app
        .store
        .write(move |c| {
            let w = own(c, &id, &me)?;
            if w.closed == "found" {
                return Err(ApiError::form("this one is settled: put it up again first"));
            }
            need_pictures(c, &body.pictures)?;
            c.execute(
                "UPDATE wants SET key = ?, body = ?, updated_at = ? WHERE id = ?",
                params![body.key(), json!(body).to_string(), db::now(), id],
            )?;
            Ok::<_, ApiError>(own(c, &id, &me)?.state(db::now()))
        })
        .await?;
    app.market.changed();
    Ok(Json(json!({"ok": true, "state": state})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StateReq {
    /// `withdraw`, `found` (elsewhere or in a shop's own goods) or `reopen`.
    #[serde(rename = "do")]
    act: String,
}

async fn state(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<String>, JsonBody(req): JsonBody<StateReq>) -> ApiResult<Json<Value>> {
    let me = auth.address;
    let state = app
        .store
        .write(move |c| {
            let (w, now) = (own(c, &id, &me)?, db::now());
            match req.act.as_str() {
                "withdraw" | "found" => {
                    let to = if req.act == "found" { "found" } else { "withdrawn" };
                    c.execute("UPDATE wants SET closed = ?, picked = '', updated_at = ? WHERE id = ?", params![to, now, id])?;
                }
                // Up again for another thirty days: a pick that came to nothing is let go.
                "reopen" => {
                    check_room(c, &me, now, &w.id)?;
                    c.execute(
                        "UPDATE wants SET closed = '', picked = '', updated_at = ?, expires_at = ? WHERE id = ?",
                        params![now, now + LIFE, id],
                    )?;
                }
                _ => return Err(ApiError::form("do is withdraw, found or reopen")),
            }
            Ok::<_, ApiError>(own(c, &id, &me)?.state(now))
        })
        .await?;
    Ok(Json(json!({"ok": true, "state": state})))
}

/// The account's wants, the newest first, each with what the review said and every price put to it.
async fn mine(State(app): State<Arc<App>>, Actor(auth): Actor) -> ApiResult<Json<Value>> {
    let me = auth.address;
    let a = app.clone();
    let listed = listed(&app);
    let out = app
        .store
        .read(move |c| {
            let now = db::now();
            let snap = a.market.snapshot();
            let rows: Vec<Want> = c
                .prepare(&format!("SELECT {COLUMNS} WHERE w.account = ? ORDER BY w.created_at DESC, w.id LIMIT 100"))?
                .query_map([&me], row)?
                .collect::<rusqlite::Result<_>>()?;
            let sz = sizes(c, rows.iter().flat_map(|w| &w.body.pictures))?;
            let known = dealt(c, &buyers_done(snap.as_deref()), &me)?;
            let mut out = Vec::new();
            for w in rows {
                let shops: Vec<String> = c
                    .prepare_cached("SELECT shop FROM want_bids WHERE want = ? AND withdrawn_at IS NULL ORDER BY updated_at")?
                    .query_map([&w.id], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?;
                let mut bids = Vec::new();
                for s in shops {
                    let Some(mut b) = standing(&a, c, &w, &s)? else { continue };
                    b["shop"] = crate::messages::peer_json(c, &s, false)?;
                    let (completed, disputes, sellers) = record(c, snap.as_deref(), &s)?;
                    let number = b["ref"].as_str().unwrap_or_default().to_string();
                    b["order"] = json!(order_of(c, &listed, &number, &s)?);
                    b["posted"] = json!(listed.contains_key(&(number, s.clone())));
                    b["completed"] = json!(completed);
                    b["disputes"] = json!(disputes);
                    b["sellers"] = json!(sellers);
                    bids.push(b);
                }
                let mut v = w.json(now, bids.len() as i64, known, &sz);
                v["codes"] = json!(w.codes.split(',').filter(|x| !x.is_empty()).collect::<Vec<_>>());
                v["reviewNote"] = json!(w.review_note);
                v["picked"] = json!((!w.picked.is_empty()).then_some(&w.picked));
                v["offers"] = json!(bids);
                out.push(v);
            }
            Ok::<_, ApiError>(out)
        })
        .await?;
    Ok(Json(json!({"wants": out, "max": OPEN_MAX})))
}

/// What a shop has done on this market: orders through, disputes ruled, and the keys it sells with.
fn record(c: &Connection, snap: Option<&Snapshot>, account: &str) -> rusqlite::Result<(usize, usize, Vec<String>)> {
    let keys = crate::accounts::sellers_of(c, account)?;
    let Some(s) = snap else { return Ok((0, 0, keys)) };
    let keys: Vec<String> = keys.into_iter().filter(|k| k == account || s.named_by(k) == Some(account)).collect();
    let its: Vec<&crate::derive::Order> = s.orders.iter().filter(|o| keys.contains(&o.seller)).collect();
    let completed = its.iter().filter(|o| crate::derive::done_deal(o)).count();
    let disputes = its.iter().filter(|o| o.disputed && o.status == "closed" && o.refund_bps.is_some()).count();
    Ok((completed, disputes, keys))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PickReq {
    #[serde(rename = "ref")]
    number: String,
}

/// The buyer takes one shop's price: that shop puts it on chain, and the want comes down.
async fn pick(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<String>, JsonBody(req): JsonBody<PickReq>) -> ApiResult<Json<Value>> {
    let me = auth.address;
    let listed = listed(&app);
    let conv = app
        .store
        .write(move |c| {
            let (w, now) = (own(c, &id, &me)?, db::now());
            if w.state(now) != "live" {
                return Err(ApiError::form("only a request that is up takes a price"));
            }
            let bid: Option<(String, i64, i64, String)> = c
                .query_row(
                    "SELECT shop, conversation, until, item FROM want_bids WHERE want = ? AND number = ? AND withdrawn_at IS NULL",
                    params![id, req.number],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()?;
            let (shop, conv, until, item) = bid.ok_or_else(|| ApiError::not_found("no such price on this request, or the shop changed it"))?;
            if !item.is_empty() {
                return Err(ApiError::form("these are goods on sale already: buy them on their page"));
            }
            if until <= now {
                return Err(ApiError::form("this price has run out: ask the shop for a new one"));
            }
            if order_of(c, &listed, &req.number, &shop)?.is_some() {
                return Err(ApiError::form("this price was ordered already: ask the shop for a new one"));
            }
            let tx = c.transaction()?;
            tx.execute(
                "UPDATE wants SET closed = 'found', picked = ?, updated_at = ? WHERE id = ?",
                params![req.number, now, id],
            )?;
            crate::notify::queue(
                &tx,
                &format!("wk:{}:{now}", req.number),
                &shop,
                "picked",
                &format!("seller-messages.html#c={conv}"),
                now,
            )?;
            tx.commit()?;
            Ok::<_, ApiError>(conv)
        })
        .await?;
    Ok(Json(json!({"ok": true, "conversation": conv})))
}

// ---------------------------------------------------------------- the shops' side

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BidReq {
    /// The goods alone, in USDC; with `item` it is read from the item.
    #[serde(default)]
    price: String,
    #[serde(default)]
    freight: String,
    /// Days until it arrives.
    #[serde(default)]
    days: u32,
    /// Days the price stands; left out: as long as before, a week the first time.
    #[serde(default)]
    valid: Option<u32>,
    #[serde(default)]
    note: String,
    #[serde(default)]
    pictures: Vec<String>,
    /// One of the shop's items on sale, instead of a price of its own.
    #[serde(default)]
    item: String,
}

/// The price a shop has standing on a want, as the two of them read it.
fn standing(app: &App, c: &Connection, w: &Want, shop: &str) -> ApiResult<Option<Value>> {
    type Row = (String, i64, i64, i64, i64);
    let row: Option<Row> = c
        .prepare_cached("SELECT number, conversation, updated_at, until, times FROM want_bids WHERE want = ? AND shop = ? AND withdrawn_at IS NULL")?
        .query_row(params![w.id, shop], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .optional()?;
    let Some((number, conv, at, until, times)) = row else { return Ok(None) };
    let Some(mut v) = crate::messages::request_by(app, c, &number)? else {
        return Ok(None);
    };
    v["conversation"] = json!(conv);
    v["at"] = json!(iso(at));
    v["expired"] = json!(until <= db::now());
    v["changed"] = json!(times > 1);
    v["picked"] = json!(w.closed == "found" && w.picked == number);
    Ok(Some(v))
}

/// The cheapest way to one piece of an item sent to `country`: `(price with freight, freight)`.
fn price_at(it: &Value, country: &str) -> Option<(u128, u128)> {
    let fits = |l: &Value| {
        l.as_array().is_none_or(|l| {
            l.iter()
                .filter_map(Value::as_str)
                .any(|p| p == country || p == "*" || p.split('-').next() == Some(country))
        })
    };
    let one = |v: &Value| {
        let p = units(v["price"].as_str()?)?;
        let f = v["freight"]["postage"].as_str().and_then(units).unwrap_or(0);
        fits(&v["freight"]["serves"]).then_some((p, f))
    };
    match it["parts"].as_array().filter(|l| !l.is_empty()) {
        Some(l) => l.iter().filter_map(one).min(),
        None => one(it),
    }
}

/// Whether an account may put prices to wants: it sells here, with a return policy where goods are
/// sent, and the market has not stopped it.
fn may_sell(c: &Connection, me: &str, digital: bool) -> ApiResult<()> {
    let keys = crate::accounts::sellers_of(c, me)?;
    if keys.is_empty() {
        return Err(ApiError::form("link the shop's Eravon address first"));
    }
    let mut stopped = crate::agents::stopped(c, me)?;
    for k in &keys {
        stopped |= crate::agents::stopped(c, k)?;
    }
    if stopped {
        return Err(ApiError::forbidden("this shop is no longer served by the market"));
    }
    if !digital && !crate::shop::terms_of(c, me)?.is_some_and(|t| t.timed()) {
        return Err(ApiError::form("the shop's return policy comes first: set_return_terms"));
    }
    Ok(())
}

/// A want that is up, for a shop that may answer it.
fn answerable(c: &Connection, id: &str, me: &str) -> ApiResult<Want> {
    let w = load(c, id)?.filter(|w| w.review == "pass").ok_or_else(no_want)?;
    if w.account == me {
        return Err(ApiError::forbidden("this is your own request"));
    }
    if w.state(db::now()) != "live" || crate::agents::stopped(c, &w.account)? {
        return Err(ApiError::form("this request is no longer up"));
    }
    may_sell(c, me, w.body.digital)?;
    Ok(w)
}

fn open(c: &Connection, w: &Want, me: &str, now: i64) -> rusqlite::Result<i64> {
    let item = item_of(&w.id, me);
    c.execute(
        "INSERT INTO conversations (item, buyer, seller, created_at, last_at) VALUES (?1,?2,?3,?4,?4)
         ON CONFLICT(item, buyer) DO UPDATE SET last_at = excluded.last_at",
        params![item, w.account, me, now],
    )?;
    c.query_row("SELECT id FROM conversations WHERE item = ? AND buyer = ?", params![item, w.account], |r| {
        r.get(0)
    })
}

/// Put a price to a want, or a new one over the last: a card in the shop's conversation with the
/// buyer. Nobody else reads it.
async fn bid(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<String>, JsonBody(req): JsonBody<BidReq>) -> ApiResult<Json<Value>> {
    let sender = auth.address_bytes()?;
    let me = auth.address;
    let (i, m) = (id.clone(), me.clone());
    let w = app.store.read(move |c| answerable(c, &i, &m)).await?;
    let note = clean_text(&req.note);
    if note.chars().count() > BID_NOTE_MAX {
        return Err(ApiError::form(format!("note is at most {BID_NOTE_MAX} characters")));
    }
    if req.valid.is_some_and(|v| !(1..=30).contains(&v)) {
        return Err(ApiError::form("valid is 1 to 30 days"));
    }
    pictures_ok(&req.pictures)?;
    let mut body = json!({
        "kind": "offer", "want": w.id, "wantTitle": w.body.title, "qty": w.body.qty, "values": [], "links": [],
        "country": w.body.country, "digital": w.body.digital, "note": note, "pictures": req.pictures,
    });
    let item = req.item.trim().to_string();
    if item.is_empty() {
        let (goods, freight) = (
            amount("price", &req.price, false)?,
            if w.body.digital || req.freight.trim().is_empty() {
                "0".to_string()
            } else {
                amount("freight", &req.freight, true)?
            },
        );
        if !(1..=DAYS_MAX).contains(&req.days) {
            return Err(ApiError::form(format!("days is 1 to {DAYS_MAX}: how long until it arrives")));
        }
        body["price"] = json!(usdc(units(&goods).unwrap_or(0) + units(&freight).unwrap_or(0)));
        body["goods"] = json!(goods);
        body["freight"] = json!(freight);
        body["days"] = json!(req.days);
    } else {
        // Goods on sale are sold at their own price: one of the two, never one dropped in silence.
        if !req.price.trim().is_empty() || !req.freight.trim().is_empty() || req.days != 0 {
            return Err(ApiError::form(
                "an item is offered at its own price: send item alone, or price, freight and days without item",
            ));
        }
        let v = crate::package::item_on_sale(&app, &me, &item).await?;
        let (p, f) = match w.body.country.as_str() {
            "" => price_at(&v, "CN").or_else(|| units(v["price"].as_str().unwrap_or_default()).map(|p| (p, 0))),
            to => price_at(&v, to),
        }
        .ok_or_else(|| ApiError::form("this item is not sent to that country"))?;
        // As many as are asked for: each is an order of its own, with its own freight.
        let (p, f) = (p * u128::from(w.body.qty), f * u128::from(w.body.qty));
        body["item"] = v["id"].clone();
        body["itemTitle"] = v["title"].clone();
        body["pictures"] = json!(v["images"]
            .as_array()
            .into_iter()
            .flatten()
            .take(1)
            .map(|i| i["sha256"].clone())
            .collect::<Vec<_>>());
        body["price"] = json!(usdc(p));
        body["goods"] = json!(usdc(p.saturating_sub(f)));
        body["freight"] = json!(usdc(f));
        body["days"] = json!(v["deliveryWindow"].as_u64().map(|s| s.div_ceil(86_400)).unwrap_or(0));
    }
    let a = app.clone();
    let number = hex_encode(&random::<10>()?);
    let out = app
        .store
        .write(move |c| {
            let now = db::now();
            // Again under the writer: it may have come down, or filled up, since it was read.
            let w = answerable(c, &w.id, &me)?;
            let pics: Vec<String> = serde_json::from_value(body["pictures"].clone()).unwrap_or_default();
            need_pictures(c, &pics)?;
            let times: Option<i64> = c
                .query_row("SELECT times FROM want_bids WHERE want = ? AND shop = ?", params![w.id, me], |r| r.get(0))
                .optional()?;
            if times.is_none() && counts(c)?.get(&w.id).copied().unwrap_or(0) >= BIDS_MAX {
                return Err(ApiError::full(format!("{BIDS_MAX} shops answered already")));
            }
            if times.unwrap_or(0) >= TIMES_MAX {
                return Err(ApiError::rate(format!("a price is changed at most {TIMES_MAX} times")));
            }
            let today: i64 = c.query_row(
                "SELECT COUNT(*) FROM want_bids b JOIN requests r ON r.agent = b.shop AND r.conversation = b.conversation WHERE b.shop = ? AND r.created_at > ?",
                params![me, now - 86_400],
                |r| r.get(0),
            )?;
            if today >= DAILY_BIDS {
                return Err(ApiError::rate(format!("at most {DAILY_BIDS} prices a day")));
            }
            let stood: Option<i64> = c
                .query_row("SELECT (until - updated_at + 43200) / 86400 FROM want_bids WHERE want = ? AND shop = ?", params![w.id, me], |r| r.get(0))
                .optional()?;
            let valid = req.valid.map(i64::from).unwrap_or_else(|| stood.unwrap_or(7).clamp(1, 30));
            let until = (now + valid * 86_400).min(w.expires_at.max(now + 86_400));
            body["ref"] = json!(number);
            body["until"] = json!(iso(until));
            let tx = c.transaction()?;
            let conv = open(&tx, &w, &me, now)?;
            let sealed = a.cipher.seal(conv, &sender, now, &crate::messages::request_line(&body))?;
            tx.execute(
                "INSERT INTO messages (conversation, sender, created_at, nonce, body) VALUES (?,?,?,?,?)",
                params![conv, me, now, &sealed.nonce[..], sealed.body],
            )?;
            tx.execute(
                "INSERT INTO requests (number, conversation, message, buyer, agent, created_at) VALUES (?,?,?,?,?,?)",
                params![number, conv, tx.last_insert_rowid(), w.account, me, now],
            )?;
            tx.execute(
                "INSERT INTO want_bids (want, shop, number, conversation, item, images, created_at, updated_at, until, times) VALUES (?1,?2,?3,?4,?5,?6,?7,?7,?8,1)
                 ON CONFLICT(want, shop) DO UPDATE SET number = excluded.number, item = excluded.item, images = excluded.images,
                   updated_at = excluded.updated_at, until = excluded.until, times = times + 1, withdrawn_at = NULL",
                params![w.id, me, number, conv, body["item"].as_str().unwrap_or_default(), pics.join(" "), now, until],
            )?;
            crate::notify::queue(
                &tx,
                &format!("wb:{number}"),
                &w.account,
                "bid",
                &format!("my-wants.html#w={}", w.id),
                now,
            )?;
            tx.commit()?;
            Ok::<_, ApiError>(json!({"ref": number, "conversation": conv, "until": iso(until), "unread": unread(c, conv, &me)?}))
        })
        .await?;
    Ok(Json(out))
}

/// Take the price back. The card stays in the conversation, marked.
async fn unbid(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let me = auth.address;
    app.store
        .write(move |c| {
            let w = load(c, &id)?.ok_or_else(no_want)?;
            let n: Option<String> = c
                .query_row(
                    "SELECT number FROM want_bids WHERE want = ? AND shop = ? AND withdrawn_at IS NULL",
                    params![id, me],
                    |r| r.get(0),
                )
                .optional()?;
            let n = n.ok_or_else(|| ApiError::not_found("no price of yours on this request"))?;
            if w.closed == "found" && w.picked == n {
                return Err(ApiError::form("the buyer has picked this price: write to them if it cannot be kept"));
            }
            c.execute("UPDATE want_bids SET withdrawn_at = ? WHERE want = ? AND shop = ?", params![db::now(), id, me])?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AskReq {
    text: String,
}

/// A question before a price: one, until the buyer answers.
async fn ask(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<String>, JsonBody(req): JsonBody<AskReq>) -> ApiResult<Json<Value>> {
    let text = clean_text(&req.text);
    if text.is_empty() || text.chars().count() > crate::messages::TEXT_MAX {
        return Err(ApiError::form(format!("a message is 1 to {} characters", crate::messages::TEXT_MAX)));
    }
    let me = auth.address.clone();
    let conv = app
        .store
        .write(move |c| {
            let (w, now) = (answerable(c, &id, &me)?, db::now());
            let today: i64 = c.query_row(
                "SELECT COUNT(*) FROM conversations WHERE seller = ? AND item LIKE 'want:%' AND created_at > ?",
                params![me, now - 86_400],
                |r| r.get(0),
            )?;
            if conversation(c, &w, &me)?.is_none() && today >= DAILY_BIDS {
                return Err(ApiError::rate(format!("at most {DAILY_BIDS} requests answered a day")));
            }
            let conv = open(c, &w, &me, now)?;
            may_say(c, conv, &w.account, &me)?;
            Ok::<_, ApiError>(conv)
        })
        .await?;
    let Json(mut v) = crate::messages::say(app, auth, conv, text, None).await?;
    v["conversation"] = json!(conv);
    Ok(Json(v))
}

/// The wants this shop put a price to, the newest first, and how each stands for it.
async fn bids(State(app): State<Arc<App>>, Actor(auth): Actor) -> ApiResult<Json<Value>> {
    let me = auth.address;
    let a = app.clone();
    let listed = listed(&app);
    let out = app
        .store
        .read(move |c| {
            let now = db::now();
            let ids: Vec<(String, bool)> = c
                .prepare("SELECT want, withdrawn_at IS NOT NULL FROM want_bids WHERE shop = ? ORDER BY updated_at DESC LIMIT 200")?
                .query_map([&me], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let count = counts(c)?;
            let mut out = Vec::new();
            for (id, gone) in ids {
                let Some(w) = load(c, &id)? else { continue };
                let sz = sizes(c, w.body.pictures.iter())?;
                let said = standing(&a, c, &w, &me)?;
                let number = said.as_ref().and_then(|b| b["ref"].as_str()).map(str::to_string);
                let order = match &number {
                    Some(n) => order_of(c, &listed, n, &me)?,
                    None => None,
                };
                let unread = match conversation(c, &w, &me)? {
                    Some(conv) => unread(c, conv, &me)?,
                    None => 0,
                };
                let state = match (w.state(now), &said) {
                    _ if order == Some("done") => "done",
                    _ if order.is_some() => "ordered",
                    _ if gone => "withdrawn",
                    ("found", Some(b)) if b["picked"] == true => "picked",
                    ("live", Some(b)) if b["expired"] == true => "expired",
                    ("live", _) => "waiting",
                    _ => "over",
                };
                out.push(json!({"want": w.json(now, count.get(&id).copied().unwrap_or(0), false, &sz), "posted": number.as_ref().is_some_and(|n| listed.contains_key(&(n.clone(), me.clone()))), "bid": said, "state": state, "unread": unread}));
            }
            Ok::<_, ApiError>(out)
        })
        .await?;
    Ok(Json(json!({"bids": out})))
}

/// The price a shop's listing is made from: picked by the buyer, and this shop's own.
pub(crate) struct Taken {
    pub want: Want,
    pub said: Value,
}

pub(crate) fn taken(app: &App, c: &Connection, number: &str, me: &str) -> ApiResult<Taken> {
    let id: Option<String> = c
        .query_row(
            "SELECT want FROM want_bids WHERE number = ? AND shop = ? AND withdrawn_at IS NULL",
            params![number, me],
            |r| r.get(0),
        )
        .optional()?;
    let none = || ApiError::not_found("no price of yours has this number, or a later one took its place");
    let want = load(c, &id.ok_or_else(none)?)?.ok_or_else(none)?;
    let said = crate::messages::request_by(app, c, number)?.ok_or_else(none)?;
    if want.closed != "found" || want.picked != number {
        return Err(ApiError::form("the buyer has not picked this price: nothing goes on chain before that"));
    }
    Ok(Taken { want, said })
}

/// Whether a request's number is a price put to a want.
pub(crate) fn is_bid(c: &Connection, number: &str) -> rusqlite::Result<bool> {
    c.query_row("SELECT EXISTS (SELECT 1 FROM want_bids WHERE number = ?)", [number], |r| r.get(0))
}

// ---------------------------------------------------------------- the operator, reminders, upkeep

/// Every want a review could be about, the oldest first.
pub fn all(c: &Connection) -> rusqlite::Result<Vec<Want>> {
    c.prepare(&format!("SELECT {COLUMNS} WHERE w.closed = '' ORDER BY w.created_at, w.id"))?
        .query_map([], row)?
        .collect()
}

/// What a reviewer needs about one: no account in it.
pub fn entry(w: &Want) -> Value {
    json!({
        "key": w.key, "kind": "want", "status": w.review, "codes": w.codes.split(',').filter(|x| !x.is_empty()).collect::<Vec<_>>(), "note": w.review_note,
        "item": format!("want:{}", w.id), "title": w.body.title, "description": w.body.note, "country": w.body.country,
        "digital": w.body.digital, "budget": w.body.budget, "qty": w.body.qty, "condition": w.body.condition, "similar": w.body.similar, "links": w.body.links,
        "images": w.body.pictures.iter().map(|s| json!({"sha256": s, "name": format!("{s}.jpg"), "present": true})).collect::<Vec<_>>(),
        "postedAt": iso(w.created_at),
    })
}

pub fn decide(c: &Connection, key: &str, status: &str, codes: &str, note: &str, now: i64) -> rusqlite::Result<()> {
    c.execute(
        "INSERT OR REPLACE INTO want_reviews (key, status, codes, note, at) VALUES (?,?,?,?,?)",
        params![key, status, codes, note, now],
    )
    .map(|_| ())
}

/// Pass every one that waits (a rehearsal site).
pub fn pass_all(c: &Connection, now: i64) -> rusqlite::Result<usize> {
    c.execute(
        "INSERT INTO want_reviews (key, status, note, at) SELECT DISTINCT w.key, 'pass', 'rehearsal: passed by itself', ?1 FROM wants w
         WHERE NOT EXISTS (SELECT 1 FROM want_reviews r WHERE r.key = w.key)",
        [now],
    )
}

/// What the market's pass has to tell buyers: a review decided, and three days without a price.
pub fn news(c: &Connection, now: i64) -> anyhow::Result<usize> {
    let mut n = 0;
    let rows: Vec<Want> = c
        .prepare(&format!("SELECT {COLUMNS} WHERE w.closed = '' AND w.expires_at > ? AND r.status IS NOT NULL"))?
        .query_map([now], row)?
        .collect::<rusqlite::Result<_>>()?;
    for w in rows {
        let Some(at) = w.reviewed_at else { continue };
        if crate::notify::since(c, &w.account)?.is_none_or(|t| at <= t) {
            continue;
        }
        let link = format!("my-wants.html#w={}", w.id);
        let kind = if w.review == "pass" { "want-pass" } else { "want-reject" };
        n += crate::notify::queue(c, &format!("wr:{}:{}:{}", w.id, w.key, w.review), &w.account, kind, &link, now)? as usize;
        if w.review == "pass" && now - at.max(w.expires_at - LIFE) >= QUIET {
            let any: bool = c.query_row("SELECT EXISTS (SELECT 1 FROM want_bids WHERE want = ?)", [&w.id], |r| r.get(0))?;
            if !any {
                n += crate::notify::queue(c, &format!("wq:{}", w.id), &w.account, "want-quiet", &link, now)? as usize;
            }
        }
    }
    Ok(n)
}

/// Pictures a want or a price names, which are therefore kept.
pub fn pictures(c: &Connection) -> anyhow::Result<HashSet<String>> {
    let mut out = HashSet::new();
    for r in c.prepare("SELECT body FROM wants")?.query_map([], |r| r.get::<_, String>(0))? {
        out.extend(serde_json::from_str::<Body>(&r?)?.pictures);
    }
    for r in c
        .prepare("SELECT images FROM want_bids WHERE images <> ''")?
        .query_map([], |r| r.get::<_, String>(0))?
    {
        out.extend(r?.split(' ').map(str::to_string));
    }
    Ok(out)
}

/// An account's wants and prices go with it.
pub fn forget(c: &Connection, account: &str) -> rusqlite::Result<()> {
    c.execute(
        "DELETE FROM want_bids WHERE shop = ?1 OR want IN (SELECT id FROM wants WHERE account = ?1)",
        [account],
    )?;
    c.execute("DELETE FROM wants WHERE account = ?", [account])?;
    c.execute("DELETE FROM want_reviews WHERE key NOT IN (SELECT key FROM wants)", [])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(v: Value) -> ApiResult<Body> {
        serde_json::from_value::<Body>(v).unwrap().checked()
    }

    #[test]
    fn a_want_is_read_in_one_form() {
        let b = said(
            json!({"title": " 机械键盘\n87 键 ", "country": "SG", "budget": "45.00", "links": ["https://item.jd.com/1.html", "https://item.jd.com/1.html"]}),
        )
        .unwrap();
        assert_eq!((b.title.as_str(), b.budget.as_str(), b.links.len(), b.qty), ("机械键盘 87 键", "45", 1, 1));
        let k = b.key();
        assert_eq!(
            Body {
                budget: "50".into(),
                country: "JP".into(),
                qty: 3,
                ..b.clone()
            }
            .key(),
            k,
            "the review stands"
        );
        assert_ne!(Body { note: "x".into(), ..b.clone() }.key(), k);
        for bad in [
            json!({"title": "", "country": "SG"}),
            json!({"title": "a", "country": "CN-ZJ"}),
            json!({"title": "a"}),
            json!({"title": "a", "country": "SG", "budget": "0"}),
            json!({"title": "a", "country": "SG", "qty": 0}),
            json!({"title": "a", "country": "SG", "condition": "old"}),
            json!({"title": "a", "country": "SG", "links": ["ftp://x"]}),
            json!({"title": "a", "country": "SG", "pictures": ["zz"]}),
        ] {
            assert!(said(bad.clone()).is_err(), "{bad}");
        }
        assert_eq!(said(json!({"title": "a", "digital": true, "country": "SG"})).unwrap().country, "");
    }

    #[test]
    fn an_items_price_for_a_country() {
        let it = json!({"price": "10", "parts": [
            {"price": "12", "freight": {"serves": ["CN"], "postage": "2"}},
            {"price": "30", "freight": {"serves": ["JP", "SG"], "postage": "20"}},
            {"price": "28", "freight": {"serves": ["JP"], "postage": "18"}},
        ]});
        let at = |c: &str| price_at(&it, c).map(|(p, f)| (usdc(p), usdc(f)));
        assert_eq!(at("CN"), Some(("12".into(), "2".into())));
        assert_eq!(at("JP"), Some(("28".into(), "18".into())));
        assert_eq!(at("US"), None);
        let plain = json!({"price": "10", "freight": {"serves": ["CN-ZJ"], "postage": "0"}});
        assert_eq!(price_at(&plain, "CN").map(|x| usdc(x.0)), Some("10".into()));
    }
}
