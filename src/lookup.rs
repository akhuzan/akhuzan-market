//! Orders the AI may look up for a visitor (spec §5.3): what the chain shows to anyone, and
//! nothing the site keeps besides. The model names an order, a case, a transaction or a party's
//! address; the fields it gets back are the ones listed in `public`, and no others.

use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;

use crate::app::App;
use crate::error::{ApiError, ApiResult};

/// Orders handed to the model at once, and cards shown at once.
const FOUND_MAX: usize = 20;
const CARDS_MAX: usize = 3;

/// The tools as the model sees them. The help desk's drafts show no cards.
pub fn tools(cards: bool) -> Value {
    let mut t = vec![json!({
        "name": "find_orders",
        "description": "Look up orders of this market on chain. Give one order address, case ID, transaction hash, buyer address or seller address the visitor wrote. Returns up to 20 orders, newest first, with what the chain shows publicly. Orders appear once the seller has opened the case.",
        "input_schema": {"type": "object", "additionalProperties": false, "required": ["number"], "properties": {
            "number": {"type": "string", "description": "0x and 40 hexadecimal digits (an address) or 64 (a case ID or transaction hash)"}
        }}
    })];
    if cards {
        t.push(json!({
            "name": "show_orders",
            "description": "Show the visitor a card for each of up to 3 orders find_orders returned, with a button to say it is the one. Then ask in your answer which order they mean.",
            "input_schema": {"type": "object", "additionalProperties": false, "required": ["orders"], "properties": {
                "orders": {"type": "array", "items": {"type": "string"}, "description": "Order addresses"}
            }}
        }));
    }
    json!(t)
}

/// `0x` and 40 or 64 digits, in lower case.
fn number(s: &str) -> Option<String> {
    let s = s.trim().to_ascii_lowercase();
    let h = s.strip_prefix("0x")?;
    (matches!(h.len(), 40 | 64) && h.bytes().all(|b| b.is_ascii_hexdigit())).then_some(s)
}

/// Whether an order's public record carries this number.
fn carries(o: &Value, n: &str) -> bool {
    let is = |v: &Value| v.as_str().is_some_and(|x| x.eq_ignore_ascii_case(n));
    ["order", "caseId", "buyer", "seller"].iter().any(|k| is(&o[*k])) || o["events"].as_array().is_some_and(|l| l.iter().any(|e| is(&e["tx"])))
}

/// What the model and the card may show: a list of what is let through, so that a field added to
/// the order's record later stays out until it is named here.
fn public(o: &Value, chain: &str) -> Value {
    let steps: Vec<Value> = o["events"]
        .as_array()
        .map(|l| l.iter().map(|e| json!({"k": e["k"], "at": e["at"]})).collect())
        .unwrap_or_default();
    let hidden = o["hidden"] == true;
    let title: String = o["title"].as_str().unwrap_or_default().chars().take(120).collect();
    json!({
        "order": o["order"], "chain": o["chain"], "network": chain, "private": hidden,
        "title": if hidden { Value::Null } else { json!(title) },
        "price": o["price"], "status": o["status"], "outcome": o["outcome"], "refundBps": o["refundBps"],
        "stage": o["stage"], "stages": o["stages"], "deliverBy": o["deliverBy"], "confirmBy": o["confirmBy"], "events": steps,
    })
}

/// The orders carrying any of these numbers, newest first.
async fn find(app: &App, numbers: &[String]) -> ApiResult<Vec<Value>> {
    let name = |id: u64| app.cfg.chain(id).map(|c| c.name.clone()).unwrap_or_else(|| id.to_string());
    let hit = |o: &Value| numbers.iter().any(|n| carries(o, n));
    let mut out: Vec<Value> = if let Some(l) = app.market.sample_orders() {
        l.iter().filter(|o| hit(o)).cloned().collect()
    } else {
        let (live, settled) = (app.market.live(), app.market.snapshot());
        let snap = live
            .as_ref()
            .map(|l| &l.snap)
            .or(settled.as_deref())
            .ok_or_else(|| ApiError::unavailable("the chains are not read yet"))?;
        let mine: Vec<&crate::derive::Order> = snap.orders.iter().filter(|o| hit(&o.to_json(None, None, false))).collect();
        let keys: Vec<(u64, String)> = mine.iter().map(|o| (o.chain, o.instance.clone())).collect();
        let due: HashMap<(u64, String), (Option<i64>, Option<i64>)> = app
            .store
            .read(move |c| {
                let mut st = c.prepare("SELECT deliver_by, confirm_by FROM order_views WHERE chain = ? AND address = ?")?;
                let mut m = HashMap::new();
                for (chain, a) in keys {
                    if let Some(v) = st.query_row(params![chain as i64, a], |r| Ok((r.get(0)?, r.get(1)?))).optional()? {
                        m.insert((chain, a), v);
                    }
                }
                Ok::<_, ApiError>(m)
            })
            .await?;
        mine.iter()
            .map(|o| {
                let (d, c) = due.get(&(o.chain, o.instance.clone())).copied().unwrap_or((None, None));
                o.to_json(d.filter(|_| o.status == "opened"), c.filter(|_| o.status == "delivered"), false)
            })
            .collect()
    };
    out.sort_by(|a, b| b["events"][0]["at"].as_str().cmp(&a["events"][0]["at"].as_str()));
    Ok(out.iter().map(|o| public(o, &name(o["chain"].as_u64().unwrap_or(0)))).collect())
}

/// One call of the model's: what it is told, whether that is an error, and the cards to show.
pub async fn run(app: &Arc<App>, name: &str, input: &Value) -> (Value, bool, Vec<Value>) {
    let no = |m: &str| (json!(m), true, Vec::new());
    let numbers: Vec<String> = match name {
        "find_orders" => input["number"].as_str().and_then(number).into_iter().collect(),
        "show_orders" => input["orders"]
            .as_array()
            .map(|l| l.iter().filter_map(|x| x.as_str().and_then(number)).take(CARDS_MAX).collect())
            .unwrap_or_default(),
        _ => return no("there is no such tool"),
    };
    if numbers.is_empty() {
        return no("give 0x and 40 or 64 hexadecimal digits, as the visitor wrote them");
    }
    let mut found = match find(app, &numbers).await {
        Ok(l) => l,
        Err(e) => {
            tracing::warn!("ai: orders could not be read: {e:?}");
            return no("orders cannot be read just now");
        }
    };
    if name == "show_orders" {
        found.retain(|o| o["order"].as_str().is_some_and(|a| numbers.iter().any(|n| n == a)));
        found.truncate(CARDS_MAX);
        return match found.len() {
            0 => no("no such order; use the addresses find_orders returned"),
            n => (json!(format!("{n} shown")), false, found),
        };
    }
    let all = found.len();
    found.truncate(FOUND_MAX);
    (json!({"found": all, "orders": found}), false, Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_people_write_them() {
        let a = format!("0x{}", "Ab".repeat(20));
        assert_eq!(number(&format!(" {a} ")), Some(a.to_lowercase()));
        assert!(number(&format!("0x{}", "ab".repeat(32))).is_some());
        for bad in ["", "0x", "ab", "样品杯", &"ab".repeat(20), &format!("0x{}", "zz".repeat(20))] {
            assert_eq!(number(bad), None, "{bad}");
        }
    }

    /// Nothing the site keeps besides the chain gets through, nor what a private order bought.
    #[test]
    fn only_what_the_chain_shows() {
        let o = json!({"order": "0x1", "chain": 8453, "buyer": "0xb", "seller": "0xs", "title": "杯", "hidden": true, "price": "1", "status": "opened",
            "events": [{"k": "opened", "at": "2026-01-01T00:00:00Z", "tx": "0xt"}], "steps": [{"number": "SF1"}], "digestAsked": true, "ship": {"to": "US"}, "proofs": ["waybill"]});
        let v = public(&o, "Base");
        assert_eq!(v["title"], Value::Null);
        for gone in ["buyer", "seller", "steps", "digestAsked", "ship", "proofs", "caseId"] {
            assert!(v.get(gone).is_none(), "{gone}");
        }
        assert!(!v.to_string().contains("SF1") && carries(&o, "0xT") && carries(&o, "0xb"));
    }
}
