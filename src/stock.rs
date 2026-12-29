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

/// What is left by the seller's own number `s` (an entry of `stock.json`), or by what the order
/// limit leaves. The seller's number counts until the item is posted again with a limit.
pub fn counted(s: &Value, opened: u64, limit: Option<u64>, posted: Option<&str>) -> Option<u64> {
    let stale = limit.is_some() && s["at"].as_str().zip(posted).is_some_and(|(a, b)| a < b);
    s["left"]
        .as_u64()
        .filter(|_| !stale)
        .map(|n| left_now(n, s["opened"].as_u64().unwrap_or(0), opened))
        .or(limit)
}

/// Orders opened for a variant, given its parts: each of them carries the whole count.
pub fn opened_of(parts: &[&Value]) -> u64 {
    parts.iter().filter_map(|p| p["optionOpened"].as_u64()).max().unwrap_or(0)
}

/// Pieces left of a catalog item, or of one variant of it, by the seller's number or by the order
/// limit; None: no count is kept (spec §5.8). The one rule for it here; the pages' is `optionLeft`
/// and `stockLeft` in base.js, the same. Freight tiers of a variant share its pieces, so what has
/// been sold is counted over all of them; an item in several variants has what those still sold
/// have together.
pub fn left_of(it: &Value, option: Option<&str>, stock: &Value) -> Option<u64> {
    let id = it["id"].as_str().unwrap_or_default();
    let parts = it["parts"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    if parts.is_empty() {
        return counted(
            &stock["stock"][id],
            it["opened"].as_u64().unwrap_or(0),
            it["limit"]["left"].as_u64(),
            it["postedAt"].as_str(),
        );
    }
    let named = it["options"].as_array().is_some_and(|o| !o.is_empty());
    let one = |o: &str| {
        let of: Vec<&Value> = parts.iter().filter(|p| p["option"] == o).collect();
        let sold = opened_of(&of);
        let limit = of.iter().filter_map(|p| p["limit"]["max"].as_u64()).map(|m| m.saturating_sub(sold)).min();
        let posted = of
            .iter()
            .flat_map(|p| p["listings"].as_array().into_iter().flatten())
            .filter_map(|l| l["postedAt"].as_str())
            .max();
        let (key, opened) = if named {
            (format!("{id}#{o}"), sold)
        } else {
            (id.to_string(), it["opened"].as_u64().unwrap_or(0))
        };
        counted(&stock["stock"][&key], opened, limit, posted)
    };
    match option {
        Some(o) => one(o),
        None => {
            let sold: std::collections::BTreeSet<&str> = parts.iter().filter(|p| p["soldOut"] != true).filter_map(|p| p["option"].as_str()).collect();
            sold.into_iter().map(one).sum()
        }
    }
}

/// Whether nothing of a catalog item can be bought: taken down sold out, or no pieces left of any
/// variant (spec §5.8).
pub fn sold_out(it: &Value, stock: &Value) -> bool {
    it["soldOut"] == true || left_of(it, None, stock) == Some(0)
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
            (format!("{}#{o}", req.item), opened_of(&of))
        }
    };
    let (account, item, now) = (auth.address.clone(), key, db::now());
    let left = req.left;
    let named = snap.named_by(&seller).map(str::to_string);
    app.store
        .write(move |c| {
            // Only the account that this seller key and it name each other may speak for it.
            if !crate::accounts::speaks_for(c, named.as_deref(), &account, &seller)? {
                return Err(ApiError::forbidden(
                    "this item's listing does not name your account, or your account has not linked its seller address",
                ));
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

    /// Freight tiers of one thing share its pieces: a limit on each tier is a limit on them together.
    #[test]
    fn freight_tiers_share_the_pieces() {
        let tier = |id: &str, opened: u64, all: u64| json!({"id": id, "option": "0", "opened": opened, "optionOpened": all, "soldOut": false, "limit": {"max": 5, "opened": opened, "left": 5 - opened}, "listings": [{"postedAt": "2026-01-02T00:00:00Z"}]});
        let of = |a: u64, b: u64| json!({"id": "a", "opened": a + b, "soldOut": false, "options": [], "limit": null, "parts": [tier("0-1", a, a + b), tier("0-2", b, a + b)]});
        assert_eq!(left_of(&of(2, 1), None, &json!({})), Some(2), "a count is kept, over both");
        assert!(!sold_out(&of(2, 1), &json!({})) && sold_out(&of(3, 2), &json!({})));
        let set = json!({"stock": {"a": {"left": 4, "opened": 3, "at": "2026-01-03T00:00:00Z"}}});
        assert_eq!(left_of(&of(3, 2), None, &set), Some(2), "restocked by hand since");
        // The tier that sold the last piece was taken down: what it sold still counts.
        let one = json!({"id": "a", "opened": 1, "soldOut": false, "options": [{"name": "色"}], "limit": null, "parts": [{"option": "1", "opened": 0, "optionOpened": 1, "soldOut": false, "limit": null, "listings": []}]});
        let last = json!({"stock": {"a#1": {"left": 1, "opened": 0, "at": "2026-01-03T00:00:00Z"}}});
        assert!(left_of(&one, Some("1"), &last) == Some(0) && sold_out(&one, &last));
    }

    #[test]
    fn sold_out_by_variant() {
        let part =
            |o: &str, opened: u64, left: Value| json!({"option": o, "optionOpened": opened, "limit": left, "listings": [{"postedAt": "2026-01-02T00:00:00Z"}]});
        let it = json!({"id": "a", "soldOut": false, "options": [{"name": "色"}], "parts": [part("1", 2, json!({"max": 2, "opened": 2, "left": 0})), part("2", 4, Value::Null), part("2", 4, Value::Null)]});
        assert!(!sold_out(&it, &json!({})), "the second variant has no limit");
        let set = |at: &str| json!({"stock": {"a#2": {"left": 3, "opened": 1, "at": at}}});
        assert!(sold_out(&it, &set("2026-01-03T00:00:00Z")), "three opened since the seller said three");
        let limited = json!({"id": "a", "opened": 0, "limit": {"left": 5}, "postedAt": "2026-01-02T00:00:00Z", "options": [], "parts": []});
        assert_eq!(left_of(&it, Some("2"), &set("2026-01-03T00:00:00Z")), Some(0));
        assert_eq!(
            left_of(
                &limited,
                None,
                &json!({"stock": {"a": {"left": 19, "opened": 0, "at": "2026-01-03T00:00:00Z"}}})
            ),
            Some(19)
        );
        assert_eq!(left_of(&limited, None, &json!({})), Some(5));
        let zero = |at: &str| json!({"stock": {"a": {"left": 0, "opened": 0, "at": at}}});
        assert!(sold_out(&limited, &zero("2026-01-03T00:00:00Z")));
        assert!(!sold_out(&limited, &zero("2026-01-01T00:00:00Z")), "posted again since, with five to sell");
    }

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
