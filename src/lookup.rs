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
    t.push(crate::manual::tool());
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
        "resignCause",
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
        .map(|l| {
            l.iter()
                .map(|e| {
                    if e["cause"].is_null() {
                        json!({"k": e["k"], "at": e["at"]})
                    } else {
                        json!({"k": e["k"], "at": e["at"], "cause": e["cause"]})
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    v
}

/// `2026-12-27 01:56 UTC`
fn at(v: &Value) -> Option<String> {
    Some(format!("{} UTC", v.as_str()?.get(..16)?.replace('T', " ")))
}

/// How long until a moment, in days, hours or minutes; None once it has passed.
fn left(v: &Value, now: i64, zh: bool) -> Option<String> {
    let s = crate::db::parse_iso(v.as_str()?)? - now;
    let (n, unit, word) = match s {
        ..=0 => return None,
        s if s >= 2 * 86_400 => (s / 86_400, "天", "days"),
        s if s >= 3_600 => (s / 3_600, "小时", "hours"),
        s => ((s / 60).max(1), "分钟", "minutes"),
    };
    Some(if zh { format!("{n} {unit}") } else { format!("{n} {word}") })
}

/// The order in words for the model: no party's address, no codes to pass on by mistake. In
/// Chinese for an answer in Chinese, else in English: a model tends to answer in the language
/// of what it was just told.
fn told(o: &Value, chain: &str, now: i64, zh: bool) -> Value {
    let say = |c: &str, e: &str| if zh { c.to_string() } else { e.to_string() };
    let hidden = o["hidden"] == true;
    let units: u128 = o["amount"].as_str().and_then(|a| a.parse().ok()).unwrap_or(0);
    let bps = o["refundBps"].as_u64();
    // Said to a person: to the cent.
    let usdc = |u: u128| format!("{} USDC", crate::num::price(&((u + 5_000) / 10_000).to_string(), 2));
    let shares = bps
        .map(|b| {
            let back = units * u128::from(b) / 10_000;
            let (b, s) = (usdc(back), usdc(units.saturating_sub(back)));
            if zh {
                format!("，按价格算买家得 {b}，卖家得 {s}")
            } else {
                format!("; of the price {b} goes to the buyer, {s} to the seller")
            }
        })
        .unwrap_or_default();
    let pct = bps.map(|b| crate::num::price(&b.to_string(), 2)).unwrap_or_default();
    let by = |k: &str| match (at(&o[k]), left(&o[k], now, zh)) {
        (Some(t), Some(l)) if zh => format!("截至 {t}，还剩 {l}"),
        (Some(t), Some(l)) => format!("by {t}, {l} left"),
        (Some(t), None) if zh => format!("{t} 已到期"),
        (Some(t), None) => format!("was due {t}"),
        _ => String::new(),
    };
    let none = say("无", "none");
    let (state, next) = match (o["status"].as_str().unwrap_or_default(), o["outcome"].as_str().unwrap_or_default()) {
        ("opened", _) if o["deliverBy"].is_null() => (
            say("已开案", "case opened"),
            say("判官接单后，由卖家交付", "once the judge accepts, the seller delivers"),
        ),
        ("opened", _) => (
            say("已开案，等待交付", "case opened, waiting for delivery"),
            format!("{}{}", say("由卖家交付，", "the seller delivers, "), by("deliverBy")),
        ),
        ("delivered", _) => (
            say("卖家已交付，等待确认", "delivered by the seller, waiting for the buyer to confirm"),
            format!(
                "{}{}",
                say(
                    "由买家确认收货，有问题的在期限内申请退款，",
                    "the buyer confirms receipt, or requests a refund in time if something is wrong, "
                ),
                by("confirmBy")
            ),
        ),
        ("disputed", _) => (
            say("争议中，买家已申请退款", "in dispute, the buyer requested a refund"),
            say(
                "由判官裁决；裁决前双方可以上交证据或和解",
                "the judge rules; until then both sides may submit evidence or settle",
            ),
        ),
        (_, "released") => (say("已结案，货款已付给卖家", "closed, the seller was paid"), none),
        (_, "refunded") => (say("已结案，全额退款给买家", "closed, the buyer was refunded in full"), none),
        (_, "settled") => (
            format!("{} {pct}%{shares}", say("已结案，双方和解，退款", "closed by settlement, refund")),
            none,
        ),
        (_, "ruled") => (
            format!("{} {pct}%{shares}", say("已结案，判官裁决退款", "closed by the judge's ruling, refund")),
            none,
        ),
        (_, "resigned") => (
            say(
                "已结案，判官未接案，全额退款给买家",
                "closed, no judge took the case, the buyer was refunded in full",
            ),
            none,
        ),
        (_, "lapsed") => (
            format!(
                "{} {pct}%{shares}",
                say("已结案，判官未裁决，按条款退款", "closed without a ruling, by the terms, refund")
            ),
            none,
        ),
        _ => (say("已结案", "closed"), none),
    };
    let past: Vec<String> = o["events"]
        .as_array()
        .map(|l| {
            l.iter()
                .filter_map(|e| {
                    let what = match e["k"].as_str()? {
                        "opened" => say("开案", "case opened"),
                        "delivered" => say("卖家提交交付", "seller declared delivery"),
                        "disputed" => say("买家申请退款", "buyer requested a refund"),
                        "ruled" => say("判官裁决", "judge ruled"),
                        "confirmed" => say("买家确认收货", "buyer confirmed receipt"),
                        "closed" => say("结案", "closed"),
                        _ => return None,
                    };
                    Some(format!("{} {what}", at(&e["at"])?))
                })
                .collect()
        })
        .unwrap_or_default();
    let title: String = o["title"].as_str().unwrap_or_default().chars().take(120).collect();
    let mut v = serde_json::Map::new();
    v.insert("order".into(), o["order"].clone());
    let title = if hidden {
        say("隐私订单，不公开", "private order, not public")
    } else {
        title
    };
    v.insert(say("商品名", "item"), json!(title));
    v.insert(say("价格", "price"), json!(usdc(units)));
    v.insert(say("网络", "network"), json!(chain));
    v.insert(say("状态", "state"), json!(state));
    v.insert(say("下一步", "next"), json!(next));
    v.insert(say("经过", "history"), json!(past));
    if let (Some(n), Some(of)) = (o["stage"].as_u64(), o["stages"].as_u64().filter(|n| *n > 1)) {
        v.insert(
            say("分期", "stage"),
            json!(if zh { format!("第 {n} 期，共 {of} 期") } else { format!("{n} of {of}") }),
        );
    }
    Value::Object(v)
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

/// The cards of the orders a number names, newest first.
pub async fn cards(app: &App, number_: &str) -> ApiResult<Vec<Value>> {
    let Some(n) = number(number_) else { return Ok(Vec::new()) };
    Ok(find(app, &[n]).await?.iter().map(card).collect())
}

/// The cards of all the orders of these buyer or seller addresses.
pub async fn of_parties(app: &App, side: &str, list: &[String]) -> ApiResult<Vec<Value>> {
    let mut l = find(app, list).await?;
    l.retain(|o| o[side].as_str().is_some_and(|a| list.iter().any(|x| x == a)));
    let out = l.iter().map(|o| {
        let mut v = card(o);
        v["terms"] = o["termsHash"].clone();
        v
    });
    Ok(out.collect())
}

/// One call of the model's: what it is told, whether that is an error, and the cards to show.
/// An order named by its own number is shown at once; one of a party's is for the model to pick.
pub async fn run(app: &Arc<App>, name: &str, input: &Value, cards: bool, zh: bool) -> (Value, bool, Vec<Value>) {
    let no = |m: &str| (json!(m), true, Vec::new());
    if name == "read_manual" {
        return match crate::manual::run(input, zh) {
            Ok(s) => (json!(s), false, Vec::new()),
            Err(e) => no(e),
        };
    }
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
    let orders: Vec<Value> = found.iter().map(|o| told(o, &name(o), now, zh)).collect();
    let party = |o: &Value| {
        ["buyer", "seller"]
            .iter()
            .any(|k| o[*k].as_str().is_some_and(|a| a.eq_ignore_ascii_case(&numbers[0])))
    };
    if cards && all == 1 && !party(&found[0]) {
        let told = json!({"found": all, "orders": orders, "card": if zh { "已经显示给用户，不用再调用 show_orders" } else { "already shown to the user; do not call show_orders" }});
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
        let v = told(&o, "Base", now, true);
        assert_eq!((v["商品名"].as_str(), v["价格"].as_str()), (Some("杯"), Some("0.5 USDC")));
        assert!(v["下一步"].as_str().unwrap().contains("还剩 2 天"), "{v}");
        for gone in ["SF1", "0xb", "0xs", "0xt", "0xacc", "8453", "waybill", "shipped"] {
            assert!(!v.to_string().contains(gone), "{gone}: {v}");
        }
        o["status"] = json!("closed");
        o["outcome"] = json!("ruled");
        o["refundBps"] = json!(3000);
        let v = told(&o, "Base", now, true);
        assert_eq!(v["状态"], "已结案，判官裁决退款 30%，按价格算买家得 0.15 USDC，卖家得 0.35 USDC");
        let e = told(&o, "Base", now, false);
        assert_eq!(
            e["state"],
            "closed by the judge's ruling, refund 30%; of the price 0.15 USDC goes to the buyer, 0.35 USDC to the seller"
        );
        o["hidden"] = json!(true);
        assert!(!told(&o, "Base", now, true).to_string().contains('杯'));
        // The card: the parties' public record, still no buyer, account or proof.
        let c = card(&o);
        for gone in ["buyer", "digestAsked", "ship", "proofs", "account", "caseId"] {
            assert!(c.get(gone).is_none(), "{gone}");
        }
        assert!(carries(&o, "0xT") && carries(&o, "0xb"));
    }
}
