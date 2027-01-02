//! Accounts and their profiles (spec §5.2).

use axum::extract::{Path, State};
use axum::routing::{get, put};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

use crate::app::App;
use crate::auth::{account_of, Actor, Auth, Keeper};
use crate::db::iso;
use crate::error::{ApiError, ApiResult, ImageBody, JsonBody};
use crate::{eth, images};

pub const NICKNAME_MAX: usize = 24;
pub const BIO_MAX: usize = 120;
pub const CITY_MAX: usize = 24;
/// Seller keys one account may name as its own.
pub const SELLERS_MAX: i64 = 20;
/// Buyer keys one account may name for notifications of their orders.
pub const BUYERS_MAX: i64 = 20;

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/me", get(me).put(update_me).delete(delete_me))
        .route("/me/avatar", put(set_avatar).delete(delete_avatar))
        .route("/me/buyer-avatar", put(set_buyer_avatar).delete(delete_buyer_avatar))
        .route("/me/sellers/{key}", put(add_seller).delete(remove_seller))
        .route("/me/buyers/{key}", put(add_buyer).delete(remove_buyer))
        .route("/accounts/{address}", get(public))
}

pub struct Account {
    pub address: String,
    pub nickname: String,
    pub bio: String,
    pub city: String,
    /// File name of the avatar in the image directory.
    pub avatar: Option<String>,
    pub created_at: i64,
    /// The seller keys the account names as its own, sorted.
    pub sellers: Vec<String>,
    /// The buyer keys it named to be notified of their orders, sorted; private.
    pub buyers: Vec<String>,
    /// Of its own addresses, those it wants no word of.
    pub muted: Vec<String>,
    /// The Eravon addresses it proved its own, sorted; private.
    pub proven: Vec<String>,
    /// The name the account goes by as a buyer: shown to the shops it writes to, never public.
    pub buyer_nickname: String,
    /// The picture it goes by as a buyer: shown with that name, never public.
    pub buyer_avatar: Option<String>,
    /// Its declaration as a buying agent with the review of it, or null (spec §5.4).
    pub agent: Value,
    /// The user name it can sign in under (spec §5.1).
    pub username: Option<String>,
    /// Whether that name's password opens the account's own key, and so its recovery words.
    pub words: bool,
    /// Whether the account's address is a key this site's page made.
    pub made: bool,
    /// Whether the page should still offer to set a user name and password.
    pub ask_password: bool,
    /// The terms its shop puts into what it publishes, or null (spec §5.8).
    pub terms: Value,
    /// Its sets of listing terms (`templates`).
    pub templates: Value,
    /// What it is being set up as: `sell`, `agent`, or empty when nothing is under way.
    pub opening: String,
    /// Whether the recovery words of a password account were written down and checked.
    pub words_kept: bool,
}

impl Account {
    pub fn avatar_url(&self) -> Option<String> {
        self.avatar.as_deref().map(App::img_url)
    }
    /// What the owner sees.
    pub fn private_json(&self) -> Value {
        json!({
            "address": self.address, "nickname": self.nickname, "bio": self.bio, "city": self.city,
            "avatar": self.avatar_url(), "createdAt": iso(self.created_at), "sellers": self.sellers, "buyers": self.buyers, "proven": self.proven, "muted": self.muted,
            "buyerNickname": self.buyer_nickname, "buyerAvatar": self.buyer_avatar.as_deref().map(App::img_url),
            "agent": self.agent, "username": self.username, "words": self.words, "made": self.made, "askPassword": self.ask_password, "terms": self.terms, "templates": self.templates,
            "opening": self.opening, "wordsKept": self.words_kept,
        })
    }
    /// What anyone sees.
    pub fn public_json(&self) -> Value {
        json!({"address": self.address, "nickname": self.nickname, "bio": self.bio, "city": self.city, "avatar": self.avatar_url()})
    }
}

pub fn load(c: &Connection, address: &str) -> rusqlite::Result<Option<Account>> {
    let sellers = sellers_of(c, address)?;
    let buyers = buyers_of(c, address)?;
    let muted = crate::notify::muted(c, address)?;
    let proven = crate::proofs::proven_of(c, address)?;
    let agent = crate::agents::private_json(c, address)?;
    let terms = crate::shop::terms_json(c, address)?;
    let templates = crate::templates::json_of(c, address)?;
    let vault: Option<(String, bool, bool)> = c
        .query_row(
            "SELECT username, account = '', words_at IS NOT NULL FROM vaults WHERE address = ?1 AND account = '' OR account = ?1",
            [address],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    c.query_row(
        "SELECT address, nickname, bio, city, avatar, created_at, buyer_nickname, buyer_avatar, made, no_password, opening FROM accounts WHERE address = ?",
        [address],
        |r| {
            let (made, passed): (bool, bool) = (r.get(8)?, r.get(9)?);
            Ok(Account {
                address: r.get(0)?,
                nickname: r.get(1)?,
                bio: r.get(2)?,
                city: r.get(3)?,
                avatar: r.get(4)?,
                created_at: r.get(5)?,
                sellers: sellers.clone(),
                buyers: buyers.clone(),
                muted: muted.clone(),
                proven: proven.clone(),
                buyer_nickname: r.get(6)?,
                buyer_avatar: r.get(7)?,
                agent: agent.clone(),
                username: vault.as_ref().map(|v| v.0.clone()),
                words: vault.as_ref().is_some_and(|v| v.1),
                made,
                ask_password: vault.is_none() && !made && !passed,
                terms: terms.clone(),
                templates: templates.clone(),
                opening: r.get(10)?,
                words_kept: vault.as_ref().is_none_or(|v| !v.1 || v.2),
            })
        },
    )
    .optional()
}

pub fn buyers_of(c: &Connection, account: &str) -> rusqlite::Result<Vec<String>> {
    c.prepare("SELECT buyer FROM account_buyers WHERE account = ? ORDER BY buyer")?
        .query_map([account], |r| r.get(0))?
        .collect()
}

/// The accounts told of a buyer key's orders, each from when: those that named the key, and
/// those it is known to belong to. Of the latter only the last day is news: nobody asked. One
/// switched off and on again is named from then on, and what went by meanwhile is not told late.
pub fn told_of(c: &Connection, buyer: &str, now: i64) -> rusqlite::Result<Vec<(String, i64)>> {
    c.prepare(
        "SELECT account, MIN(since) FROM (
           SELECT account, created_at AS since FROM account_buyers WHERE buyer = ?1
           UNION ALL SELECT p.account, MAX(p.at, ?2) FROM proven_addresses p WHERE p.address = ?1
             AND NOT EXISTS (SELECT 1 FROM account_buyers b WHERE b.account = p.account AND b.buyer = ?1)
           UNION ALL SELECT a.address, MAX(a.created_at, ?2) FROM accounts a WHERE a.address = ?1 AND a.made = 0
             AND NOT EXISTS (SELECT 1 FROM account_buyers b WHERE b.account = a.address AND b.buyer = ?1)
         ) t WHERE NOT EXISTS (SELECT 1 FROM notes_off n WHERE n.account = t.account AND n.kind = ?1)
         GROUP BY account ORDER BY account",
    )?
    .query_map(params![buyer, now - 86_400], |r| Ok((r.get(0)?, r.get(1)?)))?
    .collect()
}

pub fn sellers_of(c: &Connection, account: &str) -> rusqlite::Result<Vec<String>> {
    c.prepare("SELECT seller FROM account_sellers WHERE account = ? ORDER BY seller")?
        .query_map([account], |r| r.get(0))?
        .collect()
}

/// Whether the account names the seller key as its own. Anyone may name any key: this is half
/// of what makes the two a shop, and opens nothing by itself. Use it beside a posting of that
/// key that names the account; to let an account act for a key, ask `speaks_for`.
pub fn bound(c: &Connection, account: &str, seller: &str) -> rusqlite::Result<bool> {
    c.query_row("SELECT 1 FROM account_sellers WHERE account = ? AND seller = ?", [account, seller], |_| Ok(()))
        .optional()
        .map(|x| x.is_some())
}

/// Whether the account may act as the shop of this seller key: it names the key, and the key
/// names it back on chain (`named`, from `Snapshot::named_by`), or is the very key it signed in
/// with.
pub fn speaks_for(c: &Connection, named: Option<&str>, account: &str, seller: &str) -> rusqlite::Result<bool> {
    Ok((account == seller || named == Some(account)) && bound(c, account, seller)?)
}

/// Whether the account names the seller key, or did before it was unlinked.
pub fn once_bound(c: &Connection, account: &str, seller: &str) -> rusqlite::Result<bool> {
    c.query_row("SELECT 1 FROM account_keys WHERE account = ? AND seller = ?", [account, seller], |_| Ok(()))
        .optional()
        .map(|x| x.is_some())
}

/// Keys the account has unlinked that a posting of theirs names it on: the shop's orders under
/// them are still its to open and deliver.
pub fn left_keys(c: &Connection, state: &crate::derive::Snapshot, account: &str) -> rusqlite::Result<Vec<String>> {
    let keys: Vec<String> = c
        .prepare(
            "SELECT seller FROM account_keys WHERE account = ?1
             EXCEPT SELECT seller FROM account_sellers WHERE account = ?1 ORDER BY 1",
        )?
        .query_map([account], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let named = |k: &String| k == account || state.postings.iter().any(|v| v.seller == *k && v.account.as_deref() == Some(account));
    Ok(keys.into_iter().filter(named).collect())
}

/// Characters that reorder or hide the text around them when shown: bidirectional
/// embeddings, overrides and isolates, and invisible separators. Shown beside an address or
/// a price they can make one string read as another.
pub fn deceptive(c: char) -> bool {
    matches!(
        c,
        '\u{061C}' | '\u{180E}' | '\u{200B}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}'
    )
}

/// Profile text: control and deceptive characters removed, surrounding white space trimmed.
pub fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() && !deceptive(*c)).collect::<String>().trim().to_string()
}

fn field(name: &str, v: Option<String>, max: usize) -> ApiResult<Option<String>> {
    let Some(v) = v else { return Ok(None) };
    let v = clean(&v);
    if v.chars().count() > max {
        return Err(ApiError::form(format!("{name} is longer than {max} characters")));
    }
    Ok(Some(v))
}

async fn me(State(app): State<Arc<App>>, Actor(auth): Actor) -> ApiResult<Json<Value>> {
    let mut v = account_of(&app, &auth).await?.private_json();
    // The judge's own menu leads to the judge's page; nobody else is told there is one.
    if app.cfg.judge.as_deref() == Some(auth.address.as_str()) {
        v["judge"] = json!(true);
    }
    Ok(Json(v))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[serde(rename_all = "camelCase")]
struct ProfileReq {
    nickname: Option<String>,
    bio: Option<String>,
    city: Option<String>,
    buyer_nickname: Option<String>,
    opening: Option<String>,
}

async fn update_me(State(app): State<Arc<App>>, Keeper(auth): Keeper, JsonBody(req): JsonBody<ProfileReq>) -> ApiResult<Json<Value>> {
    let nickname = field("nickname", req.nickname, NICKNAME_MAX)?;
    let bio = field("bio", req.bio, BIO_MAX)?;
    let city = field("city", req.city, CITY_MAX)?;
    let buyer = field("buyerNickname", req.buyer_nickname, NICKNAME_MAX)?;
    if req.opening.as_deref().is_some_and(|o| !["", "sell", "agent"].contains(&o)) {
        return Err(ApiError::form("opening is sell, agent or empty"));
    }
    let (address, opening) = (auth.address.clone(), req.opening);
    app.store
        .write(move |c| {
            c.execute(
                "UPDATE accounts SET nickname = COALESCE(?, nickname), bio = COALESCE(?, bio), city = COALESCE(?, city),
                   buyer_nickname = COALESCE(?, buyer_nickname), opening = COALESCE(?, opening) WHERE address = ?",
                params![nickname, bio, city, buyer, opening, address],
            )?;
            Ok::<_, ApiError>(())
        })
        .await?;
    // A shop's profile is published in profiles.json.
    app.market.changed();
    Ok(Json(account_of(&app, &auth).await?.private_json()))
}

async fn set_avatar(State(app): State<Arc<App>>, Keeper(auth): Keeper, body: ImageBody) -> ApiResult<Json<Value>> {
    let avatar = images::encode_avatar(&app, body).await?;
    replace_avatar(&app, &auth.address, Face::Shop, Some(avatar)).await?;
    app.market.changed();
    Ok(Json(account_of(&app, &auth).await?.private_json()))
}

async fn delete_avatar(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    replace_avatar(&app, &auth.address, Face::Shop, None).await?;
    app.market.changed();
    Ok(Json(account_of(&app, &auth).await?.private_json()))
}

/// The buyer's picture is no part of any public file: nothing to publish again.
async fn set_buyer_avatar(State(app): State<Arc<App>>, auth: Auth, body: ImageBody) -> ApiResult<Json<Value>> {
    let avatar = images::encode_avatar(&app, body).await?;
    replace_avatar(&app, &auth.address, Face::Buyer, Some(avatar)).await?;
    Ok(Json(account_of(&app, &auth).await?.private_json()))
}

async fn delete_buyer_avatar(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    replace_avatar(&app, &auth.address, Face::Buyer, None).await?;
    Ok(Json(account_of(&app, &auth).await?.private_json()))
}

/// Which of an account's two pictures: the shop's (public) or the buyer's (shown to the
/// shops it writes to).
#[derive(Clone, Copy)]
enum Face {
    Shop,
    Buyer,
}

impl Face {
    fn column(self) -> &'static str {
        match self {
            Face::Shop => "avatar",
            Face::Buyer => "buyer_avatar",
        }
    }
}

async fn add_seller(State(app): State<Arc<App>>, auth: Auth, Path(key): Path<String>) -> ApiResult<Json<Value>> {
    let seller = eth::parse_address(&key).ok_or_else(|| ApiError::form("the seller key must be 0x and 40 hexadecimal digits"))?;
    let address = auth.address.clone();
    app.store
        .write(move |c| {
            crate::keys::in_use(c, &seller)?;
            let n: i64 = c.query_row("SELECT COUNT(*) FROM account_sellers WHERE account = ?", [&address], |r| r.get(0))?;
            if n >= SELLERS_MAX && !bound(c, &address, &seller)? {
                return Err(ApiError::form(format!("an account names at most {SELLERS_MAX} seller keys")));
            }
            c.execute(
                "INSERT OR IGNORE INTO account_sellers (account, seller, created_at) VALUES (?,?,?)",
                params![address, seller, crate::db::now()],
            )?;
            Ok::<_, ApiError>(())
        })
        .await?;
    app.market.changed();
    Ok(Json(account_of(&app, &auth).await?.private_json()))
}

/// Name a buyer key to be told of its orders (spec §5.6). No proof is asked: the orders of a
/// key are public on chain, and naming one tells this account no more than the chain does.
async fn add_buyer(State(app): State<Arc<App>>, Actor(auth): Actor, Path(key): Path<String>) -> ApiResult<Json<Value>> {
    let buyer = eth::parse_address(&key).ok_or_else(|| ApiError::form("the buyer key must be 0x and 40 hexadecimal digits"))?;
    let address = auth.address.clone();
    app.store
        .write(move |c| {
            let was_off = crate::notify::muted(c, &address)?.contains(&buyer);
            crate::notify::mute(c, &address, &buyer, false)?;
            // Its own is told of by itself, and from now where it was switched off.
            if crate::proofs::holds(c, &address, &buyer)? {
                if was_off {
                    c.execute(
                        "INSERT OR REPLACE INTO account_buyers (account, buyer, created_at) VALUES (?,?,?)",
                        params![address, buyer, crate::db::now()],
                    )?;
                }
                return Ok(());
            }
            let n: i64 = c.query_row("SELECT COUNT(*) FROM account_buyers WHERE account = ?", [&address], |r| r.get(0))?;
            let have = c
                .query_row("SELECT 1 FROM account_buyers WHERE account = ? AND buyer = ?", [&address, &buyer], |_| Ok(()))
                .optional()?
                .is_some();
            if n >= BUYERS_MAX && !have {
                return Err(ApiError::form(format!("an account names at most {BUYERS_MAX} buyer keys")));
            }
            c.execute(
                "INSERT OR IGNORE INTO account_buyers (account, buyer, created_at) VALUES (?,?,?)",
                params![address, buyer, crate::db::now()],
            )?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(account_of(&app, &auth).await?.private_json()))
}

async fn remove_buyer(State(app): State<Arc<App>>, Actor(auth): Actor, Path(key): Path<String>) -> ApiResult<Json<Value>> {
    let buyer = eth::parse_address(&key).ok_or_else(|| ApiError::form("the buyer key must be 0x and 40 hexadecimal digits"))?;
    let address = auth.address.clone();
    // What is under way: nothing about it goes out any more.
    let (live, snap) = (app.market.live(), app.market.snapshot());
    let theirs: Vec<(u64, String)> = live
        .as_ref()
        .map(|l| &l.snap)
        .or(snap.as_deref())
        .map(|s| {
            let all = s.orders.iter().chain(s.unopened.iter().map(|(o, _)| o));
            all.filter(|o| o.buyer == buyer).map(|o| (o.chain, o.instance.clone())).collect()
        })
        .unwrap_or_default();
    app.store
        .write(move |c| {
            let tx = c.transaction()?;
            tx.execute("DELETE FROM account_buyers WHERE account = ? AND buyer = ?", params![address, buyer])?;
            if crate::proofs::holds(&tx, &address, &buyer)? {
                crate::notify::mute(&tx, &address, &buyer, true)?;
            }
            for (chain, order) in &theirs {
                crate::notify::unsay(&tx, &address, *chain, order)?;
            }
            tx.commit()?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(account_of(&app, &auth).await?.private_json()))
}

async fn remove_seller(State(app): State<Arc<App>>, auth: Auth, Path(key): Path<String>) -> ApiResult<Json<Value>> {
    let seller = eth::parse_address(&key).ok_or_else(|| ApiError::form("the seller key must be 0x and 40 hexadecimal digits"))?;
    let address = auth.address.clone();
    if seller == address {
        return Err(ApiError::forbidden(
            "this seller address is the one the account signs in with. To stop using it, change the key in Eravon; the key that takes over then signs for the shop (POST /api/me/sellers/<address>/replace)",
        ));
    }
    app.store
        .write(move |c| {
            c.execute("DELETE FROM account_sellers WHERE account = ? AND seller = ?", params![address, seller])?;
            Ok::<_, ApiError>(())
        })
        .await?;
    app.market.changed();
    Ok(Json(account_of(&app, &auth).await?.private_json()))
}

/// Point the account at a new avatar (or none) and remove the old file when no account
/// uses it any more. Avatar files are written and removed under the writer lock, so a
/// file two accounts share cannot be removed while the other is being pointed at it.
async fn replace_avatar(app: &Arc<App>, address: &str, face: Face, avatar: Option<images::Avatar>) -> ApiResult<()> {
    let address = address.to_string();
    let dir = app.cfg.img_dir();
    app.store
        .write(move |c| {
            let new = match &avatar {
                Some(a) => {
                    images::write_atomic(&dir.join(&a.name), &a.webp)?;
                    Some(a.name.clone())
                }
                None => None,
            };
            let tx = c.transaction()?;
            let col = face.column();
            let old: Option<Option<String>> = tx
                .query_row(&format!("SELECT {col} FROM accounts WHERE address = ?"), [&address], |r| r.get(0))
                .optional()?;
            let Some(old) = old else {
                return Err(ApiError::auth("the account no longer exists"));
            };
            tx.execute(&format!("UPDATE accounts SET {col} = ? WHERE address = ?"), params![new, address])?;
            tx.commit()?;
            if let Some(o) = old.filter(|o| Some(o) != new.as_ref()) {
                remove_unused_avatar(c, &dir, &o)?;
            }
            Ok(())
        })
        .await
}

/// Remove an avatar file that no account points at. Call on the writer connection.
fn remove_unused_avatar(c: &Connection, dir: &std::path::Path, name: &str) -> ApiResult<()> {
    let users: i64 = c.query_row("SELECT COUNT(*) FROM accounts WHERE avatar = ?1 OR buyer_avatar = ?1", [name], |r| r.get(0))?;
    if users == 0 {
        let path = dir.join(name);
        if let Err(e) = std::fs::remove_file(&path) {
            tracing::warn!("removing unused avatar {}: {e}", path.display());
        }
    }
    Ok(())
}

/// Delete the account: profile, avatar and every session go now. Messages already sent stay
/// with the other side, shown under the bare address.
async fn delete_me(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    let address = auth.address;
    let dir = app.cfg.img_dir();
    app.store
        .write(move |c| {
            let tx = c.transaction()?;
            let (avatar, buyer_avatar): (Option<String>, Option<String>) = tx
                .query_row("SELECT avatar, buyer_avatar FROM accounts WHERE address = ?", [&address], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .optional()?
                .unwrap_or_default();
            tx.execute("DELETE FROM accounts WHERE address = ?", [&address])?;
            tx.execute("DELETE FROM sessions WHERE address = ?", [&address])?;
            tx.execute("DELETE FROM account_sellers WHERE account = ?", [&address])?;
            tx.execute("DELETE FROM account_keys WHERE account = ?", [&address])?;
            tx.execute("DELETE FROM account_buyers WHERE account = ?", [&address])?;
            tx.execute("DELETE FROM agents WHERE account = ?", [&address])?;
            tx.execute("DELETE FROM agent_terms WHERE account = ?", [&address])?;
            tx.execute("DELETE FROM shop_terms WHERE account = ?", [&address])?;
            crate::shots::forget(&tx, &address)?;
            tx.execute("DELETE FROM vaults WHERE address = ?1 OR account = ?1", [&address])?;
            crate::notify::forget(&tx, &address)?;
            crate::tokens::forget(&tx, &address)?;
            crate::connect::forget(&tx, &address)?;
            crate::proofs::forget(&tx, &address)?;
            crate::keys::forget(&tx, &address)?;
            crate::templates::forget(&tx, &address)?;
            crate::records::forget(&tx, &address)?;
            crate::wants::forget(&tx, &address)?;
            crate::referrers::forget(&tx, &address)?;
            tx.commit()?;
            for a in [avatar, buyer_avatar].into_iter().flatten() {
                remove_unused_avatar(c, &dir, &a)?;
            }
            Ok::<_, ApiError>(())
        })
        .await?;
    tracing::info!("account deleted");
    app.market.changed();
    Ok(Json(json!({"ok": true})))
}

async fn public(State(app): State<Arc<App>>, Path(address): Path<String>) -> ApiResult<Json<Value>> {
    let address = eth::parse_address(&address).ok_or_else(|| ApiError::form("address must be 0x and 40 hexadecimal digits"))?;
    let acc = app.store.read(move |c| Ok::<_, ApiError>(load(c, &address)?)).await?;
    acc.map(|a| Json(a.public_json()))
        .ok_or_else(|| ApiError::not_found("no account at this address"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleaning() {
        assert_eq!(clean("  a\u{0}b\nc\t "), "abc");
        assert_eq!(clean("\u{7f}圣山\u{1b}"), "圣山");
        assert_eq!(clean("abc\u{202E}fdp.exe\u{2066}\u{200B}"), "abcfdp.exe");
        assert_eq!(clean("👨\u{200D}👩"), "👨\u{200D}👩", "joiners in emoji stay");
        assert_eq!(field("x", Some("一二三".into()), 3).unwrap().as_deref(), Some("一二三"));
        assert!(field("x", Some("一二三四".into()), 3).is_err());
        assert_eq!(field("x", None, 3).unwrap(), None);
    }
}
