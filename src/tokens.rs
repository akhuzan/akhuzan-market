//! Agent tokens (spec §5.7): a second kind of bearer token an account makes for a program
//! that acts for it, such as the MCP server an AI agent drives.
//!
//! A session comes from signing in and can do everything the account can. An agent token
//! is made in the account's settings, shown once, and can do only what a handler asks for by
//! taking `Actor` instead of `Auth`: read the account and its conversations, write messages,
//! send buying requests, declare as a buying agent, upload pictures, write reviews. It cannot
//! change the profile, the password or the keys the account vouches for, delete the account,
//! or make and revoke tokens: those handlers take `Auth`, which no agent token satisfies.
//!
//! An AI app connected by address (`connect`) holds agent tokens too, short ones it renews. Its
//! account said on the consent page whether it may act or only read, and one that may act also
//! writes the shop's profile and terms (`auth::Keeper`), which the page names.

use axum::extract::{Path, State};
use axum::routing::{delete, get};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

use crate::app::App;
use crate::auth::Auth;
use crate::crypto::{hex_encode, random, sha256};
use crate::db::{self, iso};
use crate::error::{ApiError, ApiResult, JsonBody};

/// What an agent token starts with, so the two kinds are told apart at a glance.
pub const PREFIX: &str = "amk_";
/// Tokens one account may hold.
pub const TOKENS_MAX: i64 = 5;
/// Seconds a token lives; it is not extended by use.
pub const TOKEN_TTL: i64 = 180 * 86_400;
/// Longest label, in characters.
pub const LABEL_MAX: usize = 40;
/// `used_at` is written at most this often.
const USED_STEP: i64 = 3600;

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/me/tokens", get(list).post(create))
        .route("/me/tokens/{id}", delete(revoke))
}

/// What a live agent token lets its holder do.
pub struct Held {
    pub account: String,
    pub hash: [u8; 32],
    /// None: a token the account made by hand, which acts as it always has. Some: one of a
    /// connected AI app (`connect`), and whether the account let it act or only read.
    pub app: Option<bool>,
}

/// The account a token acts for, when it is a live agent token. Marks it used.
pub fn account_of(c: &Connection, token: &str, now: i64) -> rusqlite::Result<Option<Held>> {
    if !token.starts_with(PREFIX) {
        return Ok(None);
    }
    let hash = sha256(token.as_bytes());
    let row = c
        .query_row(
            "SELECT t.account, t.expires_at, t.used_at, t.connection, n.acts FROM agent_tokens t
             LEFT JOIN connections n ON n.id = t.connection WHERE t.token_hash = ?",
            [&hash[..]],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<bool>>(4)?,
                ))
            },
        )
        .optional()?;
    // A token of a connection that is gone is gone with it.
    let Some((account, _, used, connection, acts)) = row.filter(|(_, expires, _, conn, acts)| *expires > now && (conn.is_empty() || acts.is_some())) else {
        return Ok(None);
    };
    if used.is_none_or(|u| u < now - USED_STEP) {
        c.execute("UPDATE agent_tokens SET used_at = ? WHERE token_hash = ?", params![now, &hash[..]])?;
        c.execute("UPDATE connections SET used_at = ? WHERE id = ?", params![now, connection])?;
    }
    Ok(Some(Held { account, hash, app: acts }))
}

/// Whether this is the hash of an agent token still good.
pub fn live(c: &Connection, hash: &[u8; 32], now: i64) -> rusqlite::Result<bool> {
    c.query_row(
        "SELECT EXISTS (SELECT 1 FROM agent_tokens WHERE token_hash = ? AND expires_at > ?)",
        params![&hash[..], now],
        |r| r.get(0),
    )
}

fn rows(c: &Connection, account: &str, now: i64) -> rusqlite::Result<Vec<Value>> {
    let mut st = c.prepare(
        "SELECT token_hash, label, created_at, used_at, expires_at FROM agent_tokens WHERE account = ? AND expires_at > ? AND connection = '' ORDER BY created_at, token_hash",
    )?;
    let out = st
        .query_map(params![account, now], |r| {
            let hash: Vec<u8> = r.get(0)?;
            Ok(json!({
                // The first bytes of the hash name a token without being it.
                "id": hex_encode(&hash[..8]), "label": r.get::<_, String>(1)?, "createdAt": iso(r.get(2)?),
                "usedAt": r.get::<_, Option<i64>>(3)?.map(iso), "expiresAt": iso(r.get(4)?),
            }))
        })?
        .collect();
    out
}

async fn list(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    let (account, now) = (auth.address, db::now());
    Ok(Json(
        json!({"tokens": app.store.read(move |c| Ok::<_, ApiError>(rows(c, &account, now)?)).await?}),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateReq {
    #[serde(default)]
    label: String,
}

async fn create(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<CreateReq>) -> ApiResult<Json<Value>> {
    let label = crate::accounts::clean(&req.label);
    if label.chars().count() > LABEL_MAX {
        return Err(ApiError::form(format!("label is at most {LABEL_MAX} characters")));
    }
    let token = format!("{PREFIX}{}", hex_encode(&random::<32>()?));
    let (hash, account, now) = (sha256(token.as_bytes()), auth.address, db::now());
    let tokens = app
        .store
        .write(move |c| {
            c.execute("DELETE FROM agent_tokens WHERE expires_at <= ?", [now])?;
            let have: i64 = c.query_row("SELECT COUNT(*) FROM agent_tokens WHERE account = ? AND connection = ''", [&account], |r| {
                r.get(0)
            })?;
            if have >= TOKENS_MAX {
                return Err(ApiError::forbidden(format!(
                    "an account holds at most {TOKENS_MAX} agent tokens; revoke one first"
                )));
            }
            c.execute(
                "INSERT INTO agent_tokens (token_hash, account, label, created_at, expires_at) VALUES (?,?,?,?,?)",
                params![&hash[..], account, label, now, now + TOKEN_TTL],
            )?;
            Ok(rows(c, &account, now)?)
        })
        .await?;
    tracing::info!("agent token made");
    // The one time the token itself is shown.
    Ok(Json(json!({"token": token, "id": hex_encode(&hash[..8]), "tokens": tokens})))
}

async fn revoke(State(app): State<Arc<App>>, auth: Auth, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let prefix = crate::crypto::hex_decode(&id)
        .filter(|b| b.len() == 8)
        .ok_or_else(|| ApiError::form("id is 16 hexadecimal digits"))?;
    let (account, now) = (auth.address, db::now());
    let tokens = app
        .store
        .write(move |c| {
            let n = c.execute(
                "DELETE FROM agent_tokens WHERE account = ? AND connection = '' AND substr(token_hash, 1, 8) = ?",
                params![account, prefix],
            )?;
            if n == 0 {
                return Err(ApiError::not_found("no such token"));
            }
            Ok(rows(c, &account, now)?)
        })
        .await?;
    Ok(Json(json!({"tokens": tokens})))
}

/// An account's tokens go with the account.
pub fn forget(c: &Connection, account: &str) -> rusqlite::Result<()> {
    c.execute("DELETE FROM agent_tokens WHERE account = ?", [account]).map(|_| ())
}
