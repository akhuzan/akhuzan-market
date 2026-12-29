//! What happens to the goods between the case opening and the delivery (spec §5.13): the steps
//! the buying agent or the shop reports, and the parcels goods orders are packed into.
//!
//! A step is what the agent or the shop says, shown to the buyer as such: it moves no money, and in a
//! dispute the case messages in Eravon are what counts. A parcel names goods orders of one
//! buyer in one agent's warehouse; the freight quote on chain names the parcel, so the
//! freight order, its goods orders and their steps are found from each other.

use anyhow::anyhow;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crate::app::App;
use crate::auth::Actor;
use crate::crypto::{hex_encode, random};
use crate::db::{self, iso};
use crate::derive::{Order, PostingView, Snapshot};
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::eth;
use crate::messages::{clean_text, sender_bytes};

/// Every step, in the order they come. `lost` stands where `received` would: a parcel on its
/// way has one end or the other.
pub const STEPS: [&str; 8] = ["ordered", "shipped", "stored", "checked", "sent", "customs", "received", "lost"];
/// Goods orders in one parcel.
pub const PARCEL_MAX: usize = 20;
const NOTE_MAX: usize = 200;
const NUMBER_MAX: usize = 40;
const LINK_MAX: usize = 300;
/// Requests looked at for one account, the newest.
const REQUESTS_MAX: i64 = 500;

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/buying", get(buying))
        .route("/progress", put(report).delete(retract))
        .route("/parcels", post(pack))
        .route("/parcels/{number}", delete(unpack))
}

/// The steps an order has: `own` for a shop's own goods, else by what its quote covers,
/// `home`, `all`, `goods` or `freight`. A digital delivery has none.
pub fn steps_of(kind: &str) -> &'static [&'static str] {
    match kind {
        "own" => &["shipped", "received", "lost"],
        "home" => &["ordered", "shipped", "received", "lost"],
        "all" => &["ordered", "stored", "checked", "sent", "customs", "received", "lost"],
        "goods" => &["ordered", "stored", "checked"],
        "freight" => &["sent", "customs", "received", "lost"],
        _ => &[],
    }
}

fn kind_of(v: &PostingView) -> &str {
    match v.ship["stage"].as_str() {
        Some(s) => s,
        None if v.digital => "digital",
        None if v.source.is_null() => "own",
        None => "home",
    }
}

/// What kind of thing an order is for, as `kind_of` names it.
pub(crate) fn kind_in<'a>(s: &'a Snapshot, o: &crate::derive::Order) -> &'a str {
    posting_of(s, o).map(kind_of).unwrap_or("own")
}

/// One buying request: its number, the two sides, the conversation and the message it is in.
#[derive(Clone, Debug)]
pub(crate) struct Asked {
    pub(crate) id: i64,
    message: i64,
    number: String,
    pub(crate) buyer: String,
    agent: String,
}

/// The state of the chains the answers are given from: the newest blocks where they are read.
fn on_chain<T>(app: &App, f: impl FnOnce(&Snapshot, Option<&crate::market::Live>) -> ApiResult<T>) -> ApiResult<T> {
    if app.cfg.sample {
        return Err(ApiError::form("the sample edition has no orders on chain"));
    }
    let (live, snap) = (app.market.live(), app.market.snapshot());
    let s = live
        .as_ref()
        .map(|l| &l.snap)
        .or(snap.as_deref())
        .ok_or_else(|| ApiError::from(anyhow!("no snapshot yet")))?;
    f(s, live.as_deref())
}

/// The posting an order was opened under.
fn posting_of<'a>(s: &'a Snapshot, o: &Order) -> Option<&'a PostingView> {
    s.postings.iter().find(|v| v.chain == o.chain && v.terms_hash == o.terms_hash)
}

/// What one order's posting says about it, taken out of the snapshot for the database's thread.
pub(crate) struct Named {
    pub(crate) chain: u64,
    pub(crate) address: String,
    /// The request its quote answers; None for goods bought from the catalog.
    pub(crate) number: Option<String>,
    pub(crate) account: String,
    seller: String,
    pub(crate) buyer: String,
    pub(crate) kind: String,
    to: String,
    pub(crate) closed: bool,
    pub(crate) status: &'static str,
    /// The end of the time to confirm, once delivered.
    pub(crate) confirm_by: Option<i64>,
    /// When it was brought before the judge, while it is there.
    pub(crate) disputed: Option<i64>,
    /// What the terms promise of returns.
    pub(crate) promise: crate::pledge::Promise,
}

pub(crate) fn name_order(app: &App, chain: u64, address: &str) -> ApiResult<Named> {
    let address = eth::parse_address(address).ok_or_else(|| ApiError::form("order is the order's address"))?;
    on_chain(app, |s, _| {
        let none = || ApiError::not_found("no order of a shop on this market at this address");
        let o = s.orders.iter().find(|o| o.chain == chain && o.instance == address).ok_or_else(none)?;
        let v = posting_of(s, o).ok_or_else(none)?;
        Ok(Named {
            chain,
            address: address.clone(),
            number: v.quote.clone(),
            account: v.account.clone().ok_or_else(none)?,
            seller: o.seller.clone(),
            buyer: o.buyer.clone(),
            kind: kind_of(v).to_string(),
            to: v.ship["to"].as_str().unwrap_or("CN").to_string(),
            closed: o.status == "closed",
            status: o.status,
            confirm_by: crate::returns::confirm_end(o),
            disputed: crate::returns::disputed_at(o),
            promise: v.promise,
        })
    })
}

/// The request's conversation, when the quote is by the agent it went to.
pub(crate) fn asked(c: &Connection, number: &str, account: &str) -> ApiResult<Asked> {
    c.query_row(
        "SELECT conversation, buyer, agent, message FROM requests WHERE number = ? AND agent = ?",
        params![number, account],
        |r| {
            Ok(Asked {
                id: r.get(0)?,
                number: number.to_string(),
                buyer: r.get(1)?,
                agent: r.get(2)?,
                message: r.get(3)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| ApiError::not_found("no order under a quote at this address"))
}

// ---------------------------------------------------------------- steps

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReportReq {
    chain: u64,
    order: String,
    step: String,
    #[serde(default)]
    link: String,
    #[serde(default)]
    number: String,
    #[serde(default)]
    note: String,
    /// Grams, with `stored`.
    #[serde(default)]
    weight: Option<u32>,
}

async fn report(State(app): State<Arc<App>>, Actor(auth): Actor, JsonBody(req): JsonBody<ReportReq>) -> ApiResult<Json<Value>> {
    let n = name_order(&app, req.chain, &req.order)?;
    if n.account != auth.address {
        return Err(ApiError::forbidden("only this order's seller reports its progress"));
    }
    if n.closed {
        return Err(ApiError::form("the order is closed"));
    }
    let step = steps_of(&n.kind)
        .iter()
        .find(|s| **s == req.step)
        .copied()
        .ok_or_else(|| ApiError::form(format!("this order's steps are {}", steps_of(&n.kind).join(", "))))?;
    let link = req.link.trim().to_string();
    let web = link.starts_with("https://") || link.starts_with("http://");
    if !link.is_empty() && !(web && link.len() <= LINK_MAX && link.bytes().all(|b| b.is_ascii_graphic()) && crate::consts::platform_of(&link).is_some()) {
        return Err(ApiError::form(format!("link is an http(s) link of printable ASCII, at most {LINK_MAX} bytes")));
    }
    let number = req.number.trim().to_string();
    if number.len() > NUMBER_MAX || !number.bytes().all(|b| b.is_ascii_graphic() || b == b' ') {
        return Err(ApiError::form(format!("number is at most {NUMBER_MAX} characters of printable ASCII")));
    }
    let note = clean_text(&req.note);
    if note.chars().count() > NOTE_MAX {
        return Err(ApiError::form(format!("note is at most {NOTE_MAX} characters")));
    }
    if req.weight.is_some_and(|w| step != "stored" || !(1..10_000_000).contains(&w)) {
        return Err(ApiError::form("weight is grams, 1 to 9999999, with the step stored"));
    }
    if step == "stored" && n.kind == "goods" && req.weight.is_none() {
        return Err(ApiError::form("a goods order says its weight in grams when it reaches the warehouse"));
    }
    let sender = auth.address_bytes()?;
    let body = json!({"link": link, "number": number, "note": note}).to_string();
    let a = app.clone();
    app.store
        .write(move |c| {
            // An order under a quote belongs to the request's conversation; one from the
            // catalog to none, and its shop is the account the seller key and it name each other.
            let conv = match &n.number {
                Some(number) => Some(asked(c, number, &n.account)?),
                None if crate::accounts::once_bound(c, &n.account, &n.seller)? => None,
                None => return Err(ApiError::forbidden("only this order's seller reports its progress")),
            };
            let room = conv.as_ref().map(|v| v.id).unwrap_or(0);
            let now = db::now();
            let sealed = a.cipher.seal(room, &sender, now, &body)?;
            let tx = c.transaction()?;
            if step == "lost" {
                let said: Vec<String> = tx
                    .prepare("SELECT step FROM order_steps WHERE chain = ? AND address = ?")?
                    .query_map(params![n.chain as i64, n.address], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?;
                if !said.iter().any(|s| s == "shipped" || s == "sent") || said.iter().any(|s| s == "received") {
                    return Err(ApiError::form("only a parcel sent and not received can be lost"));
                }
            } else if step == "received" {
                // Found after all.
                tx.execute(
                    "DELETE FROM order_steps WHERE chain = ? AND address = ? AND step = 'lost'",
                    params![n.chain as i64, n.address],
                )?;
            }
            // Said again, a step keeps the time it was first reported: what is corrected is its
            // link or its weight, and the free storage counts from the day the goods came in.
            tx.execute(
                "INSERT INTO order_steps (chain, address, step, conversation, sender, at, sealed_at, weight, nonce, body) VALUES (?,?,?,?,?,?6,?6,?,?,?)
                 ON CONFLICT(chain, address, step) DO UPDATE SET sender = excluded.sender, sealed_at = excluded.sealed_at,
                   weight = excluded.weight, nonce = excluded.nonce, body = excluded.body",
                params![
                    n.chain as i64,
                    n.address,
                    step,
                    room,
                    n.account,
                    now,
                    req.weight,
                    &sealed.nonce[..],
                    sealed.body
                ],
            )?;
            let kind = format!("step-{step}");
            match &conv {
                Some(v) => {
                    let page = if n.kind == "own" { "orders.html" } else { "parcels.html" };
                    crate::notify::queue(&tx, &format!("s:{}:{}:{step}", n.chain, n.address), &v.buyer, &kind, page, now)?;
                }
                // The accounts that asked to hear of this buyer key's orders.
                None => {
                    for (who, _) in crate::accounts::told_of(&tx, &n.buyer, now)? {
                        crate::notify::queue(&tx, &format!("s:{}:{}:{step}:{who}", n.chain, n.address), &who, &kind, "orders.html", now)?;
                    }
                }
            }
            tx.commit()?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RetractReq {
    chain: u64,
    order: String,
    step: String,
}

/// Take back a step reported by mistake.
async fn retract(State(app): State<Arc<App>>, Actor(auth): Actor, JsonBody(req): JsonBody<RetractReq>) -> ApiResult<Json<Value>> {
    let n = name_order(&app, req.chain, &req.order)?;
    if n.account != auth.address {
        return Err(ApiError::forbidden("only this order's seller reports its progress"));
    }
    if n.closed {
        return Err(ApiError::form("the order is closed"));
    }
    app.store
        .write(move |c| {
            let packed: bool = c.query_row(
                "SELECT EXISTS (SELECT 1 FROM parcel_orders WHERE chain = ? AND address = ?)",
                params![n.chain as i64, n.address],
                |r| r.get(0),
            )?;
            if packed && req.step == "stored" {
                return Err(ApiError::form("the order is in a parcel: take the parcel apart first"));
            }
            let gone = c.execute(
                "DELETE FROM order_steps WHERE chain = ? AND address = ? AND step = ?",
                params![n.chain as i64, n.address, req.step],
            )?;
            if gone == 0 {
                return Err(ApiError::not_found("that step is not reported"));
            }
            Ok(())
        })
        .await?;
    Ok(Json(json!({"ok": true})))
}

// ---------------------------------------------------------------- parcels

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OrderRef {
    chain: u64,
    order: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PackReq {
    orders: Vec<OrderRef>,
}

/// The buyer asks for goods in the warehouse to be sent, or the agent packs them itself: one
/// parcel of one buyer's goods orders with one agent, all to one destination.
async fn pack(State(app): State<Arc<App>>, Actor(auth): Actor, JsonBody(req): JsonBody<PackReq>) -> ApiResult<Json<Value>> {
    if req.orders.is_empty() || req.orders.len() > PARCEL_MAX {
        return Err(ApiError::form(format!("a parcel holds between 1 and {PARCEL_MAX} orders")));
    }
    let mut named = Vec::new();
    let mut seen = HashSet::new();
    for o in &req.orders {
        let n = name_order(&app, o.chain, &o.order)?;
        if n.kind != "goods" || n.closed {
            return Err(ApiError::form("a parcel is packed from open goods orders"));
        }
        if !seen.insert((n.chain, n.address.clone())) {
            return Err(ApiError::form("an order is named twice"));
        }
        named.push(n);
    }
    let me = auth.address;
    let number = hex_encode(&random::<10>()?);
    let out = json!({"number": number});
    app.store
        .write(move |c| {
            let mut convs = Vec::new();
            for n in &named {
                let a = asked(c, n.number.as_deref().unwrap_or_default(), &n.account)?;
                if a.buyer != me && a.agent != me {
                    return Err(ApiError::not_found("no order under a quote at this address"));
                }
                let key = params![n.chain as i64, n.address];
                let stored: bool = c.query_row(
                    "SELECT EXISTS (SELECT 1 FROM order_steps WHERE chain = ? AND address = ? AND step = 'stored')",
                    key,
                    |r| r.get(0),
                )?;
                let packed: bool = c.query_row("SELECT EXISTS (SELECT 1 FROM parcel_orders WHERE chain = ? AND address = ?)", key, |r| r.get(0))?;
                if !stored || packed {
                    return Err(ApiError::form("every order must be in the warehouse and in no parcel yet"));
                }
                convs.push(a);
            }
            let first = &convs[0];
            if convs.iter().any(|a| a.buyer != first.buyer || a.agent != first.agent) || named.iter().any(|n| n.to != named[0].to) {
                return Err(ApiError::form("a parcel holds one buyer's orders with one agent, all to one destination"));
            }
            // The freight answers the newest of the requests the goods came from.
            let conv = convs.iter().max_by_key(|a| a.message).unwrap_or(first).clone();
            let now = db::now();
            let tx = c.transaction()?;
            tx.execute(
                "INSERT INTO parcels (number, request, buyer, agent, country, by_buyer, created_at) VALUES (?,?,?,?,?,?,?)",
                params![number, conv.number, conv.buyer, conv.agent, named[0].to, me == conv.buyer, now],
            )?;
            for n in &named {
                tx.execute(
                    "INSERT INTO parcel_orders (chain, address, parcel) VALUES (?,?,?)",
                    params![n.chain as i64, n.address, number],
                )?;
            }
            if me == conv.buyer {
                crate::notify::queue(&tx, &format!("p:{number}"), &conv.agent, "parcel", "seller-parcels.html", now)?;
            }
            tx.commit()?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(out))
}

/// Take a parcel apart, by either side, while no freight quote for it is on sale and no
/// freight order stands.
async fn unpack(State(app): State<Arc<App>>, Actor(auth): Actor, Path(number): Path<String>) -> ApiResult<Json<Value>> {
    let me = auth.address;
    let bound = on_chain(&app, |s, _| {
        Ok(s.postings.iter().any(|v| {
            v.ship["parcel"] == number.as_str()
                && (v.on_sale
                    || s.orders
                        .iter()
                        .any(|o| o.chain == v.chain && o.terms_hash == v.terms_hash && o.outcome != Some("refunded")))
        }))
    })?;
    app.store
        .write(move |c| {
            let row: Option<(String, String)> = c
                .query_row("SELECT buyer, agent FROM parcels WHERE number = ?", [&number], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            if !row.is_some_and(|(b, a)| b == me || a == me) {
                return Err(ApiError::not_found("no such parcel"));
            }
            if bound {
                return Err(ApiError::form("the freight of this parcel is quoted already"));
            }
            let tx = c.transaction()?;
            tx.execute("DELETE FROM parcel_orders WHERE parcel = ?", [&number])?;
            tx.execute("DELETE FROM parcels WHERE number = ?", [&number])?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({"ok": true})))
}

/// What the goods orders' own rates make a parcel of `grams` cost: `{price, rate, expired}` for
/// the dearest of them, so a freight quote above it asks more than any of them promised.
/// `day` is the day the freight was quoted.
pub fn agreed(s: &Snapshot, orders: &[(u64, String)], grams: u32, day: &str) -> Value {
    let rates: Vec<crate::listing::Rate> = orders
        .iter()
        .filter_map(|(chain, a)| s.orders.iter().find(|o| o.chain == *chain && o.instance == *a))
        .filter_map(|o| serde_json::from_value(o.ship["rate"].clone()).ok())
        .collect();
    let Some(r) = rates.iter().max_by_key(|r| r.cost(grams)) else {
        return Value::Null;
    };
    let c = r.cost(grams);
    let price = crate::num::price(&format!("{c}0000"), 6);
    json!({"price": price, "rate": r, "expired": rates.iter().any(|r| r.until.as_deref().is_some_and(|u| u < day))})
}

/// The orders in a parcel, when it is the one `agent` was asked to send.
pub fn orders_in(c: &Connection, number: &str, agent: &str) -> rusqlite::Result<Vec<(u64, String)>> {
    c.prepare_cached(
        "SELECT o.chain, o.address FROM parcel_orders o JOIN parcels p ON p.number = o.parcel
         WHERE p.number = ? AND p.agent = ? ORDER BY o.chain, o.address",
    )?
    .query_map(params![number, agent], |r| Ok((r.get::<_, i64>(0)? as u64, r.get(1)?)))?
    .collect()
}

// ---------------------------------------------------------------- what one account has under way

/// Orders from the catalog looked at for one account, the newest.
const OWN_MAX: usize = 300;

/// `GET /api/buying`: every order the account is a side of, with its steps, and the parcels
/// they are packed into: those under a quote of its requests; those from the catalog whose
/// buyer address it proved its own, and those of its own shop.
async fn buying(State(app): State<Arc<App>>, Actor(auth): Actor, headers: HeaderMap) -> ApiResult<Response> {
    let me = auth.address;
    if app.cfg.sample {
        return Ok(answer(&headers, Vec::new(), Vec::new()));
    }
    let who = me.clone();
    let (convs, held, shops): (HashMap<String, Asked>, HashSet<String>, HashSet<String>) = app
        .store
        .read(move |c| {
            let mut st = c.prepare_cached(
                "SELECT conversation, number, buyer, agent, message FROM requests WHERE buyer = ?1 OR agent = ?1 ORDER BY message DESC LIMIT ?2",
            )?;
            let rows = st.query_map(params![who, REQUESTS_MAX], |r| {
                let number: String = r.get(1)?;
                Ok((
                    number.clone(),
                    Asked {
                        id: r.get(0)?,
                        number,
                        buyer: r.get(2)?,
                        agent: r.get(3)?,
                        message: r.get(4)?,
                    },
                ))
            })?;
            let convs = rows.collect::<rusqlite::Result<_>>()?;
            let mut held: HashSet<String> = crate::proofs::proven_of(c, &who)?.into_iter().collect();
            if crate::proofs::holds(c, &who, &who)? {
                held.insert(who.clone());
            }
            // A key it has unlinked too: the orders under it are still its own to see through.
            let shops = c
                .prepare("SELECT seller FROM account_keys WHERE account = ?")?
                .query_map([&who], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            Ok::<_, ApiError>((convs, held, shops))
        })
        .await?;
    // Everything read from the chains' state, before the database is asked again.
    type Freight = BTreeMap<String, Vec<Value>>;
    type Under = (
        Option<Asked>,
        bool,
        u64,
        String,
        Map<String, Value>,
        (crate::pledge::Promise, Option<i64>, Vec<&'static str>),
    );
    let (mut orders, freight): (Vec<Under>, Freight) = on_chain(&app, |s, live| {
        let mut by: HashMap<(u64, &str), (&PostingView, &Asked)> = HashMap::new();
        for v in &s.postings {
            let Some(a) = v.quote.as_deref().and_then(|n| convs.get(n)) else { continue };
            if v.account.as_deref() == Some(a.agent.as_str()) {
                by.insert((v.chain, v.terms_hash.as_str()), (v, a));
            }
        }
        let mut freight: Freight = BTreeMap::new();
        for (v, _) in by.values() {
            if let Some(p) = v.ship["parcel"].as_str() {
                freight.entry(p.to_string()).or_default().push(json!({
                    "chain": v.chain, "termsHash": v.terms_hash, "postedAt": iso(v.time),
                    "onSale": v.on_sale && !v.stopped, "weight": v.ship["weight"],
                }));
            }
        }
        for l in freight.values_mut() {
            l.sort_by(|a, b| b["postedAt"].as_str().cmp(&a["postedAt"].as_str()));
        }
        let catalog: HashMap<(u64, &str), &PostingView> = s
            .postings
            .iter()
            .filter(|v| v.quote.is_none() && v.result != "invalid")
            .map(|v| ((v.chain, v.terms_hash.as_str()), v))
            .collect();
        let mut out = Vec::new();
        let mut own = 0;
        // An order that ended before its case opened is listed for its buyer, as on the orders page.
        let ended = s.unopened.iter().map(|(o, paid)| (o, Some(*paid)));
        for (o, unopened) in s.orders.iter().rev().map(|o| (o, None)).chain(ended) {
            let key = (o.chain, o.terms_hash.as_str());
            let (v, a, mine) = match (by.get(&key), catalog.get(&key)) {
                (Some((v, a)), _) => (*v, Some((*a).clone()), a.buyer == me),
                (None, Some(v)) => {
                    let mine = held.contains(&o.buyer);
                    let shop = v.account.as_deref() == Some(me.as_str()) && shops.contains(&o.seller);
                    if own >= OWN_MAX || !(mine || shop) {
                        continue;
                    }
                    own += 1;
                    (*v, None, mine)
                }
                _ => continue,
            };
            if unopened.is_some() && !mine {
                continue;
            }
            let Value::Object(mut m) = o.full_json(None, None, false) else { continue };
            for k in ["reviewed", "events", "ruling", "nextStage", "stage", "stages"] {
                m.remove(k);
            }
            m.insert("openedAt".into(), json!(o.events.first().filter(|_| unopened.is_none()).map(|e| iso(e.time))));
            m.insert("closedAt".into(), json!(o.closed_at.map(iso)));
            if let Some(paid) = unopened {
                m.insert("unopened".into(), json!({"paid": paid}));
            }
            let delivered = o.events.iter().find(|e| e.k == "delivered");
            let disputed = crate::returns::disputed_at(o);
            m.insert("disputedAt".into(), json!(disputed.map(iso)));
            m.insert("deliveredAt".into(), json!(delivered.map(|e| iso(e.time))));
            m.insert("kind".into(), json!(kind_of(v)));
            m.insert(
                "promise".into(),
                json!({"give": v.promise.give, "send": v.promise.send, "check": v.promise.check, "days": v.promise.days, "platform": v.promise.platform}),
            );
            m.insert(
                "settling".into(),
                json!(live.is_some_and(|l| l.settling.contains(&(o.chain, o.instance.clone())))),
            );
            let asks = crate::returns::offered(kind_of(v), o.status, crate::returns::confirm_end(o), db::now());
            out.push((a, mine, o.chain, o.instance.clone(), m, (v.promise, disputed, asks)));
        }
        Ok((out, freight))
    })?;
    let begun = |m: &Map<String, Value>| m["openedAt"].as_str().or(m["closedAt"].as_str()).map(str::to_string);
    orders.sort_by(|a, b| (begun(&b.4), &b.3).cmp(&(begun(&a.4), &a.3)));
    let a = app.clone();
    let (orders, parcels) = app
        .store
        .read(move |c| {
            let mut out = Vec::new();
            let mut requests: HashMap<String, Value> = HashMap::new();
            let mut peers: HashMap<(String, bool), Value> = HashMap::new();
            let mut peer = |c: &Connection, address: &str, buyer: bool| -> ApiResult<Value> {
                let key = (address.to_string(), buyer);
                if let Some(v) = peers.get(&key) {
                    return Ok(v.clone());
                }
                let v = crate::messages::peer_json(c, address, buyer)?;
                peers.insert(key, v.clone());
                Ok(v)
            };
            for (conv, mine, chain, address, mut m, (promise, disputed, asks)) in orders {
                let (d, k): (Option<i64>, Option<i64>) = c
                    .prepare_cached("SELECT deliver_by, confirm_by FROM order_views WHERE chain = ? AND address = ?")?
                    .query_row(params![chain as i64, address], |r| Ok((r.get(0)?, r.get(1)?)))
                    .optional()?
                    .unwrap_or((None, None));
                m.insert("deliverBy".into(), json!(d.filter(|_| m["status"] == "opened").map(iso)));
                m.insert("confirmBy".into(), json!(k.filter(|_| m["status"] == "delivered").map(iso)));
                let steps = steps_json(&a, c, chain, &address)?;
                // Free storage runs from the day the goods came in, by the terms' own number of days.
                let stored = steps.iter().find(|s| s["step"] == "stored").and_then(|s| s["at"].as_str());
                let until = stored
                    .and_then(db::parse_iso)
                    .zip(m["ship"]["storage"].as_i64())
                    .map(|(t, days)| iso(t + days * 86_400));
                m.insert("storedUntil".into(), json!(until));
                m.insert("steps".into(), Value::Array(steps));
                // Whichever way the two came to it: the seller has sent it, and the buyer's word is awaited.
                let sent = match m["status"].as_str() {
                    Some("delivered" | "disputed") => crate::returns::awaiting(&a, c, chain, &address, &promise, disputed)?,
                    _ => None,
                };
                m.insert("settlement".into(), json!(sent.map(|s| s.json())));
                m.insert("return".into(), crate::returns::json_of(&a, c, chain, &address, &promise, disputed)?);
                m.insert("asks".into(), json!(crate::returns::left_to_ask(&a, c, chain, &address, disputed, &promise, asks)?));
                let parcel: Option<String> = c
                    .prepare_cached("SELECT parcel FROM parcel_orders WHERE chain = ? AND address = ?")?
                    .query_row(params![chain as i64, address], |r| r.get(0))
                    .optional()?;
                m.insert("parcel".into(), json!(parcel));
                m.insert("role".into(), json!(if mine { "buyer" } else { "seller" }));
                let Some(conv) = conv else {
                    out.push(Value::Object(m));
                    continue;
                };
                m.insert("conversation".into(), json!(conv.id));
                m.insert("ref".into(), json!(conv.number));
                m.insert("peer".into(), peer(c, if mine { &conv.agent } else { &conv.buyer }, !mine)?);
                if let std::collections::hash_map::Entry::Vacant(e) = requests.entry(conv.number.clone()) {
                    e.insert(crate::messages::request_by(&a, c, &conv.number)?.unwrap_or(Value::Null));
                }
                m.insert("request".into(), requests[&conv.number].clone());
                out.push(Value::Object(m));
            }
            let mut st = c.prepare_cached(
                "SELECT p.number, r.conversation, p.buyer, p.agent, p.country, p.by_buyer, p.created_at, p.request FROM parcels p JOIN requests r ON r.number = p.request
                 WHERE p.buyer = ?1 OR p.agent = ?1 ORDER BY p.created_at DESC, p.number",
            )?;
            type Row = (String, i64, String, String, String, bool, i64, String);
            let rows: Vec<Row> = st
                .query_map([&me], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let mut parcels = Vec::new();
            for (number, conv, buyer, agent, country, by_buyer, at, request) in rows {
                let mine = buyer == me;
                let inside = orders_in(c, &number, &agent)?;
                parcels.push(json!({
                    "number": number, "ref": request, "conversation": conv, "role": if mine { "buyer" } else { "seller" },
                    "peer": peer(c, if mine { &agent } else { &buyer }, !mine)?,
                    "country": country, "byBuyer": by_buyer, "at": iso(at),
                    "orders": inside.iter().map(|(ch, o)| json!({"chain": ch, "order": o})).collect::<Vec<_>>(),
                    "quotes": freight.get(&number).cloned().unwrap_or_default(),
                }));
            }
            Ok::<_, ApiError>((out, parcels))
        })
        .await?;
    Ok(answer(&headers, orders, parcels))
}

fn answer(headers: &HeaderMap, orders: Vec<Value>, parcels: Vec<Value>) -> Response {
    crate::market::tagged_with(headers, vec![("orders", Value::Array(orders)), ("parcels", Value::Array(parcels))])
}

/// The steps reported of these orders with the time of each and nothing else: what anyone who
/// has an order's address may see.
pub fn dates(c: &Connection, keys: &[(u64, String)]) -> rusqlite::Result<HashMap<(u64, String), Vec<Value>>> {
    let mut st = c.prepare_cached("SELECT step, at FROM order_steps WHERE chain = ? AND address = ?")?;
    let mut out = HashMap::new();
    for (chain, address) in keys {
        let mut l: Vec<(String, i64)> = st
            .query_map(params![*chain as i64, address], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        if !l.is_empty() {
            l.sort_by_key(|(s, _)| STEPS.iter().position(|x| x == s));
            out.insert(
                (*chain, address.clone()),
                l.into_iter().map(|(s, at)| json!({"step": s, "at": iso(at)})).collect(),
            );
        }
    }
    Ok(out)
}

fn steps_json(app: &App, c: &Connection, chain: u64, address: &str) -> ApiResult<Vec<Value>> {
    type Row = (String, i64, String, i64, i64, Option<i64>, Vec<u8>, Vec<u8>);
    let mut st = c.prepare_cached("SELECT step, conversation, sender, at, sealed_at, weight, nonce, body FROM order_steps WHERE chain = ? AND address = ?")?;
    let rows: Vec<Row> = st
        .query_map(params![chain as i64, address], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::new();
    for (step, conv, sender, at, sealed_at, weight, nonce, body) in rows {
        let text = app.cipher.open(conv, &sender_bytes(&sender)?, sealed_at, &nonce, &body)?;
        let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        out.push(json!({"step": step, "at": iso(at), "weight": weight, "link": v["link"], "number": v["number"], "note": v["note"]}));
    }
    out.sort_by_key(|s| STEPS.iter().position(|x| s["step"] == *x));
    Ok(out)
}
