//! Screenshots a buyer puts beside the links of a buying request (spec §5.5). Unlike item
//! pictures they are private: re-encoded (which drops what the camera or the phone wrote into
//! the file), sealed, kept in the database, and answered only to the account that uploaded
//! one and to the two sides of the conversations it was sent to.

use anyhow::anyhow;
use axum::extract::{Path, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::sync::Arc;

use crate::app::App;
use crate::auth::Actor;
use crate::crypto::{hex_encode, random};
use crate::db;
use crate::error::{ApiError, ApiResult, ImageBody};

/// Longest edge a screenshot is kept at.
const EDGE: u32 = 1600;
const QUALITY: f32 = 72.0;
/// Screenshots one account may upload in 24 hours, and the bytes the whole site keeps in 24
/// hours: accounts cost nothing, so this bounds how fast uploads can fill the database.
pub const DAILY: i64 = 40;
const SITE_DAILY_BYTES: i64 = 256 * 1024 * 1024;
/// Screenshots beside one link.
pub const PER_LINK: usize = 3;
/// One that no request carries goes after this many seconds.
const LOOSE: i64 = 86_400;

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/shots", post(upload)).route("/shots/{id}", get(read))
}

fn seal_name(id: &str) -> String {
    format!("shot:{id}")
}

pub fn id_ok(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

async fn upload(State(app): State<Arc<App>>, Actor(auth): Actor, body: ImageBody) -> ApiResult<Json<Value>> {
    let (account, since) = (auth.address.clone(), db::now() - 86_400);
    let (mine, site) = app
        .store
        .read(move |c| {
            let mine: i64 = c.query_row(
                "SELECT COUNT(*) FROM shots WHERE account = ? AND created_at > ?",
                params![account, since],
                |r| r.get(0),
            )?;
            let site: i64 = c.query_row("SELECT COALESCE(SUM(bytes), 0) FROM shots WHERE created_at > ?", [since], |r| r.get(0))?;
            Ok::<_, ApiError>((mine, site))
        })
        .await?;
    if mine >= DAILY || site >= SITE_DAILY_BYTES {
        return Err(ApiError::rate(format!("at most {DAILY} screenshots a day")));
    }
    let _permit = app.image_jobs.acquire().await.map_err(|e| ApiError::from(anyhow!("image jobs: {e}")))?;
    let (w, h, webp) = tokio::task::spawn_blocking(move || crate::images::private_webp(&body.bytes, EDGE, QUALITY))
        .await
        .map_err(|e| ApiError::from(anyhow!("image task: {e}")))??;
    let id = hex_encode(&random::<16>()?);
    let sealed = app.records.seal(&seal_name(&id), &webp)?;
    let (account, key, bytes) = (auth.address, id.clone(), webp.len() as i64);
    app.store
        .write(move |c| {
            c.execute(
                "INSERT INTO shots (id, account, w, h, bytes, nonce, body, created_at) VALUES (?,?,?,?,?,?,?,?)",
                params![key, account, w, h, bytes, &sealed.nonce[..], sealed.body, db::now()],
            )?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(json!({"id": id, "w": w, "h": h})))
}

async fn read(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<String>) -> ApiResult<Response> {
    let none = || ApiError::not_found("no such screenshot");
    if !id_ok(&id) {
        return Err(none());
    }
    let (me, key) = (auth.address, id.clone());
    let row: Option<(Vec<u8>, Vec<u8>)> = app
        .store
        .read(move |c| {
            Ok::<_, ApiError>(
                c.query_row(
                    "SELECT s.nonce, s.body FROM shots s WHERE s.id = ?1 AND (s.account = ?2 OR EXISTS (
                       SELECT 1 FROM shot_links l JOIN conversations c ON c.id = l.conversation
                       WHERE l.shot = s.id AND (c.buyer = ?2 OR c.seller = ?2)))",
                    params![key, me],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?,
            )
        })
        .await?;
    // Someone else's reads as absent: the answer does not say that it exists.
    let (nonce, body) = row.ok_or_else(none)?;
    let webp = app.records.open(&seal_name(&id), &nonce, &body)?;
    Ok(([(header::CONTENT_TYPE, "image/webp")], webp).into_response())
}

/// The screenshots named are the account's own; tie them to a conversation it opened.
pub fn attach(c: &Connection, account: &str, conversation: i64, ids: &[String]) -> ApiResult<()> {
    for id in ids {
        let own: bool = c.query_row("SELECT EXISTS (SELECT 1 FROM shots WHERE id = ? AND account = ?)", params![id, account], |r| {
            r.get(0)
        })?;
        if !own {
            return Err(ApiError::form("a screenshot named was not uploaded by this account, or is gone"));
        }
        c.execute("INSERT OR IGNORE INTO shot_links (shot, conversation) VALUES (?,?)", params![id, conversation])?;
    }
    Ok(())
}

/// Remove the ones no request ever carried.
pub fn prune(c: &Connection, now: i64) -> rusqlite::Result<usize> {
    c.execute(
        "DELETE FROM shots WHERE created_at < ? AND NOT EXISTS (SELECT 1 FROM shot_links l WHERE l.shot = shots.id)",
        [now - LOOSE],
    )
}

/// An account's unsent screenshots go with it; those it sent stay with the conversation, as
/// its messages do.
pub fn forget(c: &Connection, account: &str) -> rusqlite::Result<()> {
    c.execute(
        "DELETE FROM shots WHERE account = ? AND NOT EXISTS (SELECT 1 FROM shot_links l WHERE l.shot = shots.id)",
        [account],
    )
    .map(|_| ())
}
