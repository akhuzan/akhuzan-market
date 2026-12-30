//! A site for rehearsals on test networks (spec §十五). It is the ordinary site with four
//! things beside it: a read-only export of everything it holds about an order, an item or a
//! chain; a switch that passes reviews by itself; the reminders' times shortened by its
//! config; and a banner saying what it is. None of these paths exists on another site, and
//! with a `[rehearsal]` table the server refuses to start beside a main network.
//!
//! The export carries no profile, message or session: chain facts, the market's own states,
//! and how the background readings last went. It never writes to a chain and holds no key.

use axum::extract::{RawQuery, State};
use axum::http::{header, HeaderMap};
use axum::routing::{get, put};
use axum::{Json, Router};
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::sync::Arc;

use crate::app::App;
use crate::crypto::ct_eq;
use crate::db::{self, iso};
use crate::error::{ApiError, ApiResult, JsonBody};

/// Beside the database: whether reviews pass by themselves.
const SWITCH: &str = "rehearsal-auto-review";

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/rehearsal/state", get(state))
        .route("/rehearsal/auto-review", put(auto_review))
}

fn admit(app: &App, headers: &HeaderMap) -> ApiResult<()> {
    let given = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("");
    match &app.cfg.rehearsal {
        Some(r) if ct_eq(given.as_bytes(), r.token.as_bytes()) => Ok(()),
        _ => Err(ApiError::auth("the rehearsal token is needed")),
    }
}

/// Whether reviews pass by themselves now.
pub fn passes_itself(app: &App) -> bool {
    app.cfg.rehearsal.is_some() && app.cfg.data_dir.join(SWITCH).exists()
}

/// Pass every item, agent and want that waits, when the switch is on; how many.
pub fn pass_waiting(app: &App, c: &rusqlite::Connection) -> anyhow::Result<usize> {
    if !passes_itself(app) {
        return Ok(0);
    }
    let now = db::now();
    let items = c.execute(
        "UPDATE reviews SET status = 'pass', note = 'rehearsal: passed by itself', at = ? WHERE status = 'pending'",
        [now],
    )?;
    let agents = c.execute(
        "INSERT INTO agent_reviews (key, account, status, note, at) SELECT a.key, a.account, 'pass', 'rehearsal: passed by itself', ?1 FROM agents a
         WHERE NOT EXISTS (SELECT 1 FROM agent_reviews r WHERE r.key = a.key)",
        [now],
    )?;
    Ok(items + agents + crate::wants::pass_all(c, now)?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SwitchReq {
    on: bool,
}

async fn auto_review(State(app): State<Arc<App>>, headers: HeaderMap, JsonBody(req): JsonBody<SwitchReq>) -> ApiResult<Json<Value>> {
    admit(&app, &headers)?;
    let path = app.cfg.data_dir.join(SWITCH);
    let done = if req.on {
        std::fs::write(&path, b"")
    } else {
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    };
    done.map_err(|e| ApiError::from(anyhow::Error::from(e)))?;
    app.market.changed();
    Ok(Json(json!({"autoReview": req.on})))
}

/// `GET /api/rehearsal/state[?order=<address>][&item=<item id>]`.
async fn state(State(app): State<Arc<App>>, headers: HeaderMap, RawQuery(q): RawQuery) -> ApiResult<Json<Value>> {
    admit(&app, &headers)?;
    let (mut order, mut item) = (None, None);
    for pair in q.as_deref().unwrap_or("").split('&').filter(|p| !p.is_empty()) {
        match pair.split_once('=') {
            Some(("order", v)) => order = Some(crate::eth::parse_address(v).ok_or_else(|| ApiError::form("order is the order's address"))?),
            Some(("item", v)) => item = Some(v.to_string()),
            _ => return Err(ApiError::form("ask with order=<address>, item=<item id>, or neither")),
        }
    }
    let health = crate::market::health(&app).await?;
    let told = app.market.told();
    let settled = app.market.snapshot();
    let live = app.market.live();
    let snap = live
        .as_ref()
        .map(|l| &l.snap)
        .or(settled.as_deref())
        .ok_or_else(|| ApiError::unavailable("the chains are not read yet"))?;
    let settling = |chain: u64, a: &str| live.as_ref().is_some_and(|l| l.settling.contains(&(chain, a.to_string())));

    let orders: Vec<_> = snap
        .orders
        .iter()
        .filter(|o| order.as_ref().is_none_or(|a| *a == o.instance) && item.as_ref().is_none_or(|i| *i == o.item))
        .collect();
    let keys: Vec<(u64, String)> = orders.iter().map(|o| (o.chain, o.instance.clone())).collect();
    let wanted = keys.clone();
    type Due = std::collections::HashMap<(u64, String), (Option<i64>, Option<i64>, i64)>;
    let (due, steps, reviewed, notes, counts) = app
        .store
        .read(move |c| {
            let mut due: Due = Due::new();
            let mut st = c.prepare("SELECT deliver_by, confirm_by, read_at FROM order_views WHERE chain = ? AND address = ?")?;
            for (chain, a) in wanted {
                if let Some(v) = st
                    .query_row(params![chain as i64, a], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                    .optional()?
                {
                    due.insert((chain, a), v);
                }
            }
            let steps = crate::parcels::dates(c, &keys)?;
            // Reminders by kind: queued, and gone out. Whose they are is not told.
            let notes: Vec<Value> = c
                .prepare("SELECT kind, COUNT(*), COUNT(sent_at), MAX(at) FROM notes GROUP BY kind ORDER BY kind")?
                .query_map([], |r| {
                    Ok(json!({"kind": r.get::<_, String>(0)?, "queued": r.get::<_, i64>(1)?, "taken": r.get::<_, i64>(2)?, "last": iso(r.get::<_, i64>(3)?)}))
                })?
                .collect::<rusqlite::Result<_>>()?;
            let count = |t: &str| c.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get::<_, i64>(0));
            let counts = json!({"accounts": count("accounts")?, "conversations": count("conversations")?, "messages": count("messages")?, "requests": count("requests")?, "parcels": count("parcels")?});
            Ok::<_, ApiError>((due, steps, crate::derive::reviewed_orders(c)?, notes, counts))
        })
        .await?;
    let orders: Vec<Value> = orders
        .iter()
        .map(|o| {
            let key = (o.chain, o.instance.clone());
            let (d, c, read) = due.get(&key).copied().map(|(d, c, r)| (d, c, Some(r))).unwrap_or((None, None, None));
            let mut v = o.to_json(
                d.filter(|_| o.status == "opened"),
                c.filter(|_| o.status == "delivered"),
                reviewed.contains(&key),
            );
            v["settling"] = json!(settling(o.chain, &o.instance));
            v["steps"] = json!(steps.get(&key).cloned().unwrap_or_default());
            v["currency"] = json!(crate::consts::CURRENCY);
            v["token"] = json!(app.cfg.chain(o.chain).map(|c| c.usdc.clone()));
            v["deadlinesReadAt"] = json!(read.map(iso));
            v
        })
        .collect();
    let postings: Vec<Value> = snap
        .postings
        .iter()
        .filter(|p| match (&order, &item) {
            (Some(a), _) => snap
                .orders
                .iter()
                .any(|o| o.instance == *a && o.chain == p.chain && o.terms_hash == p.terms_hash),
            (None, Some(i)) => p.item.as_deref() == Some(i),
            (None, None) => true,
        })
        .map(|p| {
            let mut v = p.to_json();
            v["seller"] = json!(p.seller);
            v["amount"] = json!(p.amount);
            v["block"] = json!(p.block);
            v
        })
        .collect();
    let items: Vec<Value> = snap.catalog["items"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .filter(|i| item.as_ref().is_none_or(|x| i["id"] == x.as_str()) && order.is_none())
        .cloned()
        .collect();
    let mut chains = Map::new();
    for c in &app.cfg.chains {
        let mut v = health["chains"][c.id.to_string()].clone();
        v["name"] = json!(c.name);
        v["readings"] = json!(told
            .iter()
            .filter(|((id, _), _)| *id == c.id)
            .map(|((_, what), s)| ((*what).to_string(), said(s)))
            .collect::<Map<String, Value>>());
        chains.insert(c.id.to_string(), v);
    }
    let tasks: Map<String, Value> = told
        .iter()
        .filter(|((id, _), _)| *id == 0)
        .map(|((_, what), s)| ((*what).to_string(), said(s)))
        .collect();
    Ok(Json(json!({
        "now": iso(db::now()), "version": env!("CARGO_PKG_VERSION"), "commit": option_env!("AKHUZAN_COMMIT"), "site": app.cfg.site_origin,
        "autoReview": passes_itself(&app), "guild": app.cfg.guild.address, "chains": chains, "tasks": tasks,
        "counts": counts, "reminders": notes, "orders": orders, "postings": postings, "items": items,
    })))
}

fn said(s: &crate::market::Said) -> Value {
    json!({"at": iso(s.at), "ok": s.ok_at == Some(s.at), "okAt": s.ok_at.map(iso), "error": s.error, "errorAt": s.error_at.map(iso)})
}
