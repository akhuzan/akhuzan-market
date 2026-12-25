//! Where a buyer lives, and who sends there (spec §5.4).
//!
//! A buyer picks a country first; the agents that send there follow from the public
//! declarations. For a country nobody sends to yet, an account can say it is waiting: it is
//! told once an agent does, and agents see how many wait where. Only the numbers are public.

use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, put};
use axum::{Json, Router};
use rusqlite::params;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

use crate::app::App;
use crate::auth::Auth;
use crate::db;
use crate::error::{ApiError, ApiResult, JsonBody};

/// How many countries one account may wait for.
const WANTS_MAX: i64 = 5;

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/places", get(waiting))
        .route("/me/places", put(want).get(mine).delete(unwant))
}

/// `{places: [{country, waiting}]}`: how many accounts wait for an agent, by country.
async fn waiting(State(app): State<Arc<App>>, headers: HeaderMap) -> ApiResult<Response> {
    let rows: Vec<(String, i64)> = app
        .store
        .read(|c| {
            Ok::<_, ApiError>(
                c.prepare("SELECT country, COUNT(*) FROM place_wants GROUP BY country ORDER BY country")?
                    .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<rusqlite::Result<_>>()?,
            )
        })
        .await?;
    let places = rows.into_iter().map(|(c, n)| json!({"country": c, "waiting": n})).collect();
    Ok(crate::market::tagged(&headers, "places", places))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaceReq {
    country: String,
}

fn abroad(s: &str) -> ApiResult<String> {
    crate::consts::country_ok(s)
        .then(|| s.to_string())
        .ok_or_else(|| ApiError::form("country is a destination abroad, two upper-case letters of ISO 3166-1"))
}

async fn list(app: &App, account: String) -> ApiResult<Json<Value>> {
    let l: Vec<String> = app
        .store
        .read(move |c| {
            Ok::<_, ApiError>(
                c.prepare("SELECT country FROM place_wants WHERE account = ? ORDER BY country")?
                    .query_map([&account], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?,
            )
        })
        .await?;
    Ok(Json(json!({ "waiting": l })))
}

async fn mine(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    list(&app, auth.address).await
}

async fn want(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<PlaceReq>) -> ApiResult<Json<Value>> {
    let (country, account) = (abroad(&req.country)?, auth.address.clone());
    app.store
        .write(move |c| {
            let n: i64 = c.query_row(
                "SELECT COUNT(*) FROM place_wants WHERE account = ? AND country <> ?",
                params![account, country],
                |r| r.get(0),
            )?;
            if n >= WANTS_MAX {
                return Err(ApiError::form(format!("an account waits for at most {WANTS_MAX} countries")));
            }
            c.execute(
                "INSERT OR IGNORE INTO place_wants (account, country, at) VALUES (?,?,?)",
                params![account, country, db::now()],
            )?;
            Ok(())
        })
        .await?;
    list(&app, auth.address).await
}

async fn unwant(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<PlaceReq>) -> ApiResult<Json<Value>> {
    let (country, account) = (abroad(&req.country)?, auth.address.clone());
    app.store
        .write(move |c| {
            c.execute("DELETE FROM place_wants WHERE account = ? AND country = ?", params![account, country])?;
            Ok::<_, ApiError>(())
        })
        .await?;
    list(&app, auth.address).await
}
