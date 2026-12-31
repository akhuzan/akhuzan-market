//! Sign-in with an Ethereum address (spec §5.1) and bearer sessions.

use axum::extract::{FromRequestParts, State};
use axum::http::request::Parts;
use axum::http::{header, Method};
use axum::routing::post;
use axum::{Json, Router};
use base64::Engine;
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

use crate::accounts::{self, Account};
use crate::app::App;
use crate::crypto::{hex_encode, random, sha256};
use crate::db::{self, iso};
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::eth;

/// A sign-in nonce is good for ten minutes.
pub const NONCE_TTL: i64 = 600;
/// A session lapses after 30 days without use.
pub const SESSION_TTL: i64 = 30 * 86_400;
/// Sliding expiry is written back at most this often per session.
const SLIDE_STEP: i64 = 3600;
/// Sessions kept per account; signing in again past it ends the oldest.
pub const SESSIONS_PER_ACCOUNT: i64 = 20;
/// Wrong passwords in a row before a vault locks, and for how long.
pub const VAULT_TRIES: i64 = 5;
pub const VAULT_LOCK: i64 = 900;

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/auth/challenge", post(challenge))
        .route("/auth/login", post(login))
        .route("/auth/eravon/link", post(eravon_link))
        .route("/auth/eravon", post(eravon_login))
        .route("/auth/logout", post(logout))
        .route("/auth/vault/create", post(vault_create))
        .route("/auth/vault/open", post(vault_open))
        .route("/auth/vault/reset", post(vault_reset))
        .route("/me/words", post(words_kept))
        .route("/auth/vault/link", post(vault_link).delete(vault_unlink))
        .route("/auth/vault/skip", post(vault_skip))
}

/// The text the address signs.
pub fn sign_in_message(domain: &str, origin: &str, address: &str, nonce: &str, issued_at: i64) -> String {
    format!(
        "{domain} wants you to sign in with your Ethereum account:\n{}\n\n\
         Sign in to Akhuzan Market. This signs you in only; it sends no transaction and moves no funds.\n\n\
         URI: {origin}\nVersion: 1\nChain ID: 1\nNonce: {nonce}\nIssued At: {}",
        eth::checksum(address),
        iso(issued_at)
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChallengeReq {
    address: String,
}

async fn challenge(State(app): State<Arc<App>>, JsonBody(req): JsonBody<ChallengeReq>) -> ApiResult<Json<Value>> {
    let address = eth::parse_address(&req.address).ok_or_else(|| ApiError::form("address must be 0x and 40 hexadecimal digits"))?;
    let nonce = hex_encode(&random::<16>()?);
    let now = db::now();
    let message = sign_in_message(app.cfg.domain(), &app.cfg.site_origin, &address, &nonce, now);
    let expires = now + NONCE_TTL;
    let (n, m) = (nonce.clone(), message.clone());
    app.store
        .write(move |c| {
            c.execute(
                "INSERT INTO auth_nonces (nonce, address, message, expires_at) VALUES (?,?,?,?)",
                params![n, address, m, expires],
            )?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(json!({"message": message, "nonce": nonce, "expiresAt": iso(expires)})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoginReq {
    address: String,
    nonce: String,
    signature: String,
    /// Whose link brought whoever signs in: a promoter's code, or its address (`referrers::claim`).
    invite: Option<String>,
}

async fn login(State(app): State<Arc<App>>, JsonBody(req): JsonBody<LoginReq>) -> ApiResult<Json<Value>> {
    let address = prove(&app, &req.address, &req.nonce, &req.signature).await?;
    enter(&app, address, req.invite).await
}

/// Sign in to the account of the address (`proofs::account_of`).
pub async fn enter(app: &Arc<App>, address: String, invite: Option<String>) -> ApiResult<Json<Value>> {
    let account = app
        .store
        .read(move |c| {
            crate::keys::in_use(c, &address)?;
            Ok::<_, ApiError>(crate::proofs::account_of(c, &address)?)
        })
        .await?;
    let (token, expires, account) = session(app, account, false, invite).await?;
    Ok(Json(json!({"token": token, "expiresAt": iso(expires), "account": account.private_json()})))
}

// ---------------------------------------------------------------- Eravon

/// The six lines an Eravon identity signs to sign in. The first keeps it apart from the
/// address proof (`proofs::proof_text`), the last ties it to the page it returns to.
pub fn eravon_text(site: &str, address: &str, nonce: &str, expires: i64, back: &str) -> String {
    let back = crate::proofs::back_line(back);
    format!("eravon.login/1\nsite:{site}\naddress:{address}\nnonce:{nonce}\nexpires:{expires}\n{back}")
}

pub fn eravon_login_link(back: &str, nonce: &str, expires: i64, hint: Option<&str>) -> String {
    let hint = hint.map(|a| format!("&a={a}")).unwrap_or_default();
    format!("eravon://login?n={nonce}&x={expires}&back={}{hint}", crate::proofs::b64url(back))
}

fn eravon_open(app: &App) -> ApiResult<()> {
    if app.cfg.sample || !app.cfg.eravon_login {
        return Err(ApiError::forbidden("this site does not take Eravon sign-ins yet"));
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EravonLinkReq {
    /// SHA-256 of 32 random bytes the asking browser keeps.
    challenge: String,
    /// The address this browser last signed in with, for Eravon to preselect.
    #[serde(default)]
    address: Option<String>,
    /// The language of the page Eravon returns to.
    #[serde(default)]
    lang: String,
}

async fn eravon_link(State(app): State<Arc<App>>, JsonBody(req): JsonBody<EravonLinkReq>) -> ApiResult<Json<Value>> {
    eravon_open(&app)?;
    let challenge = bytes_of("challenge", &req.challenge, 32)?;
    let hint = match req.address.as_deref() {
        None => None,
        Some(a) => Some(eth::parse_address(a).ok_or_else(|| ApiError::form("address must be 0x and 40 hexadecimal digits"))?),
    };
    let lang = crate::consts::lang_of(&req.lang).ok_or_else(|| ApiError::form(crate::notify::LANG_FORM))?;
    let page = crate::consts::page_in(lang, "signin.html");
    let nonce = hex_encode(&random::<16>()?);
    let expires = db::now() + NONCE_TTL;
    let back = format!("{}{page}?n={nonce}", app.cfg.site_origin);
    let (n, sent) = (nonce.clone(), back.clone());
    app.store
        .write(move |c| {
            c.execute(
                "INSERT INTO eravon_logins (nonce, challenge, back, expires_at) VALUES (?,?,?,?)",
                params![n, challenge, sent, expires],
            )?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(
        json!({"link": eravon_login_link(&back, &nonce, expires, hint.as_deref()), "nonce": nonce, "expiresAt": iso(expires)}),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EravonLoginReq {
    nonce: String,
    secret: String,
    address: String,
    signature: String,
    /// As in `LoginReq`.
    invite: Option<String>,
}

/// Finish an Eravon sign-in. It takes the secret of the browser that asked for the link, so a
/// link sent to somebody else signs nobody in: confirmed there, it comes back to a browser
/// that does not hold the secret, and the one that does never sees the signature.
/// Refusals are never `E_AUTH`: the page would take that for a session ending.
async fn eravon_login(State(app): State<Arc<App>>, JsonBody(req): JsonBody<EravonLoginReq>) -> ApiResult<Json<Value>> {
    let address = eravon_signer(&app, &req).await?;
    enter(&app, address, req.invite).await
}

/// The Eravon identity that answered a link this browser asked for: it signs in
/// (`eravon_login`), or is taken into the account signed in (`proofs::eravon`).
pub async fn eravon_signer(app: &App, req: &EravonLoginReq) -> ApiResult<String> {
    eravon_open(app)?;
    let address = eth::parse_address(&req.address).ok_or_else(|| ApiError::form("address must be 0x and 40 hexadecimal digits"))?;
    let sig = eth::parse_signature(req.signature.trim()).map_err(|_| ApiError::form("signature must be 65 bytes of hex with v 0, 1, 27 or 28 and low s"))?;
    let challenge = sha256(&bytes_of("secret", &req.secret, 32)?);
    let nonce = req.nonce.clone();
    // Spent by the first attempt from the right browser, whatever comes of it.
    let row: Option<(i64, String)> = app
        .store
        .write(move |c| {
            Ok::<_, ApiError>(
                c.query_row(
                    "DELETE FROM eravon_logins WHERE nonce = ? AND challenge = ? RETURNING expires_at, back",
                    params![nonce, &challenge[..]],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?,
            )
        })
        .await?;
    let Some((expires, back)) = row.filter(|(e, _)| *e > db::now()) else {
        return Err(ApiError::not_found("this sign-in is unknown to this browser or has expired; start again"));
    };
    let text = eravon_text(&crate::proofs::host(app), &address, &req.nonce, expires, &back);
    let signer = eth::recover_personal(&text, &sig).map_err(|_| ApiError::forbidden("the signature does not verify"))?;
    if signer != address {
        return Err(ApiError::forbidden("the signature is from a different address"));
    }
    Ok(address)
}

/// The address that signed the sign-in message this nonce was issued for.
async fn prove(app: &Arc<App>, address: &str, nonce: &str, signature: &str) -> ApiResult<String> {
    let address = eth::parse_address(address).ok_or_else(|| ApiError::form("address must be 0x and 40 hexadecimal digits"))?;
    let nonce = nonce.to_ascii_lowercase();
    // Shape errors are the client's to fix and do not spend the nonce.
    let sig = eth::parse_signature(signature.trim()).map_err(|_| ApiError::form("signature must be 65 bytes of hex with v 0, 1, 27 or 28 and low s"))?;
    // From here the nonce is spent by any attempt that names it with its address, right or wrong.
    let (a, n) = (address.clone(), nonce.clone());
    let row = app
        .store
        .write(move |c| {
            Ok::<_, ApiError>(
                c.query_row(
                    "DELETE FROM auth_nonces WHERE nonce = ? AND address = ? RETURNING message, expires_at",
                    params![n, a],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
                )
                .optional()?,
            )
        })
        .await?;
    let Some((message, expires)) = row else {
        return Err(ApiError::auth("unknown or already used nonce for this address"));
    };
    if expires <= db::now() {
        return Err(ApiError::auth("the sign-in message has expired; ask for a new one"));
    }
    let signer = eth::recover_personal(&message, &sig).map_err(|_| ApiError::auth("the signature does not verify"))?;
    if signer != address {
        return Err(ApiError::auth("the signature is from a different address"));
    }
    Ok(address)
}

/// Open a session for the address, making its account on first sign-in. `alone` ends the
/// account's other sessions: a password was just reset.
async fn session(app: &Arc<App>, address: String, alone: bool, invite: Option<String>) -> ApiResult<(String, i64, Account)> {
    let token = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random::<32>()?);
    let hash = sha256(token.as_bytes());
    let now = db::now();
    let expires = now + SESSION_TTL;
    let account = app
        .store
        .write(move |c| {
            let tx = c.transaction()?;
            tx.execute("INSERT OR IGNORE INTO accounts (address, created_at) VALUES (?, ?)", params![address, now])?;
            if let Some(who) = invite {
                crate::referrers::claim(&tx, &address, &who)?;
            }
            if alone {
                tx.execute("DELETE FROM sessions WHERE address = ?", [&address])?;
            }
            tx.execute(
                "INSERT INTO sessions (token_hash, address, created_at, expires_at) VALUES (?,?,?,?)",
                params![&hash[..], address, now, expires],
            )?;
            tx.execute(
                "DELETE FROM sessions WHERE address = ?1 AND token_hash != ?3 AND token_hash NOT IN
                   (SELECT token_hash FROM sessions WHERE address = ?1 AND token_hash != ?3
                    ORDER BY created_at DESC, expires_at DESC LIMIT ?2)",
                params![address, SESSIONS_PER_ACCOUNT - 1, &hash[..]],
            )?;
            let acc = accounts::load(&tx, &address)?.ok_or_else(|| anyhow::anyhow!("account row missing right after insert"))?;
            tx.commit()?;
            Ok::<_, ApiError>(acc)
        })
        .await?;
    tracing::info!(address = %account.address, "signed in");
    Ok((token, expires, account))
}

// ---------------------------------------------------------------- user name and password

/// A user name: 3 to 24 of a-z, 0-9, `_` and `-`, starting with a letter or digit.
fn username_of(s: &str) -> ApiResult<String> {
    let u = s.trim().to_ascii_lowercase();
    let ok = (3..=24).contains(&u.len())
        && u.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
        && u.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric());
    if ok {
        Ok(u)
    } else {
        Err(ApiError::form("a user name is 3 to 24 of a-z, 0-9, _ and -, starting with a letter or a digit"))
    }
}

/// `n` bytes of hex.
fn bytes_of(name: &str, s: &str, n: usize) -> ApiResult<Vec<u8>> {
    crate::crypto::hex_decode(s.trim().trim_start_matches("0x"))
        .filter(|b| b.len() == n)
        .ok_or_else(|| ApiError::form(format!("{name} must be {n} bytes of hex")))
}

/// What the browser hands over to keep: the hash of its password-derived asking key, and the
/// recovery words' entropy sealed under its other password-derived key (AES-256-GCM: a
/// 12-byte nonce, then 16 bytes of entropy and the 16-byte tag).
struct Kept {
    auth_hash: [u8; 32],
    nonce: Vec<u8>,
    sealed: Vec<u8>,
}

fn kept(auth: &str, nonce: &str, sealed: &str) -> ApiResult<Kept> {
    Ok(Kept {
        auth_hash: sha256(&bytes_of("auth", auth, 32)?),
        nonce: bytes_of("nonce", nonce, 12)?,
        sealed: bytes_of("sealed", sealed, 32)?,
    })
}

/// Keep the box for the account under the user name. One user name per account: a new box takes
/// the place of the one before. `address` is the key inside the box: the account itself, or a
/// key made for its password.
fn keep(c: &rusqlite::Connection, username: &str, address: &str, account: &str, k: &Kept, now: i64) -> ApiResult<()> {
    let owner: Option<String> = c
        .query_row(
            "SELECT CASE account WHEN '' THEN address ELSE account END FROM vaults WHERE username = ?",
            [username],
            |r| r.get(0),
        )
        .optional()?;
    if owner.is_some_and(|x| x != account) {
        return Err(ApiError::taken());
    }
    c.execute("DELETE FROM vaults WHERE address = ?1 OR account = ?1", [account])?;
    c.execute(
        "INSERT INTO vaults (username, address, account, auth_hash, nonce, sealed, created_at, updated_at) VALUES (?,?,?,?,?,?,?,?)",
        params![
            username,
            address,
            if address == account { "" } else { account },
            &k.auth_hash[..],
            k.nonce,
            k.sealed,
            now,
            now
        ],
    )?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VaultCreateReq {
    address: String,
    nonce: String,
    signature: String,
    username: String,
    auth: String,
    #[serde(rename = "boxNonce")]
    box_nonce: String,
    sealed: String,
    /// As in `LoginReq`.
    invite: Option<String>,
    /// The recovery words are still to be written down: the account's page keeps asking.
    #[serde(default)]
    later: bool,
}

/// A new account under a user name: the signature shows the browser holds the key the
/// words give, and the box is kept for it to fetch with the password from anywhere.
async fn vault_create(State(app): State<Arc<App>>, JsonBody(req): JsonBody<VaultCreateReq>) -> ApiResult<Json<Value>> {
    let username = username_of(&req.username)?;
    let k = kept(&req.auth, &req.box_nonce, &req.sealed)?;
    let address = prove(&app, &req.address, &req.nonce, &req.signature).await?;
    let (a, u, later) = (address.clone(), username.clone(), req.later);
    app.store
        .write(move |c| {
            let now = db::now();
            let tx = c.transaction()?;
            // A key made for another account's password makes no account of its own.
            if crate::proofs::account_of(&tx, &a)? != a {
                return Err(ApiError::is_account());
            }
            keep(&tx, &u, &a, &a, &k, now)?;
            tx.execute("INSERT OR IGNORE INTO accounts (address, created_at) VALUES (?, ?)", params![a, now])?;
            tx.execute("UPDATE accounts SET made = 1 WHERE address = ?", [&a])?;
            tx.execute("UPDATE vaults SET words_at = ? WHERE address = ?", params![(!later).then_some(now), a])?;
            tx.commit()?;
            Ok::<_, ApiError>(())
        })
        .await?;
    let (token, expires, account) = session(&app, address, false, req.invite).await?;
    Ok(Json(json!({"token": token, "expiresAt": iso(expires), "account": account.private_json()})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VaultOpenReq {
    username: String,
    auth: String,
}

/// Hand the sealed box to whoever shows the asking key the password gives. A wrong one
/// counts against the name; five in a row lock it for a quarter of an hour. An unknown
/// name answers as a wrong password does.
async fn vault_open(State(app): State<Arc<App>>, JsonBody(req): JsonBody<VaultOpenReq>) -> ApiResult<Json<Value>> {
    let username = username_of(&req.username).map_err(|_| ApiError::auth("wrong user name or password"))?;
    let given = sha256(&bytes_of("auth", &req.auth, 32)?);
    let out = app
        .store
        .write(move |c| {
            let now = db::now();
            let row = c
                .query_row(
                    "SELECT address, auth_hash, nonce, sealed, fails, locked_until FROM vaults WHERE username = ?",
                    [&username],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, Vec<u8>>(1)?,
                            r.get::<_, Vec<u8>>(2)?,
                            r.get::<_, Vec<u8>>(3)?,
                            r.get::<_, i64>(4)?,
                            r.get::<_, i64>(5)?,
                        ))
                    },
                )
                .optional()?;
            let Some((address, auth_hash, nonce, sealed, fails, locked_until)) = row else {
                return Ok(Err(ApiError::auth("wrong user name or password")));
            };
            if locked_until > now {
                return Ok(Err(ApiError::locked(locked_until)));
            }
            if !crate::crypto::ct_eq(&auth_hash, &given) {
                // A lock that has run out starts the count again.
                let fails = if locked_until > 0 { 1 } else { fails + 1 };
                let lock = if fails >= VAULT_TRIES { now + VAULT_LOCK } else { 0 };
                c.execute(
                    "UPDATE vaults SET fails = ?, locked_until = ? WHERE username = ?",
                    params![if lock > 0 { 0 } else { fails }, lock, username],
                )?;
                return Ok(Err(if lock > 0 {
                    ApiError::locked(lock)
                } else {
                    ApiError::auth("wrong user name or password")
                }));
            }
            c.execute("UPDATE vaults SET fails = 0, locked_until = 0 WHERE username = ?", [&username])?;
            Ok::<_, ApiError>(Ok(json!({"address": address, "boxNonce": hex_encode(&nonce), "sealed": hex_encode(&sealed)})))
        })
        .await??;
    Ok(Json(out))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VaultResetReq {
    address: String,
    nonce: String,
    signature: String,
    auth: String,
    #[serde(rename = "boxNonce")]
    box_nonce: String,
    sealed: String,
}

/// A new password for the account whose key signs: the holder of the recovery words (or of
/// the open vault) replaces the box and the asking key. Other sessions end.
async fn vault_reset(State(app): State<Arc<App>>, JsonBody(req): JsonBody<VaultResetReq>) -> ApiResult<Json<Value>> {
    let k = kept(&req.auth, &req.box_nonce, &req.sealed)?;
    let address = prove(&app, &req.address, &req.nonce, &req.signature).await?;
    let a = address.clone();
    let (username, account) = app
        .store
        .write(move |c| {
            let u: Option<(String, String)> = c
                .query_row(
                    "UPDATE vaults SET words_at = COALESCE(words_at, created_at), auth_hash = ?, nonce = ?, sealed = ?, fails = 0, locked_until = 0, updated_at = ? WHERE address = ?
                     RETURNING username, CASE account WHEN '' THEN address ELSE account END",
                    params![&k.auth_hash[..], k.nonce, k.sealed, db::now(), a],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            Ok::<_, ApiError>(u)
        })
        .await?
        .ok_or_else(|| ApiError::not_found("no user name is kept for this address"))?;
    let (token, expires, account) = session(&app, account, true, None).await?;
    Ok(Json(
        json!({"token": token, "expiresAt": iso(expires), "account": account.private_json(), "username": username}),
    ))
}

/// The account wrote its recovery words down, and the page checked two of them.
async fn words_kept(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    let a = auth.address.clone();
    let account = app
        .store
        .write(move |c| {
            c.execute(
                "UPDATE vaults SET words_at = COALESCE(words_at, ?) WHERE address = ? AND account = ''",
                params![db::now(), a],
            )?;
            Ok::<_, ApiError>(accounts::load(c, &a)?)
        })
        .await?;
    Ok(Json(account.ok_or_else(|| ApiError::not_found("no such account"))?.private_json()))
}

/// A user name and password for the signed-in account, as a second way in: the browser makes a
/// key for this alone, shows by its signature that it holds it, and leaves it here in the same
/// box. The account signs in with Eravon or a wallet, so whoever forgets either sets both anew
/// from there, with no need of the old ones; the account's other sessions then end.
async fn vault_link(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<VaultCreateReq>) -> ApiResult<Json<Value>> {
    let username = username_of(&req.username)?;
    let k = kept(&req.auth, &req.box_nonce, &req.sealed)?;
    let address = prove(&app, &req.address, &req.nonce, &req.signature).await?;
    let account = app
        .store
        .write(move |c| {
            let tx = c.transaction()?;
            let me = accounts::load(&tx, &auth.address)?.ok_or_else(|| ApiError::not_found("no such account"))?;
            // An account of this site's own key with no other address on it has its recovery words for this.
            if me.made && me.proven.is_empty() {
                return Err(ApiError::forbidden("this account resets its password with its recovery words"));
            }
            if crate::proofs::known(&tx, &address)? {
                return Err(ApiError::is_account());
            }
            keep(&tx, &username, &address, &auth.address, &k, db::now())?;
            if me.username.is_some() {
                end_others(&tx, &auth)?;
            }
            let acc = accounts::load(&tx, &auth.address)?.ok_or_else(|| ApiError::not_found("no such account"))?;
            tx.commit()?;
            Ok::<_, ApiError>(acc)
        })
        .await?;
    tracing::info!("a password was set");
    Ok(Json(account.private_json()))
}

fn end_others(c: &rusqlite::Connection, auth: &Auth) -> rusqlite::Result<()> {
    c.execute(
        "DELETE FROM sessions WHERE address = ? AND token_hash != ?",
        params![auth.address, &auth.token_hash[..]],
    )?;
    Ok(())
}

/// Take the user name and password off an account that has another way in.
async fn vault_unlink(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    let account = app
        .store
        .write(move |c| {
            let tx = c.transaction()?;
            let me = accounts::load(&tx, &auth.address)?.ok_or_else(|| ApiError::not_found("no such account"))?;
            if me.made {
                return Err(ApiError::forbidden("the password is what this account signs in with"));
            }
            if tx.execute("DELETE FROM vaults WHERE account = ?", [&auth.address])? == 1 {
                end_others(&tx, &auth)?;
            }
            tx.execute("UPDATE accounts SET no_password = 1 WHERE address = ?", [&auth.address])?;
            let acc = accounts::load(&tx, &auth.address)?.ok_or_else(|| ApiError::not_found("no such account"))?;
            tx.commit()?;
            Ok::<_, ApiError>(acc)
        })
        .await?;
    Ok(Json(account.private_json()))
}

/// The holder was asked for a user name and password and passed: do not ask again.
async fn vault_skip(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    app.store
        .write(move |c| {
            c.execute("UPDATE accounts SET no_password = 1 WHERE address = ?", [&auth.address])?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(json!({"ok": true})))
}

async fn logout(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    app.store
        .write(move |c| {
            c.execute("DELETE FROM sessions WHERE token_hash = ?", [&auth.token_hash[..]])?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(json!({"ok": true})))
}

/// A signed-in request. Taking `Auth` as a handler argument requires a valid bearer
/// token; each use pushes the session's expiry 30 days out.
pub struct Auth {
    /// The account's lowercase address.
    pub address: String,
    pub token_hash: [u8; 32],
}

impl Auth {
    pub fn address_bytes(&self) -> ApiResult<[u8; 20]> {
        eth::address_bytes(&self.address).ok_or_else(|| ApiError::from(anyhow::anyhow!("session address {} is malformed", self.address)))
    }
}

impl FromRequestParts<Arc<App>> for Auth {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &Arc<App>) -> ApiResult<Auth> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .ok_or_else(|| ApiError::auth("sign in first"))?;
        let token_hash = sha256(token.as_bytes());
        let now = db::now();
        let row = app
            .store
            .read(move |c| {
                Ok::<_, ApiError>(
                    c.query_row("SELECT address, expires_at FROM sessions WHERE token_hash = ?", [&token_hash[..]], |r| {
                        Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
                    })
                    .optional()?,
                )
            })
            .await?;
        let Some((address, expires)) = row.filter(|(_, e)| *e > now) else {
            // A program holding a token that is still good has the wrong key for this door, not an old one.
            let agent = app.store.read(move |c| Ok::<_, ApiError>(crate::tokens::live(c, &token_hash, now)?)).await?;
            return Err(ApiError::auth(if agent {
                "an agent token cannot do this; it is for the signed-in account alone"
            } else {
                "the session has ended; sign in again"
            }));
        };
        if expires < now + SESSION_TTL - SLIDE_STEP {
            app.store
                .write(move |c| {
                    c.execute(
                        "UPDATE sessions SET expires_at = ? WHERE token_hash = ?",
                        params![now + SESSION_TTL, &token_hash[..]],
                    )?;
                    Ok::<_, ApiError>(())
                })
                .await?;
        }
        Ok(Auth { address, token_hash })
    }
}

/// A request by the account itself or by a program holding one of its agent tokens
/// (`tokens`, spec §5.7). A handler takes `Actor` to say an agent may do this; one that takes
/// `Auth` is for the signed-in account alone.
pub struct Actor(pub Auth);

impl FromRequestParts<Arc<App>> for Actor {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &Arc<App>) -> ApiResult<Actor> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(str::trim)
            .filter(|t| t.starts_with(crate::tokens::PREFIX))
            .map(str::to_string);
        let Some(token) = token else {
            return Ok(Actor(Auth::from_request_parts(parts, app).await?));
        };
        let now = db::now();
        let found = app.store.write(move |c| Ok::<_, ApiError>(crate::tokens::account_of(c, &token, now)?)).await?;
        let held = found.ok_or_else(|| ApiError::auth("this agent token is not valid: it was revoked or has expired"))?;
        let reads = parts.method == Method::GET || READ_BY_POST.contains(&parts.uri.path().trim_start_matches("/api"));
        if held.app == Some(false) && !reads {
            return Err(ApiError::forbidden(
                "this connection only reads: the account chose so when it connected the app. To let it act, connect it again and choose that",
            ));
        }
        parts.extensions.insert(Lets(held.app));
        Ok(Actor(Auth {
            address: held.account,
            token_hash: held.hash,
        }))
    }
}

/// Requests that are sent as a POST and change nothing.
const READ_BY_POST: [&str; 1] = ["/me/public-terms"];

/// What `Actor` found out about the token of a request, for `Keeper`.
#[derive(Clone, Copy)]
struct Lets(Option<bool>);

/// The account itself, or an AI app it connected and let act (`connect`): for what the consent
/// page names beyond an ordinary agent token, the shop's profile and its terms. A token made by
/// hand is refused, as it was before there were connections.
pub struct Keeper(pub Auth);

impl FromRequestParts<Arc<App>> for Keeper {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &Arc<App>) -> ApiResult<Keeper> {
        let Actor(auth) = Actor::from_request_parts(parts, app).await?;
        match parts.extensions.get::<Lets>() {
            Some(Lets(None)) => Err(ApiError::auth("an agent token cannot do this; it is for the signed-in account alone")),
            _ => Ok(Keeper(auth)),
        }
    }
}

/// A request that may come from anyone: the account (or its agent) when it carries a bearer
/// token, a visitor when it carries none. A token that is not valid is still refused.
pub struct Visitor(pub Option<Auth>);

impl FromRequestParts<Arc<App>> for Visitor {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &Arc<App>) -> ApiResult<Visitor> {
        if parts.headers.contains_key(header::AUTHORIZATION) {
            return Ok(Visitor(Some(Actor::from_request_parts(parts, app).await?.0)));
        }
        Ok(Visitor(None))
    }
}

/// The account behind a session, for handlers that answer with it.
pub async fn account_of(app: &Arc<App>, auth: &Auth) -> ApiResult<Account> {
    let a = auth.address.clone();
    app.store
        .read(move |c| accounts::load(c, &a)?.ok_or_else(|| ApiError::auth("the account no longer exists")))
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_shape() {
        let m = sign_in_message(
            "market.example",
            "https://market.example",
            "0x5aaeb6053f3e94c9b9a09f33669435e7ef1beaed",
            "00112233445566778899aabbccddeeff",
            1_797_465_600,
        );
        assert_eq!(
            m,
            "market.example wants you to sign in with your Ethereum account:\n\
             0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed\n\n\
             Sign in to Akhuzan Market. This signs you in only; it sends no transaction and moves no funds.\n\n\
             URI: https://market.example\nVersion: 1\nChain ID: 1\nNonce: 00112233445566778899aabbccddeeff\n\
             Issued At: 2026-12-17T00:00:00Z"
        );
    }

    /// The values both sides are held to: Eravon signs these bytes with the key 0x11…11.
    #[test]
    fn the_text_and_link_eravon_reads() {
        let (address, nonce) = ("0x19e7e376e7c213b7e7e7e46cc70a5dd086daff2a", "0123456789abcdef0123456789abcdef");
        let text = eravon_text("shop.example", address, nonce, 1_800_000_000, "https://shop.example/signin?r=1");
        assert_eq!(text.len(), 211);
        let sig = "0xf1960ade8e89ac555c19c2c86fa0edf989dcce44b5545c38cdbf00addc4451fe764abc451ac8e20f5701e7708e2cf62deed42e19931ba9c4fe02fc09057d4d031c";
        assert_eq!(eth::recover_personal(&text, &eth::parse_signature(sig).unwrap()).unwrap(), address);
        let link = "eravon://login?n=0123456789abcdef0123456789abcdef&x=1800000000&back=aHR0cHM6Ly9zaG9wLmV4YW1wbGUvc2lnbmluP3I9MQ";
        assert_eq!(eravon_login_link("https://shop.example/signin?r=1", nonce, 1_800_000_000, None), link);
        assert_eq!(
            eravon_login_link("https://shop.example/signin?r=1", nonce, 1_800_000_000, Some(address)),
            format!("{link}&a={address}")
        );
    }
}
