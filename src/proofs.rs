//! Eravon addresses an account has proven to be its own (spec §七): the site hands out an
//! `eravon://prove?…` link, Eravon signs seven fixed lines with the address's key and sends the
//! signature back to `proven.html`, which posts it here. Reviews are written on the strength
//! of it, and an Eravon identity that signs in (`auth`) lands in the account its address was
//! proven for. A proven address opens the account, so only the account itself may add or remove
//! one: an agent token may not.
//!
//! The account is the one that asked for the link, and only a browser signed in to it may hand
//! the signature in. A link names the account of whoever made it, so anyone can send a buyer
//! one that names their own: confirmed in Eravon, it comes back to the buyer's browser, where
//! that account is not signed in, and proves nothing.
//!
//! Two more roads lead to the same place. A browser wallet signs a message that names both the
//! address and the account (`wallet`). An Eravon identity chosen in Eravon answers a sign-in
//! link of the browser that is signed in to the account (`eravon`).

use axum::extract::{Path, State};
use axum::routing::{delete, post};
use axum::{Json, Router};
use base64::Engine;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

use crate::app::App;
use crate::auth::Auth;
use crate::crypto::{hex_encode, random, sha256};
use crate::db::{self, iso};
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::eth;

/// How long a link can be answered. Eravon refuses one that runs for more than an hour.
pub const PROOF_TTL: i64 = 1800;
/// Addresses one account may hold.
pub const PROVEN_MAX: i64 = 20;
/// Links one account may have open at a time.
const OPEN_MAX: i64 = 20;
/// Stands in `proof_requests.back` for a request a browser wallet answers: it returns to no page.
const WALLET: &str = "wallet";

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/proofs", post(answer))
        .route("/proofs/link", post(link))
        .route("/proofs/wallet", post(wallet))
        .route("/proofs/eravon", post(eravon))
        .route("/proofs/{address}", delete(remove))
}

/// The seven lines Eravon signs. It takes the site from the host of the return address; the
/// last line is the hash of the whole of it (`back_line`).
pub fn proof_text(site: &str, account: &str, address: &str, nonce: &str, expires: i64, back: &str) -> String {
    let back = back_line(back);
    format!("eravon.address/1\nsite:{site}\naccount:{account}\naddress:{address}\nnonce:{nonce}\nexpires:{expires}\n{back}")
}

/// Binds a signature to the page it returns to. Without it, whoever asked for a link could
/// point it at another page of this host and read the signature wherever that page leaks its
/// address. The site puts in the address it sent, never one that comes back.
pub fn back_line(back: &str) -> String {
    format!("back:{}", hex_encode(&sha256(back.as_bytes())))
}

pub fn proof_link(back: &str, account: &str, address: &str, nonce: &str, expires: i64) -> String {
    let back = b64url(back);
    format!("eravon://prove?a={address}&u={account}&n={nonce}&x={expires}&back={back}")
}

/// What a browser wallet shows and signs. It opens unlike a sign-in message, so neither
/// passes for the other.
pub fn wallet_text(domain: &str, origin: &str, account: &str, address: &str, nonce: &str, expires: i64) -> String {
    format!(
        "{domain} asks you to confirm that this address is yours:\n{}\n\n\
         It is linked to the Akhuzan Market account {} and can sign in to it. This sends no transaction and moves no funds.\n\n\
         URI: {origin}\nNonce: {nonce}\nExpires: {}",
        eth::checksum(address),
        eth::checksum(account),
        iso(expires)
    )
}

pub fn b64url(s: &str) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(s)
}

/// The account an address signs in to: its own where it has one, else the one whose password
/// opens it (`auth::vault_link`), else the one it was proven for, else a new one of its own. An
/// address belongs to one of these only, so they do not compete.
pub fn account_of(c: &Connection, address: &str) -> rusqlite::Result<String> {
    if is_account(c, address)? {
        return Ok(address.to_string());
    }
    if let Some(account) = password_of(c, address)? {
        return Ok(account);
    }
    let held = c
        .query_row("SELECT account FROM proven_addresses WHERE address = ?", [address], |r| r.get(0))
        .optional()?;
    Ok(held.unwrap_or_else(|| address.to_string()))
}

/// The account a key made for its password alone signs in to.
fn password_of(c: &Connection, address: &str) -> rusqlite::Result<Option<String>> {
    c.query_row("SELECT account FROM vaults WHERE address = ? AND account <> ''", [address], |r| r.get(0))
        .optional()
}

/// Whether the address already has a place: an account of its own, a password's key, or proven.
pub fn known(c: &Connection, address: &str) -> rusqlite::Result<bool> {
    Ok(is_account(c, address)?
        || password_of(c, address)?.is_some()
        || c.query_row("SELECT EXISTS (SELECT 1 FROM proven_addresses WHERE address = ?)", [address], |r| r.get(0))?)
}

fn is_account(c: &Connection, address: &str) -> rusqlite::Result<bool> {
    c.query_row("SELECT EXISTS (SELECT 1 FROM accounts WHERE address = ?)", [address], |r| r.get(0))
}

/// The host of the site's own origin, without its port.
pub fn host(app: &App) -> String {
    let d = app.cfg.domain();
    match d.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => h,
        _ => d,
    }
    .to_ascii_lowercase()
}

fn open(app: &App) -> ApiResult<()> {
    if app.cfg.sample || !app.cfg.buyer_proofs {
        return Err(ApiError::forbidden("this site does not take address proofs yet"));
    }
    Ok(())
}

pub fn proven_of(c: &Connection, account: &str) -> rusqlite::Result<Vec<String>> {
    c.prepare("SELECT address FROM proven_addresses WHERE account = ? ORDER BY address")?
        .query_map([account], |r| r.get(0))?
        .collect()
}

/// Whether the address is known to be the account holder's: the one the account signs in with,
/// unless its key is one this site's page made (a user-name account), or one proven for it.
pub fn holds(c: &Connection, account: &str, address: &str) -> rusqlite::Result<bool> {
    if address == account {
        return c.query_row("SELECT NOT EXISTS (SELECT 1 FROM accounts WHERE address = ? AND made = 1)", [account], |r| {
            r.get(0)
        });
    }
    c.query_row(
        "SELECT EXISTS (SELECT 1 FROM proven_addresses WHERE address = ? AND account = ?)",
        [address, account],
        |r| r.get(0),
    )
}

/// Whether the account may take the address: it is no account of its own, and there is room.
pub fn admits(c: &Connection, account: &str, address: &str) -> ApiResult<()> {
    crate::keys::in_use(c, address)?;
    if address != account && is_account(c, address)? || password_of(c, address)?.is_some() {
        return Err(ApiError::is_account());
    }
    let held: i64 = c.query_row(
        "SELECT COUNT(*) FROM proven_addresses WHERE account = ? AND address <> ?",
        [account, address],
        |r| r.get(0),
    )?;
    if held >= PROVEN_MAX {
        return Err(ApiError::form(format!("an account holds at most {PROVEN_MAX} proven addresses")));
    }
    Ok(())
}

/// An address belongs to one account: the one it was proven for last.
fn take(c: &Connection, account: &str, address: &str, at: i64) -> ApiResult<()> {
    admits(c, account, address)?;
    c.execute(
        "INSERT INTO proven_addresses (address, account, at) VALUES (?1,?2,?3)
         ON CONFLICT (address) DO UPDATE SET account = ?2, at = ?3",
        params![address, account, at],
    )?;
    Ok(())
}

/// Write down a request to be answered. The oldest open ones give way, so that a page opened
/// again never runs out.
async fn request(app: &App, account: String, address: String, nonce: String, expires: i64, back: String, replaces: Option<String>) -> ApiResult<()> {
    app.store
        .write(move |c| {
            let tx = c.transaction()?;
            admits(&tx, &account, &address)?;
            tx.execute(
                "DELETE FROM proof_requests WHERE account = ?1 AND nonce NOT IN
                   (SELECT nonce FROM proof_requests WHERE account = ?1 ORDER BY expires_at DESC LIMIT ?2)",
                params![account, OPEN_MAX - 1],
            )?;
            tx.execute(
                "INSERT INTO proof_requests (nonce, account, address, expires_at, back, done, replaces) VALUES (?,?,?,?,?,0,?)",
                params![nonce, account, address, expires, back, replaces],
            )?;
            tx.commit()?;
            Ok::<_, ApiError>(())
        })
        .await
}

pub fn forget(c: &Connection, account: &str) -> rusqlite::Result<()> {
    c.execute("DELETE FROM proven_addresses WHERE account = ?", [account])?;
    c.execute("DELETE FROM proof_requests WHERE account = ?", [account])?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LinkReq {
    address: String,
    /// The language of the page the signature comes back to.
    #[serde(default)]
    lang: String,
}

async fn link(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<LinkReq>) -> ApiResult<Json<Value>> {
    let address = eth::parse_address(&req.address).ok_or_else(|| ApiError::form("address must be 0x and 40 hexadecimal digits"))?;
    ask(&app, &auth.address, &address, &req.lang, None, db::now()).await.map(Json)
}

/// A link for Eravon to sign with the key of `address`. With `replaces`, the answer also hands
/// the shop over from that older key (`keys`).
pub async fn ask(app: &App, account: &str, address: &str, lang: &str, replaces: Option<String>, now: i64) -> ApiResult<Value> {
    open(app)?;
    let lang = crate::consts::lang_of(lang).ok_or_else(|| ApiError::form(crate::notify::LANG_FORM))?;
    let page = crate::consts::page_in(lang, "proven.html");
    let nonce = hex_encode(&random::<16>()?);
    let expires = now + PROOF_TTL;
    // The account is there for the page to say whom to sign in as; nothing here reads it back.
    let back = format!("{}{page}?n={nonce}&u={account}", app.cfg.site_origin);
    request(app, account.into(), address.into(), nonce.clone(), expires, back.clone(), replaces).await?;
    Ok(json!({"link": proof_link(&back, account, address, &nonce, expires), "nonce": nonce, "address": address, "expiresAt": iso(expires)}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WalletReq {
    address: String,
}

/// The message a browser wallet signs to prove its address; answered like a link.
async fn wallet(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<WalletReq>) -> ApiResult<Json<Value>> {
    let address = eth::parse_address(&req.address).ok_or_else(|| ApiError::form("address must be 0x and 40 hexadecimal digits"))?;
    let nonce = hex_encode(&random::<16>()?);
    let expires = db::now() + PROOF_TTL;
    let message = wallet_text(app.cfg.domain(), &app.cfg.site_origin, &auth.address, &address, &nonce, expires);
    request(&app, auth.address, address.clone(), nonce.clone(), expires, WALLET.into(), None).await?;
    Ok(Json(json!({"message": message, "nonce": nonce, "address": address, "expiresAt": iso(expires)})))
}

/// Take in the Eravon identity that answered a sign-in link of this browser. The link names no
/// address, so the person picks one in Eravon; the browser proves with its secret that it asked.
async fn eravon(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<crate::auth::EravonLoginReq>) -> ApiResult<Json<Value>> {
    let address = crate::auth::eravon_signer(&app, &req).await?;
    link_to(&app, &auth.address, &address).await?;
    Ok(Json(json!({"account": auth.address, "address": address})))
}

/// Take an address that has just signed into the account.
pub async fn link_to(app: &App, account: &str, address: &str) -> ApiResult<()> {
    let (account, a) = (account.to_string(), address.to_string());
    app.store
        .write(move |c| {
            let tx = c.transaction()?;
            if !holds(&tx, &account, &a)? {
                take(&tx, &account, &a, db::now())?;
            }
            tx.commit()?;
            Ok::<_, ApiError>(())
        })
        .await?;
    tracing::info!("an address was proven");
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnswerReq {
    nonce: String,
    signature: String,
}

/// Take a signature back, from the account that asked for the link and no other.
/// The return page can be loaded again: an answered link answers the same until it is swept.
/// Refusals of the proof are never `E_AUTH`: the page would take that for its session ending.
async fn answer(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<AnswerReq>) -> ApiResult<Json<Value>> {
    let sig = eth::parse_signature(req.signature.trim()).map_err(|_| ApiError::form("signature must be 65 bytes of hex with v 0, 1, 27 or 28 and low s"))?;
    let nonce = req.nonce.clone();
    type Row = (String, String, i64, bool, String, Option<String>);
    let row: Option<Row> = app
        .store
        .read(move |c| {
            Ok::<_, ApiError>(
                c.query_row(
                    "SELECT account, address, expires_at, done, back, replaces FROM proof_requests WHERE nonce = ?",
                    [nonce],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
                )
                .optional()?,
            )
        })
        .await?;
    let Some((account, address, expires, done, back, replaces)) = row else {
        return Err(ApiError::not_found("this link is unknown or has expired; ask for a new one"));
    };
    if account != auth.address {
        return Err(ApiError::forbidden("this link was made for another account; sign in to that one"));
    }
    let text = if back == WALLET {
        wallet_text(app.cfg.domain(), &app.cfg.site_origin, &account, &address, &req.nonce, expires)
    } else {
        open(&app)?;
        proof_text(&host(&app), &account, &address, &req.nonce, expires, &back)
    };
    let signer = eth::recover_personal(&text, &sig).map_err(|_| ApiError::forbidden("the signature does not verify"))?;
    if signer != address {
        return Err(ApiError::forbidden("the signature is from a different address"));
    }
    if !done {
        let now = db::now();
        if expires <= now {
            return Err(ApiError::not_found("this link is unknown or has expired; ask for a new one"));
        }
        let (n, acc, addr, old) = (req.nonce.clone(), account.clone(), address.clone(), replaces.clone());
        app.store
            .write(move |c| {
                let tx = c.transaction()?;
                // Spent once; the account may have been deleted since.
                if tx.execute("UPDATE proof_requests SET done = 1 WHERE nonce = ? AND done = 0", [&n])? == 1 {
                    take(&tx, &acc, &addr, now)?;
                    if let Some(old) = &old {
                        crate::keys::hand_over(&tx, &acc, old, &addr, now)?;
                        // Any other session may have been opened with the old key.
                        tx.execute("DELETE FROM sessions WHERE address = ? AND token_hash != ?", params![acc, &auth.token_hash[..]])?;
                    }
                }
                tx.commit()?;
                Ok::<_, ApiError>(())
            })
            .await?;
        tracing::info!("an address was proven");
        if replaces.is_some() {
            app.market.changed();
        }
    }
    Ok(Json(json!({"account": account, "address": address, "replaced": replaces})))
}

/// Take an address off the account: it no longer opens it, and the account's other sessions
/// end, since any of them may have been opened with it.
async fn remove(State(app): State<Arc<App>>, auth: Auth, Path(address): Path<String>) -> ApiResult<Json<Value>> {
    let address = eth::parse_address(&address).ok_or_else(|| ApiError::form("address must be 0x and 40 hexadecimal digits"))?;
    let account = app
        .store
        .write(move |c| {
            let tx = c.transaction()?;
            if tx.execute("DELETE FROM proven_addresses WHERE address = ? AND account = ?", [&address, &auth.address])? == 1 {
                crate::notify::mute(&tx, &auth.address, &address, false)?;
                tx.execute(
                    "DELETE FROM sessions WHERE address = ? AND token_hash != ?",
                    params![auth.address, &auth.token_hash[..]],
                )?;
            }
            let acc = crate::accounts::load(&tx, &auth.address)?.ok_or_else(|| ApiError::not_found("no such account"))?;
            tx.commit()?;
            Ok::<_, ApiError>(acc)
        })
        .await?;
    Ok(Json(account.private_json()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No wording of one kind of signature passes for another.
    #[test]
    fn what_a_wallet_signs() {
        let (account, address) = ("0x00000000000000000000000000000000000000ab", "0x19e7e376e7c213b7e7e7e46cc70a5dd086daff2a");
        let text = wallet_text("shop.example", "https://shop.example", account, address, "00ff", 1_800_000_000);
        assert!(
            text.starts_with("shop.example asks you to confirm that this address is yours:\n0x19E7"),
            "{text}"
        );
        assert!(
            text.contains(&eth::checksum(account)) && text.ends_with("\nNonce: 00ff\nExpires: 2027-01-15T08:00:00Z"),
            "{text}"
        );
        assert!(!text.contains("wants you to sign in") && !text.contains("eravon."));
    }

    /// The values both sides are held to: Eravon signs these bytes with the key 0x11…11.
    #[test]
    fn the_text_and_link_eravon_reads() {
        let (account, address) = ("0x00000000000000000000000000000000000000ab", "0x19e7e376e7c213b7e7e7e46cc70a5dd086daff2a");
        let nonce = "0123456789abcdef0123456789abcdef";
        let text = proof_text("shop.example", account, address, nonce, 1_800_000_000, "https://shop.example/proof?r=1");
        assert_eq!(text.len(), 264);
        let sig = "0x670862c7cd96db4f84344474c95b9e48728a865de3443fd3c37be2cff686b80a5dd2e0b1a70cd2959a23bbfc41df2e44a727d9ede54b007421e8774d3d448f151c";
        assert_eq!(eth::recover_personal(&text, &eth::parse_signature(sig).unwrap()).unwrap(), address);
        assert_eq!(
            proof_link("https://shop.example/proof?r=1", account, address, nonce, 1_800_000_000),
            format!("eravon://prove?a={address}&u={account}&n={nonce}&x=1800000000&back=aHR0cHM6Ly9zaG9wLmV4YW1wbGUvcHJvb2Y_cj0x")
        );
    }
}
