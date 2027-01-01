//! An account's own records (spec §5.12): what it looked at, saved and follows, and how it
//! wants its recommendations made. One row an account, sealed with a key derived from the
//! server secret, so a copy of the database or of a backup shows nothing without that secret.
//!
//! Ranking reads them (`ranking`); nothing else does. An account that ranks on its own devices
//! (`local`) keeps what it looked at there: the server then holds no `hist` and no `seen`.

use axum::extract::{Path, State};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;

use crate::app::App;
use crate::auth::{Actor, Auth};
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::eth;
use crate::rank::Event;
use crate::rules::Rules;

/// Records ranking reads: the latest this many.
pub const HIST_MAX: usize = 200;
/// Items last looked at, newest first.
pub const SEEN_MAX: usize = 60;
pub const FAV_MAX: usize = 500;
pub const FOLLOW_MAX: usize = 200;
pub const AGENTS_MAX: usize = 200;
const TZ_MAX: usize = 64;
/// How far ahead of the server's clock a device's record may be dated.
const CLOCK_SKEW_MS: i64 = 10 * 60 * 1000;
const ID_MAX: usize = 120;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Records {
    /// What the account looked at and saved, oldest first.
    pub hist: Vec<Event>,
    /// Item ids last looked at, newest first.
    pub seen: Vec<String>,
    /// Saved item ids, newest first.
    pub fav: Vec<String>,
    /// Followed shop addresses, newest first.
    pub follow: Vec<String>,
    /// Saved buying agents, by their accounts, newest first.
    pub agents: Vec<String>,
    /// Wants a shop keeps an eye on (spec §5.15), newest first.
    pub wants: Vec<String>,
    /// The time zone times are shown in; empty for each device's own.
    pub tz: String,
    /// The country or region the account's user is in, which agents and goods are first shown
    /// for; empty for unsaid. Only the account itself reads it.
    pub place: String,
    /// The account ranks on its own devices with its own code: no `hist`, no `seen` here.
    pub local: bool,
    /// The privacy options of a request and of a purchase start ticked (spec §5.5.1).
    pub private: bool,
    /// The account's own rules (spec/rules.md), when it has set any.
    pub rules: Option<Rules>,
    /// The promoter or referrer whose link brought the account in (spec §十二); set once, empty
    /// for none. Kept on the account's own row, not in the sealed records: the note queue reads it.
    #[serde(skip)]
    pub referred_by: String,
}

impl Records {
    fn json(&self, account: &str) -> Value {
        json!({ "account": account, "hist": self.hist, "seen": self.seen, "fav": self.fav, "follow": self.follow, "agents": self.agents, "wants": self.wants, "tz": self.tz, "place": self.place, "local": self.local, "private": self.private, "rules": self.rules, "referredBy": self.referred_by })
    }

    /// Add one record of an item looked at (`w` 1) or saved (`w` 3).
    fn note(&mut self, item: &crate::rank::Item, w: f64, now_ms: i64) {
        if self.local {
            return;
        }
        self.hist.push(Event {
            c: item.category.clone(),
            b: item.sub.clone(),
            s: item.seller.clone(),
            t: now_ms,
            w,
        });
        let over = self.hist.len().saturating_sub(HIST_MAX);
        self.hist.drain(..over);
        if w == 1.0 {
            self.seen.retain(|x| *x != item.id);
            self.seen.insert(0, item.id.clone());
            self.seen.truncate(SEEN_MAX);
        }
    }
}

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/me/records", get(read).put(set))
        .route("/me/records/event", post(event))
        .route("/me/records/merge", post(merge))
        .route("/me/records/hist", delete(clear_hist))
        .route("/me/saved", get(saved))
        .route("/me/rules", put(set_rules).delete(clear_rules))
        .route("/me/fav/{id}", put(add_fav).delete(remove_fav))
        .route("/me/want/{id}", put(add_want).delete(remove_want))
        .route("/me/follow/{address}", put(add_follow).delete(remove_follow))
        .route("/me/agents/{address}", put(add_agent).delete(remove_agent))
}

/// What an account saved and which shops it follows, for its reminders (spec §5.6).
pub fn wanted(app: &App, c: &Connection, account: &str) -> ApiResult<(Vec<String>, Vec<String>)> {
    let r = load_row(app, c, account)?;
    Ok((r.fav, r.follow))
}

fn load_row(app: &App, c: &Connection, account: &str) -> ApiResult<Records> {
    let row: Option<(Vec<u8>, Vec<u8>)> = c
        .query_row("SELECT nonce, body FROM records WHERE account = ?", [account], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    let mut r: Records = match row {
        None => Records::default(),
        Some((nonce, body)) => {
            let plain = app.records.open(account, &nonce, &body)?;
            serde_json::from_slice(&plain).map_err(|e| anyhow::anyhow!("records of {account} do not parse: {e}"))?
        }
    };
    r.referred_by = c
        .query_row("SELECT referred_by FROM accounts WHERE address = ?", [account], |x| x.get(0))
        .optional()?
        .unwrap_or_default();
    Ok(r)
}

fn save_row(app: &App, c: &Connection, account: &str, r: &Records) -> ApiResult<()> {
    let sealed = app.records.seal(account, &serde_json::to_vec(r).map_err(anyhow::Error::from)?)?;
    c.execute(
        "INSERT INTO records (account, nonce, body, updated_at) VALUES (?,?,?,?)
         ON CONFLICT(account) DO UPDATE SET nonce = excluded.nonce, body = excluded.body, updated_at = excluded.updated_at",
        params![account, &sealed.nonce[..], sealed.body, crate::db::now()],
    )?;
    // Set once: a later link does not replace the first.
    if !r.referred_by.is_empty() {
        crate::referrers::claim(c, account, &r.referred_by)?;
    }
    Ok(())
}

/// The account's records; empty when it has none.
pub async fn load(app: &Arc<App>, account: &str) -> ApiResult<Records> {
    let (a, account) = (app.clone(), account.to_string());
    app.store.read(move |c| load_row(&a, c, &account)).await
}

/// Read, change and write back in one transaction.
async fn update(app: &Arc<App>, account: &str, f: impl FnOnce(&mut Records) -> ApiResult<()> + Send + 'static) -> ApiResult<Records> {
    let (a, account) = (app.clone(), account.to_string());
    app.store
        .write(move |c| {
            let tx = c.transaction()?;
            let mut r = load_row(&a, &tx, &account)?;
            f(&mut r)?;
            save_row(&a, &tx, &account, &r)?;
            r.referred_by = tx
                .query_row("SELECT referred_by FROM accounts WHERE address = ?", [&account], |x| x.get(0))
                .optional()?
                .unwrap_or_default();
            tx.commit()?;
            Ok::<_, ApiError>(r)
        })
        .await
}

/// Drop an account's records (the account is being deleted).
pub fn forget(c: &Connection, account: &str) -> rusqlite::Result<()> {
    c.execute("DELETE FROM records WHERE account = ?", [account]).map(|_| ())
}

async fn read(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    Ok(Json(load(&app, &auth.address).await?.json(&auth.address)))
}

fn tz_ok(tz: &str) -> bool {
    tz.len() <= TZ_MAX && tz.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'+' | b'-' | b'/'))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetReq {
    tz: Option<String>,
    place: Option<String>,
    local: Option<bool>,
    private: Option<bool>,
    #[serde(rename = "referredBy")]
    referred_by: Option<String>,
}

/// `{tz?, place?, local?, private?, referredBy?}`. Turning `local` on drops what the server holds of what the
/// account looked at; `referredBy` is kept only when the account has none yet.
async fn set(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<SetReq>) -> ApiResult<Json<Value>> {
    if let Some(tz) = &req.tz {
        if !tz_ok(tz) {
            return Err(ApiError::form("tz is an IANA time zone name, or empty for the device's own"));
        }
    }
    if req.place.as_deref().is_some_and(|p| !crate::consts::home_ok(p)) {
        return Err(ApiError::form("place is a country or region of ISO 3166-1 the market serves, or empty"));
    }
    let referred_by = match &req.referred_by {
        Some(a) => Some(crate::referrers::inviter(a).ok_or_else(|| ApiError::form("referredBy is a promoter's code or address"))?),
        None => None,
    };
    let r = update(&app, &auth.address, move |r| {
        // The first referrer stays: a later link does not replace it.
        if let Some(a) = referred_by {
            if r.referred_by.is_empty() {
                r.referred_by = a;
            }
        }
        if let Some(tz) = req.tz {
            r.tz = tz;
        }
        if let Some(place) = req.place {
            r.place = place;
        }
        if let Some(private) = req.private {
            r.private = private;
        }
        if let Some(local) = req.local {
            r.local = local;
            if local {
                r.hist.clear();
                r.seen.clear();
            }
        }
        Ok(())
    })
    .await?;
    Ok(Json(r.json(&auth.address)))
}

async fn clear_hist(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    let r = update(&app, &auth.address, |r| {
        r.hist.clear();
        r.seen.clear();
        Ok(())
    })
    .await?;
    Ok(Json(r.json(&auth.address)))
}

/// The account's rules, replaced by the set given; answered in canonical form.
async fn set_rules(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<Rules>) -> ApiResult<Json<Value>> {
    let rules = req.check().map_err(ApiError::form)?;
    let r = update(&app, &auth.address, move |r| {
        r.rules = Some(rules);
        Ok(())
    })
    .await?;
    Ok(Json(json!({ "rules": r.rules })))
}

async fn clear_rules(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    update(&app, &auth.address, |r| {
        r.rules = None;
        Ok(())
    })
    .await?;
    Ok(Json(json!({ "rules": null })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EventReq {
    id: String,
    w: u8,
}

/// `{id, w}`: the account looked at (1) or saved (3) this item. The category, sub-category
/// and seller are read from the catalog, not taken from the request.
async fn event(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<EventReq>) -> ApiResult<Json<Value>> {
    if req.w != 1 && req.w != 3 {
        return Err(ApiError::form("w is 1 (looked at) or 3 (saved)"));
    }
    let index = crate::ranking::index(&app);
    let item = index.item(&req.id).ok_or_else(|| ApiError::not_found("no such item in the catalog"))?.clone();
    let r = update(&app, &auth.address, move |r| {
        if r.local {
            return Err(ApiError::forbidden(
                "this account ranks on its own devices: the server keeps no record of what it looks at",
            ));
        }
        r.note(&item, f64::from(req.w), crate::db::now() * 1000);
        Ok(())
    })
    .await?;
    Ok(Json(json!({ "seen": r.seen })))
}

/// What the account saved, items and agents, and the shops it follows, and nothing of what it
/// looked at: for its AI.
async fn saved(State(app): State<Arc<App>>, Actor(auth): Actor) -> ApiResult<Json<Value>> {
    let a = app.clone();
    let r = app.store.read(move |c| load_row(&a, c, &auth.address)).await?;
    Ok(Json(json!({"fav": r.fav, "follow": r.follow, "agents": r.agents})))
}

async fn add_fav(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let index = crate::ranking::index(&app);
    let item = index.item(&id).ok_or_else(|| ApiError::not_found("no such item in the catalog"))?.clone();
    let r = update(&app, &auth.address, move |r| {
        if !r.fav.contains(&item.id) {
            if r.fav.len() >= FAV_MAX {
                return Err(ApiError::form(format!("an account saves at most {FAV_MAX} items")));
            }
            r.fav.insert(0, item.id.clone());
            r.note(&item, 3.0, crate::db::now() * 1000);
        }
        Ok(())
    })
    .await?;
    Ok(Json(json!({ "fav": r.fav })))
}

async fn add_want(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    if id.len() > 40 || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return Err(ApiError::not_found("no such request"));
    }
    let r = update(&app, &auth.address, move |r| {
        r.wants.retain(|x| *x != id);
        r.wants.insert(0, id);
        r.wants.truncate(FAV_MAX);
        Ok(())
    })
    .await?;
    Ok(Json(json!({ "wants": r.wants })))
}

async fn remove_want(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let r = update(&app, &auth.address, move |r| {
        r.wants.retain(|x| *x != id);
        Ok(())
    })
    .await?;
    Ok(Json(json!({ "wants": r.wants })))
}

async fn remove_fav(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let r = update(&app, &auth.address, move |r| {
        r.fav.retain(|x| *x != id);
        Ok(())
    })
    .await?;
    Ok(Json(json!({ "fav": r.fav })))
}

async fn add_follow(State(app): State<Arc<App>>, Actor(auth): Actor, Path(address): Path<String>) -> ApiResult<Json<Value>> {
    let a = eth::parse_address(&address).ok_or_else(|| ApiError::form("the address must be 0x and 40 hexadecimal digits"))?;
    let r = update(&app, &auth.address, move |r| {
        if !r.follow.contains(&a) {
            if r.follow.len() >= FOLLOW_MAX {
                return Err(ApiError::form(format!("an account follows at most {FOLLOW_MAX} shops")));
            }
            r.follow.insert(0, a);
        }
        Ok(())
    })
    .await?;
    Ok(Json(json!({ "follow": r.follow })))
}

async fn remove_follow(State(app): State<Arc<App>>, Actor(auth): Actor, Path(address): Path<String>) -> ApiResult<Json<Value>> {
    let a = eth::parse_address(&address).ok_or_else(|| ApiError::form("the address must be 0x and 40 hexadecimal digits"))?;
    let r = update(&app, &auth.address, move |r| {
        r.follow.retain(|x| *x != a);
        Ok(())
    })
    .await?;
    Ok(Json(json!({ "follow": r.follow })))
}

async fn add_agent(State(app): State<Arc<App>>, Actor(auth): Actor, Path(address): Path<String>) -> ApiResult<Json<Value>> {
    let a = eth::parse_address(&address).ok_or_else(|| ApiError::form("the address must be 0x and 40 hexadecimal digits"))?;
    let b = a.clone();
    if app.store.read(move |c| crate::messages::listed_agent(c, &b)).await?.is_none() {
        return Err(ApiError::not_found("no such buying agent in the directory"));
    }
    let r = update(&app, &auth.address, move |r| {
        if !r.agents.contains(&a) {
            if r.agents.len() >= AGENTS_MAX {
                return Err(ApiError::form(format!("an account saves at most {AGENTS_MAX} agents")));
            }
            r.agents.insert(0, a);
        }
        Ok(())
    })
    .await?;
    Ok(Json(json!({ "agents": r.agents })))
}

async fn remove_agent(State(app): State<Arc<App>>, Actor(auth): Actor, Path(address): Path<String>) -> ApiResult<Json<Value>> {
    let a = eth::parse_address(&address).ok_or_else(|| ApiError::form("the address must be 0x and 40 hexadecimal digits"))?;
    let r = update(&app, &auth.address, move |r| {
        r.agents.retain(|x| *x != a);
        Ok(())
    })
    .await?;
    Ok(Json(json!({ "agents": r.agents })))
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, default)]
struct MergeReq {
    hist: Vec<Event>,
    seen: Vec<String>,
    fav: Vec<String>,
    follow: Vec<String>,
    agents: Vec<String>,
    tz: String,
    place: String,
    rules: Option<Rules>,
    #[serde(rename = "referredBy")]
    referred_by: String,
}

fn label_ok(s: &str) -> bool {
    s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

/// What a device gathered before its user signed in, folded into the account: the account's
/// own entries stay first, the device's are added behind them. Entries that do not check out
/// are left behind.
async fn merge(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<MergeReq>) -> ApiResult<Json<Value>> {
    if req.hist.len() > HIST_MAX
        || req.seen.len() > SEEN_MAX
        || req.fav.len() > FAV_MAX
        || req.follow.len() > FOLLOW_MAX
        || req.agents.len() > AGENTS_MAX
        || !tz_ok(&req.tz)
        || !crate::consts::home_ok(&req.place)
    {
        return Err(ApiError::form("too many records to merge"));
    }
    // A device's rules are taken up only when the account has none of its own.
    let rules = req.rules.map(Rules::check).transpose().map_err(ApiError::form)?;
    let index = crate::ranking::index(&app);
    let known = |id: &String| id.len() <= ID_MAX && index.item(id).is_some();
    let now_ms = crate::db::now() * 1000;
    let fav: Vec<String> = req.fav.into_iter().filter(known).collect();
    let seen: Vec<String> = req.seen.into_iter().filter(known).collect();
    let follow: Vec<String> = req.follow.iter().filter_map(|a| eth::parse_address(a)).collect();
    let agents: Vec<String> = req.agents.iter().filter_map(|a| eth::parse_address(a)).collect();
    let hist: Vec<Event> = req
        .hist
        .into_iter()
        .filter_map(|e| {
            let s = eth::parse_address(&e.s)?;
            let w = if e.w == 3.0 { 3.0 } else { 1.0 };
            // A device's clock may run a little ahead of the server's: such a record counts as of now.
            (label_ok(&e.c) && label_ok(&e.b) && e.t > 0 && e.t <= now_ms + CLOCK_SKEW_MS).then_some(Event {
                c: e.c,
                b: e.b,
                s,
                t: e.t.min(now_ms),
                w,
            })
        })
        .collect();
    let r = update(&app, &auth.address, move |r| {
        for id in fav {
            if !r.fav.contains(&id) && r.fav.len() < FAV_MAX {
                r.fav.push(id);
            }
        }
        for a in follow {
            if !r.follow.contains(&a) && r.follow.len() < FOLLOW_MAX {
                r.follow.push(a);
            }
        }
        for a in agents {
            if !r.agents.contains(&a) && r.agents.len() < AGENTS_MAX {
                r.agents.push(a);
            }
        }
        if r.tz.is_empty() {
            r.tz = req.tz;
        }
        if r.place.is_empty() {
            r.place = req.place;
        }
        if r.rules.is_none() {
            r.rules = rules;
        }
        if r.referred_by.is_empty() {
            if let Some(a) = crate::referrers::inviter(&req.referred_by) {
                r.referred_by = a;
            }
        }
        if !r.local {
            for id in seen {
                if !r.seen.contains(&id) && r.seen.len() < SEEN_MAX {
                    r.seen.push(id);
                }
            }
            for e in hist {
                if !r.hist.contains(&e) {
                    r.hist.push(e);
                }
            }
            r.hist.sort_by_key(|e| e.t);
            let over = r.hist.len().saturating_sub(HIST_MAX);
            r.hist.drain(..over);
        }
        Ok(())
    })
    .await?;
    Ok(Json(r.json(&auth.address)))
}
