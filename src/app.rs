//! Shared state, the two routers (public and admin), the request guards, response headers,
//! and the background tasks.

use anyhow::{bail, Context, Result};
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{header, HeaderValue};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::Value;
use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;

use crate::backup::Backups;
use crate::config::Config;
use crate::crypto::MessageCipher;
use crate::db::{self, Store};
use crate::error::{ApiError, ApiResult};
use crate::market::{self, Market};
use crate::ratelimit::{self, Limiter};
use crate::{accounts, admin, auth, feedback, images, messages, reports, statics};

/// Database reader connections.
const READERS: usize = 4;
/// Requests the public listener works on at once; more wait for a slot.
pub const MAX_IN_FLIGHT: usize = 512;
/// How long a request waits for a slot before it is turned away.
const SLOT_WAIT: Duration = Duration::from_secs(10);
/// A public request (body upload included) must be answered within this.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// Admin requests include a backup, which takes as long as the data takes to pack.
const ADMIN_TIMEOUT: Duration = Duration::from_secs(1800);

/// The one path served with its own CSP: a Web Worker that evaluates user-supplied ranking
/// code, so it may eval and may not reach the network.
pub const SANDBOX_PATH: &str = "/rank-sandbox.js";
/// The ways back of a wallet's signing page: a phone's browsers, and Grok Bot.
const BACK_SCHEMES: &str = "grokbot: intent: googlechrome: googlechromes: firefox: x-safari-https: microsoft-edge-https:";
const SANDBOX_CSP: &str = "default-src 'none'; script-src 'unsafe-eval'; connect-src 'none'";
const PERMISSIONS_POLICY: &str = "camera=(), microphone=(), geolocation=(), payment=(), usb=()";
const HSTS: &str = "max-age=31536000; includeSubDomains";

/// Everything a handler needs. Handlers take `State<Arc<App>>`.
pub struct App {
    pub cfg: Config,
    pub store: Arc<Store>,
    pub cipher: MessageCipher,
    /// Signs conversations exported for the judge (spec §5.3).
    pub signer: crate::transcript::Signer,
    /// Seals accounts' records (spec §5.12).
    pub records: crate::crypto::RecordCipher,
    /// The published catalog as ranking reads it.
    pub rank: crate::ranking::Cache,
    /// Bounds concurrent image decoding and encoding to the number of cores.
    pub image_jobs: Semaphore,
    /// The chain side: endpoints, the derived snapshot, the publisher's wake-up.
    pub market: Market,
    /// Per-visitor request buckets of the public listener.
    pub limiter: Limiter,
    /// Slots for requests in flight on the public listener.
    slots: Semaphore,
    /// The backup schedule's state; one backup at a time.
    pub backups: Backups,
    /// What each chain costs and how fast it runs, read every few seconds (spec §5.11).
    pub fees: crate::fees::Fees,
    /// The AI's switch, what it reads, and who asked how much today (spec §5.3).
    pub help: crate::help::Help,
    /// Goods texts of private quotes (spec §5.5.1).
    pub originals: crate::originals::Originals,
    /// Sign-ins that wait for a wallet app (spec §5.1).
    pub errands: crate::wallet::Errands,
    /// Draws the pictures of shared links (spec §5.16).
    pub share: crate::share::Studio,
    csp: HeaderValue,
}

impl App {
    /// Check the directories, open (and migrate) the database, derive the keys.
    pub fn open(cfg: Config) -> Result<Arc<App>> {
        if !cfg.web_dir.is_dir() {
            bail!("web_dir {} is not a directory", cfg.web_dir.display());
        }
        for d in [cfg.data_dir.clone(), cfg.img_dir(), cfg.public_dir()] {
            private_dir(&d)?;
        }
        if cfg.backup.key.is_some() {
            private_dir(&cfg.backup_dir())?;
        }
        warn_if_open(&cfg.data_dir);
        let store = Store::open(&cfg.db_path(), READERS)?;
        let mut connect = String::from("'self'");
        // Browsers also read chains through the public nodes /api/config hands out.
        for s in cfg.connect_origins() {
            connect.push(' ');
            connect.push_str(&s);
        }
        let csp = format!(
            "default-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; script-src 'self' 'inline-speculation-rules'; \
             connect-src {connect}; worker-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'"
        );
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
        let market = Market::open(&cfg)?;
        crate::telegram::seal_old(&db::open_one(&cfg.db_path())?, &cfg.secret)?;
        Ok(Arc::new(App {
            fees: crate::fees::Fees::open(&cfg),
            help: crate::help::Help::open(&db::open_one(&cfg.db_path())?)?,
            originals: crate::originals::Originals::load(&db::open_one(&cfg.db_path())?, &crate::crypto::RecordCipher::new(&cfg.secret))?,
            market,
            cipher: MessageCipher::new(&cfg.secret),
            signer: crate::transcript::Signer::new(&cfg.secret)?,
            records: crate::crypto::RecordCipher::new(&cfg.secret),
            rank: Default::default(),
            errands: Default::default(),
            share: crate::share::Studio::open(&cfg),
            csp: HeaderValue::from_str(&csp).context("connect_src makes an invalid header")?,
            cfg,
            store,
            image_jobs: Semaphore::new(cores),
            limiter: Limiter::default(),
            slots: Semaphore::new(MAX_IN_FLIGHT),
            backups: Backups::default(),
        }))
    }

    /// Root-relative URL of a file in the image directory.
    pub fn img_url(name: &str) -> String {
        format!("/img/{name}")
    }
}

/// Create a directory readable by this user only (an existing one is left as it is).
pub fn private_dir(d: &std::path::Path) -> Result<()> {
    let mut b = std::fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(d).with_context(|| format!("creating {}", d.display()))
}

/// The data directory holds the database and every picture: others on the host should not
/// read it.
fn warn_if_open(d: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(m) = std::fs::metadata(d) {
            let mode = m.permissions().mode() & 0o777;
            if mode & 0o077 != 0 {
                tracing::warn!("data_dir {} is open to other users (mode {mode:o}); chmod 700 it", d.display());
            }
        }
    }
}

/// The public site: `/api/…` from the per-module routers, everything else static. No admin
/// route is mounted here; those live on the admin listener only.
pub fn router(app: Arc<App>) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .merge(auth::routes())
        .merge(accounts::routes())
        .merge(crate::agents::routes())
        .merge(crate::desk::routes())
        .merge(crate::shop::routes())
        .merge(crate::pledge::routes())
        .merge(crate::parcels::routes())
        .merge(crate::package::routes())
        .merge(crate::pictures::routes())
        .merge(crate::returns::routes())
        .merge(crate::receipts::routes())
        .merge(crate::shots::routes())
        .merge(images::routes())
        .merge(messages::routes())
        .merge(reports::routes())
        .merge(feedback::routes())
        .merge(crate::proofs::routes())
        .merge(crate::wallet::routes())
        .merge(crate::keys::routes())
        .merge(crate::templates::routes())
        .merge(crate::notify::routes())
        .merge(crate::mail::routes())
        .merge(crate::help::routes())
        .merge(crate::inbox::routes())
        .merge(crate::asked::routes())
        .merge(crate::originals::routes())
        .merge(crate::moderate::routes())
        .merge(crate::shares::routes())
        .merge(crate::places::routes())
        .merge(crate::phone::routes())
        .merge(crate::tokens::routes())
        .merge(crate::connect::api_routes())
        .merge(crate::stock::routes())
        .merge(crate::wants::routes())
        .merge(crate::fees::routes())
        .merge(crate::share::routes())
        .merge(crate::records::routes())
        .merge(crate::referrers::routes())
        .merge(crate::ranking::routes())
        .merge(market::routes());
    // On an ordinary site these paths do not exist.
    let api = if app.cfg.rehearsal.is_some() {
        api.merge(crate::rehearsal::routes())
    } else {
        api
    };
    let api = api.fallback(api_not_found).method_not_allowed_fallback(api_not_found);
    let site = Router::new()
        .nest("/api", api)
        .route("/.well-known/assetlinks.json", crate::phone::links_route())
        .route("/w/{id}", crate::wallet::page())
        .merge(crate::share::pictures())
        .merge(crate::connect::routes())
        .fallback(statics::serve);
    // An AI app's tools speak to the same site, from inside.
    let inner = site.clone().with_state(app.clone());
    let mcp = move |State(app): State<Arc<App>>, req: Request| crate::mcp::remote(app, inner.clone(), req);
    site.route(crate::connect::PATH, axum::routing::any(mcp))
        // Outermost last: headers on every answer, the visitor's bucket before a slot is taken.
        .layer(axum::middleware::from_fn_with_state(app.clone(), guard))
        .layer(axum::middleware::from_fn_with_state(app.clone(), limit))
        .layer(axum::middleware::from_fn_with_state(app.clone(), headers))
        .with_state(app)
}

async fn api_not_found() -> ApiError {
    ApiError::not_found("no such endpoint")
}

async fn health(State(app): State<Arc<App>>) -> ApiResult<Json<Value>> {
    Ok(Json(market::health(&app).await?))
}

/// A slot among the requests in flight, then the request with a deadline.
async fn guard(State(app): State<Arc<App>>, req: Request, next: Next) -> Response {
    let permit = match tokio::time::timeout(SLOT_WAIT, app.slots.acquire()).await {
        Ok(Ok(p)) => p,
        _ => return busy(5),
    };
    let res = match tokio::time::timeout(REQUEST_TIMEOUT, next.run(req)).await {
        Ok(r) => r,
        Err(_) => ApiError::timeout().into_response(),
    };
    drop(permit);
    res
}

fn busy(secs: u64) -> Response {
    let mut r = ApiError::rate(format!("too many requests; try again in {secs} s")).into_response();
    if let Ok(v) = HeaderValue::from_str(&secs.to_string()) {
        r.headers_mut().insert(header::RETRY_AFTER, v);
    }
    r
}

/// The visitor's bucket for this kind of request. The address is used here and nowhere else.
async fn limit(State(app): State<Arc<App>>, ConnectInfo(peer): ConnectInfo<SocketAddr>, mut req: Request, next: Next) -> Response {
    let class = ratelimit::Class::of(req.method(), req.uri().path());
    let ip = ratelimit::client_ip(peer, req.headers(), &app.cfg.client_ip_header);
    match app.limiter.take(class, ip, Instant::now()) {
        Ok(()) => {
            req.extensions_mut().insert(ratelimit::ClientIp(ip));
            next.run(req).await
        }
        Err(secs) => busy(secs),
    }
}

/// Eravon's own page for this site's buyers may hand in and fetch receipts from where it runs
/// (`Config::eravon_web`), without anybody's session. Refusals carry the headers too, or the page
/// would see a broken connection in place of the reason.
fn from_eravon(app: &App, req: &Request) -> bool {
    let there = matches!(req.uri().path(), "/api/receipts" | "/api/receipts/challenge" | "/api/receipts/fetch");
    let web = &app.cfg.eravon_web;
    there && !web.is_empty() && req.headers().get(header::ORIGIN).is_some_and(|o| o.as_bytes() == web.as_bytes())
}

async fn headers(State(app): State<Arc<App>>, req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    let shared = from_eravon(&app, &req);
    // The browser's question before the request itself.
    let mut res = if shared && req.method() == axum::http::Method::OPTIONS {
        axum::http::StatusCode::NO_CONTENT.into_response()
    } else {
        next.run(req).await
    };
    let h = res.headers_mut();
    let csp = match path.as_str() {
        SANDBOX_PATH => HeaderValue::from_static(SANDBOX_CSP),
        // The one page that tries to open the app it was opened from (`web/wallet.js`).
        "/wallet.html" => {
            HeaderValue::from_str(&format!("{}; frame-src {BACK_SCHEMES}", app.csp.to_str().unwrap_or_default())).unwrap_or_else(|_| app.csp.clone())
        }
        _ => app.csp.clone(),
    };
    h.insert(header::CONTENT_SECURITY_POLICY, csp);
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("same-origin"));
    h.insert("permissions-policy", HeaderValue::from_static(PERMISSIONS_POLICY));
    h.insert("cross-origin-opener-policy", HeaderValue::from_static("same-origin"));
    if app.cfg.site_origin.starts_with("https://") {
        h.insert(header::STRICT_TRANSPORT_SECURITY, HeaderValue::from_static(HSTS));
    }
    // The sample edition's items and sellers are made up, a rehearsal's are tests: kept out of
    // search engines.
    if app.cfg.sample || app.cfg.rehearsal.is_some() {
        h.insert("x-robots-tag", HeaderValue::from_static("noindex, nofollow"));
    }
    if path.starts_with("/api/") {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        // Pictures and data files may be embedded by other sites; answers of the interface not.
        h.insert("cross-origin-resource-policy", HeaderValue::from_static("same-origin"));
    }
    if path.starts_with("/api/receipts") {
        h.insert(header::VARY, HeaderValue::from_static("Origin"));
    }
    if let Some(origin) = HeaderValue::from_str(&app.cfg.eravon_web).ok().filter(|_| shared) {
        h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
        h.insert(header::ACCESS_CONTROL_ALLOW_METHODS, HeaderValue::from_static("POST, OPTIONS"));
        h.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, HeaderValue::from_static("content-type"));
        h.insert(header::ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("600"));
    }
    res
}

/// The admin listener's own deadline (a backup can take a while).
async fn admin_guard(req: Request, next: Next) -> Response {
    match tokio::time::timeout(ADMIN_TIMEOUT, next.run(req)).await {
        Ok(r) => r,
        Err(_) => ApiError::timeout().into_response(),
    }
}

/// What the admin listener serves.
pub fn admin_router(app: Arc<App>) -> Router {
    admin::router(app).layer(axum::middleware::from_fn(admin_guard))
}

/// Serve until `shutdown` resolves: the public listener, the admin listener when given and
/// an admin token is configured, and the background tasks.
pub async fn serve(app: Arc<App>, public: TcpListener, admin: Option<TcpListener>, shutdown: impl Future<Output = ()> + Send + 'static) -> Result<()> {
    let mut tasks = market::start(&app).await?;
    tasks.push(tokio::spawn(housekeeping(app.clone())));
    tasks.push(tokio::spawn(crate::backup::schedule(app.clone())));
    tasks.push(tokio::spawn(crate::notify::run(app.clone())));
    tasks.push(tokio::spawn(crate::receipts::run(app.clone())));
    tasks.push(tokio::spawn(crate::shares::run(app.clone())));
    tasks.push(tokio::spawn(crate::telegram::run(app.clone())));
    tasks.extend(crate::fees::start(&app));
    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
    tokio::spawn(async move {
        shutdown.await;
        let _ = stop_tx.send(true);
    });
    let stopped = |mut rx: tokio::sync::watch::Receiver<bool>| async move {
        let _ = rx.wait_for(|v| *v).await;
    };
    let admin_task = match admin {
        Some(l) if !app.cfg.admin_token.is_empty() => {
            let r = admin_router(app.clone());
            let s = stopped(stop_rx.clone());
            Some(tokio::spawn(async move { axum::serve(l, r).with_graceful_shutdown(s).await }))
        }
        Some(_) => {
            tracing::warn!("no admin_token: the admin listener is not started");
            None
        }
        None => None,
    };
    let out = axum::serve(public, router(app).into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(stopped(stop_rx))
        .await;
    if let Some(t) = admin_task {
        t.abort();
    }
    for t in tasks {
        t.abort();
    }
    Ok(out?)
}

/// Every minute: forget full rate-limit buckets. Every hour: drop expired sign-in nonces and
/// sessions, and item pictures no listing has named for 90 days.
async fn housekeeping(app: Arc<App>) {
    let mut tick = tokio::time::interval(Duration::from_secs(60));
    let mut n: u64 = 0;
    loop {
        tick.tick().await;
        app.limiter.sweep(Instant::now());
        app.errands.sweep();
        n += 1;
        if n % 60 != 1 {
            continue;
        }
        let res = app
            .store
            .write(|c| {
                let now = db::now();
                let n = c.execute("DELETE FROM auth_nonces WHERE expires_at <= ?", [now])?;
                c.execute("DELETE FROM proof_requests WHERE expires_at <= ?", [now])?;
                c.execute("DELETE FROM eravon_logins WHERE expires_at <= ?", [now])?;
                crate::shots::prune(c, now)?;
                crate::connect::prune(c, now)?;
                let s = c.execute("DELETE FROM sessions WHERE expires_at <= ?", [now])?;
                Ok::<_, anyhow::Error>((n, s))
            })
            .await;
        match res {
            Ok((n, s)) if n + s > 0 => tracing::info!(nonces = n, sessions = s, "expired sign-ins removed"),
            Ok(_) => {}
            Err(e) => tracing::error!("housekeeping: {e:#}"),
        }
        if !app.cfg.sample {
            match crate::images::prune_unreferenced(&app).await {
                Ok(0) => {}
                Ok(n) => tracing::info!(pictures = n, "pictures no listing names removed"),
                Err(e) => tracing::error!("removing unreferenced pictures: {e:#}"),
            }
        }
    }
}
