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

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/proofs", post(answer))
        .route("/proofs/link", post(link))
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

pub fn b64url(s: &str) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(s)
}

/// The account an address signs in to: its own where it has one, else the one it was proven
/// for, else a new one of its own. An address that is an account is never proven for another,
/// so the first two do not compete.
pub fn account_of(c: &Connection, address: &str) -> rusqlite::Result<String> {
    if is_account(c, address)? {
        return Ok(address.to_string());
    }
    let held = c
        .query_row("SELECT account FROM proven_addresses WHERE address = ?", [address], |r| r.get(0))
        .optional()?;
    Ok(held.unwrap_or_else(|| address.to_string()))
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

pub fn forget(c: &Connection, account: &str) -> rusqlite::Result<()> {
    c.execute("DELETE FROM proven_addresses WHERE account = ?", [account])?;
    c.execute("DELETE FROM proof_requests WHERE account = ?", [account])?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LinkReq {
    address: String,
    /// `en`: the signature comes back to the English page.
    #[serde(default)]
    lang: String,
}

async fn link(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<LinkReq>) -> ApiResult<Json<Value>> {
    open(&app)?;
    let address = eth::parse_address(&req.address).ok_or_else(|| ApiError::form("address must be 0x and 40 hexadecimal digits"))?;
    let page = match req.lang.as_str() {
        "" | "zh" => "proven.html",
        "en" => "en/proven.html",
        _ => return Err(ApiError::form("lang is zh or en")),
    };
    let nonce = hex_encode(&random::<16>()?);
    let expires = db::now() + PROOF_TTL;
    // The account is there for the page to say whom to sign in as; nothing here reads it back.
    let back = format!("{}/{page}?n={nonce}&u={}", app.cfg.site_origin, auth.address);
    let (n, acc, addr, sent) = (nonce.clone(), auth.address.clone(), address.clone(), back.clone());
    app.store
        .write(move |c| {
            let tx = c.transaction()?;
            if addr != acc && is_account(&tx, &addr)? {
                return Err(ApiError::is_account());
            }
            let held: i64 = tx.query_row(
                "SELECT COUNT(*) FROM proven_addresses WHERE account = ? AND address <> ?",
                params![acc, addr],
                |r| r.get(0),
            )?;
            if held >= PROVEN_MAX {
                return Err(ApiError::form(format!("an account holds at most {PROVEN_MAX} proven addresses")));
            }
            // The oldest open links give way, so that a page opened again never runs out.
            tx.execute(
                "DELETE FROM proof_requests WHERE account = ?1 AND nonce NOT IN
                   (SELECT nonce FROM proof_requests WHERE account = ?1 ORDER BY expires_at DESC LIMIT ?2)",
                params![acc, OPEN_MAX - 1],
            )?;
            tx.execute(
                "INSERT INTO proof_requests (nonce, account, address, expires_at, back, done) VALUES (?,?,?,?,?,0)",
                params![n, acc, addr, expires, sent],
            )?;
            tx.commit()?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(
        json!({"link": proof_link(&back, &auth.address, &address, &nonce, expires), "address": address, "expiresAt": iso(expires)}),
    ))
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
    open(&app)?;
    let sig = eth::parse_signature(req.signature.trim()).map_err(|_| ApiError::form("signature must be 65 bytes of hex with v 0, 1, 27 or 28 and low s"))?;
    let nonce = req.nonce.clone();
    let row: Option<(String, String, i64, bool, String)> = app
        .store
        .read(move |c| {
            Ok::<_, ApiError>(
                c.query_row(
                    "SELECT account, address, expires_at, done, back FROM proof_requests WHERE nonce = ?",
                    [nonce],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
                )
                .optional()?,
            )
        })
        .await?;
    let Some((account, address, expires, done, back)) = row else {
        return Err(ApiError::not_found("this link is unknown or has expired; ask for a new one"));
    };
    if account != auth.address {
        return Err(ApiError::forbidden("this link was made for another account; sign in to that one"));
    }
    let text = proof_text(&host(&app), &account, &address, &req.nonce, expires, &back);
    let signer = eth::recover_personal(&text, &sig).map_err(|_| ApiError::forbidden("the signature does not verify"))?;
    if signer != address {
        return Err(ApiError::forbidden("the signature is from a different address"));
    }
    if !done {
        let now = db::now();
        if expires <= now {
            return Err(ApiError::not_found("this link is unknown or has expired; ask for a new one"));
        }
        let (n, acc, addr) = (req.nonce.clone(), account.clone(), address.clone());
        app.store
            .write(move |c| {
                let tx = c.transaction()?;
                // Spent once; the account may have been deleted since.
                if tx.execute("UPDATE proof_requests SET done = 1 WHERE nonce = ? AND done = 0", [&n])? == 1 {
                    if addr != acc && is_account(&tx, &addr)? {
                        return Err(ApiError::is_account());
                    }
                    let held: i64 = tx.query_row(
                        "SELECT COUNT(*) FROM proven_addresses WHERE account = ? AND address <> ?",
                        params![acc, addr],
                        |r| r.get(0),
                    )?;
                    if held >= PROVEN_MAX {
                        return Err(ApiError::form(format!("an account holds at most {PROVEN_MAX} proven addresses")));
                    }
                    // An address belongs to one account: the one it was proven for last.
                    tx.execute(
                        "INSERT INTO proven_addresses (address, account, at) VALUES (?1,?2,?3)
                         ON CONFLICT (address) DO UPDATE SET account = ?2, at = ?3",
                        params![addr, acc, now],
                    )?;
                }
                tx.commit()?;
                Ok::<_, ApiError>(())
            })
            .await?;
        tracing::info!("an address was proven");
    }
    Ok(Json(json!({"account": account, "address": address})))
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
