//! The chain side at run time: one follower per chain, the publisher that derives and writes
//! the public files, the order deadline reader, the deposit readings, and the endpoints
//! /api/config, /api/health, /api/orders and /api/seller/<key>/listings (spec §十一).
//!
//! Orders have a second, faster layer. The followers store what has settled and the catalog
//! is derived from that alone. Beside them a tip reader per chain holds, in memory only, the
//! order events of the blocks above the settled head, read whole again every second; the
//! orders the endpoints answer with are the settled inputs with those events laid over
//! them, derived by the same code. Nothing of it is stored, so a reorganisation up there is
//! gone with the next read.
//! In sample mode (spec §十三) none of the chain tasks run and the endpoints answer from
//! the ready-made sample files.

use anyhow::{anyhow, bail, Context, Result};
use axum::extract::{Path, RawQuery, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::Notify;

use crate::app::App;
use crate::auth::Visitor;
use crate::config::{Chain, Config};
use crate::consts;
use crate::crypto::{hex_encode, sha256};
use crate::db::{self, iso};
use crate::derive::{self, Snapshot};
use crate::error::{ApiError, ApiResult};
use crate::eth;
use crate::index::{self, Follower, Net, TipRows};
use crate::listing::{self, Posting};
use crate::num;
use crate::publish::{self, Disk};

/// At most this many addresses in one /api/orders query.
pub const ORDERS_MAX_ADDRESSES: usize = 20;
/// Deposit readings are refreshed at most this often.
const STATE_EVERY: i64 = 60;
/// Order deadlines are read again after this long even when nothing happened.
const VIEWS_EVERY: i64 = 300;
/// Instance view reads per publisher pass.
const VIEWS_PER_PASS: usize = 64;

/// A code reading that said "not the standard's" is asked again after this long: a node a
/// block behind answers that for an instance it has not seen yet.
const CODE_RETRY: Duration = Duration::from_secs(3);
/// Code readings per tip read.
const CODE_PER_TICK: usize = 8;

pub struct Sample {
    catalog: Value,
    orders: Vec<Value>,
    /// The texts of the sample postings, by `<chain>:<terms hash>`.
    texts: Value,
}

/// What one chain's tip reader holds: the market's events above the settled head.
pub struct Tip {
    pub latest: u64,
    pub rows: TipRows,
    /// Instances opened up there whose code was read and is the standard's.
    pub code_ok: HashSet<String>,
}

/// The market as of the chains' newest blocks: the settled inputs with what the tip readers
/// hold laid over them, derived again. It answers the endpoints only; the published files
/// stay with the settled blocks.
pub struct Live {
    pub snap: Snapshot,
    /// (chain, instance) of orders with an event above the settled head.
    pub settling: HashSet<(u64, String)>,
    /// (chain, terms hash) of postings posted or revoked above the settled head.
    pub postings_settling: HashSet<(u64, String)>,
    /// The postings above the settled head.
    pub tip_postings: Vec<Posting>,
}

/// The market's share of the shared state.
pub struct Market {
    /// Endpoints by chain id; empty in sample mode.
    pub nets: BTreeMap<u64, Arc<Net>>,
    snapshot: RwLock<Option<Arc<Snapshot>>>,
    /// What the snapshot was derived from.
    settled: RwLock<Option<Arc<derive::Inputs>>>,
    tips: Mutex<BTreeMap<u64, Arc<Tip>>>,
    /// None while no tip reader holds anything: the snapshot's orders are the orders.
    live: RwLock<Option<Arc<Live>>>,
    /// One live derivation at a time, each from the state it finds.
    reliving: tokio::sync::Mutex<()>,
    /// Wakes the publisher: a round finished, a profile or a picture changed.
    pub poke: Notify,
    /// The judge has its page of shares open: read the guild's papers now, not at the next round.
    pub look: Notify,
    sample: Option<Sample>,
    /// How each background reading last went: (chain, what) to the time and the error, if any.
    /// Shown by a rehearsal site only.
    health: Mutex<BTreeMap<(u64, &'static str), Said>>,
}

/// The last time a background task tried, the last time it worked, and its last error.
#[derive(Clone, Debug, Default)]
pub struct Said {
    pub at: i64,
    pub ok_at: Option<i64>,
    pub error: Option<String>,
    pub error_at: Option<i64>,
}

impl Market {
    pub fn open(cfg: &Config) -> Result<Market> {
        let mut nets = BTreeMap::new();
        let mut sample = None;
        if cfg.sample {
            let dir = cfg.public_dir();
            let catalog: Value = read_json(&dir.join("catalog.json")).context("sample mode reads public/catalog.json from the data directory")?;
            let orders_file = cfg.data_dir.join("sample").join("orders.json");
            let orders = if orders_file.exists() {
                read_json(&orders_file)?["orders"].as_array().cloned().unwrap_or_default()
            } else {
                Vec::new()
            };
            let texts = read_json(&cfg.data_dir.join("sample").join("texts.json")).unwrap_or(Value::Null);
            sample = Some(Sample { catalog, orders, texts });
        } else {
            for c in &cfg.chains {
                nets.insert(c.id, Arc::new(Net::new(c)?));
            }
        }
        Ok(Market {
            nets,
            snapshot: RwLock::new(None),
            settled: RwLock::new(None),
            tips: Mutex::new(BTreeMap::new()),
            live: RwLock::new(None),
            reliving: tokio::sync::Mutex::new(()),
            poke: Notify::new(),
            look: Notify::new(),
            sample,
            health: Mutex::new(BTreeMap::new()),
        })
    }

    pub fn snapshot(&self) -> Option<Arc<Snapshot>> {
        self.snapshot.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn set_snapshot(&self, s: Arc<Snapshot>) {
        *self.snapshot.write().unwrap_or_else(|e| e.into_inner()) = Some(s);
    }

    fn settled(&self) -> Option<Arc<derive::Inputs>> {
        self.settled.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The orders of sample mode.
    pub fn sample_orders(&self) -> Option<&[Value]> {
        self.sample.as_ref().map(|s| s.orders.as_slice())
    }

    pub fn live(&self) -> Option<Arc<Live>> {
        self.live.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn tips(&self) -> BTreeMap<u64, Arc<Tip>> {
        self.tips.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Note how a background task went.
    pub fn said(&self, chain: u64, what: &'static str, error: Option<String>) {
        let now = db::now();
        let mut m = self.health.lock().unwrap_or_else(|e| e.into_inner());
        let s = m.entry((chain, what)).or_default();
        s.at = now;
        match error {
            None => s.ok_at = Some(now),
            Some(e) => (s.error, s.error_at) = (Some(e), Some(now)),
        }
    }

    pub fn told(&self) -> BTreeMap<(u64, &'static str), Said> {
        self.health.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Ask the publisher to run now (no-op in sample mode, where nothing is derived).
    pub fn changed(&self) {
        self.poke.notify_one();
    }
}

fn read_json(path: &std::path::Path) -> Result<Value> {
    let b = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_slice(&b).with_context(|| format!("{} is not JSON", path.display()))
}

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/config", get(config))
        .route("/orders", get(orders))
        .route("/seller/{key}/listings", get(seller_listings))
        .route("/postings", get(postings))
        .route("/texts", get(texts))
        .route("/quotes", get(quotes))
}

/// Start the chain side: in sample mode, lay out the sample files and items; otherwise one
/// follower task per chain and the publisher. The first derivation runs before this
/// returns, so the endpoints have a snapshot from the first request on.
pub async fn start(app: &Arc<App>) -> Result<Vec<tokio::task::JoinHandle<()>>> {
    if let Some(s) = &app.market.sample {
        start_sample(app, s).await?;
        return Ok(Vec::new());
    }
    if app.cfg.chains.is_empty() {
        tracing::warn!("no chains configured and not in sample mode: no catalog is derived or published");
        return Ok(Vec::new());
    }
    if app.cfg.admit_unmarked {
        tracing::warn!("TEST FACILITY ON: test.admit_unmarked takes postings without the market block or the guild into the catalog");
    }
    let mut disk = Disk::default();
    let mut state = Readings::default();
    if let Err(e) = pass(app, &mut disk, &mut state).await {
        tracing::error!("deriving the catalog: {e:#}");
    }
    let mut tasks = Vec::new();
    for c in &app.cfg.chains {
        let Some(net) = app.market.nets.get(&c.id).cloned() else { continue };
        let a = app.clone();
        let mut f = Follower::new(c.clone(), net);
        tasks.push(tokio::spawn(async move { follow(a, &mut f).await }));
    }
    for c in app.cfg.chains.iter().filter(|c| c.tip_poll_ms > 0) {
        let Some(net) = app.market.nets.get(&c.id).cloned() else { continue };
        let (a, c) = (app.clone(), c.clone());
        tasks.push(tokio::spawn(async move { tip_follow(a, c, net).await }));
    }
    let a = app.clone();
    tasks.push(tokio::spawn(async move { publisher(a, disk, state).await }));
    Ok(tasks)
}

async fn follow(app: Arc<App>, f: &mut Follower) {
    let every = Duration::from_secs(f.chain.poll_secs);
    // Endpoints of another chain would fill the catalog with the wrong records: refuse them.
    loop {
        match crate::index::chain_ids(&f.net).await {
            Ok((a, b)) if a == f.chain.id && b == f.chain.id => break,
            Ok((a, b)) => {
                tracing::error!(
                    chain = f.chain.id,
                    "chains.{}: the logs endpoints answer chain id {a} and the rpc endpoints {b}; this chain is not read until the config is fixed",
                    f.chain.key
                );
                return;
            }
            Err(e) => {
                tracing::warn!(chain = f.chain.id, "checking the chain id: {e:#}");
                tokio::time::sleep(every).await;
            }
        }
    }
    loop {
        let t = std::time::Instant::now();
        match f.round(&app.store, &app.cfg, None).await {
            Ok(r) => {
                tracing::debug!(
                    chain = f.chain.id,
                    head = r.head,
                    latest = r.latest,
                    from = r.from,
                    ms = t.elapsed().as_millis() as u64,
                    "indexed"
                );
                app.market.changed();
                app.market.said(f.chain.id, "blocks", None);
                match f.look_into(&app.store).await {
                    Ok(true) => app.market.changed(),
                    Ok(false) => {}
                    Err(e) => tracing::warn!(chain = f.chain.id, "orders that ended unopened: {e:#}"),
                }
            }
            Err(e) => {
                tracing::warn!(chain = f.chain.id, "index round failed: {e:#}");
                app.market.said(f.chain.id, "blocks", Some(format!("{e:#}")));
            }
        }
        tokio::time::sleep(every).await;
    }
}

/// Read the blocks above the settled head for the market's events, again and again.
async fn tip_follow(app: Arc<App>, chain: Chain, net: Arc<Net>) {
    let every = Duration::from_millis(chain.tip_poll_ms);
    let mut times: HashMap<u64, i64> = HashMap::new();
    let mut code: HashMap<String, (bool, Instant)> = HashMap::new();
    let mut failing = false;
    loop {
        tokio::time::sleep(every).await;
        match tip_once(&app, &chain, &net, &mut times, &mut code).await {
            Ok(changed) => {
                app.market.said(chain.id, "tip", None);
                if failing {
                    tracing::info!(chain = chain.id, "reading the blocks above the settled head again");
                    failing = false;
                }
                if changed {
                    relive(&app).await;
                }
            }
            // Said once: at this pace an endpoint that is down would fill the log.
            Err(e) if !failing => {
                tracing::warn!(
                    chain = chain.id,
                    "reading the blocks above the settled head: {e:#}; the market shows as of the settled blocks until it answers"
                );
                failing = true;
            }
            Err(e) => app.market.said(chain.id, "tip", Some(format!("{e:#}"))),
        }
    }
}

/// One tip read. True when what the chain's reader holds changed.
async fn tip_once(app: &Arc<App>, chain: &Chain, net: &Arc<Net>, times: &mut HashMap<u64, i64>, code: &mut HashMap<String, (bool, Instant)>) -> Result<bool> {
    let (Some(settled), Some(snap)) = (app.market.settled(), app.market.snapshot()) else {
        return Ok(false);
    };
    let Some(head) = settled.heads.get(&chain.id).map(|h| h.block) else {
        return Ok(false);
    };
    let latest = net.logs.block_number().await.context("reading the latest block")?;
    let mut rows = if latest > head {
        index::tip_rows(net, chain.id, head + 1, latest, times).await?
    } else {
        TipRows::default()
    };
    // The market's own orders: opened under a listing record's terms (settled, or posted up
    // here) by that record's seller at its price (spec §四), from an address that holds the
    // standard's code.
    let mut records: HashMap<String, (String, String)> = snap
        .records
        .iter()
        .filter(|r| r.l.chain == chain.id)
        .map(|r| (r.l.terms_hash.clone(), (r.l.seller.clone(), r.l.amount.clone())))
        .collect();
    for p in &rows.postings {
        if !derive::is_record(&app.cfg, p) {
            continue;
        }
        if let Ok(l) = listing::read(p, &chain.usdc, &app.cfg.guild.address) {
            records.entry(l.terms_hash).or_insert((l.seller, l.amount));
        }
    }
    rows.opened
        .retain(|o| records.get(&o.terms_hash).is_some_and(|(s, a)| *s == o.seller && *a == o.amount));
    code.retain(|a, _| rows.opened.iter().any(|o| &o.instance == a));
    let now = Instant::now();
    let mut asked = 0;
    for o in &rows.opened {
        if settled.code_ok.contains_key(&(chain.id, o.instance.clone())) {
            continue;
        }
        let due = match code.get(&o.instance) {
            Some((true, _)) => false,
            Some((false, at)) => now.duration_since(*at) >= CODE_RETRY,
            None => true,
        };
        if due && asked < CODE_PER_TICK {
            asked += 1;
            let ok = index::standard_code(net, &o.instance).await.context("reading an instance's code")?;
            code.insert(o.instance.clone(), (ok, now));
        }
    }
    let good = |a: &str| match settled.code_ok.get(&(chain.id, a.to_string())) {
        Some(ok) => *ok,
        None => code.get(a).is_some_and(|(ok, _)| *ok),
    };
    rows.opened.retain(|o| good(&o.instance));
    let known: HashSet<&str> = snap
        .orders
        .iter()
        .filter(|o| o.chain == chain.id)
        .map(|o| o.instance.as_str())
        .chain(rows.opened.iter().map(|o| o.instance.as_str()))
        .collect();
    rows.logs.retain(|(a, _)| known.contains(a.as_str()));
    let code_ok: HashSet<String> = rows.opened.iter().map(|o| o.instance.clone()).collect();
    let mut tips = app.market.tips.lock().unwrap_or_else(|e| e.into_inner());
    let changed = tips.get(&chain.id).is_none_or(|t| t.rows != rows);
    tips.insert(chain.id, Arc::new(Tip { latest, rows, code_ok }));
    Ok(changed)
}

/// Lay what the tip readers hold over the settled inputs and derive the market again.
pub async fn relive(app: &Arc<App>) {
    let _one = app.market.reliving.lock().await;
    let Some(settled) = app.market.settled() else { return };
    let mut opened = Vec::new();
    let mut postings: Vec<Posting> = Vec::new();
    let mut revocations: Vec<(u64, String, String)> = Vec::new();
    let mut logs: Vec<(u64, String, derive::InstLog)> = Vec::new();
    let mut code_ok: Vec<(u64, String)> = Vec::new();
    for (chain, tip) in app.market.tips() {
        // Rows the followers have stored since are in the settled inputs already.
        let Some(head) = settled.heads.get(&chain).map(|h| h.block) else { continue };
        opened.extend(tip.rows.opened.iter().filter(|o| o.block > head).cloned());
        postings.extend(tip.rows.postings.iter().filter(|p| p.block > head).cloned());
        revocations.extend(
            tip.rows
                .revocations
                .iter()
                .filter(|r| r.0 > head)
                .map(|(_, _, s, t)| (chain, s.clone(), t.clone())),
        );
        logs.extend(tip.rows.logs.iter().filter(|(_, l)| l.block > head).map(|(a, l)| (chain, a.clone(), l.clone())));
        code_ok.extend(tip.code_ok.iter().map(|a| (chain, a.clone())));
    }
    let live = if opened.is_empty() && logs.is_empty() && postings.is_empty() && revocations.is_empty() {
        None
    } else {
        let cfg = app.cfg.clone();
        let made = tokio::task::spawn_blocking(move || {
            let mut inp = (*settled).clone();
            let mut settling = HashSet::new();
            let mut postings_settling = HashSet::new();
            for p in &postings {
                postings_settling.insert((p.chain, p.key.clone()));
            }
            inp.postings.extend(postings.iter().cloned());
            for (chain, seller, terms) in revocations {
                postings_settling.insert((chain, terms.clone()));
                inp.revoked.insert((chain, seller, terms));
            }
            for (chain, a) in code_ok {
                inp.code_ok.entry((chain, a)).or_insert(true);
            }
            for o in opened {
                settling.insert((o.chain, o.instance.clone()));
                inp.opened.push(o);
            }
            for (chain, a, l) in logs {
                settling.insert((chain, a.clone()));
                inp.logs.entry((chain, a)).or_default().push(l);
            }
            Live {
                snap: derive::derive(&cfg, &inp),
                settling,
                postings_settling,
                tip_postings: postings,
            }
        })
        .await;
        match made {
            Ok(l) => Some(Arc::new(l)),
            Err(e) => {
                tracing::error!("deriving the market as of the newest blocks: {e}");
                None
            }
        }
    };
    *app.market.live.write().unwrap_or_else(|e| e.into_inner()) = live;
}

async fn publisher(app: Arc<App>, mut disk: Disk, mut state: Readings) {
    let secs = app.cfg.chains.iter().map(|c| c.poll_secs).min().unwrap_or(10).clamp(1, 10);
    loop {
        tokio::select! {
            _ = app.market.poke.notified() => {}
            _ = tokio::time::sleep(Duration::from_secs(secs)) => {}
        }
        if let Err(e) = pass(&app, &mut disk, &mut state).await {
            tracing::error!("publishing: {e:#}");
        }
    }
}

/// When state.json was last read, and for which funds.
#[derive(Default)]
pub struct Readings {
    at: i64,
    funds: BTreeMap<u64, BTreeSet<String>>,
}

/// Derive, record new review rows, sync the items table, write the files, read deadlines
/// and deposits that are due.
pub async fn pass(app: &Arc<App>, disk: &mut Disk, state: &mut Readings) -> Result<()> {
    let (cfg, held) = (app.cfg.clone(), app.originals.clone());
    let (inp, snap) = app
        .store
        .read(move |c| {
            let mut inp = derive::load(c)?;
            inp.originals = held;
            let snap = derive::derive(&cfg, &inp);
            Ok::<_, anyhow::Error>((inp, snap))
        })
        .await?;
    let snap = Arc::new(snap);
    let (a, s) = (app.clone(), snap.clone());
    let mut d = std::mem::take(disk);
    let (d, written) = app
        .store
        .write(move |c| {
            let tx = c.transaction()?;
            {
                let mut st = tx.prepare("INSERT OR IGNORE INTO reviews (key, seller, item, status, codes, note, at) VALUES (?,?,?,?,?,?,?)")?;
                for r in &s.new_reviews {
                    st.execute(params![r.key, r.seller, r.item, r.status, r.codes.join(","), r.note, r.at])?;
                }
                sync_items(&tx, &s)?;
            }
            // On a rehearsal site with the switch on, what waits passes now; the next pass shows it.
            let passed = crate::rehearsal::pass_waiting(&a, &tx)?;
            if passed > 0 {
                a.market.changed();
            }
            let told = crate::notify::from_snapshot(&a, &tx, &s, db::now())?;
            if told > 0 {
                tracing::info!(notes = told, "reminders queued");
            }
            let mut owed = crate::referrals::wanted(&s, db::now());
            owed.extend(crate::referrals::promoted(&tx, &s, db::now())?);
            let queued = crate::referrals::enqueue(&tx, &owed, db::now())?;
            if queued > 0 {
                tracing::info!(notes = queued, "referral client notes queued");
            }
            tx.commit()?;
            let written = if s.ready {
                let reviews: Vec<derive::ReviewRow> = derive::load_reviews(c)?.into_values().collect();
                publish::publish(&a, c, &mut d, &s, &reviews)?
            } else {
                0
            };
            Ok::<_, anyhow::Error>((d, written))
        })
        .await?;
    *disk = d;
    if written > 0 {
        tracing::info!(files = written, items = snap.item_rows.len(), "published");
    }
    app.market.set_snapshot(snap.clone());
    *app.market.settled.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(inp));
    // The settled head moved or a review changed: the live orders follow.
    relive(app).await;
    if let Err(e) = refresh_views(app, &snap).await {
        tracing::warn!("reading order deadlines: {e:#}");
    }
    // Deposits are read every minute, and at once when the catalog names a new fund: an item is
    // payable only while its seller's covers a case.
    let funds = wanted_funds(&snap);
    if snap.ready && (db::now() - state.at >= STATE_EVERY || funds != state.funds) {
        match write_state(app, &funds).await {
            Ok(()) => {
                state.at = db::now();
                state.funds = funds;
            }
            Err(e) => tracing::warn!("reading deposits: {e:#}"),
        }
    }
    Ok(())
}

/// The `items` table follows the catalog: public items on sale, everything else off sale
/// (rows stay, so a conversation keeps its item's title).
fn sync_items(c: &Connection, s: &Snapshot) -> Result<()> {
    // A key that signed in as an account and names that same account in its postings is its shop
    // already: both halves are the one key, so there is nothing left to link by hand.
    let own: BTreeSet<&str> = s
        .records
        .iter()
        .filter(|r| r.block.as_ref().is_some_and(|b| b.account.as_deref() == Some(r.l.seller.as_str())))
        .map(|r| r.l.seller.as_str())
        .collect();
    for a in own {
        c.execute(
            "INSERT OR IGNORE INTO account_sellers (account, seller, created_at) SELECT address, address, ?2 FROM accounts
             WHERE address = ?1 AND NOT EXISTS (SELECT 1 FROM key_lineage WHERE old = ?1)",
            params![a, db::now()],
        )?;
    }
    c.execute("UPDATE items SET on_sale = 0", [])?;
    let mut st = c.prepare(
        "INSERT INTO items (id, seller, account, title, image_sha, on_sale) VALUES (?,?,?,?,?,1)
         ON CONFLICT (id) DO UPDATE SET seller = excluded.seller, account = excluded.account, title = excluded.title,
           image_sha = excluded.image_sha, on_sale = 1",
    )?;
    for r in &s.item_rows {
        st.execute(params![r.id, r.seller, r.account, r.title, r.image_sha])?;
    }
    Ok(())
}

fn word(v: u64) -> String {
    format!("{v:064x}")
}

/// Read deadlines for open orders whose history changed or whose reading is old.
async fn refresh_views(app: &Arc<App>, snap: &Snapshot) -> Result<()> {
    // Only these two show a deadline.
    let open: Vec<derive::Order> = snap
        .orders
        .iter()
        .filter(|o| o.status == "opened" || o.status == "delivered")
        .cloned()
        .collect();
    if open.is_empty() {
        return Ok(());
    }
    let keys: Vec<(u64, String)> = open.iter().map(|o| (o.chain, o.instance.clone())).collect();
    let stored: HashMap<(u64, String), (String, i64)> = app
        .store
        .read(move |c| {
            let mut st = c.prepare("SELECT sig, read_at FROM order_views WHERE chain = ? AND address = ?")?;
            let mut out = HashMap::new();
            for (chain, a) in keys {
                if let Some(v) = st.query_row(params![chain as i64, a], |r| Ok((r.get(0)?, r.get(1)?))).optional()? {
                    out.insert((chain, a), v);
                }
            }
            Ok::<_, anyhow::Error>(out)
        })
        .await?;
    let now = db::now();
    let due: Vec<&derive::Order> = open
        .iter()
        .filter(|o| match stored.get(&(o.chain, o.instance.clone())) {
            Some((sig, at)) => *sig != o.sig || now - at >= VIEWS_EVERY,
            None => true,
        })
        .take(VIEWS_PER_PASS)
        .collect();
    let status_sel = consts::selector("status()");
    let seat_sel = consts::selector("seatOf(bytes32,uint64)");
    let mut rows = Vec::new();
    for o in due {
        let Some(net) = app.market.nets.get(&o.chain) else { continue };
        let read = async {
            let st = num::words(&net.rpc.eth_call(&o.instance, &status_sel).await?).ok_or_else(|| anyhow!("status() answered malformed"))?;
            if st.len() < 16 {
                bail!("status() answered {} words", st.len());
            }
            let seats = num::word_u64(&st[1]).ok_or_else(|| anyhow!("status().seats out of range"))?;
            let claimed = num::word_u64(&st[6]).unwrap_or(0);
            let mut accepted = 0;
            if seats > 0 {
                let data = format!("{seat_sel}{}{}", o.case_id.trim_start_matches("0x"), word(seats - 1));
                accepted = num::seat_accepted(&net.rpc.eth_call(&o.instance, &data).await?).ok_or_else(|| anyhow!("seatOf answered malformed"))?;
            }
            // Times beyond any real clock are read as no time at all.
            let at = |t: u64, window: u64| (t != 0).then(|| t.checked_add(window).and_then(|x| i64::try_from(x).ok())).flatten();
            Ok::<_, anyhow::Error>((at(accepted, o.delivery_window), at(claimed, o.confirm_window)))
        };
        match read.await {
            Ok((d, c)) => rows.push((o.chain, o.instance.clone(), o.sig.clone(), d, c)),
            Err(e) => {
                // Unknowable for now: shown as null, read again on the next event or after a while.
                tracing::warn!(chain = o.chain, order = %o.instance, "reading deadlines: {e:#}");
                rows.push((o.chain, o.instance.clone(), o.sig.clone(), None, None));
            }
        }
    }
    if rows.is_empty() {
        return Ok(());
    }
    app.store
        .write(move |c| {
            let mut st = c.prepare("INSERT OR REPLACE INTO order_views (chain, address, sig, deliver_by, confirm_by, read_at) VALUES (?,?,?,?,?,?)")?;
            for (chain, a, sig, d, cb) in rows {
                st.execute(params![chain as i64, a, sig, d, cb, now])?;
            }
            Ok::<_, anyhow::Error>(())
        })
        .await
}

/// The deposit funds of every listing in the catalog, by chain.
fn wanted_funds(snap: &Snapshot) -> BTreeMap<u64, BTreeSet<String>> {
    let mut wanted: BTreeMap<u64, BTreeSet<String>> = BTreeMap::new();
    for it in snap.catalog["items"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        for ph in it["phases"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            for l in ph["listings"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
                if let (Some(chain), Some(fund)) = (l["chain"].as_u64(), l["fund"].as_str()) {
                    wanted.entry(chain).or_default().insert(fund.to_string());
                }
            }
        }
    }
    // Of every posting on show, each variant's and each phase's included.
    for r in snap.records.iter().filter(|r| r.shown) {
        wanted.entry(r.l.chain).or_default().insert(r.l.fund.clone());
    }
    // And of every quote on sale: a buying agent's deposit shows in the directory before
    // it has anything in the catalog.
    for r in snap.records.iter().filter(|r| r.on_sale && r.block.as_ref().is_some_and(|b| b.quote.is_some())) {
        wanted.entry(r.l.chain).or_default().insert(r.l.fund.clone());
    }
    wanted
}

/// state.json: each deposit fund's available amount, min(balance, allowance to the logic).
async fn write_state(app: &Arc<App>, wanted: &BTreeMap<u64, BTreeSet<String>>) -> Result<()> {
    // A fund a node did not answer for keeps its last reading: an item is payable by it.
    let path = app.cfg.public_dir().join("state.json");
    let last = read_json(&path).unwrap_or_default();
    let mut funds = Map::new();
    for (&chain, set) in wanted {
        let (Some(net), Some(cc)) = (app.market.nets.get(&chain), app.cfg.chain(chain)) else {
            continue;
        };
        let mut m = Map::new();
        for fund in set.iter().cloned() {
            let pad = format!("{:0>64}", fund.trim_start_matches("0x"));
            let logic = format!("{:0>64}", consts::LOGIC.trim_start_matches("0x"));
            let bal = net.rpc.eth_call(&cc.usdc, &format!("0x70a08231{pad}")).await;
            let alw = net.rpc.eth_call(&cc.usdc, &format!("0xdd62ed3e{pad}{logic}")).await;
            let w = |r: Result<String>| r.ok().and_then(|h| num::words(&h)).and_then(|w| w.first().map(num::word_dec));
            match (w(bal), w(alw)) {
                (Some(b), Some(a)) => {
                    m.insert(fund, json!({"available": num::dec_min(&b, &a)}));
                }
                _ => {
                    tracing::warn!(chain, fund = %fund, "a deposit fund could not be read");
                    let was = &last["funds"][chain.to_string()][&fund];
                    if was.is_object() {
                        m.insert(fund, was.clone());
                    }
                }
            }
        }
        funds.insert(chain.to_string(), Value::Object(m));
    }
    let d = &app.cfg.guild.deposit;
    let v = json!({
        "format": "akhuzan.market.state/1", "generated": iso(db::now()), "funds": funds,
        "deposit": {"premiumBps": d.premium_bps, "feeBps": d.fee_bps, "feeFixed": d.fee_fixed, "feeMin": d.fee_min, "feeMax": d.fee_max},
    });
    crate::images::write_atomic(&path, &publish::to_bytes(&v))
}

async fn start_sample(app: &Arc<App>, s: &Sample) -> Result<()> {
    let dir = app.cfg.public_dir();
    let profiles = read_json(&dir.join("profiles.json")).unwrap_or_else(|_| json!({"accounts": {}}));
    let mut disk = Disk::default();
    disk.put(&dir.join("search.json"), publish::to_bytes(&publish::search_json(&s.catalog, &profiles)))?;
    disk.put_items(&dir, &publish::item_files(&s.catalog))?;
    let accounts: HashMap<String, Option<String>> = s.catalog["sellers"]
        .as_array()
        .map(|v| {
            v.iter()
                .filter_map(|x| Some((x["address"].as_str()?.to_string(), x["account"].as_str().map(str::to_string))))
                .collect()
        })
        .unwrap_or_default();
    let rows: Vec<derive::ItemRow> = s.catalog["items"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .filter_map(|it| {
            let seller = it["seller"].as_str()?.to_string();
            Some(derive::ItemRow {
                id: it["id"].as_str()?.to_string(),
                account: accounts.get(&seller).cloned().flatten(),
                seller,
                title: it["title"].as_str().unwrap_or("").to_string(),
                image_sha: it["images"][0]["sha256"].as_str().map(str::to_string),
            })
        })
        .collect();
    let n = rows.len();
    // The sample shops' accounts name their seller keys, as the sample profiles say.
    let pairs: Vec<(String, String)> = profiles["accounts"]
        .as_object()
        .map(|m| {
            m.iter()
                .flat_map(|(a, p)| {
                    p["sellers"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default()
                        .into_iter()
                        .filter_map(move |k| Some((a.clone(), k.as_str()?.to_string())))
                })
                .collect()
        })
        .unwrap_or_default();
    app.store
        .write(move |c| {
            let tx = c.transaction()?;
            for (a, k) in &pairs {
                tx.execute(
                    "INSERT OR IGNORE INTO account_sellers (account, seller, created_at) VALUES (?,?,?)",
                    params![a, k, db::now()],
                )?;
            }
            sync_items(
                &tx,
                &Snapshot {
                    ready: true,
                    catalog: Value::Null,
                    item_rows: rows,
                    records: Vec::new(),
                    postings: Vec::new(),
                    orders: Vec::new(),
                    unopened: Vec::new(),
                    new_reviews: Vec::new(),
                    referrers: Vec::new(),
                },
            )?;
            tx.commit()?;
            Ok::<_, anyhow::Error>(())
        })
        .await?;
    tracing::info!(items = n, "sample mode: serving the sample catalog, no chain is read");
    Ok(())
}

async fn config(State(app): State<Arc<App>>) -> Json<Value> {
    let rpc: Map<String, Value> = app.cfg.chains.iter().map(|c| (c.id.to_string(), json!(c.browser_rpc))).collect();
    Json(
        json!({"siteOrigin": app.cfg.site_origin, "sample": app.cfg.sample, "trading": app.cfg.trading, "buyerProofs": app.cfg.buyer_proofs && !app.cfg.sample, "eravonLogin": app.cfg.eravon_login && !app.cfg.sample, "eravonOpen": app.cfg.eravon_open && !app.cfg.sample, "eravonUpdate": app.cfg.eravon_update && !app.cfg.sample, "previewUrl": app.cfg.preview_url, "transcriptSigner": app.signer.address, "app": !app.cfg.app_certs.is_empty(), "rehearsal": app.cfg.rehearsal.is_some(), "support": {"chat": app.cfg.support.account.is_some() && !app.cfg.sample, "email": app.cfg.support.email, "ai": crate::help::offered(&app)}, "rpc": rpc}),
    )
}

/// `{ok, version, chains: {<id>: {head, latest, behind}}}`.
pub async fn health(app: &Arc<App>) -> ApiResult<Value> {
    let rows: Vec<(i64, i64, i64)> = app
        .store
        .read(|c| {
            let mut st = c.prepare("SELECT chain, indexed, latest FROM chain_heads ORDER BY chain")?;
            let rows = st
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok::<_, ApiError>(rows)
        })
        .await?;
    let mut chains = Map::new();
    let tips = app.market.tips();
    if !app.cfg.sample {
        for c in &app.cfg.chains {
            let v = match rows.iter().find(|r| r.0 as u64 == c.id) {
                Some((_, head, latest)) => json!({"head": head, "latest": latest, "behind": (latest - head).max(0)}),
                None => json!({"head": null, "latest": null, "behind": null}),
            };
            let mut v = v;
            // The newest block the tip reader has read; null when it is off or has not read yet.
            v["tip"] = json!(tips.get(&c.id).map(|t| t.latest));
            chains.insert(c.id.to_string(), v);
        }
    }
    Ok(json!({"ok": true, "version": env!("CARGO_PKG_VERSION"), "chains": chains}))
}

/// What /api/orders is asked by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    Buyer,
    Seller,
    /// The order instances' own addresses.
    Order,
}

/// `buyer=a,b`, `seller=a` or `order=a,b`: what to look up by, and the addresses.
fn parse_orders_query(q: Option<String>) -> ApiResult<(By, Vec<String>)> {
    let q = q.unwrap_or_default();
    let mut side = None;
    for pair in q.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let by = match k {
            "buyer" => By::Buyer,
            "seller" => By::Seller,
            "order" => By::Order,
            _ => continue,
        };
        if side.is_some() {
            return Err(ApiError::form("give buyer, seller or order, once"));
        }
        let v = v.replace("%2C", ",").replace("%2c", ",");
        let mut list = Vec::new();
        for a in v.split(',').filter(|a| !a.is_empty()) {
            list.push(eth::parse_address(a).ok_or_else(|| ApiError::form(format!("{a} is not an address")))?);
        }
        side = Some((by, list));
    }
    let (by, list) = side.ok_or_else(|| ApiError::form("give buyer=<address,…>, seller=<address,…> or order=<address,…>"))?;
    if list.is_empty() {
        return Err(ApiError::form("no address given"));
    }
    if list.len() > ORDERS_MAX_ADDRESSES {
        return Err(ApiError::form(format!("at most {ORDERS_MAX_ADDRESSES} addresses")));
    }
    Ok((by, list))
}

/// The answer to /api/orders. Its ETag names the orders alone (`now` moves every second), so
/// a page asking again with If-None-Match gets 304 and no body while nothing happened.
fn orders_answer(headers: &HeaderMap, out: Vec<Value>) -> Response {
    tagged(headers, "orders", out)
}

/// `{"now", <key>: out}` with an ETag over `out`; `304` with no body when the asker has it.
pub(crate) fn tagged(headers: &HeaderMap, key: &str, out: Vec<Value>) -> Response {
    tagged_with(headers, vec![(key, Value::Array(out))])
}

/// The same with several parts, the ETag over all of them.
pub(crate) fn tagged_with(headers: &HeaderMap, parts: Vec<(&str, Value)>) -> Response {
    let body: Map<String, Value> = parts.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    let tag = format!("\"{}\"", &hex_encode(&sha256(&serde_json::to_vec(&body).unwrap_or_default()))[..32]);
    let etag = HeaderValue::from_str(&tag).unwrap_or(HeaderValue::from_static("\"0\""));
    let same = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.split(',').any(|t| t.trim() == tag));
    let mut res = if same {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        let mut body = body;
        body.insert("now".into(), json!(iso(db::now())));
        Json(Value::Object(body)).into_response()
    };
    res.headers_mut().insert(header::ETAG, etag);
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    res
}

async fn orders(State(app): State<Arc<App>>, headers: HeaderMap, RawQuery(q): RawQuery) -> ApiResult<Response> {
    let (by, list) = parse_orders_query(q)?;
    let field = match by {
        By::Buyer => "buyer",
        By::Seller => "seller",
        By::Order => "order",
    };
    if let Some(s) = &app.market.sample {
        let out: Vec<Value> = s
            .orders
            .iter()
            .filter(|o| o[field].as_str().is_some_and(|a| list.iter().any(|x| x == a)))
            .cloned()
            .collect();
        return Ok(orders_answer(&headers, out));
    }
    let snap = app.market.snapshot().ok_or_else(|| ApiError::from(anyhow!("no snapshot yet")))?;
    let live = app.market.live();
    let now_ = live.as_ref().map(|l| &l.snap).unwrap_or(&snap);
    // An order that ended before its case opened is its buyer's to see: the seller had none.
    let ended: HashMap<(u64, &str), bool> = now_.unopened.iter().map(|(o, paid)| ((o.chain, o.instance.as_str()), *paid)).collect();
    let mut mine: Vec<&derive::Order> = now_
        .orders
        .iter()
        .chain(now_.unopened.iter().filter(|_| by != By::Seller).map(|(o, _)| o))
        .filter(|o| {
            let a = match by {
                By::Buyer => &o.buyer,
                By::Seller => &o.seller,
                By::Order => &o.instance,
            };
            list.iter().any(|x| x == a)
        })
        .collect();
    mine.sort_by(|a, b| (b.events[0].time, b.chain, &b.instance).cmp(&(a.events[0].time, a.chain, &a.instance)));
    let keys: Vec<(u64, String)> = mine.iter().map(|o| (o.chain, o.instance.clone())).collect();
    // The shop as both sides name it, for an order whose shop has nothing in the catalog now.
    let named: HashMap<String, String> = mine
        .iter()
        .filter_map(|o| Some((o.seller.clone(), now_.named_by(&o.seller)?.to_string())))
        .collect();
    let (views, reviewed, steps, asked, shops) = app
        .store
        .read(move |c| {
            let mut shops: HashMap<String, Value> = HashMap::new();
            for (seller, account) in named {
                if crate::accounts::bound(c, &account, &seller)? {
                    if let Some(a) = crate::accounts::load(c, &account)? {
                        shops.insert(seller, json!({"address": a.address, "nickname": a.nickname, "avatar": a.avatar_url()}));
                    }
                }
            }
            let steps = crate::parcels::dates(c, &keys)?;
            let mut st = c.prepare("SELECT deliver_by, confirm_by FROM order_views WHERE chain = ? AND address = ?")?;
            let mut views = HashMap::new();
            for (chain, a) in keys {
                if let Some(v) = st
                    .query_row(params![chain as i64, a], |r| Ok((r.get::<_, Option<i64>>(0)?, r.get::<_, Option<i64>>(1)?)))
                    .optional()?
                {
                    views.insert((chain, a), v);
                }
            }
            Ok::<_, ApiError>((views, derive::reviewed_orders(c)?, steps, crate::originals::digest_asked(c)?, shops))
        })
        .await?;
    let now = crate::db::now();
    let out: Vec<Value> = mine
        .iter()
        .map(|o| {
            let key = (o.chain, o.instance.clone());
            let (d, c) = views.get(&key).copied().unwrap_or((None, None));
            let (d, c) = match o.status {
                "opened" => (d, None),
                "delivered" => (None, c),
                _ => (None, None),
            };
            let mut v = o.to_json(d, c, reviewed.contains(&key));
            // Its newest event is above the settled blocks: shown now, final once they settle.
            v["settling"] = json!(live.as_ref().is_some_and(|l| l.settling.contains(&key)));
            v["steps"] = json!(steps.get(&key).cloned().unwrap_or_default());
            v["digestAsked"] = json!(asked.contains(&key));
            // Who a private order was bought from is for its two parties.
            v["shop"] = shops.get(&o.seller).filter(|_| !o.hidden).cloned().unwrap_or(Value::Null);
            v["asks"] = json!(crate::returns::offered(
                crate::parcels::kind_in(now_, o),
                o.status,
                crate::returns::confirm_end(o),
                now
            ));
            if let Some(paid) = ended.get(&(o.chain, o.instance.as_str())) {
                v["unopened"] = json!({"paid": paid});
            }
            v
        })
        .collect();
    Ok(orders_answer(&headers, out))
}

async fn seller_listings(State(app): State<Arc<App>>, Path(key): Path<String>) -> ApiResult<Json<Value>> {
    let seller = eth::parse_address(&key).ok_or_else(|| ApiError::form("the seller key must be 0x and 40 hexadecimal digits"))?;
    if let Some(s) = &app.market.sample {
        let mut out = Vec::new();
        for it in s.catalog["items"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            if it["seller"].as_str() != Some(seller.as_str()) {
                continue;
            }
            for ph in it["phases"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
                for l in ph["listings"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
                    out.push(json!({
                        "item": it["id"], "chain": l["chain"], "termsHash": l["termsHash"], "title": ph["title"],
                        "postedAt": l["postedAt"], "onSale": true, "account": Value::Null, "settling": false,
                        "quote": Value::Null, "source": it["source"], "proofs": it["proofs"], "assurance": it["assurance"], "stopped": false,
                        "review": {"result": "pass", "codes": [], "note": "", "at": it["review"]["at"]},
                    }));
                }
            }
        }
        out.sort_by(|a, b| b["postedAt"].as_str().cmp(&a["postedAt"].as_str()));
        return Ok(Json(Value::Array(out)));
    }
    let snap = app.market.snapshot().ok_or_else(|| ApiError::from(anyhow!("no snapshot yet")))?;
    let live = app.market.live();
    let (views, settling) = match &live {
        Some(l) => (&l.snap.postings, Some(&l.postings_settling)),
        None => (&snap.postings, None),
    };
    Ok(Json(Value::Array(
        views
            .iter()
            .filter(|p| p.seller == seller)
            .map(|p| {
                let mut v = p.to_json();
                v["settling"] = json!(settling.is_some_and(|s| s.contains(&(p.chain, p.terms_hash.clone()))));
                v
            })
            .collect(),
    )))
}

/// `account=<address>&item=<the market block's item>`: as of the newest blocks, every posting
/// whose market block names both, with what it carries, for the sell page to check against
/// the package it made (spec §十一).
/// `?chain=<chain id>&terms=<terms hash>` → the three texts a posting's hashes are taken of,
/// byte for byte, so that anyone can take them again (spec §5.2): `goods` (null when only its
/// hash is on chain), `delivery` (the same) and `terms`, whose SHA-256 is the terms hash.
async fn texts(State(app): State<Arc<App>>, RawQuery(q): RawQuery) -> ApiResult<Json<Value>> {
    let (mut chain, mut terms) = (None, None);
    for pair in q.unwrap_or_default().split('&').filter(|p| !p.is_empty()) {
        match pair.split_once('=') {
            Some(("chain", v)) => chain = v.parse::<u64>().ok(),
            Some(("terms", v)) => {
                terms = Some(v.to_ascii_lowercase()).filter(|t| t.len() == 66 && t.starts_with("0x") && t[2..].bytes().all(|b| b.is_ascii_hexdigit()))
            }
            _ => return Err(ApiError::form("ask with chain=<chain id>&terms=<terms hash>")),
        }
    }
    let (Some(chain), Some(terms)) = (chain, terms) else {
        return Err(ApiError::form("ask with chain=<chain id>&terms=<terms hash>"));
    };
    let unknown = || ApiError::not_found("no such posting");
    if let Some(s) = &app.market.sample {
        return s.texts.get(format!("{chain}:{terms}")).cloned().map(Json).ok_or_else(unknown);
    }
    let live = app.market.live();
    let settled = app.market.settled();
    let tip: &[Posting] = live.as_ref().map(|l| l.tip_postings.as_slice()).unwrap_or(&[]);
    let ch = app.cfg.chain(chain).ok_or_else(unknown)?;
    let p = settled
        .iter()
        .flat_map(|i| i.postings.iter())
        .chain(tip.iter())
        .filter(|p| p.chain == chain && p.key == terms)
        .min_by_key(|p| (p.block, p.log_index))
        .ok_or_else(unknown)?;
    let l = listing::read(p, &ch.usdc, &app.cfg.guild.address).map_err(|_| unknown())?;
    let doc: Value = serde_json::from_slice(&p.document).map_err(anyhow::Error::from)?;
    Ok(Json(json!({"goods": l.goods, "delivery": l.delivery, "terms": doc["terms"]["inline_md"]})))
}

async fn postings(State(app): State<Arc<App>>, who: Visitor, headers: HeaderMap, RawQuery(q): RawQuery) -> ApiResult<Response> {
    let (mut account, mut item) = (None, None);
    for pair in q.unwrap_or_default().split('&').filter(|p| !p.is_empty()) {
        match pair.split_once('=') {
            Some(("account", v)) => account = eth::parse_address(v),
            Some(("item", v)) if listing::item_ok(v) => item = Some(v.to_string()),
            _ => return Err(ApiError::form("ask with account=<address>&item=<item>")),
        }
    }
    let (Some(account), Some(item)) = (account, item) else {
        return Err(ApiError::form("ask with account=<address>&item=<item>"));
    };
    if app.market.sample.is_some() {
        return Ok(tagged(&headers, "postings", Vec::new()));
    }
    let snap = app.market.snapshot().ok_or_else(|| ApiError::from(anyhow!("no snapshot yet")))?;
    let settled = app.market.settled();
    let live = app.market.live();
    let (views, settling) = match &live {
        Some(l) => (&l.snap.postings, Some(&l.postings_settling)),
        None => (&snap.postings, None),
    };
    let tip: &[Posting] = live.as_ref().map(|l| l.tip_postings.as_slice()).unwrap_or(&[]);
    // A document posted twice counts from its first posting (spec §3.1).
    let first = |chain: u64, terms: &str| -> Option<&Posting> {
        settled
            .iter()
            .flat_map(|i| i.postings.iter())
            .chain(tip.iter())
            .filter(|p| p.chain == chain && p.key == terms)
            .min_by_key(|p| (p.block, p.log_index))
    };
    let me = who.0.map(|a| a.address);
    let mut out = Vec::new();
    for v in views
        .iter()
        .filter(|v| v.account.as_deref().or(v.claims.as_deref()) == Some(account.as_str()))
        .filter(|v| match v.hidden {
            false => v.item.as_deref().and_then(|id| id.get(17..)) == Some(item.as_str()),
            // A private quote answers its agent alone.
            true => v.own_item.as_deref() == Some(item.as_str()) && me.as_deref() == Some(account.as_str()),
        })
    {
        let Some(p) = first(v.chain, &v.terms_hash) else { continue };
        let Some(ch) = app.cfg.chain(v.chain) else { continue };
        let Ok(mut l) = listing::read(p, &ch.usdc, &app.cfg.guild.address) else {
            continue;
        };
        l.reveal(&app.originals);
        let mut j = v.full_json();
        j["unlinked"] = json!(v.claims.is_some());
        j["account"] = json!(v.account.as_ref().or(v.claims.as_ref()));
        j["seller"] = json!(v.seller);
        j["tx"] = json!(p.tx);
        j["block"] = json!(p.block);
        j["settling"] = json!(settling.is_some_and(|s| s.contains(&(v.chain, v.terms_hash.clone()))));
        j["detail"] = carried(&l);
        out.push(j);
    }
    out.sort_by(|a, b| (a["chain"].as_u64(), a["block"].as_u64()).cmp(&(b["chain"].as_u64(), b["block"].as_u64())));
    Ok(tagged(&headers, "postings", out))
}

/// Requests one call for quotes may name.
const QUOTES_REFS_MAX: usize = 40;

/// `ref=<request number>,…`: the quotes that answer these buying requests, as of the newest
/// blocks, each ready to pay (spec §5.5). The number is known to the buyer and the agent it
/// went to; only postings whose block names that agent's account count, so nobody else can
/// put a quote into their conversation.
async fn quotes(State(app): State<Arc<App>>, who: Visitor, headers: HeaderMap, RawQuery(q): RawQuery) -> ApiResult<Response> {
    let numbers: Vec<String> = q
        .as_deref()
        .and_then(|q| q.strip_prefix("ref="))
        .map(|q| q.replace("%2C", ",").replace("%2c", ","))
        .map(|q| q.split(',').map(str::to_string).collect::<Vec<_>>())
        .filter(|l| l.len() <= QUOTES_REFS_MAX)
        .filter(|l| {
            l.iter()
                .all(|v| (16..=32).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
        })
        .ok_or_else(|| ApiError::form(format!("ask with ref=<request number>, up to {QUOTES_REFS_MAX} separated by commas")))?;
    if app.market.sample.is_some() {
        return Ok(tagged(&headers, "quotes", Vec::new()));
    }
    let me = who.0.map(|a| a.address);
    // Each request's agent: only that account's postings answer it. Of a price put to a want, also
    // what the buyer picked it at.
    let (a, m) = (app.clone(), me.clone());
    let (agents, picked): (HashMap<String, String>, HashMap<String, Value>) = app
        .store
        .read(move |c| {
            let (mut out, mut picked) = (HashMap::new(), HashMap::new());
            for n in numbers {
                if let Some((buyer, shop)) = crate::messages::request_sides(c, &n)? {
                    let side = m.as_ref().is_some_and(|m| *m == buyer || *m == shop);
                    if side && crate::wants::is_bid(c, &n)? {
                        let said = crate::messages::request_by(&a, c, &n)?.unwrap_or_default();
                        picked.insert(n.clone(), json!({"price": said["price"], "expired": false}));
                    }
                    out.insert(n, shop);
                }
            }
            Ok::<_, ApiError>((out, picked))
        })
        .await?;
    if agents.is_empty() {
        return Err(ApiError::not_found("no such request"));
    }
    let answers = |v: &derive::PostingView| {
        v.quote
            .as_ref()
            .and_then(|n| agents.get(n))
            // An agent sees its own quote from a key it has not linked, to be told so.
            .is_some_and(|a| v.account.as_ref() == Some(a) || (v.claims.as_ref() == Some(a) && me.as_ref() == Some(a)))
            // A private quote is for the two it is between.
            && (!v.hidden || app.originals.party(&v.goods_sha, me.as_deref()))
    };
    let snap = app.market.snapshot().ok_or_else(|| ApiError::from(anyhow!("no snapshot yet")))?;
    let settled = app.market.settled();
    let live = app.market.live();
    let (views, settling) = match &live {
        Some(l) => (&l.snap.postings, Some(&l.postings_settling)),
        None => (&snap.postings, None),
    };
    let tip: &[Posting] = live.as_ref().map(|l| l.tip_postings.as_slice()).unwrap_or(&[]);
    // The goods orders of the parcels these quotes send, for the rate they were promised.
    let parcels: Vec<(String, String)> = views
        .iter()
        .filter(|v| answers(v))
        .filter_map(|v| Some((v.ship["parcel"].as_str()?.to_string(), v.account.clone()?)))
        .collect();
    let inside: HashMap<String, Vec<(u64, String)>> = if parcels.is_empty() {
        HashMap::new()
    } else {
        app.store
            .read(move |c| {
                parcels
                    .into_iter()
                    .map(|(n, agent)| Ok((n.clone(), crate::parcels::orders_in(c, &n, &agent)?)))
                    .collect::<Result<_, ApiError>>()
            })
            .await?
    };
    let asked: Vec<(u64, String)> = views.iter().filter(|v| answers(v)).map(|v| (v.chain, v.terms_hash.clone())).collect();
    let whose: Vec<(String, String)> = views
        .iter()
        .filter(|v| answers(v))
        .filter_map(|v| Some((v.account.clone()?, v.seller.clone())))
        .collect();
    let (paid, unlinked) = app
        .store
        .read(move |c| {
            let mut unlinked = std::collections::HashSet::new();
            for (a, k) in whose {
                if a != k && !crate::accounts::bound(c, &a, &k)? {
                    unlinked.insert(k);
                }
            }
            Ok::<_, ApiError>((crate::receipts::paid_terms(c, &asked)?, unlinked))
        })
        .await?;
    let state = live.as_ref().map(|l| &l.snap).unwrap_or(&snap);
    let mut out = Vec::new();
    for v in views.iter().filter(|v| answers(v)) {
        let p = settled
            .iter()
            .flat_map(|i| i.postings.iter())
            .chain(tip.iter())
            .filter(|p| p.chain == v.chain && p.key == v.terms_hash)
            .min_by_key(|p| (p.block, p.log_index));
        let (Some(p), Some(ch)) = (p, app.cfg.chain(v.chain)) else { continue };
        let Ok(mut l) = listing::read(p, &ch.usdc, &app.cfg.guild.address) else {
            continue;
        };
        l.reveal(&app.originals);
        // A quote is for one order: once its case has opened there is nothing left to pay. One
        // refunded leaves the quote open again.
        let taken = state
            .orders
            .iter()
            .find(|o| o.chain == v.chain && o.terms_hash == v.terms_hash && o.outcome != Some("refunded"));
        // Paid, and the case not open yet: the shop has the buyer's receipt (spec §5.8).
        let waits = taken.is_none() && paid.contains(&(v.chain, v.terms_hash.clone()));
        // A key the agent has unlinked still answers for the orders paid with it, and quotes no
        // more: whoever holds it now may not be the agent. Only the agent sees such a quote.
        let cut = v.account.is_some() && unlinked.contains(&v.seller) && taken.is_none() && !waits;
        if cut && me != v.account {
            continue;
        }
        let mut j = v.full_json();
        // The goods text itself, for the buyer's browser to hash and compare with the chain's.
        j["original"] = json!(l.goods.as_ref().filter(|_| v.hidden));
        j["unlinked"] = json!(v.claims.is_some() || cut);
        j["account"] = json!(v.account.as_ref().or(v.claims.as_ref()));
        j["seller"] = json!(v.seller);
        j["tx"] = json!(p.tx);
        j["block"] = json!(p.block);
        j["settling"] = json!(settling.is_some_and(|s| s.contains(&(v.chain, v.terms_hash.clone()))));
        j["price"] = json!(num::price(&l.amount, consts::DECIMALS));
        j["amount"] = json!(l.amount);
        // The delivery terms as they stand on chain, for the buyer to read before paying.
        j["delivery"] = json!(l.delivery);
        // Which lines of the request it answers, counted from 1; null when the posting does not say.
        j["covers"] = json!(l.market.as_ref().ok().and_then(|b| b.covers.clone()));
        j["deliveryWindow"] = json!(l.delivery_window);
        j["confirmWindow"] = json!(l.confirm_window);
        j["expiry"] = json!(iso(l.expiry as i64));
        j["fund"] = json!(l.fund);
        // A freight quote beside what the goods orders' own rates make it (spec §5.13).
        j["agreed"] = match (v.ship["parcel"].as_str().and_then(|p| inside.get(p)), v.ship["weight"].as_u64()) {
            (Some(orders), Some(g)) => crate::parcels::agreed(state, orders, g as u32, &iso(v.time)[..10]),
            _ => v.quote.as_ref().and_then(|n| picked.get(n)).cloned().unwrap_or_default(),
        };
        j["parcelOrders"] = json!(v.ship["parcel"].as_str().and_then(|p| inside.get(p)).map(Vec::len));
        j["order"] = json!(taken.map(|o| o.instance.clone()));
        j["state"] = json!(taken.map(|o| o.state_json()));
        j["paid"] = json!(waits);
        // Payable while it is on sale, well formed and its seller is served.
        j["payLink"] = if taken.is_none() && !waits && !cut && v.claims.is_none() && v.on_sale && v.result != "invalid" && v.result != "reject" && !v.stopped {
            json!(l.pay_link())
        } else {
            Value::Null
        };
        out.push(j);
    }
    out.sort_by(|a, b| (b["postedAt"].as_str(), b["chain"].as_u64()).cmp(&(a["postedAt"].as_str(), a["chain"].as_u64())));
    Ok(tagged(&headers, "quotes", out))
}

/// What a posting carries, field by field, as the sell page compares it with its package.
fn carried(l: &listing::Listing) -> Value {
    let block = l.market.as_ref().ok().map(|b| {
        json!({
            "item": b.item, "category": b.category, "sub": b.sub, "shipFrom": b.ship_from, "delivery": if b.digital { "digital" } else { "physical" }, "account": b.account, "referrer": b.referrer, "limit": b.limit,
            "source": b.source_json(), "proofs": b.proofs, "quote": b.quote, "ship": b.ship_json(),
            "part": b.part.as_ref().map(|p| json!({
                "title": p.title, "options": p.options.iter().map(|(n, v)| json!({"name": n, "values": v})).collect::<Vec<_>>(),
                "id": p.id, "all": p.all, "pic": p.pic,
            })),
            "freight": b.freight.as_ref().map(|f| f.json()), "elsewhere": b.freight.as_ref().map(|f| if f.ask { "ask" } else { "no" }),
            "duty": b.freight.as_ref().and_then(|f| f.duty.as_deref()),
            "dutyNote": b.freight.as_ref().and_then(|f| f.duty_note.as_deref()),
        })
    });
    json!({
        "title": l.title,
        "description": l.description,
        "goodsOnBoard": l.goods.is_some(),
        "delivery": l.delivery,
        "deliverySha256": l.delivery_sha,
        "deliveryOnBoard": l.delivery.is_some(),
        "images": l.refs.images.iter().map(|i| i.sha256.clone()).collect::<Vec<_>>(),
        "amount": l.amount,
        "deliveryWindow": l.delivery_window,
        "confirmWindow": l.confirm_window,
        "openWindow": l.open_window,
        "buyerMayOpen": l.buyer_may_open,
        "tiers": l.tiers.iter().map(|t| json!({"bps": t.buyer_bps, "note": t.note})).collect::<Vec<_>>(),
        "series": l.series.as_ref().map(|s| json!({"stage": s.stage, "stages": s.stages})),
        "block": block,
        "tokenOk": l.token_ok,
        "guildOk": l.guild_ok,
        "textOk": l.text_ok,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders_query() {
        let a = "0x1111111111111111111111111111111111111111";
        let b = "0x2222222222222222222222222222222222222222";
        assert_eq!(
            parse_orders_query(Some(format!("buyer={a},{b}"))).unwrap(),
            (By::Buyer, vec![a.to_string(), b.to_string()])
        );
        assert_eq!(parse_orders_query(Some(format!("buyer={a}%2C{b}"))).unwrap().1.len(), 2);
        assert_eq!(parse_orders_query(Some(format!("seller={a}"))).unwrap(), (By::Seller, vec![a.to_string()]));
        assert_eq!(parse_orders_query(Some(format!("order={a},{b}"))).unwrap().0, By::Order);
        assert!(parse_orders_query(Some(format!("order={a}&buyer={b}"))).is_err());
        assert_eq!(parse_orders_query(Some(format!("seller={a},{b}"))).unwrap().1.len(), 2);
        assert!(parse_orders_query(Some(format!("buyer={a}&seller={b}"))).is_err());
        assert!(parse_orders_query(None).is_err());
        assert!(parse_orders_query(Some("buyer=0x12".into())).is_err());
        let many = vec![a; 21].join(",");
        assert!(parse_orders_query(Some(format!("buyer={many}"))).is_err());
    }
}
