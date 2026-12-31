//! The review queue on the judge's page (spec §六): listings, wants and agents' declarations
//! that wait, what each says in full, and the decision. The same rules, rows and reasons as the
//! command line (`review`, `agents`); a decision made in either place is the same decision.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::Arc;

use crate::app::App;
use crate::auth::Auth;
use crate::consts;
use crate::db::{self, iso};
use crate::derive::{ReviewRow, Snapshot};
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::review::{listing_entry, versions, NOTE_MAX};

/// Decisions listed at most, newest first.
const DECIDED_MAX: usize = 60;

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/judge/reviews", get(list).post(decide))
}

/// For the account `[judge]` names, signed in; to everyone else there is nothing here.
pub(crate) fn judge_only(app: &App, auth: &Auth) -> ApiResult<()> {
    match app.cfg.judge.as_deref() == Some(auth.address.as_str()) {
        true => Ok(()),
        false => Err(ApiError::not_found("no such endpoint")),
    }
}

async fn list(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    judge_only(&app, &auth)?;
    let snap = app.market.snapshot();
    let (pending, decided) = app
        .store
        .read(move |c| Ok::<_, ApiError>((waiting(c, snap.as_deref())?, decided(c, snap.as_deref())?)))
        .await?;
    Ok(Json(json!({"pending": pending, "decided": decided})))
}

fn listing_row(r: &rusqlite::Row) -> rusqlite::Result<ReviewRow> {
    Ok(ReviewRow {
        key: r.get(0)?,
        seller: r.get(1)?,
        item: r.get(2)?,
        status: r.get(3)?,
        codes: r.get::<_, String>(4)?.split(',').filter(|x| !x.is_empty()).map(str::to_string).collect(),
        note: r.get(5)?,
        at: r.get(6)?,
    })
}

/// A listing still offered under this key: one taken down or run out needs no review.
fn offered(snap: &Snapshot, key: &str) -> bool {
    snap.records.iter().any(|r| r.key == key && r.on_sale)
}

fn tally(rows: impl Iterator<Item = String>) -> (usize, usize) {
    rows.fold((0, 0), |(p, r), s| match s.as_str() {
        "pass" => (p + 1, r),
        "reject" => (p, r + 1),
        _ => (p, r),
    })
}

/// A listing with who offers it and how their other listings fared.
fn listing(c: &Connection, snap: &Snapshot, row: &ReviewRow, images: &HashSet<String>) -> rusqlite::Result<Option<Value>> {
    let Some(mut v) = listing_entry(snap, Some(row), &|s| images.contains(s), &row.key) else {
        return Ok(None);
    };
    let others: Vec<(String, String)> = c
        .prepare("SELECT item, status FROM reviews WHERE seller = ? AND key != ?")?
        .query_map([&row.seller, &row.key], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    v["again"] = json!(others.iter().any(|(i, _)| *i == row.item));
    let (pass, reject) = tally(others.into_iter().map(|(_, s)| s));
    let first = versions(snap, &row.key).iter().map(|r| r.l.time).min().unwrap_or(row.at);
    v["kind"] = json!("item");
    v["at"] = json!(iso(first));
    v["decidedAt"] = json!((row.status != "pending").then(|| iso(row.at)));
    v["by"] = by(c, v["account"].as_str(), Some(&row.seller), pass, reject)?;
    Ok(Some(v))
}

fn by(c: &Connection, account: Option<&str>, seller: Option<&str>, pass: usize, reject: usize) -> rusqlite::Result<Value> {
    let a = match account {
        Some(a) => crate::accounts::load(c, a)?,
        None => None,
    };
    Ok(json!({
        "address": account, "seller": seller, "nickname": a.as_ref().map(|a| a.nickname.as_str()), "city": a.as_ref().map(|a| a.city.as_str()),
        "avatar": a.as_ref().and_then(|a| a.avatar_url()), "since": a.as_ref().map(|a| iso(a.created_at)), "passed": pass, "rejected": reject,
    }))
}

/// A want: whose it is stays out, as on the command line; how that account's others fared does not.
fn want(c: &Connection, w: &crate::wants::Want) -> rusqlite::Result<Value> {
    let mut v = crate::wants::entry(w);
    let others: Vec<String> = c
        .prepare("SELECT r.status FROM wants w JOIN want_reviews r ON r.key = w.key WHERE w.account = ? AND w.id != ?")?
        .query_map([&w.account, &w.id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let (pass, reject) = tally(others.into_iter());
    v["at"] = json!(iso(w.created_at));
    v["decidedAt"] = json!(w.reviewed_at.map(iso));
    v["within"] = json!(w.body.within);
    v["proofs"] = json!(w.body.proofs);
    v["by"] = json!({"passed": pass, "rejected": reject});
    Ok(v)
}

fn agent(c: &Connection, d: &crate::agents::Declaration) -> rusqlite::Result<Value> {
    let (status, codes, note, at) = crate::agents::decision(c, &d.key)?;
    let others: Vec<String> = c
        .prepare("SELECT status FROM agent_reviews WHERE account = ? AND key != ?")?
        .query_map([&d.account, &d.key], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let again = !others.is_empty();
    let (pass, reject) = tally(others.into_iter());
    let who = by(c, Some(&d.account), None, pass, reject)?;
    let (t, acc) = (crate::desk::load(c, &d.account)?, crate::accounts::load(c, &d.account)?);
    // As the public directory would carry it, so what is read here is what a pass publishes.
    let shown = json!({
        "account": d.account, "nickname": who["nickname"], "bio": acc.as_ref().map(|a| a.bio.as_str()), "city": who["city"], "avatar": who["avatar"],
        "platforms": d.platforms, "rule": d.rule, "proofs": d.proofs, "home": d.home, "ship": d.ship, "cap": d.cap, "scope": d.scope(),
        "paused": t.paused, "fee": t.fee, "rates": t.rates, "banned": t.banned, "sellers": [], "completed": 0, "disputes": 0, "funds": {}, "reviews": [],
    });
    Ok(json!({
        "kind": "agent", "key": d.key, "status": status, "codes": codes, "note": note, "title": who["nickname"], "description": d.rule, "images": [],
        "agent": shown, "at": iso(d.updated_at), "decidedAt": at.map(iso), "again": again, "by": who,
    }))
}

fn pictures(c: &Connection) -> rusqlite::Result<HashSet<String>> {
    c.prepare("SELECT sha FROM images")?.query_map([], |r| r.get(0))?.collect()
}

fn rows_of(c: &Connection, tail: &str) -> rusqlite::Result<Vec<ReviewRow>> {
    c.prepare(&format!("SELECT key, seller, item, status, codes, note, at FROM reviews WHERE {tail}"))?
        .query_map([], listing_row)?
        .collect()
}

/// Everything that waits, the longest wait first.
fn waiting(c: &Connection, snap: Option<&Snapshot>) -> rusqlite::Result<Vec<Value>> {
    let mut out = Vec::new();
    if let Some(snap) = snap {
        let have = pictures(c)?;
        for r in rows_of(c, "status = 'pending' ORDER BY at")?.iter().filter(|r| offered(snap, &r.key)) {
            out.extend(listing(c, snap, r, &have)?);
        }
    }
    for w in wants(c)?.iter().filter(|w| w.review == "pending") {
        out.push(want(c, w)?);
    }
    for d in crate::agents::every(c)? {
        let v = agent(c, &d)?;
        if v["status"] == "pending" {
            out.push(v);
        }
    }
    out.sort_by(|a, b| a["at"].as_str().cmp(&b["at"].as_str()));
    Ok(out)
}

/// Wants still up for review or up at all, one per key.
fn wants(c: &Connection) -> rusqlite::Result<Vec<crate::wants::Want>> {
    let (now, mut seen) = (db::now(), HashSet::new());
    Ok(crate::wants::all(c)?
        .into_iter()
        .filter(|w| w.expires_at > now && seen.insert(w.key.clone()))
        .collect())
}

fn decided(c: &Connection, snap: Option<&Snapshot>) -> rusqlite::Result<Vec<Value>> {
    let mut out = Vec::new();
    if let Some(snap) = snap {
        let have = pictures(c)?;
        for r in rows_of(c, &format!("status IN ('pass', 'reject') ORDER BY at DESC LIMIT {DECIDED_MAX}"))? {
            out.extend(listing(c, snap, &r, &have)?);
        }
    }
    for w in wants(c)?.iter().filter(|w| w.review != "pending") {
        out.push(want(c, w)?);
    }
    for d in crate::agents::every(c)? {
        let v = agent(c, &d)?;
        if v["status"] != "pending" {
            out.push(v);
        }
    }
    out.sort_by(|a, b| b["decidedAt"].as_str().cmp(&a["decidedAt"].as_str()));
    out.truncate(DECIDED_MAX);
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DecideReq {
    kind: String,
    key: String,
    result: String,
    #[serde(default)]
    codes: Vec<String>,
    #[serde(default)]
    note: String,
}

/// Decide a listing version. False when no row has the key.
pub(crate) fn set_listing(c: &Connection, key: &str, result: &str, codes: &str, note: &str, now: i64) -> rusqlite::Result<bool> {
    let n = c.execute(
        "UPDATE reviews SET status = ?, codes = ?, note = ?, at = ? WHERE key = ?",
        params![result, codes, note, now, key],
    )?;
    Ok(n > 0)
}

/// A key names what was read, to the letter: once its words change it has another, and a decision
/// on the old one finds nothing (`E_NOT_FOUND`) instead of passing what nobody has read.
async fn decide(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<DecideReq>) -> ApiResult<Json<Value>> {
    judge_only(&app, &auth)?;
    let note = crate::accounts::clean(&req.note);
    if note.chars().count() > NOTE_MAX {
        return Err(ApiError::form(format!("the note is at most {NOTE_MAX} characters")));
    }
    match req.result.as_str() {
        "pass" if req.codes.is_empty() => {}
        "reject" if !req.codes.is_empty() && req.codes.iter().all(|x| consts::review_code_ok(x)) => {}
        _ => {
            return Err(ApiError::form(
                "result is pass without codes, or reject with codes from R1 to R10 and the M- codes",
            ))
        }
    }
    let snap = app.market.snapshot();
    app.store
        .write(move |c| {
            let (tx, now, codes) = (c.transaction()?, db::now(), req.codes.join(","));
            let gone = || ApiError::not_found("nothing under review has this key: it was changed or taken down");
            match req.kind.as_str() {
                "item" => {
                    if !snap.as_deref().is_some_and(|s| offered(s, &req.key)) {
                        return Err(gone());
                    }
                    if !set_listing(&tx, &req.key, &req.result, &codes, &note, now)? {
                        return Err(gone());
                    }
                }
                "want" => {
                    if !wants(&tx)?.iter().any(|w| w.key == req.key) {
                        return Err(gone());
                    }
                    crate::wants::decide(&tx, &req.key, &req.result, &codes, &note, now)?;
                }
                "agent" => {
                    let account: Option<String> = tx.query_row("SELECT account FROM agents WHERE key = ?", [&req.key], |r| r.get(0)).optional()?;
                    crate::agents::decide(&tx, &req.key, &account.ok_or_else(gone)?, &req.result, &codes, &note, now)?;
                }
                _ => return Err(ApiError::form("kind is item, want or agent")),
            }
            tx.commit()?;
            Ok(())
        })
        .await?;
    app.market.poke.notify_one();
    Ok(Json(json!({"ok": true})))
}

/// Tell the judge, once each, of what has come to wait.
pub fn news(c: &Connection, snap: &Snapshot, judge: &str, now: i64) -> anyhow::Result<usize> {
    let mut keys: Vec<String> = rows_of(c, "status = 'pending'")?
        .into_iter()
        .filter(|r| offered(snap, &r.key))
        .map(|r| r.key)
        .collect();
    keys.extend(wants(c)?.into_iter().filter(|w| w.review == "pending").map(|w| w.key));
    for d in crate::agents::every(c)? {
        if crate::agents::decision(c, &d.key)?.0 == "pending" {
            keys.push(d.key);
        }
    }
    let mut n = 0;
    for k in keys {
        n += crate::notify::queue(c, &format!("rv:{k}"), judge, "review", "judge.html", now)? as usize;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tally_counts_decisions_only() {
        let l = ["pass", "reject", "pending", "pass", "invalid"];
        assert_eq!(tally(l.iter().map(|s| s.to_string())), (2, 1));
    }
}
