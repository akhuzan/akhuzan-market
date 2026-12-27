//! What visitors asked the AI and what it answered (spec §5.3.2), kept for the help desk to read:
//! sealed, for ninety days, and until the visitor clears the chat. Nobody's account, address or
//! network address is kept with it: a chat is known by a number its browser tab made up.

use axum::extract::{Path, State};
use axum::routing::{delete, get};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::sync::Arc;

use crate::app::App;
use crate::auth::Auth;
use crate::crypto::{derive, hex_encode, sha256};
use crate::db::iso;
use crate::error::{ApiError, ApiResult};

const KEEP: i64 = 90 * 86_400;
const CHATS_MAX: usize = 300;
/// Turns kept of one chat.
const TURNS_MAX: i64 = 200;

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/support/ask/{chat}", delete(clear))
        .route("/desk/ai", get(list))
        .route("/desk/ai/{id}", get(read))
}

/// The number a tab gives its chat: 32 hexadecimal digits.
pub fn chat_ok(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The number is what clears the chat, so only its tag is kept.
fn tag(app: &App, chat: &str) -> String {
    let key = derive(&app.cfg.secret, "akhuzan.market ai chat");
    hex_encode(&sha256(&[&key[..], chat.as_bytes()].concat())[..16])
}

/// Keep one turn: the visitor's question (`end` None) or the answer, and how it ended.
pub fn keep(app: &App, c: &Connection, chat: &str, lang: &str, end: Option<&str>, text: &str, now: i64) -> ApiResult<()> {
    let key = tag(app, chat);
    // An answer to a chat cleared meanwhile does not bring it back.
    if end.is_none() {
        c.execute(
            "INSERT INTO ai_chats (key, lang, last_at) VALUES (?1,?2,?3) ON CONFLICT (key) DO UPDATE SET last_at = ?3, lang = ?2",
            params![key, lang, now],
        )?;
    }
    let id: Option<i64> = c.query_row("SELECT id FROM ai_chats WHERE key = ?", [&key], |r| r.get(0)).optional()?;
    let Some(id) = id else { return Ok(()) };
    let n: i64 = c.query_row("SELECT COUNT(*) FROM ai_turns WHERE chat = ?", [id], |r| r.get(0))?;
    if n >= TURNS_MAX {
        return Ok(());
    }
    let s = app.records.seal(&format!("ai chat:{id}"), text.as_bytes())?;
    c.execute(
        "INSERT INTO ai_turns (chat, how, nonce, body, at) VALUES (?,?,?,?,?)",
        params![id, end, &s.nonce[..], s.body, now],
    )?;
    Ok(())
}

/// The last turns of a chat since a moment, oldest first: whether the visitor's, and the words.
/// An answer that failed is left out with its question.
pub fn recent(app: &App, c: &Connection, chat: &str, n: usize, since: i64) -> ApiResult<Vec<(bool, String)>> {
    let id: Option<i64> = c
        .query_row("SELECT id FROM ai_chats WHERE key = ?", [tag(app, chat)], |r| r.get(0))
        .optional()?;
    let Some(id) = id else { return Ok(Vec::new()) };
    type Row = (Option<String>, Vec<u8>, Vec<u8>);
    let mut rows: Vec<Row> = c
        .prepare("SELECT how, nonce, body FROM ai_turns WHERE chat = ? AND at >= ? ORDER BY id DESC LIMIT ?")?
        .query_map(params![id, since, n as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    rows.reverse();
    let mut out: Vec<(bool, String)> = Vec::new();
    for (how, nonce, body) in rows {
        let text = String::from_utf8(app.records.open(&format!("ai chat:{id}"), &nonce, &body)?).unwrap_or_default();
        match how.as_deref() {
            None => out.push((true, text)),
            Some("ok" | "cut") if !text.is_empty() => out.push((false, text)),
            Some(_) => {
                if out.last().is_some_and(|t| t.0) {
                    out.pop();
                }
            }
        }
    }
    Ok(out)
}

pub fn forget(app: &App, c: &mut Connection, chat: &str) -> ApiResult<()> {
    let key = tag(app, chat);
    let tx = c.transaction()?;
    tx.execute("DELETE FROM ai_turns WHERE chat IN (SELECT id FROM ai_chats WHERE key = ?)", [&key])?;
    tx.execute("DELETE FROM ai_chats WHERE key = ?", [&key])?;
    tx.commit()?;
    Ok(())
}

/// The visitor clears the chat: it goes here too.
async fn clear(State(app): State<Arc<App>>, Path(chat): Path<String>) -> ApiResult<Json<Value>> {
    if !chat_ok(&chat) {
        return Err(ApiError::form("chat is 32 hexadecimal digits"));
    }
    let a = app.clone();
    app.store.write(move |c| forget(&a, c, &chat)).await?;
    Ok(Json(json!({"cleared": true})))
}

fn only_desk(app: &App, auth: &Auth) -> ApiResult<()> {
    match app.cfg.support.account.as_deref() == Some(auth.address.as_str()) {
        true => Ok(()),
        false => Err(ApiError::not_found("no such endpoint")),
    }
}

/// (by the visitor, how the answer ended, text, at)
type Turn = (bool, Option<String>, String, i64);

fn turns(app: &App, c: &Connection, id: i64, first: usize) -> ApiResult<Vec<Turn>> {
    type Row = (Option<String>, Vec<u8>, Vec<u8>, i64);
    let rows: Vec<Row> = c
        .prepare("SELECT how, nonce, body, at FROM ai_turns WHERE chat = ? ORDER BY id LIMIT ?")?
        .query_map(params![id, first as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    rows.into_iter()
        .map(|(how, nonce, b, at)| {
            let text = String::from_utf8(app.records.open(&format!("ai chat:{id}"), &nonce, &b)?).map_err(anyhow::Error::from)?;
            Ok((how.is_none(), how, text, at))
        })
        .collect()
}

/// The chats, the newest first, each by its first question.
async fn list(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    only_desk(&app, &auth)?;
    let a = app.clone();
    let out = app
        .store
        .read(move |c| {
            let rows: Vec<(i64, String, i64, i64)> = c
                .prepare(
                    "SELECT c.id, c.lang, c.last_at, (SELECT COUNT(*) FROM ai_turns t WHERE t.chat = c.id AND t.how IS NULL)
                       FROM ai_chats c ORDER BY c.last_at DESC, c.id DESC LIMIT ?",
                )?
                .query_map([CHATS_MAX as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let mut out = Vec::new();
            for (id, lang, at, asked) in rows {
                let first: String = turns(&a, c, id, 1)?.pop().map(|t| t.2.chars().take(120).collect()).unwrap_or_default();
                out.push(json!({"id": id, "lang": lang, "lastAt": iso(at), "asked": asked, "first": first}));
            }
            Ok::<_, ApiError>(out)
        })
        .await?;
    Ok(Json(json!({"chats": out})))
}

async fn read(State(app): State<Arc<App>>, auth: Auth, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    only_desk(&app, &auth)?;
    let a = app.clone();
    let v = app
        .store
        .read(move |c| {
            let lang: Option<String> = c.query_row("SELECT lang FROM ai_chats WHERE id = ?", [id], |r| r.get(0)).optional()?;
            let lang = lang.ok_or_else(|| ApiError::not_found("no such chat"))?;
            let l: Vec<Value> = turns(&a, c, id, TURNS_MAX as usize)?
                .into_iter()
                .map(|(me, how, text, at)| json!({"from": if me { "me" } else { "ai" }, "text": text, "at": iso(at), "end": how}))
                .collect();
            Ok::<_, ApiError>(json!({"id": id, "lang": lang, "turns": l}))
        })
        .await?;
    Ok(Json(v))
}

/// Drop chats ninety days old.
pub fn sweep(c: &Connection, now: i64) -> rusqlite::Result<()> {
    c.execute("DELETE FROM ai_turns WHERE chat IN (SELECT id FROM ai_chats WHERE last_at < ?)", [now - KEEP])?;
    c.execute("DELETE FROM ai_chats WHERE last_at < ?", [now - KEEP])?;
    Ok(())
}
