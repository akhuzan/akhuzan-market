//! The admin listener: a second HTTP interface on a loopback address, reached by the operator
//! through an SSH tunnel (`ssh -N -L 8751:127.0.0.1:8751 <host>`). Every request carries
//! `Authorization: Bearer <admin_token>`; nothing here is mounted on the public listener.
//!
//! `GET /admin/health`, `GET /admin/referrals?status=queued|done|failed|all`,
//! `POST /admin/referrals/<id>` with `{tx}`, `{error}`, `{retry: true}` or `{covered: true}`,
//! `GET /admin/shares` (the promoters' shares to declare), `POST /admin/shares` with
//! `{promoter, error}` (null once it is declared), `POST /admin/backup`,
//! `GET /admin/reports?status=open|all`, `POST /admin/reports/<id>` with `{status: "closed"}`.

use axum::extract::{Path, RawQuery, Request, State};
use axum::http::{header, HeaderValue};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

use crate::accounts::clean;
use crate::app::App;
use crate::crypto::ct_eq;
use crate::db::{self, iso};
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::referrals::{self, Outcome};
use crate::{backup, market};

/// Longest failure text the signer may post.
const ERROR_MAX: usize = 500;

pub fn router(app: Arc<App>) -> Router {
    Router::new()
        .route("/admin/health", get(health))
        .route("/admin/referrals", get(referral_list))
        .route("/admin/referrals/{id}", post(referral_settle))
        .route("/admin/shares", get(shares_due).post(shares_failed))
        .route("/admin/backup", post(backup_now))
        .route("/admin/reports", get(report_list))
        .route("/admin/reports/{id}", post(report_close))
        .fallback(not_found)
        .method_not_allowed_fallback(not_found)
        .layer(axum::middleware::from_fn_with_state(app.clone(), gate))
        .with_state(app)
}

async fn not_found() -> ApiError {
    ApiError::not_found("no such endpoint")
}

/// `akhuzan-market call GET|POST <path>`: one request to the running service's operator
/// interface, its body read from standard input, its answer printed. What works on the server
/// already through ssh needs neither a tunnel nor a copy of the token.
pub async fn run_call(cfg: &crate::config::Config, args: &[String]) -> anyhow::Result<bool> {
    let (method, path) = match args {
        [m, p] if (m == "GET" || m == "POST") && p.starts_with("/admin/") => (m.as_str(), p.as_str()),
        _ => anyhow::bail!("use: call GET|POST /admin/<path>"),
    };
    anyhow::ensure!(!cfg.admin_token.is_empty(), "admin_token is not set: the operator interface is off");
    let url = format!("http://{}{path}", cfg.admin_listen);
    let http = reqwest::Client::builder().no_proxy().timeout(std::time::Duration::from_secs(60)).build()?;
    let mut req = if method == "GET" { http.get(&url) } else { http.post(&url) };
    req = req.bearer_auth(&cfg.admin_token);
    if method == "POST" {
        let body = std::io::read_to_string(std::io::stdin())?;
        req = req.header(header::CONTENT_TYPE.as_str(), "application/json").body(body);
    }
    let res = req.send().await?;
    let ok = res.status().is_success();
    println!("{}", res.text().await?);
    Ok(ok)
}

/// The bearer token, compared in constant time; then the answer is never cached.
async fn gate(State(app): State<Arc<App>>, req: Request, next: Next) -> Response {
    let given = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .unwrap_or("");
    let ok = !app.cfg.admin_token.is_empty() && ct_eq(given.as_bytes(), app.cfg.admin_token.as_bytes());
    let mut res = if ok {
        next.run(req).await
    } else {
        ApiError::auth("admin token required").into_response()
    };
    let h = res.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    res
}

/// The one query parameter these routes take.
fn status_param(q: Option<String>, allowed: &[&str], default: &str) -> ApiResult<String> {
    let mut out = default.to_string();
    for pair in q.unwrap_or_default().split('&').filter(|p| !p.is_empty()) {
        match pair.split_once('=') {
            Some(("status", v)) if allowed.contains(&v) => out = v.to_string(),
            Some(("status", _)) => return Err(ApiError::form(format!("status is one of {}", allowed.join(", ")))),
            _ => return Err(ApiError::form("the only parameter is status")),
        }
    }
    Ok(out)
}

async fn health(State(app): State<Arc<App>>) -> ApiResult<Json<Value>> {
    let mut v = market::health(&app).await?;
    let (queued, failed, open) = app
        .store
        .read(|c| {
            let n = |sql: &str| c.query_row(sql, [], |r| r.get::<_, i64>(0));
            Ok::<_, ApiError>((
                n("SELECT COUNT(*) FROM referral_notes WHERE status = 'queued'")?,
                n("SELECT COUNT(*) FROM referral_notes WHERE status = 'failed'")?,
                n("SELECT COUNT(*) FROM reports WHERE status = 'open'")?,
            ))
        })
        .await?;
    v["referrals"] = json!({"queued": queued, "failed": failed});
    v["reports"] = json!({"open": open});
    v["backups"] = backup::health(&app).await;
    Ok(Json(v))
}

async fn referral_list(State(app): State<Arc<App>>, RawQuery(q): RawQuery) -> ApiResult<Json<Value>> {
    let status = status_param(q, &["queued", "done", "failed", "all"], "queued")?;
    let filter = (status != "all").then_some(status);
    let rows = app.store.read(move |c| Ok::<_, ApiError>(referrals::list(c, filter.as_deref())?)).await?;
    Ok(Json(Value::Array(rows)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SettleReq {
    tx: Option<String>,
    error: Option<String>,
    retry: Option<bool>,
    covered: Option<bool>,
}

fn parse_id(id: &str) -> ApiResult<i64> {
    id.parse::<i64>().ok().filter(|n| *n > 0).ok_or_else(|| ApiError::not_found("no such entry"))
}

async fn referral_settle(State(app): State<Arc<App>>, Path(id): Path<String>, JsonBody(req): JsonBody<SettleReq>) -> ApiResult<Json<Value>> {
    let id = parse_id(&id)?;
    let outcome = match (req.tx, req.error, req.retry, req.covered) {
        (Some(tx), None, None, None) => {
            let tx = tx.trim().to_ascii_lowercase();
            let ok = tx.len() == 66 && tx.starts_with("0x") && tx[2..].bytes().all(|b| b.is_ascii_hexdigit());
            if !ok {
                return Err(ApiError::form("tx must be 0x and 64 hexadecimal digits"));
            }
            Outcome::Sent(tx)
        }
        (None, Some(e), None, None) => {
            let e = clean(&e);
            if e.is_empty() || e.chars().count() > ERROR_MAX {
                return Err(ApiError::form(format!("error must be 1 to {ERROR_MAX} characters")));
            }
            Outcome::Failed(e)
        }
        (None, None, Some(true), None) => Outcome::Retry,
        (None, None, None, Some(true)) => Outcome::Covered,
        _ => return Err(ApiError::form("send exactly one of {tx}, {error}, {retry: true} or {covered: true}")),
    };
    app.store
        .write(move |c| match referrals::settle(c, id, &outcome, db::now())? {
            Ok(()) => Ok(()),
            Err("no such note") => Err(ApiError::not_found("no such note")),
            Err(why) => Err(ApiError::forbidden(why)),
        })
        .await?;
    let row = app
        .store
        .read(move |c| Ok::<_, ApiError>(referrals::list(c, None)?.into_iter().find(|r| r["id"] == id)))
        .await?;
    row.map(Json).ok_or_else(|| ApiError::not_found("no such note"))
}

async fn shares_due(State(app): State<Arc<App>>) -> ApiResult<Json<Value>> {
    let (snap, guild) = (app.market.snapshot(), app.cfg.guild.address.clone());
    app.market.look.notify_one();
    let v = app
        .store
        .write(move |c| Ok::<_, ApiError>(crate::shares::due(c, snap.as_deref(), &guild, db::now())?))
        .await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SharesReq {
    promoter: String,
    error: Option<String>,
}

async fn shares_failed(State(app): State<Arc<App>>, JsonBody(req): JsonBody<SharesReq>) -> ApiResult<Json<Value>> {
    let who = crate::eth::parse_address(&req.promoter).ok_or_else(|| ApiError::form("promoter must be an address"))?;
    let error = req.error.map(|e| clean(&e));
    if error.as_ref().is_some_and(|e| e.is_empty() || e.chars().count() > ERROR_MAX) {
        return Err(ApiError::form(format!("error must be 1 to {ERROR_MAX} characters")));
    }
    app.store
        .write(move |c| Ok::<_, ApiError>(crate::shares::failed(c, &who, error.as_deref(), db::now())?))
        .await?;
    app.market.changed();
    Ok(Json(json!({"ok": true})))
}

async fn backup_now(State(app): State<Arc<App>>) -> ApiResult<Json<Value>> {
    if app.cfg.backup.key.is_none() {
        return Err(ApiError::forbidden(backup::NO_KEY));
    }
    match backup::run_now(&app).await {
        Ok(m) => Ok(Json(json!({"file": m.file, "sha256": m.sha256, "bytes": m.bytes}))),
        Err(e) => {
            tracing::error!("backup: {e:#}");
            Err(ApiError::unavailable(format!("the backup failed: {e:#}")))
        }
    }
}

async fn report_list(State(app): State<Arc<App>>, RawQuery(q): RawQuery) -> ApiResult<Json<Value>> {
    let status = status_param(q, &["open", "all"], "open")?;
    let a = app.clone();
    let rows = app
        .store
        .read(move |c| {
            let mut st = c.prepare(
                "SELECT id, reporter, kind, target, reason, note, created_at, status, closed_at FROM reports
                 WHERE ?1 = 'all' OR status = 'open' ORDER BY id",
            )?;
            let rows = st
                .query_map([&status], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, i64>(6)?,
                        r.get::<_, String>(7)?,
                        r.get::<_, Option<i64>>(8)?,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut out = Vec::with_capacity(rows.len());
            for (id, reporter, kind, target, reason, note, at, status, closed) in rows {
                let mut v = json!({
                    "id": id, "reporter": reporter, "kind": kind, "target": target, "reason": reason, "note": note,
                    "createdAt": iso(at), "status": status, "closedAt": closed.map(iso),
                });
                // The reported message itself: the operator holds the key to read it (spec §5.3).
                if kind == "message" {
                    v["message"] = reported_message(c, &a, &target)?;
                }
                out.push(v);
            }
            Ok::<_, ApiError>(out)
        })
        .await?;
    Ok(Json(Value::Array(rows)))
}

/// `{conversation, item, buyer, seller, from, at, text}` of a reported `<conversation>:<message>`.
pub(crate) fn reported_message(c: &rusqlite::Connection, app: &App, target: &str) -> ApiResult<Value> {
    let Some((conv, msg)) = target.split_once(':').and_then(|(a, b)| Some((a.parse::<i64>().ok()?, b.parse::<i64>().ok()?))) else {
        return Ok(Value::Null);
    };
    let row = c
        .query_row(
            "SELECT c.item, c.buyer, c.seller, m.sender, m.created_at, m.nonce, m.body FROM messages m
             JOIN conversations c ON c.id = m.conversation WHERE m.id = ? AND m.conversation = ?",
            params![msg, conv],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, Vec<u8>>(5)?,
                    r.get::<_, Vec<u8>>(6)?,
                ))
            },
        )
        .optional()?;
    let Some((item, buyer, seller, sender, at, nonce, body)) = row else {
        return Ok(Value::Null);
    };
    let who = crate::eth::address_bytes(&sender).ok_or_else(|| ApiError::from(anyhow::anyhow!("stored sender {sender} is malformed")))?;
    let text = app.cipher.open(conv, &who, at, &nonce, &body)?;
    Ok(json!({"conversation": conv, "item": item, "buyer": buyer, "seller": seller, "from": sender, "at": iso(at), "text": text}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReportStatus {
    status: String,
}

async fn report_close(State(app): State<Arc<App>>, Path(id): Path<String>, JsonBody(req): JsonBody<ReportStatus>) -> ApiResult<Json<Value>> {
    let id = parse_id(&id)?;
    if req.status != "closed" {
        return Err(ApiError::form("status must be closed"));
    }
    app.store
        .write(move |c| {
            let st: Option<String> = c.query_row("SELECT status FROM reports WHERE id = ?", [id], |r| r.get(0)).optional()?;
            match st.as_deref() {
                None => Err(ApiError::not_found("no such report")),
                Some("closed") => Ok(()),
                Some(_) => {
                    c.execute("UPDATE reports SET status = 'closed', closed_at = ? WHERE id = ?", params![db::now(), id])?;
                    Ok(())
                }
            }
        })
        .await?;
    Ok(Json(json!({"ok": true})))
}
