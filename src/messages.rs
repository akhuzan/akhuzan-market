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
/// A conversation's `item` when it is about a buying request and no catalog item.
const REQUEST_ITEM: &str = "req:";

/// The request a stored message text carries, if it is one.
fn request_of(text: &str) -> Option<Value> {
    serde_json::from_str(text.strip_prefix(REQUEST_MARK)?).ok()
}

/// The reason stored with a request turned down; empty when none was given.
pub(crate) fn decline_of(text: &str) -> Option<&str> {
    text.strip_prefix(DECLINE_MARK)
}

/// The request a conversation was opened with.
pub(crate) fn first_request(app: &App, c: &Connection, id: i64) -> ApiResult<Option<Value>> {
    let row: Option<(String, i64, Vec<u8>, Vec<u8>)> = c
        .prepare_cached("SELECT sender, created_at, nonce, body FROM messages WHERE conversation = ? ORDER BY id LIMIT 1")?
        .query_row([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .optional()?;
    let Some((sender, at, nonce, body)) = row else { return Ok(None) };
    Ok(request_of(&app.cipher.open(id, &sender_bytes(&sender)?, at, &nonce, &body)?))
}

/// The same, as the JSON text it was stored as.
pub(crate) fn request_text(text: &str) -> Option<&str> {
    text.strip_prefix(REQUEST_MARK)
}

/// The buying agent's account a request with this number went to.
pub fn request_agent(c: &Connection, r#ref: &str) -> rusqlite::Result<Option<String>> {
    c.query_row("SELECT seller FROM conversations WHERE item = ?", [format!("{REQUEST_ITEM}{}", r#ref)], |r| {
        r.get(0)
    })
    .optional()
}

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/conversations", get(list).post(open))
        .route("/requests", post(request))
        .route("/conversations/{id}", get(read))
        .route("/conversations/{id}/transcript", get(crate::transcript::export))
        .route("/conversations/{id}/messages", post(send))
        .route("/conversations/{id}/decline", post(decline))
        .route("/unread", get(unread))
}

pub(crate) struct Conversation {
    pub(crate) id: i64,
    pub(crate) item: String,
    pub(crate) buyer: String,
    pub(crate) seller: String,
}

impl Conversation {
    /// The number of the buying request it is about, if it is about one.
    pub(crate) fn request(&self) -> Option<&str> {
        self.item.strip_prefix(REQUEST_ITEM)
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
    item: String,
}

async fn open(State(app): State<Arc<App>>, Actor(auth): Actor, JsonBody(req): JsonBody<OpenReq>) -> ApiResult<Json<Value>> {
    let me = auth.address;
    let id = app
        .store
        .write(move |c| {
            let shop: Option<(Option<String>, String)> = c
                .query_row("SELECT account, seller FROM items WHERE id = ?", [&req.item], |r| Ok((r.get(0)?, r.get(1)?)))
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
            let existing: Option<i64> = c
                .query_row("SELECT id FROM conversations WHERE item = ? AND buyer = ?", params![req.item, me], |r| r.get(0))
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
                params![req.item, me, shop, now, now],
            )?;
            Ok(c.last_insert_rowid())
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

/// A buyer sends a link to one or more buying agents (spec §5.5): one conversation each,
/// opened by the request itself, with its own number for the quote to answer to.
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
        let platform = crate::consts::platform_of(&link)
            .filter(|_| link.len() <= 300 && link.bytes().all(|b| b.is_ascii_graphic()))
            .ok_or_else(|| ApiError::form("links are http(s) links of printable ASCII, at most 300 bytes"))?
            .id;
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
        let mut v = json!({"url": link, "platform": platform});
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
            platforms.push(platform);
            shots.extend(it.shots);
        }
    }
    if links.is_empty() || links.len() > crate::consts::SOURCES_MAX {
        return Err(ApiError::form(format!("a request carries between 1 and {} links", crate::consts::SOURCES_MAX)));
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
    let body = format!(
        "{REQUEST_MARK}{}",
        json!({"links": links,
               "country": country, "spec": spec, "city": city, "note": note})
    );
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
            let opened: i64 = c.query_row(
                "SELECT COUNT(*) FROM conversations WHERE buyer = ? AND created_at > ?",
                params![me, now - 86_400],
                |r| r.get(0),
            )?;
            if opened + agents.len() as i64 > DAILY_CONVERSATIONS {
                return Err(ApiError::rate(format!("at most {DAILY_CONVERSATIONS} new conversations a day")));
            }
            let tx = c.transaction()?;
            let mut out = Vec::new();
            for agent in &agents {
                let number = crate::crypto::hex_encode(&crate::crypto::random::<10>()?);
                tx.execute(
                    "INSERT INTO conversations (item, buyer, seller, created_at, last_at) VALUES (?,?,?,?,?)",
                    params![format!("{REQUEST_ITEM}{number}"), me, agent, now, now],
                )?;
                let id = tx.last_insert_rowid();
                let sealed = a.cipher.seal(id, &sender, now, &body)?;
                tx.execute(
                    "INSERT INTO messages (conversation, sender, created_at, nonce, body) VALUES (?,?,?,?,?)",
                    params![id, me, now, &sealed.nonce[..], sealed.body],
                )?;
                crate::shots::attach(&tx, &me, id, &shots)?;
                crate::notify::message(&tx, id, agent, true, true, now)?;
                out.push(json!({"id": id, "ref": number, "agent": agent}));
            }
            tx.commit()?;
            Ok::<_, ApiError>(out)
        })
        .await?;
    Ok(Json(Value::Array(out)))
}

async fn list(State(app): State<Arc<App>>, Actor(auth): Actor) -> ApiResult<Json<Value>> {
    let me = auth.address;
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
            let mut out = Vec::new();
            for row in rows {
                let (conv, last_at, title, image, last, unread) = row?;
                let mut declined = false;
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
                    "request": conv.item.strip_prefix(REQUEST_ITEM),
                    "declined": declined,
                    "itemTitle": title,
                    "itemImage": image.map(|s| App::img_url(&format!("{s}-480.webp"))),
                    "peer": peer_json(c, conv.peer(&me), conv.role(&me) == "seller")?,
                    "role": conv.role(&me),
                    "lastAt": iso(last_at),
                    "lastText": last_text,
                    "unread": unread,
                }));
            }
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
    // Read on a reader; the writer is taken only when there is something to mark read.
    let (out, through, unread) = app
        .store
        .read(move |c| {
            let conv = load_for(c, id, &m)?;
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
                messages.push(match (request_of(&text), decline_of(&text)) {
                    (Some(r), _) => json!({"id": mid, "from": sender, "text": "", "request": r, "at": iso(at)}),
                    (None, Some(why)) => json!({"id": mid, "from": sender, "text": "", "declined": {"note": why}, "at": iso(at)}),
                    (None, None) => json!({"id": mid, "from": sender, "text": text, "at": iso(at)}),
                });
                through = through.max(mid);
            }
            drop(st);
            let out = json!({
                "id": conv.id,
                "item": conv.item,
                "request": conv.item.strip_prefix(REQUEST_ITEM),
                "peer": peer_json(c, conv.peer(&m), conv.role(&m) == "seller")?,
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
    say(app, auth, id, text, false).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeclineReq {
    #[serde(default)]
    note: String,
}

/// A buying agent turns a request down, with or without a reason. The conversation stays open.
async fn decline(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<String>, JsonBody(req): JsonBody<DeclineReq>) -> ApiResult<Json<Value>> {
    let id = parse_id(&id)?;
    let note = clean_text(&req.note);
    if note.chars().count() > DECLINE_MAX {
        return Err(ApiError::form(format!("the reason is at most {DECLINE_MAX} characters")));
    }
    say(app, auth, id, format!("{DECLINE_MARK}{note}"), true).await
}

/// Seal a text into the conversation and tell the other side.
async fn say(app: Arc<App>, auth: crate::auth::Auth, id: i64, text: String, declines: bool) -> ApiResult<Json<Value>> {
    let sender = auth.address_bytes()?;
    let me = auth.address;
    let a = app.clone();
    let (mid, at) = app
        .store
        .write(move |c| {
            let conv = load_for(c, id, &me)?;
            if declines && (conv.request().is_none() || conv.role(&me) != "seller") {
                return Err(ApiError::forbidden("only the agent a request went to can turn it down"));
            }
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
            let sealed = a.cipher.seal(id, &sender, now, &text)?;
            let tx = c.transaction()?;
            tx.execute(
                "INSERT INTO messages (conversation, sender, created_at, nonce, body) VALUES (?,?,?,?,?)",
                params![id, me, now, &sealed.nonce[..], sealed.body],
            )?;
            let mid = tx.last_insert_rowid();
            tx.execute("UPDATE conversations SET last_at = ? WHERE id = ?", params![now, id])?;
            if declines {
                crate::notify::queue(&tx, &format!("d:{id}"), &to, "declined", &format!("messages.html#c={id}"), now)?;
            } else {
                crate::notify::message(&tx, id, &to, to_is_seller, false, now)?;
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
