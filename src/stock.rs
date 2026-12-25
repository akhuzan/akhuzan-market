//! Stock (spec §5.8): how many pieces of an item its seller says are left.
//!
//! The chain knows how many orders an item has opened, not how many pieces the seller holds;
//! that number lives in the seller's Eravon (its order limit) and, set here by hand, on the
//! site. A seller sets "N left" from the selling side; the site keeps N with the count of
//! orders the item had opened at that moment, and what is left afterwards is N less the
//! orders opened since: the same events Eravon counts down by, so the two stay level until
//! the seller changes one of them. Nothing here touches the chain or the catalog's review:
//! the numbers are published in `stock.json`, beside the catalog and not in it, because the
//! catalog holds only what anyone can derive from the chains again.

use axum::extract::State;
use axum::routing::put;
use axum::{Json, Router};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::sync::Arc;

use crate::app::App;
use crate::auth::Actor;
use crate::consts::STOCK_MAX;
use crate::db::{self, iso};
use crate::error::{ApiError, ApiResult, JsonBody};

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/me/stock", put(set))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetReq {
    /// The item's id in the catalog.
    item: String,
    /// For an item in several variants: which one, as its parts name it (`2.3`). Freight tiers
    /// of one variant share its stock.
    #[serde(default)]
    option: Option<String>,
    /// Pieces left now; null takes the seller's number away (the listing's own limit, if it
    /// has one, counts again).
    left: Option<u64>,
}

/// `stock.json`: every number a seller has set, by item id, and `<item id>#<option>` for a
/// variant.
pub fn stock_json(c: &Connection) -> anyhow::Result<Value> {
    let mut st = c.prepare("SELECT item, pieces, opened, set_at FROM stock ORDER BY item")?;
    let mut m = Map::new();
    for r in st.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?))
    })? {
        let (item, pieces, opened, at) = r?;
        m.insert(item, json!({"left": pieces, "opened": opened, "at": iso(at)}));
    }
    Ok(json!({"format": "akhuzan.market.stock/1", "stock": m}))
}

/// Pieces left now: the seller's number less the orders opened since it was set.
pub fn left_now(pieces: u64, opened_then: u64, opened_now: u64) -> u64 {
    pieces.saturating_sub(opened_now.saturating_sub(opened_then))
}

async fn set(State(app): State<Arc<App>>, Actor(auth): Actor, JsonBody(req): JsonBody<SetReq>) -> ApiResult<Json<Value>> {
    if app.cfg.sample {
        return Err(ApiError::forbidden("the sample site keeps no stock"));
    }
    if req.left.is_some_and(|n| n > STOCK_MAX) {
        return Err(ApiError::form(format!("left is 0 to {STOCK_MAX}")));
    }
    let snap = app
        .market
        .snapshot()
        .ok_or_else(|| ApiError::unavailable("the market is still reading the chains; try again shortly"))?;
    // The item as the catalog has it now: its seller key, and the orders it has opened.
    let it = snap.catalog["items"]
        .as_array()
        .and_then(|l| l.iter().find(|i| i["id"] == req.item.as_str()))
        .ok_or_else(|| ApiError::not_found("no such item in the catalog"))?;
    let seller = it["seller"].as_str().unwrap_or_default().to_string();
    let parts = it["parts"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let (key, opened) = match &req.option {
        None if parts.is_empty() || it["options"].as_array().is_some_and(Vec::is_empty) => (req.item.clone(), it["opened"].as_u64().unwrap_or(0)),
        None => return Err(ApiError::form("this item has variants: say which one")),
        Some(o) => {
            let of: Vec<&Value> = parts.iter().filter(|p| p["option"] == o.as_str()).collect();
            if of.is_empty() {
                return Err(ApiError::not_found("no such variant of the item"));
            }
            (format!("{}#{o}", req.item), of.iter().filter_map(|p| p["opened"].as_u64()).sum())
        }
    };
    let (account, item, now) = (auth.address.clone(), key, db::now());
    let left = req.left;
    app.store
        .write(move |c| {
            // Only the account that this seller key and it name each other may speak for it.
            if !crate::accounts::bound(c, &account, &seller)? {
                return Err(ApiError::forbidden("this item is not sold by a seller address your account has linked"));
            }
            match left {
                Some(n) => c.execute(
                    "INSERT INTO stock (item, seller, pieces, opened, set_by, set_at) VALUES (?,?,?,?,?,?)
                     ON CONFLICT(item) DO UPDATE SET seller = excluded.seller, pieces = excluded.pieces, opened = excluded.opened,
                       set_by = excluded.set_by, set_at = excluded.set_at",
                    params![item, seller, n as i64, opened as i64, account, now],
                )?,
                None => c.execute("DELETE FROM stock WHERE item = ?", [&item])?,
            };
            Ok(())
        })
        .await?;
    // stock.json is written with the market's other files.
    app.market.changed();
    Ok(Json(
        json!({"item": req.item, "option": req.option, "left": req.left, "opened": opened, "at": iso(now)}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_left_counts_down_by_the_orders_opened_since() {
        assert_eq!(left_now(5, 10, 10), 5);
        assert_eq!(left_now(5, 10, 13), 2);
        assert_eq!(left_now(5, 10, 99), 0);
        assert_eq!(left_now(0, 0, 0), 0);
        // A count that went down (a re-read chain) takes nothing away.
        assert_eq!(left_now(5, 10, 8), 5);
    }
}
