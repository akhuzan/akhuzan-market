//! Reports about an item, a shop, a buying agent's declaration, a message, a review or a want, and the judge's
//! page of them (spec §六): what was reported as it stands now, who may be stopped over it, and
//! how each ended. Whoever filed one hears of that.

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use crate::accounts::clean;
use crate::app::App;
use crate::auth::Auth;
use crate::consts;
use crate::db::{self, iso};
use crate::derive::Snapshot;
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::eth;

pub const KINDS: [&str; 6] = ["item", "shop", "agent", "message", "review", "want"];
pub const REASONS: [&str; 4] = ["prohibited", "mismatch", "scam", "other"];
pub const NOTE_MAX: usize = 500;
/// Longest target for kinds whose target is free-form (item ids, review references).
const TARGET_MAX: usize = 128;
/// Reports one account may file in 24 hours.
pub const DAILY_REPORTS: i64 = 20;
/// Settled reports listed at most, newest first.
const SETTLED_MAX: usize = 60;

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/reports", post(report)).route("/judge/reports", get(list).post(settle))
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
        return Err(ApiError::form("kind must be item, shop, agent, message, review or want"));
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
        "shop" | "agent" => eth::parse_address(req.target.trim()).ok_or_else(|| ApiError::form("a shop or an agent is reported by its address"))?,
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
    let judge = app.cfg.judge.clone();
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
            // The judge hears of one subject once a day, however many report it.
            if let Some(judge) = judge {
                let now = db::now();
                let key = format!("rp:{}:{target}:{}", req.kind, now / 86_400);
                crate::notify::queue(c, &key, &judge, "report", "judge.html#reports", now)?;
            }
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(json!({"ok": true})))
}

// ---------------------------------------------------------------- the judge's page

/// What a report names, as it stands now. `state` is `up` while anyone can still see it, `down`
/// once the market took it down, `gone` when its owner did or it is not to be found. `acts` are
/// the things the judge can do about it.
fn subject(c: &Connection, app: &App, snap: Option<&Snapshot>, kind: &str, target: &str) -> ApiResult<Value> {
    let gone = json!({"title": Value::Null, "state": "gone", "acts": []});
    Ok(match kind {
        "item" => {
            let Some(snap) = snap else { return Ok(gone) };
            let mine: Vec<_> = snap.records.iter().filter(|r| r.id == target).collect();
            let Some(r) = mine.iter().max_by_key(|r| (r.on_sale, r.l.time)) else {
                return Ok(gone);
            };
            let live = mine.iter().any(|r| r.shown);
            let refused = mine.iter().any(|r| r.on_sale && !r.shown);
            let row = snap.item_rows.iter().find(|x| x.id == target);
            let mut v = json!({"title": r.l.title, "price": crate::num::price(&r.l.amount, consts::DECIMALS), "image": row.and_then(|x| x.image_sha.clone()),
                               "state": if live { "up" } else if refused { "down" } else { "gone" }, "page": format!("item.html?id={target}")});
            v["shop"] = shop(c, Some(snap), &r.l.seller)?;
            v["acts"] = json!(acts(live.then_some("down"), &v["shop"]));
            v
        }
        "shop" => {
            let s = shop(c, snap, target)?;
            let up = s["stopped"] == false;
            json!({"title": s["nickname"], "state": if up { "up" } else { "down" }, "page": s["key"].as_str().map(|k| format!("shop.html?s={k}")), "acts": acts(None, &s), "shop": s})
        }
        "agent" => {
            let Some(d) = crate::agents::load(c, target)? else { return Ok(gone) };
            let review = crate::agents::decision(c, &d.key)?.0;
            let (s, up) = (shop(c, snap, target)?, crate::messages::listed_agent(c, target)?.is_some());
            let state = if up {
                "up"
            } else if review == "pending" {
                "gone"
            } else {
                "down"
            };
            json!({"title": s["nickname"], "text": Some(d.rule.as_str()).filter(|r| !r.is_empty()), "state": state, "key": d.key,
                   "page": format!("agent.html?a={target}"), "acts": acts(up.then_some("down"), &s), "shop": s})
        }
        "want" => {
            let Some(w) = crate::wants::all(c)?.into_iter().find(|w| w.id == target) else {
                return Ok(gone);
            };
            let live = w.review == "pass" && w.closed.is_empty() && w.expires_at > db::now();
            let mut v = crate::wants::entry(&w);
            v["image"] = json!(w.body.pictures.first());
            v["state"] = json!(if live {
                "up"
            } else if w.review == "reject" {
                "down"
            } else {
                "gone"
            });
            v["page"] = json!(format!("want.html?id={target}"));
            v["acts"] = json!(if live { vec!["down"] } else { vec![] });
            v
        }
        "review" => {
            let Some((chain, order)) = order_of(target) else { return Ok(gone) };
            let row: Option<(String, String, i64, Option<i64>)> = c
                .query_row(
                    "SELECT item, text, at, removed_at FROM buyer_reviews WHERE chain = ? AND instance = ?",
                    params![chain, order],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()?;
            let Some((item, text, at, removed)) = row else { return Ok(gone) };
            let title = snap.and_then(|s| s.item_rows.iter().find(|x| x.id == item)).map(|x| x.title.clone());
            json!({"title": title, "text": text, "at": iso(at), "state": if removed.is_none() { "up" } else { "down" },
                   "page": format!("item.html?id={item}"), "acts": if removed.is_none() { vec!["remove"] } else { vec![] }})
        }
        "message" => {
            let m = crate::admin::reported_message(c, app, target)?;
            let Some(from) = m["from"].as_str() else { return Ok(gone) };
            let mut v =
                json!({"title": Value::Null, "text": m["text"], "at": m["at"], "state": "up", "fromShop": m["from"] == m["seller"], "from": from, "acts": []});
            // A buyer's address is on no list to be taken off; a shop's word can cost it the shop.
            if m["from"] == m["seller"] {
                v["shop"] = shop(c, snap, from)?;
                v["acts"] = json!(acts(None, &v["shop"]));
                if v["shop"]["stopped"] == true {
                    v["state"] = json!("down");
                }
            }
            v
        }
        _ => gone,
    })
}

fn acts(own: Option<&'static str>, shop: &Value) -> Vec<&'static str> {
    own.into_iter().chain((shop["stopped"] == false).then_some("stop")).collect()
}

/// The shop an address is of: a seller key or an account. `address` is what a stop goes on: the
/// account when it and the key name each other, so that another key of the same shop is stopped
/// with it; else the key alone, whatever account its postings claim. `key` is its shop page's.
fn shop(c: &Connection, snap: Option<&Snapshot>, address: &str) -> rusqlite::Result<Value> {
    let named = snap.and_then(|s| s.named_by(address)).filter(|a| *a != address);
    let account = match named {
        Some(a) if crate::accounts::bound(c, a, address)? => a,
        _ => address,
    };
    let sells = |k: &str| snap.is_some_and(|s| s.records.iter().any(|r| r.l.seller == k));
    let key = match sells(address) {
        true => Some(address.to_string()),
        false => crate::accounts::sellers_of(c, account)?.into_iter().find(|k| sells(k)),
    };
    let stopped = crate::agents::stopped(c, account)? || crate::agents::stopped(c, address)?;
    let a = crate::accounts::load(c, account)?;
    Ok(json!({"address": account, "key": key, "nickname": a.as_ref().map(|a| a.nickname.as_str()), "stopped": stopped}))
}

fn order_of(target: &str) -> Option<(i64, String)> {
    let (chain, order) = target.split_once(':')?;
    Some((chain.parse().ok()?, eth::parse_address(order)?))
}

/// One subject with every report of it that is open (or, settled, that ended together).
fn groups(c: &Connection, app: &App, snap: Option<&Snapshot>, open: bool) -> ApiResult<Vec<Value>> {
    type Row = (i64, String, String, String, String, i64, String, Option<i64>);
    let rows: Vec<Row> = c
        .prepare(if open {
            "SELECT id, kind, target, reason, note, created_at, outcome, closed_at FROM reports WHERE status = 'open' ORDER BY id"
        } else {
            "SELECT id, kind, target, reason, note, created_at, outcome, closed_at FROM reports WHERE status != 'open' ORDER BY closed_at DESC, id DESC LIMIT 500"
        })?
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut out: Vec<Value> = Vec::new();
    for (id, kind, target, reason, note, at, outcome, closed) in rows {
        let said = json!({"reason": reason, "note": note, "at": iso(at)});
        let same = out
            .iter_mut()
            .find(|g| g["kind"] == kind.as_str() && g["target"] == target.as_str() && g["closedAt"] == json!(closed.map(iso)));
        if let Some(g) = same {
            for (k, v) in [("ids", json!(id)), ("reports", said)] {
                if let Some(a) = g[k].as_array_mut() {
                    a.push(v);
                }
            }
            continue;
        }
        if !open && out.len() == SETTLED_MAX {
            break;
        }
        out.push(
            json!({"kind": kind, "target": target, "ids": [id], "reports": [said], "at": iso(at), "outcome": outcome, "closedAt": closed.map(iso),
                        "subject": subject(c, app, snap, &kind, &target)?}),
        );
    }
    Ok(out)
}

async fn list(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    crate::moderate::judge_only(&app, &auth)?;
    let (snap, a) = (app.market.snapshot(), app.clone());
    let (open, settled) = app
        .store
        .read(move |c| Ok::<_, ApiError>((groups(c, &a, snap.as_deref(), true)?, groups(c, &a, snap.as_deref(), false)?)))
        .await?;
    Ok(Json(json!({"open": open, "settled": settled})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SettleReq {
    kind: String,
    target: String,
    /// The reports read; one that came in meanwhile stays open.
    ids: Vec<i64>,
    result: String,
    #[serde(default)]
    codes: Vec<String>,
    #[serde(default)]
    note: String,
}

/// `down` takes an item, a declaration or a want out of view, as a refusal in the review queue does; `stop` puts
/// the shop on the public stop list; `remove` takes a buyer's review away; `keep` leaves things as
/// they are; `undo` lifts a stop or puts a review back.
async fn settle(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<SettleReq>) -> ApiResult<Json<Value>> {
    crate::moderate::judge_only(&app, &auth)?;
    let note = clean(&req.note);
    if note.chars().count() > NOTE_MAX {
        return Err(ApiError::form(format!("the note is at most {NOTE_MAX} characters")));
    }
    let coded = !req.codes.is_empty() && req.codes.iter().all(|x| consts::review_code_ok(x));
    if (req.result == "down") != coded || (req.result != "down" && !req.codes.is_empty()) {
        return Err(ApiError::form("down takes codes from R1 to R10 and the M- codes; the rest take none"));
    }
    let (snap, a) = (app.market.snapshot(), app.clone());
    app.store
        .write(move |c| {
            let (tx, now) = (c.transaction()?, db::now());
            let stale = || ApiError::not_found("these reports were settled already, or what they name has changed");
            let was = subject(&tx, &a, snap.as_deref(), &req.kind, &req.target)?;
            let can = |x: &str| was["acts"].as_array().is_some_and(|l| l.iter().any(|v| v == x));
            let shop = was["shop"]["address"].as_str();
            let outcome = match req.result.as_str() {
                "keep" if was["state"] == "up" => "keep",
                "keep" => "gone",
                "undo" => {
                    let last: Option<String> = tx
                        .query_row(
                            "SELECT outcome FROM reports WHERE id = ? AND kind = ? AND target = ?",
                            params![req.ids.first(), req.kind, req.target],
                            |r| r.get(0),
                        )
                        .optional()?;
                    let n = match (last.as_deref(), shop) {
                        (Some("stop"), Some(s)) => tx.execute("DELETE FROM stops WHERE address = ? AND order_addr IS NULL", [s])?,
                        (Some("remove"), _) => {
                            let (chain, order) = order_of(&req.target).ok_or_else(stale)?;
                            tx.execute(
                                "UPDATE buyer_reviews SET removed_at = NULL WHERE chain = ? AND instance = ? AND removed_at IS NOT NULL",
                                params![chain, order],
                            )?
                        }
                        _ => 0,
                    };
                    if n == 0 {
                        return Err(stale());
                    }
                    "undone"
                }
                x if !can(x) => return Err(stale()),
                "down" => {
                    let codes = req.codes.join(",");
                    if req.kind == "want" {
                        let key = was["key"].as_str().ok_or_else(stale)?;
                        crate::wants::decide(&tx, key, "reject", &codes, &note, now)?;
                    } else if req.kind == "agent" {
                        let key = was["key"].as_str().ok_or_else(stale)?;
                        crate::agents::decide(&tx, key, &req.target, "reject", &codes, &note, now)?;
                    } else {
                        // Every version on show goes, on whatever chain.
                        let keys: BTreeSet<&str> = snap
                            .iter()
                            .flat_map(|s| &s.records)
                            .filter(|r| r.id == req.target && r.shown)
                            .map(|r| r.key.as_str())
                            .collect();
                        for k in keys {
                            crate::moderate::set_listing(&tx, k, "reject", &codes, &note, now)?;
                        }
                    }
                    "down"
                }
                "stop" => {
                    tx.execute(
                        "INSERT OR REPLACE INTO stops (address, note, at) VALUES (?,?,?)",
                        params![shop.ok_or_else(stale)?, note, now],
                    )?;
                    "stop"
                }
                "remove" => {
                    let (chain, order) = order_of(&req.target).ok_or_else(stale)?;
                    tx.execute(
                        "UPDATE buyer_reviews SET removed_at = ? WHERE chain = ? AND instance = ?",
                        params![now, chain, order],
                    )?;
                    "remove"
                }
                _ => return Err(ApiError::form("result is down, stop, remove, keep or undo")),
            };
            let (mut n, mut told) = (0, HashSet::new());
            for id in &req.ids {
                if outcome == "undone" {
                    n += tx.execute(
                        "UPDATE reports SET outcome = 'undone' WHERE id = ? AND kind = ? AND target = ?",
                        params![id, req.kind, req.target],
                    )?;
                    continue;
                }
                let k = tx.execute(
                    "UPDATE reports SET status = 'closed', closed_at = ?, outcome = ? WHERE id = ? AND kind = ? AND target = ? AND status = 'open'",
                    params![now, outcome, id, req.kind, req.target],
                )?;
                n += k;
                let by: Option<String> = tx.query_row("SELECT reporter FROM reports WHERE id = ?", [id], |r| r.get(0)).optional()?;
                if let Some(by) = by.filter(|b| k > 0 && told.insert(b.clone())) {
                    let kind = if outcome == "keep" { "report-kept" } else { "report-done" };
                    crate::notify::queue(&tx, &format!("rr:{id}"), &by, kind, "me.html", now)?;
                }
            }
            if n == 0 {
                return Err(stale());
            }
            tx.commit()?;
            Ok(())
        })
        .await?;
    app.market.changed();
    Ok(Json(json!({"ok": true})))
}
