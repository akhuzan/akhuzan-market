//! Pre-sale consultation between a buyer and a shop's account (spec §5.3).
//!
//! Message text is sealed with AES-256-GCM before it reaches the database and is opened
//! only to answer one of the two participants. It is never logged.

use axum::extract::{Path, RawQuery, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

use crate::app::App;
use crate::auth::Actor;
use crate::db::{self, iso};
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::eth;

/// Longest message, in characters.
pub const TEXT_MAX: usize = 2000;
/// New conversations one account may open in 24 hours.
pub const DAILY_CONVERSATIONS: i64 = 30;
/// Messages one account may send in any ten minutes.
pub const MESSAGES_PER_WINDOW: i64 = 40;
pub const MESSAGE_WINDOW: i64 = 600;
/// `lastText` in the conversation list is cut to this many characters.
pub const PREVIEW_CHARS: usize = 60;
/// The conversation list holds the most recent this many.
pub const LIST_MAX: i64 = 300;
/// One read of a conversation answers at most this many messages after `after`; the next
/// read with the last id as `after` goes on from there.
pub const READ_MAX: i64 = 500;
/// Buying agents one request may go to.
pub const REQUEST_AGENTS_MAX: usize = 5;
/// Opens the stored text of a request (spec §5.5). A message a user sends never starts with
/// it: `clean_text` takes control characters out, so only the server writes one.
const REQUEST_MARK: &str = "\u{1}request\n";
/// Opens the stored text of a request turned down by its agent, in the same way.
const DECLINE_MARK: &str = "\u{1}decline\n";
/// Longest reason an agent gives for turning a request down.
const DECLINE_MAX: usize = 200;
/// Opens a conversation's `item` when it is with a buying agent and about no catalog item: the
/// agent's account follows. A buyer and an agent have one, with all their requests in it.
const AGENT_ITEM: &str = "agent:";
/// The same for one with the market's help desk: the account that answers there follows.
const SUPPORT_ITEM: &str = "support:";
/// Requests one account may send in 24 hours, one to each agent counted.
pub const DAILY_REQUESTS: i64 = 30;

/// Offers one shop may make in 24 hours.
const DAILY_OFFERS: i64 = 200;

/// A request or a shop's price as it is stored in a message.
pub(crate) fn request_line(body: &Value) -> String {
    format!("{REQUEST_MARK}{body}")
}

/// The request a stored message text carries, if it is one.
fn request_of(text: &str) -> Option<Value> {
    serde_json::from_str(text.strip_prefix(REQUEST_MARK)?).ok()
}

/// What is stored with a request turned down: its number and the reason, which may be empty.
pub(crate) fn decline_of(text: &str) -> Option<Value> {
    serde_json::from_str(text.strip_prefix(DECLINE_MARK)?).ok()
}

/// A request as it was sent, by its number.
pub(crate) fn request_by(app: &App, c: &Connection, number: &str) -> ApiResult<Option<Value>> {
    type Row = (i64, String, i64, Vec<u8>, Vec<u8>);
    let row: Option<Row> = c
        .prepare_cached(
            "SELECT m.conversation, m.sender, m.created_at, m.nonce, m.body FROM requests r JOIN messages m ON m.id = r.message WHERE r.number = ?",
        )?
        .query_row([number], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .optional()?;
    let Some((conv, sender, at, nonce, body)) = row else { return Ok(None) };
    Ok(request_of(&app.cipher.open(conv, &sender_bytes(&sender)?, at, &nonce, &body)?))
}

/// The same, as the JSON text it was stored as.
pub(crate) fn request_text(text: &str) -> Option<&str> {
    text.strip_prefix(REQUEST_MARK)
}

/// The two accounts of a request: who sent it and the agent it went to.
pub(crate) fn request_sides(c: &Connection, number: &str) -> rusqlite::Result<Option<(String, String)>> {
    c.query_row("SELECT buyer, agent FROM requests WHERE number = ?", [number], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()
}

/// The buying agent's account a request with this number went to.
pub fn request_agent(c: &Connection, number: &str) -> rusqlite::Result<Option<String>> {
    c.query_row("SELECT agent FROM requests WHERE number = ?", [number], |r| r.get(0)).optional()
}

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/conversations", get(list).post(open))
        .route("/support", post(support))
        .route("/requests", get(requests).post(request))
        .route("/requests/{number}/decline", post(decline))
        .route("/conversations/{id}", get(read))
        .route("/conversations/{id}/transcript", get(crate::transcript::export))
        .route("/conversations/{id}/messages", post(send))
        .route("/conversations/{id}/offer", post(offer))
        .route("/unread", get(unread))
}

pub(crate) struct Conversation {
    pub(crate) id: i64,
    pub(crate) item: String,
    pub(crate) buyer: String,
    pub(crate) seller: String,
}

impl Conversation {
    /// The buying agent it is with, when it is about buying requests.
    pub(crate) fn agent(&self) -> Option<&str> {
        self.item.strip_prefix(AGENT_ITEM)
    }
    /// Whether it is about a want of the buyer's (spec §5.15).
    pub(crate) fn want(&self) -> bool {
        self.item.starts_with(crate::wants::WANT_ITEM)
    }
    /// Whether `me` may know who the other side is: a buyer whose want a shop answers shows once
    /// they ordered from it.
    pub(crate) fn shown(&self, c: &Connection, me: &str, listed: &crate::wants::Listed) -> rusqlite::Result<bool> {
        Ok(!self.want() || self.buyer == me || crate::wants::known(c, self.id, &self.seller, listed)?)
    }
    /// The other side as `me` sees it. Before an order nothing of a buyer: any part of its address
    /// would match it with what it asked the same shop elsewhere.
    fn peer_seen(&self, c: &Connection, me: &str, listed: &crate::wants::Listed) -> ApiResult<Value> {
        if self.shown(c, me, listed)? {
            return peer_json(c, self.peer(me), self.role(me) == "seller");
        }
        Ok(json!({"address": null, "nickname": "", "avatar": null}))
    }
    /// Whether it is with the market's help desk.
    pub(crate) fn support(&self) -> bool {
        self.item.starts_with(SUPPORT_ITEM)
    }
    fn role(&self, me: &str) -> &'static str {
        if self.buyer == me {
            "buyer"
        } else {
            "seller"
        }
    }
    fn peer(&self, me: &str) -> &str {
        if self.buyer == me {
            &self.seller
        } else {
            &self.buyer
        }
    }
}

pub(crate) fn parse_id(id: &str) -> ApiResult<i64> {
    id.parse::<i64>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| ApiError::not_found("no such conversation"))
}

/// The conversation, if `me` is one of its two participants.
pub(crate) fn load_for(c: &Connection, id: i64, me: &str) -> ApiResult<Conversation> {
    let conv = c
        .query_row("SELECT id, item, buyer, seller FROM conversations WHERE id = ?", [id], |r| {
            Ok(Conversation {
                id: r.get(0)?,
                item: r.get(1)?,
                buyer: r.get(2)?,
                seller: r.get(3)?,
            })
        })
        .optional()?
        .ok_or_else(|| ApiError::not_found("no such conversation"))?;
    if conv.buyer != me && conv.seller != me {
        return Err(ApiError::forbidden("only the buyer and the shop can read this conversation"));
    }
    Ok(conv)
}

/// `{address, nickname, avatar}` of the other side, with or without an account behind it.
/// A shop shows its public profile. A buyer shows the name and the picture it chose for
/// buying: the same account's shop name and avatar are not carried into what it buys.
pub(crate) fn peer_json(c: &Connection, address: &str, peer_is_buyer: bool) -> ApiResult<Value> {
    let row: Option<(String, Option<String>, String, Option<String>)> = c
        .query_row(
            "SELECT nickname, avatar, buyer_nickname, buyer_avatar FROM accounts WHERE address = ?",
            [address],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let (nickname, avatar, buyer, buyer_avatar) = row.unwrap_or_default();
    Ok(if peer_is_buyer {
        json!({"address": address, "nickname": buyer, "avatar": buyer_avatar.as_deref().map(App::img_url)})
    } else {
        json!({"address": address, "nickname": nickname, "avatar": avatar.as_deref().map(App::img_url)})
    })
}

pub(crate) fn sender_bytes(a: &str) -> ApiResult<[u8; 20]> {
    eth::address_bytes(a).ok_or_else(|| ApiError::from(anyhow::anyhow!("stored sender {a} is malformed")))
}

/// Message text: control characters other than line breaks and deceptive characters
/// removed, ends trimmed.
pub fn clean_text(s: &str) -> String {
    s.chars()
        .filter(|c| *c == '\n' || (!c.is_control() && !crate::accounts::deceptive(*c)))
        .collect::<String>()
        .trim()
        .to_string()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpenReq {
    /// About an item of a shop's, or with a buying agent: one of the two.
    #[serde(default)]
    item: Option<String>,
    #[serde(default)]
    agent: Option<String>,
}

/// Whether an account's declaration stands in the directory: passed review, not stopped, nor
/// selling with a stopped key (spec §5.4).
pub(crate) fn listed_agent(c: &Connection, agent: &str) -> ApiResult<Option<crate::agents::Declaration>> {
    let Some(d) = crate::agents::load(c, agent)? else { return Ok(None) };
    let mut stopped = crate::agents::stopped(c, agent)?;
    for k in crate::accounts::sellers_of(c, agent)? {
        stopped |= crate::agents::stopped(c, &k)?;
    }
    Ok((!stopped && crate::agents::decision(c, &d.key)?.0 == "pass").then_some(d))
}

/// What the conversation is keyed by and whose inbox it lands in. An agent's one talk with a
/// buyer holds their questions and their requests alike.
fn inbox(c: &Connection, me: &str, req: OpenReq) -> ApiResult<(String, String)> {
    let item = match (req.item, req.agent) {
        (Some(item), None) => item,
        (None, Some(a)) => {
            let a = eth::parse_address(&a).ok_or_else(|| ApiError::form("agent is an account address"))?;
            if a == me {
                return Err(ApiError::forbidden("this is your own declaration"));
            }
            return match listed_agent(c, &a)? {
                Some(_) => Ok((format!("{AGENT_ITEM}{a}"), a)),
                None => Err(ApiError::not_found("no such buying agent in the directory")),
            };
        }
        _ => return Err(ApiError::form("give item or agent")),
    };
    let shop: Option<(Option<String>, String)> = c
        .query_row("SELECT account, seller FROM items WHERE id = ?", [&item], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    // The shop's inbox is the account its seller key names on chain, once that
    // account names the key back: a key cannot point buyers at someone else's inbox.
    let shop = match shop {
        None => return Err(ApiError::not_found("no such item")),
        Some((Some(a), seller)) if crate::accounts::bound(c, &a.to_ascii_lowercase(), &seller)? => {
            if crate::agents::stopped(c, &seller)? || crate::agents::stopped(c, &a.to_ascii_lowercase())? {
                return Err(ApiError::form("this shop is no longer served by the market"));
            }
            a.to_ascii_lowercase()
        }
        Some(_) => return Err(ApiError::form("this shop has no market account to message")),
    };
    if shop == me {
        return Err(ApiError::forbidden("this is your own shop"));
    }
    Ok((item, shop))
}

async fn open(State(app): State<Arc<App>>, Actor(auth): Actor, JsonBody(req): JsonBody<OpenReq>) -> ApiResult<Json<Value>> {
    let me = auth.address;
    let id = app
        .store
        .write(move |c| {
            let (item, shop) = inbox(c, &me, req)?;
            let existing: Option<i64> = c
                .query_row("SELECT id FROM conversations WHERE item = ? AND buyer = ?", params![item, me], |r| r.get(0))
                .optional()?;
            if let Some(id) = existing {
                return Ok(id);
            }
            let now = db::now();
            let opened: i64 = c.query_row(
                "SELECT COUNT(*) FROM conversations WHERE buyer = ? AND created_at > ?",
                params![me, now - 86_400],
                |r| r.get(0),
            )?;
            if opened >= DAILY_CONVERSATIONS {
                return Err(ApiError::rate(format!("at most {DAILY_CONVERSATIONS} new conversations a day")));
            }
            c.execute(
                "INSERT INTO conversations (item, buyer, seller, created_at, last_at) VALUES (?,?,?,?,?)",
                params![item, me, shop, now, now],
            )?;
            Ok(c.last_insert_rowid())
        })
        .await?;
    Ok(Json(json!({"id": id})))
}

/// The last of what was said in a conversation with the help desk `me` is: (by the desk, text).
pub(crate) fn support_talk(app: &App, c: &Connection, id: i64, me: &str, last: usize) -> ApiResult<Vec<(bool, String)>> {
    let conv = load_for(c, id, me)?;
    if !conv.support() || conv.seller != me {
        return Err(ApiError::not_found("no such conversation"));
    }
    let mut st = c.prepare("SELECT sender, created_at, nonce, body FROM messages WHERE conversation = ? ORDER BY id DESC LIMIT ?")?;
    type Row = (String, i64, Vec<u8>, Vec<u8>);
    let rows: Vec<Row> = st
        .query_map(params![id, last as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    rows.into_iter()
        .rev()
        .map(|(sender, at, nonce, body)| Ok((sender == me, app.cipher.open(id, &sender_bytes(&sender)?, at, &nonce, &body)?)))
        .collect()
}

/// The account's conversation with the help desk, opened by the first question: one for good.
async fn support(State(app): State<Arc<App>>, Actor(auth): Actor) -> ApiResult<Json<Value>> {
    let Some(desk) = app.cfg.support.account.clone() else {
        return Err(ApiError::not_found("this site has no help desk to message"));
    };
    let me = auth.address;
    if desk == me {
        return Err(ApiError::forbidden("this account is the help desk"));
    }
    let id = app
        .store
        .write(move |c| {
            let (item, now) = (format!("{SUPPORT_ITEM}{desk}"), db::now());
            c.execute(
                "INSERT OR IGNORE INTO conversations (item, buyer, seller, created_at, last_at) VALUES (?,?,?,?,?)",
                params![item, me, desk, now, now],
            )?;
            Ok::<_, ApiError>(
                c.query_row("SELECT id FROM conversations WHERE item = ? AND buyer = ?", params![item, me], |r| {
                    r.get::<_, i64>(0)
                })?,
            )
        })
        .await?;
    Ok(Json(json!({"id": id})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestReq {
    agents: Vec<String>,
    links: Vec<LinkReq>,
    /// Where the goods go: CN (or empty) at home, else a destination abroad.
    #[serde(default)]
    country: String,
    #[serde(default)]
    spec: String,
    #[serde(default)]
    city: String,
    #[serde(default)]
    note: String,
    /// The language of the page the request was written on, for the agent to answer in.
    #[serde(default)]
    lang: Option<String>,
    #[serde(default)]
    private: PrivateReq,
}

/// What the buyer wants kept from the public (spec §5.5.1).
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct PrivateReq {
    /// The goods text off the chain, its hash only.
    #[serde(default)]
    goods: bool,
    /// Of a judgment, the hash only. A private goods text brings it along.
    #[serde(default)]
    ruling: bool,
}

/// One thing asked for: a link alone, or with the variant in the buyer's own words, how many,
/// and screenshots uploaded before (`shots`).
#[derive(Deserialize)]
#[serde(untagged)]
enum LinkReq {
    Url(String),
    Item(ItemReq),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemReq {
    /// Left out when the buyer has no link: then `spec` or a screenshot says what it is.
    #[serde(default)]
    url: String,
    #[serde(default)]
    spec: String,
    #[serde(default)]
    qty: Option<u32>,
    #[serde(default)]
    shots: Vec<String>,
}

/// How many of one thing a request may ask for.
const QTY_MAX: u32 = 999;

/// A buyer sends a link to one or more buying agents (spec §5.5): a message in the conversation
/// with each, opened by the first, with a number of its own for the quote to answer to.
async fn request(State(app): State<Arc<App>>, Actor(auth): Actor, JsonBody(req): JsonBody<RequestReq>) -> ApiResult<Json<Value>> {
    let mut links: Vec<Value> = Vec::new();
    let mut platforms: Vec<&'static str> = Vec::new();
    let mut shots: Vec<String> = Vec::new();
    for l in req.links {
        let it = match l {
            LinkReq::Url(url) => ItemReq {
                url,
                spec: String::new(),
                qty: None,
                shots: Vec::new(),
            },
            LinkReq::Item(it) => it,
        };
        let link = it.url.trim().to_string();
        let platform = match link.is_empty() {
            true => None,
            false => Some(
                crate::consts::platform_of(&link)
                    .filter(|_| link.len() <= 300 && link.bytes().all(|b| b.is_ascii_graphic()))
                    .ok_or_else(|| ApiError::form("links are http(s) links of printable ASCII, at most 300 bytes"))?
                    .id,
            ),
        };
        let spec = clean_text(&it.spec);
        if spec.chars().count() > 200 || it.qty.is_some_and(|q| !(1..=QTY_MAX).contains(&q)) {
            return Err(ApiError::form(format!("a link's spec is at most 200 characters and its qty 1 to {QTY_MAX}")));
        }
        if it.shots.len() > crate::shots::PER_LINK || it.shots.iter().any(|s| !crate::shots::id_ok(s)) {
            return Err(ApiError::form(format!(
                "a link carries at most {} screenshots, by their ids",
                crate::shots::PER_LINK
            )));
        }
        if platform.is_none() && spec.is_empty() && it.shots.is_empty() {
            return Err(ApiError::form("an item without a link says what it is: spec, a screenshot, or both"));
        }
        let mut v = match platform {
            Some(p) => json!({"url": link, "platform": p}),
            None => json!({}),
        };
        if !spec.is_empty() {
            v["spec"] = json!(spec);
        }
        if let Some(q) = it.qty {
            v["qty"] = json!(q);
        }
        if !it.shots.is_empty() {
            v["shots"] = json!(it.shots);
        }
        if !links.contains(&v) {
            links.push(v);
            platforms.extend(platform);
            shots.extend(it.shots);
        }
    }
    if links.is_empty() || links.len() > crate::consts::SOURCES_MAX {
        return Err(ApiError::form(format!("a request carries between 1 and {} items", crate::consts::SOURCES_MAX)));
    }
    let country = match req.country.trim() {
        "" | "CN" => "CN".to_string(),
        c if crate::consts::country_ok(c) => c.to_string(),
        _ => return Err(ApiError::form("country is CN or a destination abroad, two upper-case letters of ISO 3166-1")),
    };
    let field = |name: &str, v: &str, max: usize| -> ApiResult<String> {
        let v = clean_text(v);
        if v.chars().count() > max {
            return Err(ApiError::form(format!("{name} is longer than {max} characters")));
        }
        Ok(v)
    };
    let (spec, city, note) = (field("spec", &req.spec, 200)?, field("city", &req.city, 40)?, field("note", &req.note, 500)?);
    let mut agents = Vec::new();
    for a in &req.agents {
        let a = eth::parse_address(a).ok_or_else(|| ApiError::form("agents are account addresses"))?;
        if !agents.contains(&a) {
            agents.push(a);
        }
    }
    if agents.is_empty() || agents.len() > REQUEST_AGENTS_MAX {
        return Err(ApiError::form(format!("a request goes to between 1 and {REQUEST_AGENTS_MAX} agents")));
    }
    let sender = auth.address_bytes()?;
    let me = auth.address;
    let a = app.clone();
    let mut body = json!({"links": links, "country": country, "spec": spec, "city": city, "note": note});
    if req.private.goods || req.private.ruling {
        body["private"] = json!({"goods": req.private.goods, "ruling": true});
    }
    if let Some(l) = req.lang.as_deref() {
        body["lang"] = json!(crate::consts::lang_of(l).ok_or_else(|| ApiError::form(crate::notify::LANG_FORM))?);
    }
    let out = app
        .store
        .write(move |c| {
            let now = db::now();
            // Each must be in the directory for these platforms and this destination: passed
            // review, not stopped.
            for agent in &agents {
                if *agent == me {
                    return Err(ApiError::forbidden("this is your own declaration"));
                }
                let takes = match crate::agents::load(c, agent)? {
                    Some(d) => {
                        crate::agents::decision(c, &d.key)?.0 == "pass" && platforms.iter().all(|p| d.platforms.iter().any(|x| x == p)) && d.serves(&country)
                    }
                    None => false,
                };
                // Stopped itself, or selling with a stopped key (spec §5.4).
                let mut stopped = crate::agents::stopped(c, agent)?;
                for k in crate::accounts::sellers_of(c, agent)? {
                    stopped |= crate::agents::stopped(c, &k)?;
                }
                if takes && !stopped && crate::desk::load(c, agent)?.paused {
                    return Err(ApiError::form(format!("{agent} takes no requests for now")));
                }
                if !takes || stopped {
                    return Err(ApiError::form(format!(
                        "{agent} does not take requests for these platforms or this destination"
                    )));
                }
            }
            let sent: i64 = c.query_row(
                "SELECT COUNT(*) FROM requests WHERE buyer = ? AND created_at > ?",
                params![me, now - 86_400],
                |r| r.get(0),
            )?;
            if sent + agents.len() as i64 > DAILY_REQUESTS {
                return Err(ApiError::rate(format!("at most {DAILY_REQUESTS} requests a day")));
            }
            let tx = c.transaction()?;
            let mut out = Vec::new();
            for agent in &agents {
                let number = crate::crypto::hex_encode(&crate::crypto::random::<10>()?);
                tx.execute(
                    "INSERT INTO conversations (item, buyer, seller, created_at, last_at) VALUES (?1,?2,?3,?4,?4)
                     ON CONFLICT(item, buyer) DO UPDATE SET last_at = excluded.last_at",
                    params![format!("{AGENT_ITEM}{agent}"), me, agent, now],
                )?;
                let id: i64 = tx.query_row(
                    "SELECT id FROM conversations WHERE item = ? AND buyer = ?",
                    params![format!("{AGENT_ITEM}{agent}"), me],
                    |r| r.get(0),
                )?;
                let mut body = body.clone();
                body["ref"] = json!(number);
                let sealed = a.cipher.seal(id, &sender, now, &format!("{REQUEST_MARK}{body}"))?;
                tx.execute(
                    "INSERT INTO messages (conversation, sender, created_at, nonce, body) VALUES (?,?,?,?,?)",
                    params![id, me, now, &sealed.nonce[..], sealed.body],
                )?;
                tx.execute(
                    "INSERT INTO requests (number, conversation, message, buyer, agent, created_at) VALUES (?,?,?,?,?,?)",
                    params![number, id, tx.last_insert_rowid(), me, agent, now],
                )?;
                crate::shots::attach(&tx, &me, id, &shots)?;
                crate::notify::queue(&tx, &format!("rq:{number}"), agent, "request", &format!("seller-messages.html#c={id}"), now)?;
                out.push(json!({"id": id, "ref": number, "agent": agent}));
            }
            tx.commit()?;
            Ok::<_, ApiError>(out)
        })
        .await?;
    Ok(Json(Value::Array(out)))
}

/// A shop's offer to one buyer who wrote to it about an item (spec §5.5): which variant, how
/// many, where to and at what price for all of it. It takes a request number as a buyer's
/// request does, so the quote the shop then posts is found and paid in the same way.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfferReq {
    /// The variant's values, in the order of the item's options; empty for an item without.
    #[serde(default)]
    values: Vec<String>,
    qty: u32,
    /// The whole price in USDC, freight included.
    price: String,
    /// Where the goods go; empty for what is not sent anywhere.
    #[serde(default)]
    place: String,
    #[serde(default)]
    note: String,
}

async fn offer(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<String>, JsonBody(req): JsonBody<OfferReq>) -> ApiResult<Json<Value>> {
    let id = parse_id(&id)?;
    let number = make_offer(&app, &auth.address, id, &req.values, req.qty, &req.price, &req.place, &req.note).await?;
    Ok(Json(json!({"ref": number})))
}

/// The catalog item a conversation is about, for the shop in it.
pub(crate) fn shop_item(c: &Connection, id: i64, me: &str) -> ApiResult<String> {
    let conv = load_for(c, id, me)?;
    if conv.role(me) != "seller" || conv.agent().is_some() || conv.support() || conv.want() {
        return Err(ApiError::forbidden("only the shop makes an offer in a conversation about its item"));
    }
    Ok(conv.item)
}

/// What an offer of this shop said, when it stands in that conversation.
pub(crate) fn offer_said(app: &App, c: &Connection, number: &str, conversation: i64, me: &str) -> ApiResult<Option<Value>> {
    let here: Option<i64> = c
        .query_row(
            "SELECT 1 FROM requests WHERE number = ? AND conversation = ? AND agent = ?",
            params![number, conversation, me],
            |r| r.get(0),
        )
        .optional()?;
    Ok(match here {
        Some(_) => request_by(app, c, number)?.filter(|r| r["kind"] == "offer"),
        None => None,
    })
}

/// Put a shop's price for one buyer into their conversation; its number, for the listing that
/// carries it out.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn make_offer(app: &Arc<App>, me: &str, id: i64, values: &[String], qty: u32, price: &str, place: &str, note: &str) -> ApiResult<String> {
    let values: Vec<String> = values.iter().map(|v| clean_text(v)).collect();
    if values.len() > 2 || values.iter().any(|v| v.is_empty() || v.chars().count() > crate::listing::OPTION_VALUE_MAX) {
        return Err(ApiError::form("values are the variant's, one for each option"));
    }
    if !(1..=QTY_MAX).contains(&qty) {
        return Err(ApiError::form(format!("qty is 1 to {QTY_MAX}")));
    }
    if price == "0" || !crate::listing::money_ok(price) {
        return Err(ApiError::form("price is an amount in USDC with at most two decimals"));
    }
    if !place.is_empty() && !crate::consts::place_ok(place) {
        return Err(ApiError::form("place is an ISO 3166 code of a country or a province of China"));
    }
    let note = clean_text(note);
    if note.chars().count() > 200 {
        return Err(ApiError::form("note is at most 200 characters"));
    }
    let sender = sender_bytes(me)?;
    let (me, price, place) = (me.to_string(), price.to_string(), place.to_string());
    let a = app.clone();
    let number = crate::crypto::hex_encode(&crate::crypto::random::<10>()?);
    let out = number.clone();
    app.store
        .write(move |c| {
            shop_item(c, id, &me)?;
            let conv = load_for(c, id, &me)?;
            let now = db::now();
            let made: i64 = c.query_row(
                "SELECT COUNT(*) FROM requests WHERE agent = ? AND created_at > ?",
                params![me, now - 86_400],
                |r| r.get(0),
            )?;
            if made >= DAILY_OFFERS {
                return Err(ApiError::rate(format!("at most {DAILY_OFFERS} offers a day")));
            }
            let body = json!({
                "kind": "offer", "ref": number, "item": conv.item, "values": values, "qty": qty, "price": price,
                "country": place, "note": note, "links": [],
            });
            let sealed = a.cipher.seal(id, &sender, now, &format!("{REQUEST_MARK}{body}"))?;
            let tx = c.transaction()?;
            tx.execute(
                "INSERT INTO messages (conversation, sender, created_at, nonce, body) VALUES (?,?,?,?,?)",
                params![id, me, now, &sealed.nonce[..], sealed.body],
            )?;
            tx.execute(
                "INSERT INTO requests (number, conversation, message, buyer, agent, created_at) VALUES (?,?,?,?,?,?)",
                params![number, id, tx.last_insert_rowid(), conv.peer(&me), me, now],
            )?;
            tx.execute("UPDATE conversations SET last_at = ? WHERE id = ?", params![now, id])?;
            tx.commit()?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(out)
}

/// Requests listed at most, the newest.
const REQUESTS_MAX: i64 = 200;

/// `GET /api/requests`: the requests the account sent as a buyer and received as an agent, the
/// newest first, each with what it asks and how it stands: `declined`, or `quotes`, how many
/// quotes on chain answer it.
async fn requests(State(app): State<Arc<App>>, Actor(auth): Actor) -> ApiResult<Json<Value>> {
    let me = auth.address;
    let mut quoted: std::collections::HashMap<(String, String), usize> = std::collections::HashMap::new();
    let (live, snap) = (app.market.live(), app.market.snapshot());
    for v in live.as_ref().map(|l| &l.snap).or(snap.as_deref()).map(|s| s.postings.as_slice()).unwrap_or(&[]) {
        if let (Some(n), Some(a)) = (&v.quote, &v.account) {
            *quoted.entry((n.clone(), a.clone())).or_default() += 1;
        }
    }
    let a = app.clone();
    let out = app
        .store
        .read(move |c| {
            type Row = (String, i64, String, String, i64, Option<i64>);
            let rows: Vec<Row> = c
                .prepare(
                    "SELECT number, conversation, buyer, agent, created_at, declined_at FROM requests
                     WHERE buyer = ?1 OR agent = ?1 ORDER BY created_at DESC, message DESC LIMIT ?2",
                )?
                .query_map(params![me, REQUESTS_MAX], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
                })?
                .collect::<rusqlite::Result<_>>()?;
            let mut out = Vec::new();
            for (number, conv, buyer, agent, at, declined) in rows {
                let mine = buyer == me;
                // A shop's own offer asks nobody for anything.
                let asked = request_by(&a, c, &number)?;
                if asked.as_ref().is_some_and(|r| r["kind"] == "offer") {
                    continue;
                }
                out.push(json!({
                    "ref": number, "conversation": conv, "role": if mine { "buyer" } else { "seller" },
                    "peer": peer_json(c, if mine { &agent } else { &buyer }, !mine)?,
                    "at": iso(at), "declined": declined.is_some(), "request": asked,
                    "quotes": quoted.get(&(number, agent)).copied().unwrap_or(0),
                }));
            }
            Ok::<_, ApiError>(out)
        })
        .await?;
    Ok(Json(Value::Array(out)))
}

/// `GET /api/conversations`: newest first. A quote on chain counts as the newest thing said when
/// it came after the last message: `quoted`, whatever was answered before it.
async fn list(State(app): State<Arc<App>>, Actor(auth): Actor) -> ApiResult<Json<Value>> {
    let me = auth.address;
    // When each request was last answered with a quote, by its number and the account quoting.
    // With the key that quoted, and how its order stands, once its case has opened.
    type Quoted = Vec<(i64, String, Option<Value>)>;
    let mut answered: std::collections::HashMap<(String, String), Quoted> = std::collections::HashMap::new();
    let (live, snap) = (app.market.live(), app.market.snapshot());
    if let Some(s) = live.as_ref().map(|l| &l.snap).or(snap.as_deref()) {
        for v in &s.postings {
            if let (Some(n), Some(a)) = (&v.quote, &v.account) {
                let taken = s
                    .orders
                    .iter()
                    .find(|o| o.chain == v.chain && o.terms_hash == v.terms_hash && o.outcome != Some("refunded"))
                    .map(|o| o.state_json());
                answered.entry((n.clone(), a.clone())).or_default().push((v.time, v.seller.clone(), taken));
            }
        }
    }
    let listed = crate::wants::listed(&app);
    let a = app.clone();
    let out = app
        .store
        .read(move |c| {
            let mut st = c.prepare(
                "SELECT c.id, c.item, c.buyer, c.seller, c.last_at, i.title, i.image_sha,
                        m.sender, m.created_at, m.nonce, m.body,
                        (SELECT COUNT(*) FROM messages u WHERE u.conversation = c.id AND u.sender != ?1 AND u.read_at IS NULL)
                 FROM conversations c
                 LEFT JOIN items i ON i.id = c.item
                 LEFT JOIN messages m ON m.id = (SELECT MAX(id) FROM messages WHERE conversation = c.id)
                 WHERE c.buyer = ?1 OR c.seller = ?1
                 ORDER BY c.last_at DESC, c.id DESC
                 LIMIT ?2",
            )?;
            let rows = st.query_map(params![&me, LIST_MAX], |r| {
                Ok((
                    Conversation {
                        id: r.get(0)?,
                        item: r.get(1)?,
                        buyer: r.get(2)?,
                        seller: r.get(3)?,
                    },
                    r.get::<_, i64>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    match r.get::<_, Option<String>>(7)? {
                        Some(sender) => Some((sender, r.get::<_, i64>(8)?, r.get::<_, Vec<u8>>(9)?, r.get::<_, Vec<u8>>(10)?)),
                        None => None,
                    },
                    r.get::<_, i64>(11)?,
                ))
            })?;
            let mut quoted_at: std::collections::HashMap<i64, (i64, Option<Value>)> = std::collections::HashMap::new();
            for r in c
                .prepare("SELECT number, conversation, agent FROM requests WHERE buyer = ?1 OR agent = ?1")?
                .query_map([&me], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))?
            {
                let (number, conv, agent) = r?;
                for (at, key, taken) in answered.get(&(number, agent.clone())).into_iter().flatten() {
                    // A key the agent has unlinked quotes no more (`market::quotes`).
                    if taken.is_some() || *key == agent || crate::accounts::bound(c, &agent, key)? {
                        let slot = quoted_at.entry(conv).or_default();
                        if *at > slot.0 || (*at == slot.0 && slot.1.is_none()) {
                            *slot = (*at, taken.clone());
                        }
                    }
                }
            }
            let mut out = Vec::new();
            for row in rows {
                let (conv, last_at, title, image, last, unread) = row?;
                let quoted = quoted_at.get(&conv.id).filter(|q| q.0 >= last_at);
                let last_at = quoted.map(|q| q.0).unwrap_or(last_at);
                let mut declined = false;
                // Whose turn it is: the other side spoke last.
                let waiting = last.as_ref().is_some_and(|l| l.0 != me);
                let last_text = match last {
                    Some((sender, at, nonce, body)) => {
                        let text = a.cipher.open(conv.id, &sender_bytes(&sender)?, at, &nonce, &body)?;
                        declined = decline_of(&text).is_some();
                        // A request shows as one: its fields are not a line of talk.
                        Some(if request_of(&text).is_some() || decline_of(&text).is_some() {
                            String::new()
                        } else {
                            text.chars().take(PREVIEW_CHARS).collect::<String>()
                        })
                    }
                    None => None,
                };
                out.push(json!({
                    "id": conv.id,
                    "item": conv.item,
                    "agent": conv.agent(),
                    "support": conv.support(),
                    "declined": declined && quoted.is_none(),
                    "quoted": quoted.is_some(),
                    "paid": quoted.is_some_and(|q| q.1.is_some()),
                    "state": quoted.and_then(|q| q.1.clone()),
                    "itemTitle": title,
                    "itemImage": image.map(|s| App::img_url(&format!("{s}-480.webp"))),
                    "want": crate::wants::head(c, &conv.item, &listed)?,
                    "peer": conv.peer_seen(c, &me, &listed)?,
                    "role": conv.role(&me),
                    "lastAt": iso(last_at),
                    "lastText": last_text,
                    "waiting": waiting,
                    "unread": unread,
                }));
            }
            out.sort_by(|x: &Value, y: &Value| y["lastAt"].as_str().cmp(&x["lastAt"].as_str()));
            Ok::<_, ApiError>(out)
        })
        .await?;
    Ok(Json(Value::Array(out)))
}

fn parse_after(q: Option<String>) -> ApiResult<i64> {
    let Some(q) = q else { return Ok(0) };
    for pair in q.split('&') {
        if let Some(v) = pair.strip_prefix("after=") {
            return v
                .parse::<i64>()
                .ok()
                .filter(|n| *n >= 0)
                .ok_or_else(|| ApiError::form("after must be a message number"));
        }
    }
    Ok(0)
}

async fn read(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<String>, RawQuery(q): RawQuery) -> ApiResult<Json<Value>> {
    let id = parse_id(&id)?;
    let after = parse_after(q)?;
    let me = auth.address;
    let a = app.clone();
    let m = me.clone();
    let listed = crate::wants::listed(&app);
    // Read on a reader; the writer is taken only when there is something to mark read.
    let (out, through, unread) = app
        .store
        .read(move |c| {
            let conv = load_for(c, id, &m)?;
            let shown = conv.shown(c, &m, &listed)?;
            let mut st =
                c.prepare("SELECT id, sender, created_at, nonce, body, read_at FROM messages WHERE conversation = ? AND id > ? ORDER BY id LIMIT ?")?;
            let rows = st.query_map(params![id, after, READ_MAX], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, Vec<u8>>(3)?,
                    r.get::<_, Vec<u8>>(4)?,
                    r.get::<_, Option<i64>>(5)?,
                ))
            })?;
            let mut messages = Vec::new();
            let mut through = after;
            let mut unread = false;
            for row in rows {
                let (mid, sender, at, nonce, body, read_at) = row?;
                let text = a.cipher.open(id, &sender_bytes(&sender)?, at, &nonce, &body)?;
                unread |= sender != m && read_at.is_none();
                // A buyer the shop may not know yet: no address on their messages either.
                let sender = (shown || sender == m).then_some(sender);
                messages.push(match (request_of(&text), decline_of(&text)) {
                    (Some(r), _) => json!({"id": mid, "from": sender, "text": "", "request": r, "at": iso(at)}),
                    (None, Some(d)) => json!({"id": mid, "from": sender, "text": "", "declined": d, "at": iso(at)}),
                    (None, None) => json!({"id": mid, "from": sender, "text": text, "at": iso(at)}),
                });
                through = through.max(mid);
            }
            drop(st);
            let out = json!({
                "id": conv.id,
                "item": conv.item,
                "agent": conv.agent(),
                "support": conv.support(),
                "want": crate::wants::head(c, &conv.item, &listed)?,
                "peer": conv.peer_seen(c, &m, &listed)?,
                "role": conv.role(&m),
                "messages": messages,
            });
            Ok::<_, ApiError>((out, through, unread))
        })
        .await?;
    if unread {
        // Read is what was answered: the messages up to the last one sent back.
        app.store
            .write(move |c| {
                c.execute(
                    "UPDATE messages SET read_at = ? WHERE conversation = ? AND sender != ? AND read_at IS NULL AND id <= ?",
                    params![db::now(), id, me, through],
                )?;
                Ok::<_, ApiError>(())
            })
            .await?;
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SendReq {
    text: String,
}

async fn send(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<String>, JsonBody(req): JsonBody<SendReq>) -> ApiResult<Json<Value>> {
    let id = parse_id(&id)?;
    let text = clean_text(&req.text);
    if text.is_empty() {
        return Err(ApiError::form("the message is empty"));
    }
    if text.chars().count() > TEXT_MAX {
        return Err(ApiError::form(format!("a message is at most {TEXT_MAX} characters")));
    }
    say(app, auth, id, text, None).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeclineReq {
    #[serde(default)]
    note: String,
}

/// A buying agent turns a request down, with or without a reason. The conversation stays open,
/// and the request can still be quoted.
async fn decline(State(app): State<Arc<App>>, Actor(auth): Actor, Path(number): Path<String>, JsonBody(req): JsonBody<DeclineReq>) -> ApiResult<Json<Value>> {
    let note = clean_text(&req.note);
    if note.chars().count() > DECLINE_MAX {
        return Err(ApiError::form(format!("the reason is at most {DECLINE_MAX} characters")));
    }
    let (me, n) = (auth.address.clone(), number.clone());
    let row: Option<(i64, String, bool)> = app
        .store
        .read(move |c| {
            Ok::<_, ApiError>(
                c.query_row(
                    "SELECT conversation, agent, declined_at IS NOT NULL FROM requests WHERE number = ?1 AND (agent = ?2 OR buyer = ?2)",
                    params![n, me],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?,
            )
        })
        .await?;
    let Some((id, agent, declined)) = row else {
        return Err(ApiError::not_found("no such request"));
    };
    if agent != auth.address {
        return Err(ApiError::forbidden("only the agent a request went to can turn it down"));
    }
    if declined {
        return Err(ApiError::form("the request is turned down already"));
    }
    let text = format!("{DECLINE_MARK}{}", json!({"ref": number, "note": note}));
    say(app, auth, id, text, Some(number)).await
}

/// Seal a text into the conversation and tell the other side. `declines` is the request it
/// turns down.
pub(crate) async fn say(app: Arc<App>, auth: crate::auth::Auth, id: i64, text: String, declines: Option<String>) -> ApiResult<Json<Value>> {
    let sender = auth.address_bytes()?;
    let me = auth.address;
    let a = app.clone();
    let (mid, at) = app
        .store
        .write(move |c| {
            let conv = load_for(c, id, &me)?;
            let (to, to_is_seller) = (conv.peer(&me).to_string(), conv.role(&me) == "buyer");
            let now = db::now();
            let recent: i64 = c.query_row(
                "SELECT COUNT(*) FROM messages WHERE sender = ? AND created_at > ?",
                params![me, now - MESSAGE_WINDOW],
                |r| r.get(0),
            )?;
            if recent >= MESSAGES_PER_WINDOW {
                return Err(ApiError::rate(format!("at most {MESSAGES_PER_WINDOW} messages in ten minutes")));
            }
            if !to_is_seller && conv.want() {
                crate::wants::may_say(c, id, &conv.buyer, &me)?;
            }
            let sealed = a.cipher.seal(id, &sender, now, &text)?;
            let tx = c.transaction()?;
            tx.execute(
                "INSERT INTO messages (conversation, sender, created_at, nonce, body) VALUES (?,?,?,?,?)",
                params![id, me, now, &sealed.nonce[..], sealed.body],
            )?;
            let mid = tx.last_insert_rowid();
            tx.execute("UPDATE conversations SET last_at = ? WHERE id = ?", params![now, id])?;
            match &declines {
                Some(n) => {
                    tx.execute("UPDATE requests SET declined_at = ? WHERE number = ?", params![now, n])?;
                    crate::notify::queue(&tx, &format!("d:{n}"), &to, "declined", &format!("messages.html#c={id}"), now)?;
                }
                None => {
                    crate::notify::message(&tx, id, &to, to_is_seller, now)?;
                }
            }
            tx.commit()?;
            Ok::<_, ApiError>((mid, now))
        })
        .await?;
    Ok(Json(json!({"id": mid, "at": iso(at)})))
}

async fn unread(State(app): State<Arc<App>>, Actor(auth): Actor) -> ApiResult<Json<Value>> {
    let me = auth.address;
    // By the side the account is on: what it asked shops as a buyer, what buyers asked its shop.
    let (buyer, seller): (i64, i64) = app
        .store
        .read(move |c| {
            Ok::<_, ApiError>(c.query_row(
                "SELECT COALESCE(SUM(c.buyer = ?1), 0), COALESCE(SUM(c.seller = ?1), 0)
                 FROM messages m JOIN conversations c ON c.id = m.conversation
                 WHERE (c.buyer = ?1 OR c.seller = ?1) AND m.sender != ?1 AND m.read_at IS NULL",
                [&me],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await?;
    Ok(Json(json!({"count": buyer + seller, "buyer": buyer, "seller": seller})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_cleaning() {
        assert_eq!(clean_text("  第一行\r\n第二行\u{0}\t \n"), "第一行\n第二行");
    }

    #[test]
    fn after_parameter() {
        assert_eq!(parse_after(None).unwrap(), 0);
        assert_eq!(parse_after(Some("after=12".into())).unwrap(), 12);
        assert_eq!(parse_after(Some("x=1&after=3".into())).unwrap(), 3);
        assert!(parse_after(Some("after=-1".into())).is_err());
        assert!(parse_after(Some("after=abc".into())).is_err());
    }
}
