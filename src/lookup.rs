//! Orders the AI may look up for a visitor (spec §5.3): what the chain shows to anyone, and
//! nothing the site keeps besides. The model names an order, a case, a transaction or a party's
//! address; it is told what `told` puts in words, and no more. The card the visitor sees is made
//! by the page from `card`, which has the site's public record of the order besides: the picture,
//! the shop, the steps the seller reported. The model gets no card.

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
            "description": "Show the visitor a card for each of up to 3 orders find_orders returned: picture, title, price, shop, progress and deadline. With ask, each card has a button to say it is the one; then ask in your answer which order they mean.",
            "input_schema": {"type": "object", "additionalProperties": false, "required": ["orders", "ask"], "properties": {
                "orders": {"type": "array", "items": {"type": "string"}, "description": "The `order` values from find_orders"},
                "ask": {"type": "boolean", "description": "true when it is not certain which order the visitor means"}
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

/// What the card shows: a list of what is let through, so that a field added to the order's record
/// later stays out until it is named here.
fn card(o: &Value) -> Value {
    let mut v = json!({});
    for k in [
        "order",
        "chain",
        "title",
        "image",
        "item",
        "seller",
        "price",
        "amount",
        "status",
        "outcome",
        "refundBps",
        "refundCause",
        "lapseCause",
        "stage",
        "stages",
        "deliverBy",
        "confirmBy",
        "steps",
        "hidden",
        "goodsSha",
        "quote",
    ] {
        v[k] = o[k].clone();
    }
    v["events"] = o["events"]
        .as_array()
        .map(|l| l.iter().map(|e| json!({"k": e["k"], "at": e["at"]})).collect())
        .unwrap_or_default();
    v
}

/// `2026-12-27 01:56 UTC`
fn at(v: &Value) -> Option<String> {
    Some(format!("{} UTC", v.as_str()?.get(..16)?.replace('T', " ")))
}

/// How long until a moment, in days, hours or minutes; None once it has passed.
fn left(v: &Value, now: i64) -> Option<String> {
    let s = crate::db::parse_iso(v.as_str()?)? - now;
    Some(match s {
        ..=0 => return None,
        s if s >= 2 * 86_400 => format!("{} 天", s / 86_400),
        s if s >= 3_600 => format!("{} 小时", s / 3_600),
        s => format!("{} 分钟", (s / 60).max(1)),
    })
}

/// The order in words for the model: no party's address, no codes to pass on by mistake.
fn told(o: &Value, chain: &str, now: i64) -> Value {
    let hidden = o["hidden"] == true;
    let units: u128 = o["amount"].as_str().and_then(|a| a.parse().ok()).unwrap_or(0);
    let bps = o["refundBps"].as_u64();
    let usdc = |u: u128| format!("{} USDC", crate::num::price(&u.to_string(), crate::consts::DECIMALS));
    let shares = bps.map(|b| {
        let back = units * u128::from(b) / 10_000;
        format!("，按价格算买家得 {}，卖家得 {}", usdc(back), usdc(units.saturating_sub(back)))
    });
    let pct = bps.map(|b| crate::num::price(&b.to_string(), 2)).unwrap_or_default();
    let by = |k: &str| match (at(&o[k]), left(&o[k], now)) {
        (Some(t), Some(l)) => format!("截至 {t}，还剩 {l}"),
        (Some(t), None) => format!("{t} 已到期"),
        _ => String::new(),
    };
    let (state, next) = match (o["status"].as_str().unwrap_or_default(), o["outcome"].as_str().unwrap_or_default()) {
        ("opened", _) if o["deliverBy"].is_null() => ("已开案".to_string(), "判官接单后，由卖家交付".to_string()),
        ("opened", _) => ("已开案，等待交付".into(), format!("由卖家交付，{}", by("deliverBy"))),
        ("delivered", _) => (
            "卖家已交付，等待确认".into(),
            format!("由买家确认收货，有问题的在期限内申请退款，{}", by("confirmBy")),
        ),
        ("disputed", _) => ("争议中，买家已申请退款".into(), "由判官裁决；裁决前双方可以上交证据或和解".into()),
        (_, "released") => ("已结案，货款已付给卖家".into(), "无".into()),
        (_, "refunded") => ("已结案，全额退款给买家".into(), "无".into()),
        (_, "settled") => (format!("已结案，双方和解，退款 {pct}%{}", shares.unwrap_or_default()), "无".into()),
        (_, "ruled") => (format!("已结案，判官裁决退款 {pct}%{}", shares.unwrap_or_default()), "无".into()),
        (_, "resigned") => ("已结案，判官未接案，全额退款给买家".into(), "无".into()),
        (_, "lapsed") => (format!("已结案，判官未裁决，按条款退款 {pct}%{}", shares.unwrap_or_default()), "无".into()),
        _ => ("已结案".into(), "无".into()),
    };
    let past: Vec<String> = o["events"]
        .as_array()
        .map(|l| {
            l.iter()
                .filter_map(|e| {
                    let what = match e["k"].as_str()? {
                        "opened" => "开案",
                        "delivered" => "卖家提交交付",
                        "disputed" => "买家申请退款",
                        "ruled" => "判官裁决",
                        "confirmed" => "买家确认收货",
                        "closed" => "结案",
                        _ => return None,
                    };
                    Some(format!("{} {what}", at(&e["at"])?))
                })
                .collect()
        })
        .unwrap_or_default();
    let title: String = o["title"].as_str().unwrap_or_default().chars().take(120).collect();
    let mut v = json!({
        "order": o["order"],
        "商品名": if hidden { "隐私订单，不公开".to_string() } else { title },
        "价格": usdc(units), "网络": chain, "状态": state, "下一步": next, "经过": past,
    });
    if let (Some(n), Some(of)) = (o["stage"].as_u64(), o["stages"].as_u64().filter(|n| *n > 1)) {
        v["分期"] = json!(format!("第 {n} 期，共 {of} 期"));
    }
    v
}

/// The orders carrying any of these numbers, newest first.
async fn find(app: &App, numbers: &[String]) -> ApiResult<Vec<Value>> {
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
        type Due = HashMap<(u64, String), (Option<i64>, Option<i64>)>;
        let (due, steps): (Due, HashMap<(u64, String), Vec<Value>>) = app
            .store
            .read(move |c| {
                let mut st = c.prepare("SELECT deliver_by, confirm_by FROM order_views WHERE chain = ? AND address = ?")?;
                let steps = crate::parcels::dates(c, &keys)?;
                let mut m = HashMap::new();
                for (chain, a) in keys {
                    if let Some(v) = st.query_row(params![chain as i64, a], |r| Ok((r.get(0)?, r.get(1)?))).optional()? {
                        m.insert((chain, a), v);
                    }
                }
                Ok::<_, ApiError>((m, steps))
            })
            .await?;
        mine.iter()
            .map(|o| {
                let key = (o.chain, o.instance.clone());
                let (d, c) = due.get(&key).copied().unwrap_or((None, None));
                let mut v = o.to_json(d.filter(|_| o.status == "opened"), c.filter(|_| o.status == "delivered"), false);
                v["steps"] = json!(steps.get(&key).cloned().unwrap_or_default());
                v
            })
            .collect()
    };
    out.sort_by(|a, b| b["events"][0]["at"].as_str().cmp(&a["events"][0]["at"].as_str()));
    Ok(out)
}

/// One call of the model's: what it is told, whether that is an error, and the cards to show.
/// An order named by its own number is shown at once; one of a party's is for the model to pick.
pub async fn run(app: &Arc<App>, name: &str, input: &Value, cards: bool) -> (Value, bool, Vec<Value>) {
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
            n => (json!(format!("{n} shown")), false, found.iter().map(card).collect()),
        };
    }
    let all = found.len();
    found.truncate(FOUND_MAX);
    let name = |o: &Value| {
        let id = o["chain"].as_u64().unwrap_or(0);
        app.cfg.chain(id).map(|c| c.name.clone()).unwrap_or_else(|| id.to_string())
    };
    let now = crate::db::now();
    let orders: Vec<Value> = found.iter().map(|o| told(o, &name(o), now)).collect();
    let party = |o: &Value| {
        ["buyer", "seller"]
            .iter()
            .any(|k| o[*k].as_str().is_some_and(|a| a.eq_ignore_ascii_case(&numbers[0])))
    };
    if cards && all == 1 && !party(&found[0]) {
        let told = json!({"found": all, "orders": orders, "卡片": "已经显示给用户，不用再调用 show_orders"});
        return (told, false, vec![card(&found[0])]);
    }
    (json!({"found": all, "orders": orders}), false, Vec::new())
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

    /// The model is told what the chain shows, in words, and nothing the site keeps besides.
    #[test]
    fn only_what_the_chain_shows() {
        let mut o = json!({"order": "0x1", "chain": 8453, "buyer": "0xb", "seller": "0xs", "title": "杯", "hidden": false, "amount": "500000", "status": "delivered",
            "confirmBy": "2026-01-04T00:00:00Z", "events": [{"k": "opened", "at": "2026-01-01T00:00:00Z", "tx": "0xt"}], "steps": [{"step": "shipped", "number": "SF1"}],
            "digestAsked": true, "ship": {"to": "US"}, "proofs": ["waybill"], "account": "0xacc"});
        let now = crate::db::parse_iso("2026-01-02T00:00:00Z").unwrap();
        let v = told(&o, "Base", now);
        assert_eq!((v["商品名"].as_str(), v["价格"].as_str()), (Some("杯"), Some("0.5 USDC")));
        assert!(v["下一步"].as_str().unwrap().contains("还剩 2 天"), "{v}");
        for gone in ["SF1", "0xb", "0xs", "0xt", "0xacc", "8453", "waybill", "shipped"] {
            assert!(!v.to_string().contains(gone), "{gone}: {v}");
        }
        o["status"] = json!("closed");
        o["outcome"] = json!("ruled");
        o["refundBps"] = json!(3000);
        let v = told(&o, "Base", now);
        assert_eq!(v["状态"], "已结案，判官裁决退款 30%，按价格算买家得 0.15 USDC，卖家得 0.35 USDC");
        o["hidden"] = json!(true);
        assert!(!told(&o, "Base", now).to_string().contains('杯'));
        // The card: the parties' public record, still no buyer, account or proof.
        let c = card(&o);
        for gone in ["buyer", "digestAsked", "ship", "proofs", "account", "caseId"] {
            assert!(c.get(gone).is_none(), "{gone}");
        }
        assert!(carries(&o, "0xT") && carries(&o, "0xb"));
    }
}
