//! A seller key that was changed in Eravon (spec §三). The chain's succession book says which key
//! acts for the old one now; that key signs once more for the account, and the shop goes on under
//! it: the old key signs nobody in, sells nothing more, and stays in the shop's record with the
//! key that followed it.

use anyhow::{anyhow, Result};
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::sync::Arc;

use crate::app::App;
use crate::auth::{Actor, Auth};
use crate::consts;
use crate::db::{self, iso};
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::eth;

/// Galeed's succession book, at one address on every chain; Eravon's own contracts ask it.
pub const BOOK: &str = "0x3db7c505dd25361f1a66f6c5bd96b48df27f668c";

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/me/keys", get(list)).route("/me/sellers/{key}/replace", post(replace))
}

/// The key an old one was changed for, once that has been confirmed here.
pub fn followed_by(c: &Connection, old: &str) -> rusqlite::Result<Option<String>> {
    c.query_row("SELECT new FROM key_lineage WHERE old = ?", [old], |r| r.get(0)).optional()
}

/// Refuses a key that was changed: it no longer opens or adds to anything.
pub fn in_use(c: &Connection, key: &str) -> ApiResult<()> {
    match followed_by(c, key)? {
        Some(new) => Err(ApiError::replaced(&new)),
        None => Ok(()),
    }
}

/// The account's changed keys, oldest first.
pub fn lineage(c: &Connection, account: &str) -> rusqlite::Result<Vec<(String, String, i64)>> {
    c.prepare("SELECT old, new, at FROM key_lineage WHERE account = ? ORDER BY at, old")?
        .query_map([account], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect()
}

pub fn lineage_json(l: &[(String, String, i64)]) -> Value {
    l.iter().map(|(from, to, at)| json!({"from": from, "to": to, "at": iso(*at)})).collect()
}

/// The shop goes on under the new key, which has just signed for the account.
pub fn hand_over(c: &Connection, account: &str, old: &str, new: &str, now: i64) -> ApiResult<()> {
    in_use(c, old)?;
    c.execute(
        "INSERT INTO key_lineage (old, new, account, at) VALUES (?,?,?,?)",
        params![old, new, account, now],
    )?;
    c.execute("DELETE FROM account_sellers WHERE account = ? AND seller = ?", params![account, old])?;
    c.execute(
        "INSERT OR IGNORE INTO account_sellers (account, seller, created_at) VALUES (?,?,?)",
        params![account, new, now],
    )?;
    c.execute("DELETE FROM proven_addresses WHERE account = ? AND address = ?", params![account, old])?;
    Ok(())
}

pub fn forget(c: &Connection, account: &str) -> rusqlite::Result<()> {
    c.execute("DELETE FROM key_lineage WHERE account = ?", [account])?;
    Ok(())
}

/// Who acts for the key on one chain, by its succession book; the key itself when nobody took over.
async fn current(app: &App, chain: u64, key: &str) -> Result<String> {
    let net = app.market.nets.get(&chain).ok_or_else(|| anyhow!("chain {chain} is not read"))?;
    let data = format!("{}{:0>64}", consts::selector("current(address)"), key.trim_start_matches("0x"));
    let out = net.rpc.eth_call(BOOK, &data).await?;
    let word = out
        .strip_prefix("0x")
        .filter(|w| w.len() == 64)
        .ok_or_else(|| anyhow!("current() answered malformed"))?;
    eth::parse_address(&format!("0x{}", &word[24..])).ok_or_else(|| anyhow!("current() answered no address"))
}

/// What the chains say of a key.
#[derive(Default)]
struct Standing {
    /// The key that took over, where one did.
    to: Option<String>,
    /// Chains where it still sells here and nobody took over yet.
    waiting: Vec<u64>,
    /// Not every chain answered, or they name different keys.
    unclear: bool,
}

async fn standing(app: &Arc<App>, key: &str) -> Standing {
    let selling: BTreeSet<u64> = app
        .market
        .snapshot()
        .map(|s| s.postings.iter().filter(|p| p.seller == key && p.on_sale).map(|p| p.chain).collect())
        .unwrap_or_default();
    let mut asked = tokio::task::JoinSet::new();
    for c in &app.cfg.chains {
        let (app, id, key) = (app.clone(), c.id, key.to_string());
        asked.spawn(async move { (id, current(&app, id, &key).await) });
    }
    let (mut found, mut waiting, mut unclear) = (BTreeSet::new(), Vec::new(), false);
    while let Some(Ok((chain, said))) = asked.join_next().await {
        match said {
            Ok(k) if k == key => waiting.extend(selling.contains(&chain).then_some(chain)),
            Ok(k) => {
                found.insert(k);
            }
            Err(e) => {
                tracing::warn!(chain, "reading the succession book: {e:#}");
                unclear = true;
            }
        }
    }
    unclear |= found.len() > 1;
    let to = found.pop_first();
    waiting.sort_unstable();
    Standing { to, waiting, unclear }
}

/// The account's seller keys with what the chains say of each, and the ones changed before.
async fn list(State(app): State<Arc<App>>, Actor(auth): Actor) -> ApiResult<Json<Value>> {
    let me = auth.address.clone();
    let (keys, before) = app
        .store
        .read(move |c| Ok::<_, ApiError>((crate::accounts::sellers_of(c, &me)?, lineage(c, &me)?)))
        .await?;
    let mut out = Vec::new();
    for k in keys {
        let s = if app.cfg.sample { Standing::default() } else { standing(&app, &k).await };
        out.push(json!({"address": k, "changedTo": s.to, "waiting": s.waiting, "unclear": s.unclear}));
    }
    Ok(Json(json!({"keys": out, "lineage": lineage_json(&before)})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplaceReq {
    /// The language of the page the signature comes back to.
    #[serde(default)]
    lang: String,
}

/// A link for the key that took over to sign: answered at `/api/proofs`, it hands the shop over.
async fn replace(State(app): State<Arc<App>>, auth: Auth, Path(key): Path<String>, JsonBody(req): JsonBody<ReplaceReq>) -> ApiResult<Json<Value>> {
    let old = eth::parse_address(&key).ok_or_else(|| ApiError::form("the seller key must be 0x and 40 hexadecimal digits"))?;
    let (me, k) = (auth.address.clone(), old.clone());
    app.store
        .read(move |c| {
            in_use(c, &k)?;
            if !crate::accounts::bound(c, &me, &k)? {
                return Err(ApiError::not_found("the account has no such seller address"));
            }
            // A key that is an account of its own is that account's to hand over.
            if k != me && crate::proofs::known(c, &k)? && !crate::proofs::holds(c, &me, &k)? {
                return Err(ApiError::is_account());
            }
            Ok(())
        })
        .await?;
    let s = standing(&app, &old).await;
    let Some(new) = s.to.filter(|_| !s.unclear) else {
        return Err(if s.unclear {
            ApiError::unavailable("the chains could not be read, or do not agree yet; try again later")
        } else {
            ApiError::forbidden("no chain shows a change of this key yet: change it in Eravon first, then come back")
        });
    };
    if !s.waiting.is_empty() {
        let names: Vec<&str> = s.waiting.iter().filter_map(|id| app.cfg.chain(*id)).map(|c| c.name.as_str()).collect();
        return Err(ApiError::forbidden(format!(
            "the key still sells on {} and has not been changed there: finish the change in Eravon on every network first",
            names.join(", ")
        )));
    }
    crate::proofs::ask(&app, &auth.address, &new, &req.lang, Some(old), db::now()).await.map(Json)
}
