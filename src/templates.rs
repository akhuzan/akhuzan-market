//! Sets of listing terms a shop keeps under names of its own, as an address book keeps addresses
//! (spec §5.8): the times, where it ships to and for how much, the refund tiers, its own words,
//! and what else stays the same from item to item. New listings and quotes begin with the default one, or with another chosen for
//! them. A part a set leaves out is the site's own default. Nothing here binds anyone: the listing
//! does, once it is published, so a change reaches only what is made afterwards.

use axum::extract::{Path, State};
use axum::routing::{get, put};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;

use crate::app::App;
use crate::auth::{Actor, Keeper};
use crate::consts;
use crate::crypto::{hex_encode, random};
use crate::db::{self, iso};
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::goods::{refunds_ok, Refund, Sending, EVERY, REFUNDS};
use crate::listing::money_ok;

/// Days a delivery or a confirmation may take, hours a digital delivery may.
const DAYS_MAX: u32 = 365;
const HOURS_MAX: u32 = 2160;

/// Sets one account may keep, and characters of a name.
const SETS_MAX: i64 = 20;
const NAME_MAX: usize = 24;

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/me/templates", get(list).post(add))
        .route("/me/templates/{id}", put(change).delete(remove))
        .route("/me/templates/{id}/default", put(choose))
}

/// One time for each kind of sale: inside the seller's own country, abroad, and digital goods.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Times {
    pub home: Option<u32>,
    pub abroad: Option<u32>,
    pub digital: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Set {
    /// Days; of digital goods, hours.
    pub deliver: Times,
    /// Days, of digital goods too.
    pub confirm: Times,
    /// Hours.
    pub open: Option<u32>,
    /// Not used in a quote: what a buying agent gives back for has tiers of its own.
    pub refunds: Vec<Refund>,
    pub note: String,
    pub ship_from: String,
    pub chains: Vec<u64>,
    /// Freight left empty is filled in for each item. Not used in a quote, nor are `elsewhere`,
    /// `duty`, `private_ruling` and `referrer`.
    pub shipping: Vec<Sending>,
    pub elsewhere: String,
    pub duty: String,
    /// The goods come from another platform, and what is handed over with them.
    pub bought: bool,
    pub proofs: Vec<String>,
    /// Of digital goods.
    pub format: String,
    pub licence: String,
    /// False: the buyer may not ask for a ruling published as its hash only. Null is the site's
    /// default, that they may.
    pub private_ruling: Option<bool>,
    pub referrer: String,
}

/// Characters of a digital item's format or licence.
const LINE_MAX: usize = 200;

impl Set {
    fn checked(mut self, app: &App) -> ApiResult<Set> {
        let bad = |m: String| Err(ApiError::form(m));
        let within = |v: Option<u32>, max: u32| v.is_none_or(|n| (1..=max).contains(&n));
        let days = [
            self.deliver.home,
            self.deliver.abroad,
            self.confirm.home,
            self.confirm.abroad,
            self.confirm.digital,
        ];
        if days.iter().any(|d| !within(*d, DAYS_MAX)) {
            return bad(format!("times in days are 1 to {DAYS_MAX}, or null"));
        }
        if !within(self.deliver.digital, HOURS_MAX) {
            return bad(format!("deliver.digital is 1 to {HOURS_MAX} hours, or null"));
        }
        if !within(self.open, 72) {
            return bad("open is 1 to 72 hours, or null".into());
        }
        self.refunds.iter_mut().for_each(|r| r.when = crate::messages::clean_text(&r.when));
        self.refunds.sort_by(|a, b| a.percent.total_cmp(&b.percent));
        if !self.refunds.is_empty() && !refunds_ok(&self.refunds) {
            return bad(format!("refunds: {REFUNDS}"));
        }
        self.note = crate::messages::clean_text(&self.note);
        if self.note.chars().count() > crate::shop::WORDS_MAX || self.note.contains("```") {
            return bad(format!("note is at most {} characters, without ```", crate::shop::WORDS_MAX));
        }
        if !self.ship_from.is_empty() && !consts::place_ok(&self.ship_from) {
            return bad("shipFrom is a country by ISO 3166 (DE), or a province of China (CN-ZJ)".into());
        }
        self.chains.sort_unstable();
        self.chains.dedup();
        if self.chains.iter().any(|c| app.cfg.chain(*c).is_none()) {
            return bad("chains are chain ids of this market".into());
        }
        let mut seen = std::collections::BTreeSet::new();
        for t in &self.shipping {
            if t.to.is_empty() || t.to.iter().any(|c| c != EVERY && !consts::place_ok(c)) {
                return bad("shipping: to names countries by ISO 3166 (US), provinces of China (CN-ZJ), CN, or \"*\" for everywhere else".into());
            }
            if t.to.iter().any(|c| !seen.insert(c.as_str())) {
                return bad("shipping: a place is in one tier only".into());
            }
            if !t.freight.is_empty() && !money_ok(&t.freight) {
                return bad("shipping: freight is USDC with at most two decimals; \"0\" is free, empty is filled in for each item".into());
            }
        }
        if self.shipping.len() > 3 {
            return bad("shipping has at most 3 tiers".into());
        }
        if !matches!(self.elsewhere.as_str(), "" | "no" | "ask") || !matches!(self.duty.as_str(), "" | "buyer" | "paid") {
            return bad("elsewhere is no or ask; duty is buyer or paid".into());
        }
        if self.proofs.iter().any(|p| !consts::PROOFS.contains(&p.as_str())) {
            return bad(format!("proofs are {}", consts::PROOFS.join(", ")));
        }
        self.proofs = consts::PROOFS
            .iter()
            .filter(|p| self.proofs.iter().any(|x| x == *p))
            .map(|p| p.to_string())
            .collect();
        for t in [&mut self.format, &mut self.licence] {
            *t = crate::accounts::clean(t);
            if t.chars().count() > LINE_MAX || t.contains("```") {
                return bad(format!("format and licence are one line of at most {LINE_MAX} characters each"));
            }
        }
        self.private_ruling = self.private_ruling.filter(|on| !on);
        self.referrer = self.referrer.to_lowercase();
        if !self.referrer.is_empty() && !referrers(app).contains(&self.referrer) {
            return bad("referrer is not one of this market's; leave it empty for none".into());
        }
        Ok(self)
    }
}

/// The guild's referrers, by address.
pub fn referrers(app: &App) -> Vec<String> {
    let known = app.market.snapshot().map(|s| s.referrers.iter().map(|r| r.address.to_lowercase()).collect());
    known.unwrap_or_default()
}

/// The account's sets as it sees them, in the order they were made.
pub fn json_of(c: &Connection, account: &str) -> rusqlite::Result<Value> {
    let l: Vec<(String, String, String, bool, i64)> = c
        .prepare("SELECT id, name, body, chosen, updated_at FROM term_templates WHERE account = ? ORDER BY created_at, id")?
        .query_map([account], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(l.into_iter()
        .filter_map(|(id, name, body, chosen, at)| {
            let mut v = serde_json::to_value(serde_json::from_str::<Set>(&body).ok()?).ok()?;
            v["id"] = json!(id);
            v["name"] = json!(name);
            v["default"] = json!(chosen);
            v["at"] = json!(iso(at));
            Some(v)
        })
        .collect())
}

/// The set a new listing is filled in with, and its name: the one asked for by id or by name,
/// else the default; none when it is asked for without (`none`) or there is none.
pub fn pick(c: &Connection, account: &str, asked: Option<&str>) -> ApiResult<Option<(String, Set)>> {
    if asked == Some("none") {
        return Ok(None);
    }
    let row: Option<(String, String)> = c
        .query_row(
            "SELECT name, body FROM term_templates WHERE account = ?1 AND CASE WHEN ?2 IS NULL THEN chosen = 1 ELSE id = ?2 OR name = ?2 END
             ORDER BY id = ?2 DESC LIMIT 1",
            params![account, asked],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    match (row, asked) {
        (None, Some(a)) => Err(ApiError::form(format!("template: no set of terms is called {a}"))),
        (r, _) => Ok(r.and_then(|(name, body)| Some((name, serde_json::from_str(&body).ok()?)))),
    }
}

pub fn forget(c: &Connection, account: &str) -> rusqlite::Result<()> {
    c.execute("DELETE FROM term_templates WHERE account = ?", [account])?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveReq {
    name: String,
    #[serde(default)]
    terms: Set,
    /// New listings begin with it. The first set of an account is the default whatever this says.
    #[serde(default)]
    default: bool,
}

fn name_of(s: &str) -> ApiResult<String> {
    let n = crate::accounts::clean(s);
    if n.is_empty() || n.chars().count() > NAME_MAX || n == "none" {
        return Err(ApiError::form(format!("name is 1 to {NAME_MAX} characters")));
    }
    Ok(n)
}

/// Two sets of one account do not share a name: it is what a person and an AI call them by.
fn free(c: &Connection, account: &str, id: &str, name: &str) -> ApiResult<()> {
    let taken: bool = c.query_row(
        "SELECT EXISTS (SELECT 1 FROM term_templates WHERE account = ? AND id <> ? AND (name = ? OR id = ?))",
        params![account, id, name, name],
        |r| r.get(0),
    )?;
    if taken {
        return Err(ApiError::form("another set of terms has this name"));
    }
    Ok(())
}

fn make_default(c: &Connection, account: &str, id: &str) -> rusqlite::Result<()> {
    c.execute("UPDATE term_templates SET chosen = (id = ?2) WHERE account = ?1", params![account, id])?;
    Ok(())
}

fn none() -> ApiError {
    ApiError::not_found("no such set of terms")
}

async fn answer(app: &App, account: String) -> ApiResult<Json<Value>> {
    let l = app.store.read(move |c| Ok::<_, ApiError>(json_of(c, &account)?)).await?;
    Ok(Json(json!({"templates": l})))
}

async fn list(State(app): State<Arc<App>>, Actor(auth): Actor) -> ApiResult<Json<Value>> {
    answer(&app, auth.address).await
}

async fn add(State(app): State<Arc<App>>, Keeper(auth): Keeper, JsonBody(req): JsonBody<SaveReq>) -> ApiResult<Json<Value>> {
    let (name, set, me) = (name_of(&req.name)?, req.terms.checked(&app)?, auth.address.clone());
    let (id, now) = (hex_encode(&random::<8>()?), db::now());
    app.store
        .write(move |c| {
            let tx = c.transaction()?;
            let held: i64 = tx.query_row("SELECT COUNT(*) FROM term_templates WHERE account = ?", [&me], |r| r.get(0))?;
            if held >= SETS_MAX {
                return Err(ApiError::form(format!("an account keeps at most {SETS_MAX} sets of terms")));
            }
            free(&tx, &me, &id, &name)?;
            let body = serde_json::to_string(&set).map_err(anyhow::Error::from)?;
            // One after another within a second keep the order they were made in.
            let last: Option<i64> = tx.query_row("SELECT MAX(created_at) FROM term_templates WHERE account = ?", [&me], |r| r.get(0))?;
            let made = last.map_or(now, |t| now.max(t + 1));
            tx.execute(
                "INSERT INTO term_templates (account, id, name, body, chosen, created_at, updated_at) VALUES (?,?,?,?,0,?,?)",
                params![me, id, name, body, made, now],
            )?;
            if req.default || held == 0 {
                make_default(&tx, &me, &id)?;
            }
            tx.commit()?;
            Ok::<_, ApiError>(())
        })
        .await?;
    answer(&app, auth.address).await
}

async fn change(State(app): State<Arc<App>>, Keeper(auth): Keeper, Path(id): Path<String>, JsonBody(req): JsonBody<SaveReq>) -> ApiResult<Json<Value>> {
    let (name, set, me) = (name_of(&req.name)?, req.terms.checked(&app)?, auth.address.clone());
    app.store
        .write(move |c| {
            let tx = c.transaction()?;
            free(&tx, &me, &id, &name)?;
            let body = serde_json::to_string(&set).map_err(anyhow::Error::from)?;
            let n = tx.execute(
                "UPDATE term_templates SET name = ?, body = ?, updated_at = ? WHERE account = ? AND id = ?",
                params![name, body, db::now(), me, id],
            )?;
            if n == 0 {
                return Err(none());
            }
            if req.default {
                make_default(&tx, &me, &id)?;
            }
            tx.commit()?;
            Ok(())
        })
        .await?;
    answer(&app, auth.address).await
}

async fn choose(State(app): State<Arc<App>>, Keeper(auth): Keeper, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let me = auth.address.clone();
    app.store
        .write(move |c| {
            let tx = c.transaction()?;
            let there: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM term_templates WHERE account = ? AND id = ?)", [&me, &id], |r| {
                r.get(0)
            })?;
            if !there {
                return Err(none());
            }
            make_default(&tx, &me, &id)?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    answer(&app, auth.address).await
}

/// Where the default one is taken away, the oldest left takes its place.
async fn remove(State(app): State<Arc<App>>, Keeper(auth): Keeper, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let me = auth.address.clone();
    app.store
        .write(move |c| {
            let tx = c.transaction()?;
            if tx.execute("DELETE FROM term_templates WHERE account = ? AND id = ?", [&me, &id])? == 0 {
                return Err(none());
            }
            tx.execute(
                "UPDATE term_templates SET chosen = 1 WHERE account = ?1 AND NOT EXISTS (SELECT 1 FROM term_templates WHERE account = ?1 AND chosen = 1)
                   AND id = (SELECT id FROM term_templates WHERE account = ?1 ORDER BY created_at, id LIMIT 1)",
                [&me],
            )?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    answer(&app, auth.address).await
}
