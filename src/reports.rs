//! Reports to the operator about an item, a shop, a consultation message, a review or a want.

use axum::extract::State;
use axum::routing::post;
use axum::{Json, Router};
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

use crate::accounts::clean;
use crate::app::App;
use crate::auth::Auth;
use crate::db;
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::eth;

pub const KINDS: [&str; 5] = ["item", "shop", "message", "review", "want"];
pub const REASONS: [&str; 4] = ["prohibited", "mismatch", "scam", "other"];
pub const NOTE_MAX: usize = 500;
/// Longest target for kinds whose target is free-form (item ids, review references).
const TARGET_MAX: usize = 128;
/// Reports one account may file in 24 hours.
pub const DAILY_REPORTS: i64 = 20;

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/reports", post(report))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReportReq {
    kind: String,
    target: String,
    reason: String,
    note: Option<String>,
}

async fn report(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<ReportReq>) -> ApiResult<Json<Value>> {
    if !KINDS.contains(&req.kind.as_str()) {
        return Err(ApiError::form("kind must be item, shop, message, review or want"));
    }
    if !REASONS.contains(&req.reason.as_str()) {
        return Err(ApiError::form("reason must be prohibited, mismatch, scam or other"));
    }
    let note = clean(req.note.as_deref().unwrap_or(""));
    if note.chars().count() > NOTE_MAX {
        return Err(ApiError::form(format!("note is longer than {NOTE_MAX} characters")));
    }
    let mut message_ref = None;
    let target = match req.kind.as_str() {
        "shop" => eth::parse_address(req.target.trim()).ok_or_else(|| ApiError::form("a shop is reported by its address"))?,
        "message" => {
            let (conv, msg) = req
                .target
                .trim()
                .split_once(':')
                .and_then(|(a, b)| Some((a.parse::<i64>().ok()?, b.parse::<i64>().ok()?)))
                .ok_or_else(|| ApiError::form("a message is reported as <conversation id>:<message id>"))?;
            message_ref = Some((conv, msg));
            format!("{conv}:{msg}")
        }
        _ => {
            let t = clean(&req.target);
            if t.is_empty() || t.chars().count() > TARGET_MAX {
                return Err(ApiError::form(format!("target must be 1 to {TARGET_MAX} characters")));
            }
            t
        }
    };
    let me = auth.address;
    app.store
        .write(move |c| {
            if let Some((conv, msg)) = message_ref {
                let row: Option<(String, String)> = c
                    .query_row(
                        "SELECT c.buyer, c.seller FROM messages m JOIN conversations c ON c.id = m.conversation
                         WHERE m.id = ? AND m.conversation = ?",
                        params![msg, conv],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                let (buyer, seller) = row.ok_or_else(|| ApiError::not_found("no such message"))?;
                if buyer != me && seller != me {
                    return Err(ApiError::forbidden("only a participant can report a message"));
                }
            }
            let today: i64 = c.query_row(
                "SELECT COUNT(*) FROM reports WHERE reporter = ? AND created_at > ?",
                params![me, db::now() - 86_400],
                |r| r.get(0),
            )?;
            if today >= DAILY_REPORTS {
                return Err(ApiError::rate(format!("at most {DAILY_REPORTS} reports a day")));
            }
            c.execute(
                "INSERT INTO reports (reporter, kind, target, reason, note, created_at) VALUES (?,?,?,?,?,?)",
                params![me, req.kind, target, req.reason, note, db::now()],
            )?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(json!({"ok": true})))
}
