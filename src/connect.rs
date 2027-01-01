//! Connecting an AI app by address (spec §5.7): the account pastes `<site>/mcp` into its AI, the
//! AI opens this site, the account signs in and says what the app may do, and the app gets short
//! tokens it renews. OAuth 2.1 with PKCE, as the Model Context Protocol's authorization asks.
//!
//! Only apps whose way back is known are let in here: those of ChatGPT, Grok Bot, Grok, Gemini, Antigravity and Claude,
//! by the addresses their makers publish, and a program on the same computer, which nothing on the
//! internet can stand in for. A link that would hand the token to anybody else is refused before the account
//! sees a page to agree on. Other programs use a token made by hand (`tokens`).

use axum::body::Bytes;
use axum::extract::{Path, RawQuery, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64URL;
use base64::Engine;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

use crate::app::App;
use crate::auth::Auth;
use crate::crypto::{ct_eq, hex_encode, random, sha256};
use crate::db::{self, iso};
use crate::error::{ApiError, ApiResult, JsonBody};

/// Where the AI connects.
pub const PATH: &str = "/mcp";
/// Seconds an access token is good for; the app renews it.
pub const ACCESS_TTL: i64 = 3600;
/// Seconds without a renewal after which a connection ends.
pub const IDLE_TTL: i64 = 90 * 86_400;
/// Apps one account may have connected.
pub const CONNECTIONS_MAX: i64 = 10;
/// Seconds the consent page waits, sign-in included, and a code waits to be taken up.
const ASK_TTL: i64 = 1800;
const CODE_TTL: i64 = 300;
/// A renewal token already used is still taken for this long: an answer can be lost on the way,
/// and an app may renew twice at once.
const TWICE_TTL: i64 = 120;
/// A registration nobody connected with goes after this.
const CLIENT_TTL: i64 = 90 * 86_400;
const NAME_MAX: usize = 60;
const CLIENT_PREFIX: &str = "amr_";
const RENEW_PREFIX: &str = "amf_";

/// What an app may be let do; `read` alone changes nothing.
const SCOPES: [&str; 2] = ["read", "act"];

pub fn api_routes() -> Router<Arc<App>> {
    Router::new()
        .route("/connect/{id}", get(asked).post(agree).delete(refuse))
        .route("/me/connections", get(list))
        .route("/me/connections/{id}", axum::routing::delete(end))
}

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/.well-known/oauth-protected-resource", get(resource))
        .route("/.well-known/oauth-protected-resource/mcp", get(resource))
        .route("/.well-known/oauth-authorization-server", get(server))
        .route("/.well-known/oauth-authorization-server/mcp", get(server))
        .route("/oauth/register", post(register))
        .route("/oauth/authorize", get(authorize))
        .route("/oauth/token", post(token))
        .route("/oauth/revoke", post(revoke))
}

pub fn address(app: &App) -> String {
    format!("{}{PATH}", app.cfg.site_origin)
}

// ---------------------------------------------------------------- who may connect

/// Who a way back belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Maker {
    ChatGpt,
    /// Grok Bot, which signs in as Cursor.
    GrokBot,
    /// Grok on the web, another product.
    Grok,
    Gemini,
    /// Google's Antigravity: its page shows the code, which the person pastes into the app.
    Antigravity,
    Claude,
    /// A program on the computer whose browser is open: `http://localhost:<port>/…`.
    Here,
}

impl Maker {
    pub fn key(self) -> &'static str {
        match self {
            Maker::ChatGpt => "chatgpt",
            Maker::GrokBot => "grok",
            Maker::Grok => "grokweb",
            Maker::Gemini => "gemini",
            Maker::Antigravity => "antigravity",
            Maker::Claude => "claude",
            Maker::Here => "here",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Maker::ChatGpt => "ChatGPT",
            Maker::GrokBot => "Grok Bot",
            Maker::Grok => "Grok",
            Maker::Gemini => "Gemini",
            Maker::Antigravity => "Antigravity",
            Maker::Claude => "Claude",
            Maker::Here => "",
        }
    }
}

/// Whose a redirect address is, or None for one this site hands nothing to.
pub fn maker_of(redirect: &str) -> Option<Maker> {
    let u = reqwest::Url::parse(redirect).ok()?;
    if !u.username().is_empty() || u.password().is_some() || u.fragment().is_some() {
        return None;
    }
    let host = u.host_str()?;
    if u.scheme() == "http" && ["localhost", "127.0.0.1", "[::1]"].contains(&host) {
        return Some(Maker::Here);
    }
    if u.scheme() != "https" || u.port().is_some() || u.query().is_some() {
        return None;
    }
    match host {
        "claude.ai" | "claude.com" if u.path() == "/api/mcp/auth_callback" => Some(Maker::Claude),
        "chatgpt.com" => {
            let own = u
                .path()
                .strip_prefix("/connector/oauth/")
                .is_some_and(|id| !id.is_empty() && id.len() <= 128 && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')));
            (own || u.path() == "/connector_platform_oauth_redirect").then_some(Maker::ChatGpt)
        }
        "grok.com" if u.path() == "/connectors-oauth-exchange-code/" => Some(Maker::Grok),
        "www.cursor.com" if ["/agents/mcp/oauth/callback", "/bot/mcp/oauth/callback"].contains(&u.path()) => Some(Maker::GrokBot),
        // One address for each person and server, under a beginning of its own; the same hosts carry
        // other products' sign-ins under other names.
        "oauth-redirect.googleusercontent.com" | "oauth-redirect-sandbox.googleusercontent.com" | "oauth-redirect-test.googleusercontent.com" => {
            let own = ["/r/", "/a/"].iter().find_map(|p| u.path().strip_prefix(p)).is_some_and(|s| {
                s.strip_prefix("user_bound_custom-mcp-")
                    .is_some_and(|x| !x.is_empty() && x.len() <= 200 && x.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')))
            });
            own.then_some(Maker::Gemini)
        }
        // The app, and its agents that run at Google.
        "antigravity.google" if u.path() == "/oauth-callback" => Some(Maker::Antigravity),
        "antigravity.google.com" if u.path() == "/oauth/callback" => Some(Maker::Antigravity),
        _ => None,
    }
}

/// A client that names itself by the address of its own description. Its makers' hosts alone;
/// what it may be sent back to is decided by `maker_of`, not by that description.
fn known_document(client: &str) -> Option<Maker> {
    let u = reqwest::Url::parse(client).ok().filter(|u| u.scheme() == "https" && u.port().is_none())?;
    match u.host_str()? {
        "claude.ai" | "claude.com" => Some(Maker::Claude),
        "chatgpt.com" => Some(Maker::ChatGpt),
        "cursor.com" if u.path() == "/oauth/mcp-client.json" => Some(Maker::GrokBot),
        "antigravity.google" if u.path() == "/oauth/client-metadata.json" => Some(Maker::Antigravity),
        _ => None,
    }
}

/// Whether two redirect addresses are the same; on this computer the port may differ, since a
/// program takes whichever is free (RFC 8252 §7.3).
fn same_redirect(known: &str, given: &str) -> bool {
    if known == given {
        return true;
    }
    match (reqwest::Url::parse(known), reqwest::Url::parse(given)) {
        (Ok(a), Ok(b)) => {
            maker_of(known) == Some(Maker::Here)
                && maker_of(given) == Some(Maker::Here)
                && a.host_str() == b.host_str()
                && a.path() == b.path()
                && a.query() == b.query()
        }
        _ => false,
    }
}

// ---------------------------------------------------------------- what the app reads first

fn plain(v: Value) -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Json(v)).into_response()
}

async fn resource(State(app): State<Arc<App>>) -> Response {
    plain(json!({
        "resource": address(&app), "authorization_servers": [app.cfg.site_origin], "scopes_supported": SCOPES,
        "bearer_methods_supported": ["header"], "resource_name": "Akhuzan Market",
    }))
}

async fn server(State(app): State<Arc<App>>) -> Response {
    let o = &app.cfg.site_origin;
    plain(json!({
        "issuer": o, "authorization_endpoint": format!("{o}/oauth/authorize"), "token_endpoint": format!("{o}/oauth/token"),
        "registration_endpoint": format!("{o}/oauth/register"), "revocation_endpoint": format!("{o}/oauth/revoke"),
        "response_types_supported": ["code"], "grant_types_supported": ["authorization_code", "refresh_token"],
        "token_endpoint_auth_methods_supported": ["none"], "revocation_endpoint_auth_methods_supported": ["none"],
        "code_challenge_methods_supported": ["S256"], "scopes_supported": ["read", "act", "offline_access"],
        "client_id_metadata_document_supported": true, "authorization_response_iss_parameter_supported": true,
    }))
}

/// The answer to a call of `/mcp` without a good token: where to get one.
pub fn unauthorized(app: &App, bad: bool) -> Response {
    let mut say = format!(
        "Bearer resource_metadata=\"{}/.well-known/oauth-protected-resource/mcp\", scope=\"read act\"",
        app.cfg.site_origin
    );
    if bad {
        say.push_str(", error=\"invalid_token\"");
    }
    let mut r = ApiError::auth("connect this app to an account first").into_response();
    if let Ok(v) = HeaderValue::from_str(&say) {
        r.headers_mut().insert(header::WWW_AUTHENTICATE, v);
    }
    r
}

// ---------------------------------------------------------------- the protocol's own errors

struct Fault(&'static str, String);

fn fault<T>(code: &'static str, m: impl Into<String>) -> Result<T, Fault> {
    Err(Fault(code, m.into()))
}

impl From<ApiError> for Fault {
    fn from(e: ApiError) -> Fault {
        Fault(if e.status.is_server_error() { "server_error" } else { "invalid_request" }, e.message)
    }
}
impl From<anyhow::Error> for Fault {
    fn from(e: anyhow::Error) -> Fault {
        ApiError::from(e).into()
    }
}
impl From<rusqlite::Error> for Fault {
    fn from(e: rusqlite::Error) -> Fault {
        ApiError::from(e).into()
    }
}

impl IntoResponse for Fault {
    fn into_response(self) -> Response {
        let status = if self.0 == "server_error" {
            StatusCode::INTERNAL_SERVER_ERROR
        } else {
            StatusCode::BAD_REQUEST
        };
        (status, plain(json!({"error": self.0, "error_description": self.1}))).into_response()
    }
}

/// `a=b&c=d`, percent-decoded, each name once.
fn form(s: &str) -> Result<std::collections::HashMap<String, String>, Fault> {
    let mut out = std::collections::HashMap::new();
    for (k, v) in reqwest::Url::parse("http://x/")
        .map(|mut u| {
            u.set_query(Some(s));
            u.query_pairs().into_owned().collect::<Vec<_>>()
        })
        .unwrap_or_default()
    {
        if out.insert(k.clone(), v).is_some() {
            return fault("invalid_request", format!("{k} is given twice"));
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- registering

/// An app says its name and where it is sent back to; it gets a client id (RFC 7591).
async fn register(State(app): State<Arc<App>>, body: Bytes) -> Response {
    match registered(&app, &body).await {
        Ok(v) => (StatusCode::CREATED, plain(v)).into_response(),
        Err(f) => f.into_response(),
    }
}

async fn registered(app: &Arc<App>, body: &[u8]) -> Result<Value, Fault> {
    if body.len() > 16 * 1024 {
        return fault("invalid_client_metadata", "the registration is too long");
    }
    let v: Value = serde_json::from_slice(body).or_else(|_| fault("invalid_client_metadata", "send JSON"))?;
    let redirects: Vec<String> = v["redirect_uris"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    // Some apps name every address they might use, one of their own scheme among them: the known
    // ones are kept and the answer says which, as RFC 7591 has it.
    let named = redirects.len();
    let redirects: Vec<String> = redirects.into_iter().filter(|r| r.len() <= 500 && maker_of(r).is_some()).collect();
    if redirects.is_empty() || named > 20 {
        tracing::info!("an app was not registered: none of its addresses is known here");
        return fault(
            "invalid_redirect_uri",
            "this site connects ChatGPT, Grok Bot, Grok on the web, Gemini, Antigravity, Claude and programs on the same computer (http://localhost); another app takes an agent token made on the site",
        );
    }
    let name = name_of(v["client_name"].as_str().unwrap_or_default());
    let id = format!("{CLIENT_PREFIX}{}", hex_encode(&random::<16>()?));
    let now = db::now();
    let (i, n, r) = (id.clone(), name.clone(), json!(redirects).to_string());
    app.store
        .write(move |c| {
            c.execute(
                "INSERT INTO connect_clients (id, name, redirects, created_at, used_at) VALUES (?1,?2,?3,?4,?4)",
                params![i, n, r, now],
            )?;
            Ok::<_, Fault>(())
        })
        .await?;
    Ok(json!({
        "client_id": id, "client_id_issued_at": now, "client_name": name, "redirect_uris": redirects,
        "token_endpoint_auth_method": "none", "grant_types": ["authorization_code", "refresh_token"], "response_types": ["code"],
    }))
}

/// A name an app gave itself, on one line.
fn name_of(s: &str) -> String {
    crate::accounts::clean(s).chars().take(NAME_MAX).collect::<String>().trim().to_string()
}

// ---------------------------------------------------------------- asking

/// The app sends the account's browser here. What is wrong with the app itself is said on the
/// page; what is wrong with the request goes back to the app, as the protocol has it.
async fn authorize(State(app): State<Arc<App>>, headers: HeaderMap, RawQuery(q): RawQuery) -> Response {
    let lang = page_language(&headers);
    let page = |tail: &str| to(&format!("{lang}connect-ai.html?{tail}"));
    let Ok(q) = form(&q.unwrap_or_default()) else { return page("e=link") };
    let get = |k: &str| q.get(k).map(String::as_str).unwrap_or_default();
    let (client, redirect) = (get("client_id").to_string(), get("redirect_uri").to_string());
    let Some(maker) = maker_of(&redirect).filter(|_| redirect.len() <= 500) else {
        return page("e=app");
    };
    let named = match known_document(&client) {
        // Its own maker's address back, or a program of that maker's on this computer.
        Some(m) if m == maker || maker == Maker::Here => Some(m.name().to_string()),
        Some(_) => None,
        None => {
            let c = client.clone();
            let row: Option<(String, String)> = match app
                .store
                .read(move |db| {
                    Ok::<_, ApiError>(
                        db.query_row("SELECT name, redirects FROM connect_clients WHERE id = ?", [c], |r| Ok((r.get(0)?, r.get(1)?)))
                            .optional()?,
                    )
                })
                .await
            {
                Ok(r) => r,
                Err(_) => return page("e=link"),
            };
            row.filter(|(_, l)| {
                serde_json::from_str::<Vec<String>>(l)
                    .unwrap_or_default()
                    .iter()
                    .any(|known| same_redirect(known, &redirect))
            })
            .map(|(n, _)| n)
        }
    };
    let Some(name) = named else { return page("e=app") };
    let state = get("state").to_string();
    let back = |code: &str, m: &str| {
        to(&with_query(
            &redirect,
            &[("error", code), ("error_description", m), ("state", &state), ("iss", &app.cfg.site_origin)],
        ))
    };
    if get("response_type") != "code" {
        return back("unsupported_response_type", "response_type is code");
    }
    let challenge = get("code_challenge").to_string();
    if get("code_challenge_method") != "S256" || B64URL.decode(&challenge).map(|b| b.len()) != Ok(32) {
        return back("invalid_request", "PKCE with S256 is required");
    }
    if !for_us(&app, get("resource")) {
        return back("invalid_target", "resource is this site's /mcp");
    }
    if state.len() > 2000 {
        return back("invalid_request", "state is too long");
    }
    let Ok(id) = random::<16>().map(|b| hex_encode(&b)) else {
        return back("server_error", "try again");
    };
    // The name an app gave itself stands only for a program here; the makers' own are ours.
    let name = match maker {
        Maker::Here => name,
        m => m.name().into(),
    };
    let i = id.clone();
    let kept = app
        .store
        .write(move |c| {
            c.execute(
                "INSERT INTO connect_asks (id, client, name, redirect, state, challenge, expires_at) VALUES (?,?,?,?,?,?,?)",
                params![i, client, name, redirect, state, challenge, db::now() + ASK_TTL],
            )?;
            Ok::<_, ApiError>(())
        })
        .await;
    match kept {
        Ok(()) => page(&format!("r={id}")),
        Err(_) => page("e=link"),
    }
}

/// Whether a `resource` names this server; left out, it can mean nothing else.
fn for_us(app: &App, resource: &str) -> bool {
    let r = resource.trim_end_matches('/');
    r.is_empty() || r == address(app) || r == app.cfg.site_origin
}

fn to(url: &str) -> Response {
    match HeaderValue::from_str(url) {
        Ok(v) => (
            StatusCode::FOUND,
            [(header::LOCATION, v), (header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
        )
            .into_response(),
        Err(_) => ApiError::form("the address back is malformed").into_response(),
    }
}

/// `url` with more in its query; empty values are left out.
fn with_query(url: &str, more: &[(&str, &str)]) -> String {
    match reqwest::Url::parse(url) {
        Ok(mut u) => {
            {
                let mut q = u.query_pairs_mut();
                for (k, v) in more.iter().filter(|(_, v)| !v.is_empty()) {
                    q.append_pair(k, v);
                }
            }
            u.to_string()
        }
        Err(_) => url.to_string(),
    }
}

/// The folder of the site in the first of the browser's languages the site is written in.
fn page_language(h: &HeaderMap) -> String {
    let said = h.get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()).unwrap_or_default();
    for one in said.split(',') {
        let tag = one.split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
        let base = tag.split('-').next().unwrap_or_default();
        if base == "zh" {
            return "/".into();
        }
        if let Some(l) = crate::consts::LANGS.iter().find(|l| **l == base) {
            return format!("/{l}/");
        }
    }
    "/en/".into()
}

// ---------------------------------------------------------------- the account's word

struct Ask {
    client: String,
    name: String,
    redirect: String,
    state: String,
}

fn ask_of(c: &Connection, id: &str) -> ApiResult<Ask> {
    c.query_row(
        "SELECT client, name, redirect, state FROM connect_asks WHERE id = ? AND expires_at > ? AND code IS NULL",
        params![id, db::now()],
        |r| {
            Ok(Ask {
                client: r.get(0)?,
                name: r.get(1)?,
                redirect: r.get(2)?,
                state: r.get(3)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| ApiError::not_found("this request to connect has ended; start again from the AI"))
}

/// What the consent page shows: which app, whose, and where the browser goes afterwards.
async fn asked(State(app): State<Arc<App>>, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let a = app.store.read(move |c| ask_of(c, &id)).await?;
    let maker = maker_of(&a.redirect).map(Maker::key);
    Ok(Json(json!({"name": a.name, "maker": maker})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AgreeReq {
    /// True: the app may act for the account; false: it only reads.
    acts: bool,
}

/// The signed-in account lets the app in. Answered with the address to go back to, which
/// carries a code good once and for five minutes.
async fn agree(State(app): State<Arc<App>>, auth: Auth, Path(id): Path<String>, JsonBody(req): JsonBody<AgreeReq>) -> ApiResult<Json<Value>> {
    let code = format!("amc_{}", hex_encode(&random::<32>()?));
    let hash = sha256(code.as_bytes());
    let a = app
        .store
        .write(move |c| {
            let tx = c.transaction()?;
            let a = ask_of(&tx, &id)?;
            let have: i64 = tx.query_row(
                "SELECT COUNT(*) FROM connections WHERE account = ? AND client <> ?",
                params![auth.address, a.client],
                |r| r.get(0),
            )?;
            if have >= CONNECTIONS_MAX {
                return Err(ApiError::forbidden(format!(
                    "an account has at most {CONNECTIONS_MAX} apps connected; disconnect one first"
                )));
            }
            tx.execute(
                "UPDATE connect_asks SET code = ?, account = ?, acts = ?, expires_at = ? WHERE id = ?",
                params![&hash[..], auth.address, req.acts, db::now() + CODE_TTL, id],
            )?;
            tx.commit()?;
            Ok::<_, ApiError>(a)
        })
        .await?;
    Ok(Json(
        json!({"to": with_query(&a.redirect, &[("code", &code), ("state", &a.state), ("iss", &app.cfg.site_origin)])}),
    ))
}

/// The person turned it down: the app is told so. No sign-in is needed to say no.
async fn refuse(State(app): State<Arc<App>>, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let a = app
        .store
        .write(move |c| {
            let a = ask_of(c, &id)?;
            c.execute("DELETE FROM connect_asks WHERE id = ?", [&id])?;
            Ok::<_, ApiError>(a)
        })
        .await?;
    Ok(Json(json!({"to": with_query(&a.redirect, &[
        ("error", "access_denied"), ("error_description", "the account declined"), ("state", &a.state), ("iss", &app.cfg.site_origin),
    ])})))
}

// ---------------------------------------------------------------- tokens

async fn token(State(app): State<Arc<App>>, body: Bytes) -> Response {
    match granted(&app, &body).await {
        Ok(v) => plain(v),
        Err(f) => f.into_response(),
    }
}

async fn granted(app: &Arc<App>, body: &[u8]) -> Result<Value, Fault> {
    let q = form(std::str::from_utf8(body).ok().filter(|s| s.len() <= 16 * 1024).unwrap_or_default())?;
    let get = |k: &str| q.get(k).map(String::as_str).unwrap_or_default().to_string();
    if !for_us(app, &get("resource")) {
        return fault("invalid_target", "resource is this site's /mcp");
    }
    let (access, renew) = (
        format!("{}{}", crate::tokens::PREFIX, hex_encode(&random::<32>()?)),
        format!("{RENEW_PREFIX}{}", hex_encode(&random::<32>()?)),
    );
    let (ah, rh) = (sha256(access.as_bytes()), sha256(renew.as_bytes()));
    let client = get("client_id");
    let (acts, kept) = match get("grant_type").as_str() {
        "authorization_code" => {
            let (code, verifier, redirect) = (sha256(get("code").as_bytes()), get("code_verifier"), get("redirect_uri"));
            let id = hex_encode(&random::<16>()?);
            // Google asks that the token its app renews with stay the same.
            let keeps = maker_of(&redirect) == Some(Maker::Gemini);
            app.store
                .write(move |c| {
                    let now = db::now();
                    let tx = c.transaction()?;
                    // Taken out whatever comes of it: a code is good for one try.
                    let row = tx
                        .query_row(
                            "DELETE FROM connect_asks WHERE code = ? RETURNING client, name, redirect, challenge, expires_at, account, acts",
                            [&code[..]],
                            |r| {
                                Ok((
                                    r.get::<_, String>(0)?,
                                    r.get::<_, String>(1)?,
                                    r.get::<_, String>(2)?,
                                    r.get::<_, String>(3)?,
                                    r.get::<_, i64>(4)?,
                                    r.get::<_, String>(5)?,
                                    r.get::<_, bool>(6)?,
                                ))
                            },
                        )
                        .optional()?;
                    let good = row.filter(|(cl, _, re, ch, until, _, _)| {
                        *until > now
                            && *cl == client
                            && *re == redirect
                            && (43..=128).contains(&verifier.len())
                            && ct_eq(B64URL.encode(sha256(verifier.as_bytes())).as_bytes(), ch.as_bytes())
                    });
                    let Some((client, name, _, _, _, account, acts)) = good else {
                        tx.commit()?;
                        return fault("invalid_grant", "the code is not good any more; connect again");
                    };
                    let here: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM accounts WHERE address = ?)", [&account], |r| r.get(0))?;
                    if !here {
                        tx.commit()?;
                        return fault("invalid_grant", "the account no longer exists");
                    }
                    // Connecting the same app again takes the place of the one before.
                    drop_where(&tx, "account = ?1 AND client = ?2", params![account, client])?;
                    tx.execute(
                        "INSERT INTO connections (id, account, client, name, acts, keeps, created_at, expires_at) VALUES (?,?,?,?,?,?,?,?)",
                        params![id, account, client, name, acts, keeps, now, now + IDLE_TTL],
                    )?;
                    tx.execute("UPDATE connect_clients SET used_at = ? WHERE id = ?", params![now, client])?;
                    hand(&tx, &ah, &rh, &account, &id, now)?;
                    tx.commit()?;
                    Ok::<_, Fault>((acts, false))
                })
                .await?
        }
        "refresh_token" => {
            let given = sha256(get("refresh_token").as_bytes());
            app.store
                .write(move |c| {
                    let now = db::now();
                    let tx = c.transaction()?;
                    let row = tx
                        .query_row(
                            "SELECT n.id, n.account, n.client, n.acts, n.expires_at, r.taken_at, n.keeps FROM connection_renewals r
                             JOIN connections n ON n.id = r.connection WHERE r.hash = ?",
                            [&given[..]],
                            |r| {
                                Ok((
                                    r.get::<_, String>(0)?,
                                    r.get::<_, String>(1)?,
                                    r.get::<_, String>(2)?,
                                    r.get::<_, bool>(3)?,
                                    r.get::<_, i64>(4)?,
                                    r.get::<_, Option<i64>>(5)?,
                                    r.get::<_, bool>(6)?,
                                ))
                            },
                        )
                        .optional()?;
                    let gone = || fault("invalid_grant", "this connection has ended; connect again");
                    let Some((id, account, of, acts, until, taken, keeps)) = row else {
                        return gone();
                    };
                    // One used long ago that turns up again was copied: the connection ends for both.
                    if until <= now || of != client || taken.is_some_and(|t| now - t > TWICE_TTL) {
                        drop_where(&tx, "id = ?1", params![id])?;
                        tx.commit()?;
                        return gone();
                    }
                    if !keeps {
                        tx.execute(
                            "UPDATE connection_renewals SET taken_at = COALESCE(taken_at, ?) WHERE hash = ?",
                            params![now, &given[..]],
                        )?;
                    }
                    tx.execute(
                        "UPDATE connections SET used_at = ?, expires_at = ? WHERE id = ?",
                        params![now, now + IDLE_TTL, id],
                    )?;
                    tx.execute("DELETE FROM agent_tokens WHERE connection = ? AND expires_at <= ?", params![id, now])?;
                    tx.execute("UPDATE connect_clients SET used_at = ? WHERE id = ?", params![now, client])?;
                    hand(&tx, &ah, if keeps { &given } else { &rh }, &account, &id, now)?;
                    tx.commit()?;
                    Ok::<_, Fault>((acts, keeps))
                })
                .await?
        }
        _ => return fault("unsupported_grant_type", "grant_type is authorization_code or refresh_token"),
    };
    Ok(json!({
        "access_token": access, "token_type": "Bearer", "expires_in": ACCESS_TTL, "refresh_token": if kept { get("refresh_token") } else { renew },
        "scope": if acts { "read act" } else { "read" },
    }))
}

/// A new access token and the token to renew it with.
fn hand(c: &Connection, access: &[u8; 32], renew: &[u8; 32], account: &str, connection: &str, now: i64) -> rusqlite::Result<()> {
    c.execute(
        "INSERT OR IGNORE INTO connection_renewals (hash, connection) VALUES (?,?)",
        params![&renew[..], connection],
    )?;
    c.execute(
        "INSERT INTO agent_tokens (token_hash, account, label, created_at, expires_at, connection) VALUES (?,?,'',?,?,?)",
        params![&access[..], account, now, now + ACCESS_TTL, connection],
    )
    .map(|_| ())
}

fn drop_where(c: &Connection, which: &str, p: &[&dyn rusqlite::ToSql]) -> rusqlite::Result<usize> {
    for t in ["agent_tokens", "connection_renewals"] {
        c.execute(
            &format!("DELETE FROM {t} WHERE connection <> '' AND connection IN (SELECT id FROM connections WHERE {which})"),
            p,
        )?;
    }
    c.execute(&format!("DELETE FROM connections WHERE {which}"), p)
}

/// The app gives its access back (RFC 7009): the connection ends, whichever token it shows.
async fn revoke(State(app): State<Arc<App>>, body: Bytes) -> Response {
    let run = async {
        let q = form(std::str::from_utf8(&body).unwrap_or_default())?;
        let hash = sha256(q.get("token").map(String::as_str).unwrap_or_default().as_bytes());
        app.store
            .write(move |c| {
                let tx = c.transaction()?;
                let id: Option<String> = tx
                    .query_row(
                        "SELECT connection FROM connection_renewals WHERE hash = ?1 UNION SELECT connection FROM agent_tokens WHERE token_hash = ?1 AND connection <> ''",
                        [&hash[..]],
                        |r| r.get(0),
                    )
                    .optional()?;
                drop_where(&tx, "id = ?1", params![id])?;
                tx.commit()?;
                Ok::<_, Fault>(())
            })
            .await
    };
    match run.await {
        Ok(()) => StatusCode::OK.into_response(),
        Err(f) => f.into_response(),
    }
}

// ---------------------------------------------------------------- the account's list

fn rows(c: &Connection, account: &str) -> rusqlite::Result<Vec<Value>> {
    c.prepare("SELECT id, name, acts, created_at, used_at FROM connections WHERE account = ? AND expires_at > ? ORDER BY created_at DESC, id")?
        .query_map(params![account, db::now()], |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "acts": r.get::<_, bool>(2)?,
                "createdAt": iso(r.get(3)?), "usedAt": r.get::<_, Option<i64>>(4)?.map(iso),
            }))
        })?
        .collect()
}

async fn list(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    let at = address(&app);
    let l = app.store.read(move |c| Ok::<_, ApiError>(rows(c, &auth.address)?)).await?;
    Ok(Json(json!({"address": at, "connections": l})))
}

async fn end(State(app): State<Arc<App>>, auth: Auth, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let at = address(&app);
    let l = app
        .store
        .write(move |c| {
            let tx = c.transaction()?;
            if drop_where(&tx, "account = ?1 AND id = ?2", params![auth.address, id])? == 0 {
                return Err(ApiError::not_found("no such connection"));
            }
            let l = rows(&tx, &auth.address)?;
            tx.commit()?;
            Ok::<_, ApiError>(l)
        })
        .await?;
    Ok(Json(json!({"address": at, "connections": l})))
}

/// Everything of an account that is deleted.
pub fn forget(c: &Connection, account: &str) -> rusqlite::Result<()> {
    drop_where(c, "account = ?1", params![account])?;
    for t in ["connect_asks", "packages", "picture_links"] {
        c.execute(&format!("DELETE FROM {t} WHERE account = ?"), [account])?;
    }
    Ok(())
}

/// What has run out (every hour).
pub fn prune(c: &Connection, now: i64) -> rusqlite::Result<()> {
    drop_where(c, "expires_at <= ?1", params![now])?;
    c.execute("DELETE FROM agent_tokens WHERE expires_at <= ?", [now])?;
    for t in ["connect_asks", "packages", "picture_links"] {
        c.execute(&format!("DELETE FROM {t} WHERE expires_at <= ?"), [now])?;
    }
    c.execute(
        "DELETE FROM connect_clients WHERE used_at <= ? AND id NOT IN (SELECT client FROM connections)",
        [now - CLIENT_TTL],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_ways_back() {
        for (u, m) in [
            ("https://claude.ai/api/mcp/auth_callback", Maker::Claude),
            ("https://claude.com/api/mcp/auth_callback", Maker::Claude),
            ("https://chatgpt.com/connector_platform_oauth_redirect", Maker::ChatGpt),
            ("https://chatgpt.com/connector/oauth/ab_C-9", Maker::ChatGpt),
            ("https://grok.com/connectors-oauth-exchange-code/", Maker::Grok),
            ("https://www.cursor.com/agents/mcp/oauth/callback", Maker::GrokBot),
            ("https://www.cursor.com/bot/mcp/oauth/callback", Maker::GrokBot),
            (
                "https://oauth-redirect.googleusercontent.com/r/user_bound_custom-mcp-1234-akhuzanmarket_xyz",
                Maker::Gemini,
            ),
            (
                "https://oauth-redirect-sandbox.googleusercontent.com/a/user_bound_custom-mcp-52da",
                Maker::Gemini,
            ),
            ("https://antigravity.google/oauth-callback", Maker::Antigravity),
            ("https://antigravity.google.com/oauth/callback", Maker::Antigravity),
            ("http://localhost:3118/callback", Maker::Here),
            ("http://127.0.0.1/callback", Maker::Here),
            ("http://[::1]:9/x", Maker::Here),
        ] {
            assert_eq!(maker_of(u), Some(m), "{u}");
        }
        for u in [
            "https://claude.ai.evil.example/api/mcp/auth_callback",
            "https://claude.ai/api/mcp/auth_callback/../../x",
            "https://claude.ai/elsewhere",
            "https://evil.example@claude.ai/api/mcp/auth_callback",
            "https://claude.ai:8443/api/mcp/auth_callback",
            "https://claude.ai/api/mcp/auth_callback?next=//evil.example",
            "http://claude.ai/api/mcp/auth_callback",
            "https://chatgpt.com/connector/oauth/a/b",
            "https://chatgpt.com/connector/oauth/",
            "https://grok.com/connectors-oauth-exchange-code",
            "https://cursor.com/agents/mcp/oauth/callback",
            "cursor://anysphere.cursor-mcp/oauth/callback",
            "https://oauth-redirect.googleusercontent.com/r/some-other-project",
            "https://oauth-redirect.googleusercontent.com/r/user_bound_custom-mcp-1/x",
            "https://oauth-redirect.googleusercontent.com/r/user_bound_custom-mcp-",
            "https://evil.googleusercontent.com/r/user_bound_custom-mcp-1",
            "https://antigravity.google/oauth/callback",
            "https://antigravity.google.com/oauth-callback",
            "https://antigravity.google/oauth-callback/x",
            "https://antigravity.google/oauth-callback?next=x",
            "https://antigravity.google.evil.example/oauth-callback",
            "http://antigravity.google/oauth-callback",
            "https://localhost/callback",
            "http://localhost.evil.example/callback",
            "http://localhost@evil.example/callback",
            "http://localhost/callback#x",
            "cursor://callback",
            "javascript:alert(1)",
            "",
        ] {
            assert_eq!(maker_of(u), None, "{u}");
        }
    }

    #[test]
    fn a_program_here_may_take_another_port() {
        assert!(same_redirect("http://localhost/callback", "http://localhost:4567/callback"));
        assert!(!same_redirect("http://localhost/callback", "http://127.0.0.1/callback"));
        assert!(!same_redirect("http://localhost/callback", "http://localhost/other"));
        assert!(!same_redirect(
            "https://claude.ai/api/mcp/auth_callback",
            "http://localhost/api/mcp/auth_callback"
        ));
    }

    #[test]
    fn addresses_back_keep_what_they_had() {
        assert_eq!(
            with_query("http://localhost:1/cb?a=1", &[("code", "x y"), ("state", ""), ("iss", "https://s")]),
            "http://localhost:1/cb?a=1&code=x+y&iss=https%3A%2F%2Fs"
        );
    }

    #[test]
    fn the_page_speaks_the_browsers_language() {
        let at = |s: &str| {
            let mut h = HeaderMap::new();
            h.insert(header::ACCEPT_LANGUAGE, HeaderValue::from_str(s).unwrap());
            page_language(&h)
        };
        assert_eq!(at("zh-CN,zh;q=0.9,en;q=0.8"), "/");
        assert_eq!(at("de-DE,fr;q=0.8,en;q=0.5"), "/fr/");
        assert_eq!(at("en-GB"), "/en/");
        assert_eq!(page_language(&HeaderMap::new()), "/en/");
    }
}
