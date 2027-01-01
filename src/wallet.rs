//! A wallet app on the visitor's own phone (spec §5.1). A phone's browser has no wallet in it and
//! a wallet's browser is another browser, so signing in or linking an address goes through both:
//! the page the visitor is on opens an errand here and keeps its secret, the wallet app opens
//! `/w/<id>`, the address signs there, and the page with the secret is signed in.
//!
//! An errand opened by one person and signed by another would sign the first in as the second.
//! A signature from the network the errand was opened on is taken as the same person's. From any
//! other it waits for six digits, shown where it was signed and typed in where it was opened: one
//! phone often has two addresses (IPv6 in one app, a relay or a proxy in another), and a link
//! sent to somebody signs nobody in unless they also hand those digits over.
//!
//! Errands live in memory for ten minutes; the visitor's address goes with them.

use axum::extract::{Path, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

use crate::app::App;
use crate::auth::Auth;
use crate::crypto::{ct_eq, hex_encode, random};
use crate::db::{self, iso};
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::eth;
use crate::ratelimit::ClientIp;

const TTL: i64 = 600;
const MAX: usize = 10_000;
/// How often the digits may be tried.
const TRIES: u8 = 5;

/// Where an errand was opened, and so where the wallet's page offers to go back to: a browser of
/// the phone's, Grok Bot (whose sign-in window it was), or another app. `/web/wallet.js` has the links.
const FROM: [&str; 13] = [
    "",
    "app",
    "grok",
    "ios-safari",
    "ios-chrome",
    "ios-firefox",
    "ios-edge",
    "chrome",
    "samsung",
    "firefox",
    "edge",
    "opera",
    "brave",
];

struct Errand {
    secret: String,
    ip: IpAddr,
    expires: i64,
    lang: &'static str,
    from: &'static str,
    /// The account an address is to be linked to; None: signing in.
    account: Option<String>,
    /// The address that was given a text to sign, and the text.
    asked: Option<(String, String)>,
    signed: Option<String>,
    /// The digits the page with the secret has to bring, when the signature came from elsewhere.
    code: Option<String>,
    tries: u8,
}

#[derive(Default)]
pub struct Errands(Mutex<HashMap<String, Errand>>);

impl Errands {
    fn with<T>(&self, id: &str, f: impl FnOnce(&mut Errand) -> ApiResult<T>) -> ApiResult<T> {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let e = m.get_mut(id).filter(|e| e.expires > db::now()).ok_or_else(gone)?;
        f(e)
    }

    fn add(&self, id: String, e: Errand) -> ApiResult<()> {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if m.len() >= MAX {
            let now = db::now();
            m.retain(|_, e| e.expires > now);
            if m.len() >= MAX {
                return Err(ApiError::rate("too many sign-ins are open; try again shortly"));
            }
        }
        m.insert(id, e);
        Ok(())
    }

    pub fn sweep(&self) {
        let now = db::now();
        self.0.lock().unwrap_or_else(|e| e.into_inner()).retain(|_, e| e.expires > now);
    }
}

fn gone() -> ApiError {
    ApiError::not_found("this sign-in is unknown or has expired; start again")
}

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/auth/wallet", post(open))
        .route("/proofs/phone", post(open_link))
        .route("/auth/wallet/{id}/ask", post(ask))
        .route("/auth/wallet/{id}/sign", post(sign))
        .route("/auth/wallet/{id}/take", post(take))
}

/// The address a wallet app is given: short and without a query, since each wallet carries the
/// page's address inside a link of its own.
pub fn page() -> axum::routing::MethodRouter<Arc<App>> {
    get(|State(app): State<Arc<App>>, Path(id): Path<String>| async move {
        let (lang, link, from) = app
            .errands
            .with(&id, |e| Ok((e.lang, e.account.is_some(), e.from)))
            .unwrap_or(("zh", false, ""));
        let id: String = id.chars().filter(|c| c.is_ascii_hexdigit()).take(32).collect();
        let to = format!("/wallet.html?h={id}&l={lang}{}&f={from}", if link { "&b=1" } else { "" });
        let mut r: Response = StatusCode::FOUND.into_response();
        if let Ok(v) = HeaderValue::from_str(&to) {
            r.headers_mut().insert(header::LOCATION, v);
        }
        r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        r
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpenReq {
    #[serde(default)]
    lang: String,
    /// One of `FROM`; anything else is as if left out.
    #[serde(default)]
    from: String,
}

/// `POST /api/auth/wallet`: an errand for signing in.
async fn open(State(app): State<Arc<App>>, Extension(ClientIp(ip)): Extension<ClientIp>, JsonBody(req): JsonBody<OpenReq>) -> ApiResult<Json<Value>> {
    begin(&app, ip, &req, None)
}

/// `POST /api/proofs/phone`: one for linking an address to the account signed in.
async fn open_link(
    State(app): State<Arc<App>>,
    auth: Auth,
    Extension(ClientIp(ip)): Extension<ClientIp>,
    JsonBody(req): JsonBody<OpenReq>,
) -> ApiResult<Json<Value>> {
    begin(&app, ip, &req, Some(auth.address))
}

fn begin(app: &App, ip: IpAddr, req: &OpenReq, account: Option<String>) -> ApiResult<Json<Value>> {
    let from = FROM.into_iter().find(|f| *f == req.from).unwrap_or_default();
    let lang = crate::consts::lang_of(&req.lang).ok_or_else(|| ApiError::form(crate::notify::LANG_FORM))?;
    let (id, secret, expires) = (hex_encode(&random::<16>()?), hex_encode(&random::<32>()?), db::now() + TTL);
    let errand = Errand {
        secret: secret.clone(),
        ip,
        expires,
        lang,
        from,
        account,
        asked: None,
        signed: None,
        code: None,
        tries: 0,
    };
    app.errands.add(id.clone(), errand)?;
    let url = format!("{}/w/{id}", app.cfg.site_origin);
    Ok(Json(json!({"id": id, "secret": secret, "url": url, "expiresAt": iso(expires)})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AskReq {
    address: String,
}

/// `POST /api/auth/wallet/<id>/ask`: the text for this address to sign.
async fn ask(State(app): State<Arc<App>>, Path(id): Path<String>, JsonBody(req): JsonBody<AskReq>) -> ApiResult<Json<Value>> {
    let address = eth::parse_address(&req.address).ok_or_else(|| ApiError::form("address must be 0x and 40 hexadecimal digits"))?;
    let (account, expires) = app.errands.with(&id, |e| Ok((e.account.clone(), e.expires)))?;
    let (domain, origin, nonce) = (app.cfg.domain(), &app.cfg.site_origin, hex_encode(&random::<16>()?));
    let text = match account {
        None => crate::auth::sign_in_message(domain, origin, &address, &nonce, db::now()),
        Some(account) => {
            let text = crate::proofs::wallet_text(domain, origin, &account, &address, &nonce, expires);
            let a = address.clone();
            app.store.read(move |c| crate::proofs::admits(c, &account, &a)).await?;
            text
        }
    };
    app.errands.with(&id, |e| {
        if e.signed.is_some() {
            return Err(gone());
        }
        e.asked = Some((address, text.clone()));
        Ok(())
    })?;
    Ok(Json(json!({"message": text})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignReq {
    signature: String,
}

/// `POST /api/auth/wallet/<id>/sign`: the signature, from the wallet's browser; with it, when it
/// came from another network, the digits to type in on the other side. Refusals are never
/// `E_AUTH`: the page would take that for a session ending.
async fn sign(
    State(app): State<Arc<App>>,
    Path(id): Path<String>,
    Extension(ClientIp(ip)): Extension<ClientIp>,
    JsonBody(req): JsonBody<SignReq>,
) -> ApiResult<Json<Value>> {
    let sig = eth::parse_signature(req.signature.trim()).map_err(|_| ApiError::form("signature must be 65 bytes of hex with v 0, 1, 27 or 28 and low s"))?;
    let digits = format!("{:06}", u32::from_le_bytes(random::<4>()?) % 1_000_000);
    app.errands.with(&id, |e| {
        // A text is good for one attempt.
        let (address, text) = e.asked.take().ok_or_else(gone)?;
        if eth::recover_personal(&text, &sig).ok().as_deref() != Some(address.as_str()) {
            return Err(ApiError::forbidden("the signature is not from this address"));
        }
        e.signed = Some(address);
        if e.ip == ip {
            return Ok(Json(json!({"done": true})));
        }
        e.code = Some(digits.clone());
        Ok(Json(json!({"done": true, "code": digits})))
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TakeReq {
    secret: String,
    /// The digits the wallet's page shows.
    code: Option<String>,
    /// As in `auth::LoginReq`.
    invite: Option<String>,
}

/// `POST /api/auth/wallet/<id>/take`: what came of it, for the page that holds the secret. `waiting`
/// until the address has signed, `code` while its digits are wanted; then once a session, or the
/// address that was linked.
async fn take(State(app): State<Arc<App>>, Path(id): Path<String>, JsonBody(req): JsonBody<TakeReq>) -> ApiResult<Json<Value>> {
    let done = app.errands.with(&id, |e| {
        if !ct_eq(e.secret.as_bytes(), req.secret.as_bytes()) {
            return Err(gone());
        }
        if e.signed.is_none() {
            return Ok(Err("waiting"));
        }
        if let Some(code) = &e.code {
            let Some(given) = &req.code else { return Ok(Err("code")) };
            if !ct_eq(code.as_bytes(), given.as_bytes()) {
                e.tries += 1;
                if e.tries >= TRIES {
                    e.expires = 0;
                    return Err(gone());
                }
                return Err(ApiError::forbidden("these are not the digits the wallet shows"));
            }
        }
        e.expires = 0;
        e.signed.take().map(|a| Ok((a, e.account.take()))).ok_or_else(gone)
    })?;
    match done {
        Err(state) => Ok(Json(json!({"state": state}))),
        Ok((address, None)) => crate::auth::enter(&app, address, req.invite).await,
        Ok((address, Some(account))) => {
            crate::proofs::link_to(&app, &account, &address).await?;
            Ok(Json(json!({"account": account, "address": address})))
        }
    }
}
