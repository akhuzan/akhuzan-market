//! Deployment configuration (`config.toml`).
//!
//! Any string value written as `env:NAME` is read from the environment variable NAME,
//! so the server secret, the backup key and the admin token can live in an environment
//! file outside the config.

use anyhow::{anyhow, bail, Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

use crate::consts;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    #[serde(default = "default_listen")]
    listen: String,
    data_dir: PathBuf,
    #[serde(default = "default_web_dir")]
    web_dir: PathBuf,
    #[serde(default)]
    fonts_dir: Option<PathBuf>,
    site_origin: String,
    secret: String,
    #[serde(default)]
    admin_token: String,
    #[serde(default = "default_admin_listen")]
    admin_listen: String,
    #[serde(default)]
    client_ip_header: String,
    #[serde(default)]
    connect_src: Vec<String>,
    #[serde(default)]
    sample: bool,
    #[serde(default = "default_trading")]
    trading: bool,
    #[serde(default)]
    buyer_proofs: bool,
    #[serde(default)]
    eravon_login: bool,
    #[serde(default)]
    eravon_open: bool,
    #[serde(default)]
    eravon_update: bool,
    #[serde(default)]
    eravon_web: String,
    #[serde(default)]
    preview_url: String,
    #[serde(default)]
    app_certs: Vec<String>,
    #[serde(default)]
    guild: Option<RawGuild>,
    /// `[chains.<key>]` tables, kept in file order: the order is the market's chain preference.
    #[serde(default)]
    chains: toml::Table,
    #[serde(default)]
    referrers: Vec<RawReferrer>,
    #[serde(default)]
    backup: RawBackup,
    #[serde(default)]
    notify: RawNotify,
    #[serde(default)]
    telegram: Option<RawTelegram>,
    #[serde(default)]
    mail: Option<RawMail>,
    #[serde(default)]
    support: RawSupport,
    #[serde(default)]
    judge: RawJudge,
    #[serde(default)]
    ai: Option<RawAi>,
    #[serde(default)]
    test: RawTest,
    #[serde(default)]
    rehearsal: Option<RawRehearsal>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNotify {
    #[serde(default)]
    contact: String,
    #[serde(default)]
    push_hosts: Vec<String>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMail {
    smtp: String,
    user: String,
    password: String,
    from: String,
    #[serde(default = "default_per_day")]
    per_day: i64,
}

impl std::fmt::Debug for RawMail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RawMail")
            .field("smtp", &self.smtp)
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

fn default_per_day() -> i64 {
    100
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAi {
    key: String,
    #[serde(default = "default_model")]
    model: String,
    #[serde(default = "default_effort")]
    effort: String,
    #[serde(default = "default_answers")]
    per_day: i64,
    #[serde(default)]
    api: String,
}

impl std::fmt::Debug for RawAi {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RawAi").field("model", &self.model).finish_non_exhaustive()
    }
}

fn default_model() -> String {
    "claude-sonnet-5-6".into()
}

fn default_effort() -> String {
    "medium".into()
}

fn default_answers() -> i64 {
    200
}

/// `[judge]`: who may read the originals of private orders in dispute.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawJudge {
    #[serde(default)]
    account: String,
}

/// `[support]`: whom a user may write to about using the site.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSupport {
    #[serde(default)]
    account: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    inbound: String,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTelegram {
    bot: String,
    token: String,
    #[serde(default)]
    api: String,
}

impl std::fmt::Debug for RawTelegram {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RawTelegram")
            .field("bot", &self.bot)
            .field("token", &"set")
            .field("api", &self.api)
            .finish()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBackup {
    #[serde(default = "default_backup_every")]
    every_hours: u64,
    #[serde(default = "default_backup_keep")]
    keep: usize,
    #[serde(default)]
    key: String,
}

impl Default for RawBackup {
    fn default() -> RawBackup {
        RawBackup {
            every_hours: default_backup_every(),
            keep: default_backup_keep(),
            key: String::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawGuild {
    address: String,
    name: String,
    name_en: String,
    rulings_url: Option<String>,
    premium_bps: Option<u64>,
    fee_bps: Option<u64>,
    fee_fixed: Option<String>,
    fee_min: Option<String>,
    fee_max: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawChain {
    id: u64,
    name: String,
    name_zh: String,
    short: String,
    short_zh: String,
    explorer: String,
    usdc: Option<String>,
    logs: Vec<String>,
    rpc: Vec<String>,
    #[serde(default)]
    browser_rpc: Vec<String>,
    board_from: Option<u64>,
    logic_from: Option<u64>,
    confirmations: Option<u64>,
    poll_secs: Option<u64>,
    tip_poll_ms: Option<u64>,
    eth_usd: Option<String>,
    op_stack: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawReferrer {
    address: String,
    name: String,
    #[serde(default)]
    declarations: Vec<RawDeclaration>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDeclaration {
    chain: u64,
    id: String,
    bps: u32,
    client_days: u32,
    from: String,
    until: String,
}

impl std::fmt::Debug for RawRehearsal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RawRehearsal")
    }
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRehearsal {
    token: String,
    #[serde(default)]
    confirm_due_secs: Option<i64>,
    #[serde(default)]
    expiry_due_secs: Option<[i64; 2]>,
    #[serde(default)]
    return_day_secs: Option<i64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTest {
    #[serde(default)]
    admit_unmarked: bool,
}

/// One chain the market reads.
#[derive(Debug, Clone)]
pub struct Chain {
    /// The `[chains.<key>]` name: mainnet, optimism, base, sepolia.
    pub key: String,
    pub id: u64,
    pub name: String,
    pub name_zh: String,
    pub short: String,
    pub short_zh: String,
    pub explorer: String,
    /// The settlement token, lowercase.
    pub usdc: String,
    /// Log-index endpoints: eth_getLogs over wide ranges, eth_blockNumber.
    pub logs: Vec<String>,
    /// Full nodes: eth_call, eth_getCode, eth_getBlockByNumber.
    pub rpc: Vec<String>,
    /// Public CORS-enabled nodes the browser reads the chain through.
    pub browser_rpc: Vec<String>,
    pub board_from: u64,
    pub logic_from: u64,
    /// Blocks below the latest that are taken as settled.
    pub confirmations: u64,
    pub poll_secs: u64,
    /// How often the blocks above the settled head are read for the market's events; 0: never.
    pub tip_poll_ms: u64,
    /// The chain's ETH/USD aggregator (spec §5.11); none: fees are given in ETH only.
    pub eth_usd: Option<String>,
    /// An OP Stack chain: fees carry a part for data posted to Ethereum.
    pub op_stack: bool,
}

#[derive(Debug, Clone)]
pub struct Guild {
    pub address: String,
    pub name: String,
    pub name_en: String,
    /// Where the guild publishes its rulings in full.
    pub rulings_url: String,
    /// The guild's quote for USDC orders, as it stands on chain: what a seller's deposit must
    /// cover when a case opens (the standby premium and the litigation fee, eravon.terms/1 §6.1).
    pub deposit: DepositRule,
}

/// deposit = amount × premium_bps ÷ 10000 + clamp(fee_fixed + amount × fee_bps ÷ 10000, fee_min, fee_max);
/// the three amounts in USDC's smallest unit, a zero min or max meaning none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepositRule {
    pub premium_bps: u64,
    pub fee_bps: u64,
    pub fee_fixed: String,
    pub fee_min: String,
    pub fee_max: String,
}

impl Default for DepositRule {
    /// The Akhuzan guild's quote: 2.5% standby premium, 5% litigation fee, no fixed part or bounds.
    fn default() -> DepositRule {
        DepositRule {
            premium_bps: 250,
            fee_bps: 500,
            fee_fixed: "0".into(),
            fee_min: "0".into(),
            fee_max: "0".into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Declaration {
    pub chain: u64,
    pub id: String,
    pub bps: u32,
    pub client_days: u32,
    pub from: String,
    pub until: String,
}

#[derive(Debug, Clone)]
pub struct Referrer {
    pub address: String,
    pub name: String,
    pub declarations: Vec<Declaration>,
}

/// Reminders (`[notify]`, `[telegram]`; spec §5.6).
#[derive(Clone, Debug)]
pub struct Notify {
    /// Who a push service may write to about this sender: a `mailto:` or `https:` address.
    pub contact: String,
    /// Origins taken as push services beside the browsers' own. For tests.
    pub push_hosts: Vec<String>,
    /// The market's bot. None: no Telegram reminders.
    pub telegram: Option<Telegram>,
}

/// A Telegram bot the operator made with BotFather.
#[derive(Clone)]
pub struct Telegram {
    /// Its user name, without the at sign.
    pub bot: String,
    pub token: String,
    /// The Bot API's origin.
    pub api: String,
}

impl std::fmt::Debug for Telegram {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Telegram")
            .field("bot", &self.bot)
            .field("token", &"set")
            .field("api", &self.api)
            .finish()
    }
}

fn parse_notify(n: RawNotify, t: Option<RawTelegram>, site_origin: &str) -> Result<Notify> {
    let contact = resolve(&n.contact)?.trim().to_string();
    let contact = match contact.as_str() {
        // The site itself, when it has an https address a push service takes.
        "" if site_origin.starts_with("https://") => site_origin.to_string(),
        "" => "mailto:postmaster@localhost".to_string(),
        c if (c.starts_with("mailto:") || c.starts_with("https://")) && c.len() <= 200 && c.bytes().all(|b| b.is_ascii_graphic()) => contact,
        _ => bail!("notify.contact is a mailto: or https: address"),
    };
    let mut push_hosts = Vec::new();
    for h in &n.push_hosts {
        push_hosts.push(parse_origin(&resolve(h)?).with_context(|| format!("notify.push_hosts {h}"))?);
    }
    let telegram = match t {
        None => None,
        Some(t) => {
            let bot = resolve(&t.bot)?.trim().trim_start_matches('@').to_string();
            if !(5..=32).contains(&bot.len()) || !bot.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                bail!("telegram.bot is the bot's user name: 5 to 32 letters, digits and underscores");
            }
            let token = resolve(&t.token)?.trim().to_string();
            let shaped = token.split_once(':').is_some_and(|(id, key)| {
                !id.is_empty()
                    && id.bytes().all(|b| b.is_ascii_digit())
                    && key.len() >= 20
                    && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            });
            if !shaped {
                bail!("telegram.token is the token BotFather gave: digits, a colon, then the key");
            }
            let api = match resolve(&t.api)?.trim() {
                "" => "https://api.telegram.org".to_string(),
                a => parse_origin(a).context("telegram.api")?,
            };
            Some(Telegram { bot, token, api })
        }
    };
    Ok(Notify { contact, push_hosts, telegram })
}

/// The help desk (`[support]`; spec §5.3): the account that answers on the site, and the address
/// for those who have no account. Either may be left out.
#[derive(Clone, Default)]
pub struct Support {
    pub account: Option<String>,
    pub email: Option<String>,
    /// What the program that hands letters to that address over proves itself with (spec
    /// §5.3.1); None: letters do not come to the desk's page.
    pub inbound: Option<String>,
}

impl std::fmt::Debug for Support {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Support")
            .field("account", &self.account)
            .field("email", &self.email)
            .field("inbound", &self.inbound.as_ref().map(|_| "set"))
            .finish()
    }
}

fn parse_support(s: RawSupport) -> Result<Support> {
    let account = match resolve(&s.account)?.trim() {
        "" => None,
        a => Some(crate::eth::parse_address(a).ok_or_else(|| anyhow!("support.account is not an address"))?),
    };
    let email = match resolve(&s.email)?.trim() {
        "" => None,
        e if crate::mail::address_ok(e) => Some(e.to_string()),
        _ => bail!("support.email is not an e-mail address"),
    };
    let inbound = match resolve(&s.inbound)?.trim() {
        "" => None,
        k if k.len() >= 32 => Some(k.to_string()),
        _ => bail!("support.inbound is at least 32 characters"),
    };
    if inbound.is_some() && (account.is_none() || email.is_none()) {
        bail!("support.inbound needs support.account and support.email");
    }
    Ok(Support { account, email, inbound })
}

fn parse_ai(a: RawAi) -> Result<crate::help::Ai> {
    let (key, model) = (resolve(&a.key)?.trim().to_string(), resolve(&a.model)?.trim().to_string());
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_graphic()) {
        bail!("ai.key is a key of the Claude API");
    }
    if model.is_empty() || !model.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.') {
        bail!("ai.model is a model's id, such as claude-sonnet-5-6");
    }
    if !["low", "medium", "high"].contains(&a.effort.as_str()) {
        bail!("ai.effort is low, medium or high");
    }
    if !(1..=1_000_000).contains(&a.per_day) {
        bail!("ai.per_day is 1 to 1000000");
    }
    let api = match resolve(&a.api)?.trim() {
        "" => "https://api.anthropic.com".to_string(),
        o => parse_origin(o).context("ai.api")?,
    };
    // The key and what visitors write never cross a network in the clear.
    if !api.starts_with("https://") && !api.starts_with("http://127.0.0.1:") {
        bail!("ai.api is an https origin");
    }
    Ok(crate::help::Ai {
        key,
        model,
        effort: a.effort,
        per_day: a.per_day,
        api,
    })
}

fn parse_mail(m: RawMail) -> Result<crate::mail::Mail> {
    let smtp = resolve(&m.smtp)?.trim().to_string();
    let (tls, rest) = match (smtp.strip_prefix("smtps://"), smtp.strip_prefix("smtp://")) {
        (Some(r), _) => (true, r),
        (_, Some(r)) => (false, r),
        _ => bail!("mail.smtp is smtps://<host>:<port>"),
    };
    let (host, port) = rest.split_once(':').unwrap_or((rest, "465"));
    let port: u16 = port.parse().context("mail.smtp: the port")?;
    if host.is_empty() || !host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') {
        bail!("mail.smtp is smtps://<host>:<port>");
    }
    // The password and the letters never cross a network in the clear.
    if !tls && host != "127.0.0.1" {
        bail!("mail.smtp without TLS is only for a server on 127.0.0.1; write smtps://");
    }
    let from = resolve(&m.from)?.trim().to_string();
    if !crate::mail::address_ok(&from) {
        bail!("mail.from is not an e-mail address");
    }
    let (user, password) = (resolve(&m.user)?.trim().to_string(), resolve(&m.password)?.trim().to_string());
    if user.is_empty() || password.is_empty() {
        bail!("mail.user and mail.password sign in to the mail service");
    }
    if !(5..=1_000_000).contains(&m.per_day) {
        bail!("mail.per_day is 5 to 1000000");
    }
    Ok(crate::mail::Mail {
        host: host.to_string(),
        port,
        tls,
        user,
        password,
        from,
        per_day: m.per_day,
    })
}

/// Backups (`[backup]`): a key to encrypt them with, how often, how many to keep.
#[derive(Clone)]
pub struct Backup {
    /// Hours between scheduled backups; 0 turns the schedule off.
    pub every_hours: u64,
    /// Backups kept in <data_dir>/backups; older ones are removed.
    pub keep: usize,
    /// 32 bytes. None: no key configured, so no backup can be made.
    pub key: Option<[u8; 32]>,
}

impl std::fmt::Debug for Backup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Backup")
            .field("every_hours", &self.every_hours)
            .field("keep", &self.keep)
            .field("key", &if self.key.is_some() { "set" } else { "none" })
            .finish()
    }
}

/// The configuration with `env:` values resolved and every value checked.
#[derive(Clone)]
pub struct Config {
    /// Address the HTTP interface listens on.
    pub listen: String,
    /// Database, images and published data files live here.
    pub data_dir: PathBuf,
    /// The static front end.
    pub web_dir: PathBuf,
    /// The fonts the share pictures are drawn with (spec §5.16); None: no such pictures.
    pub fonts_dir: Option<PathBuf>,
    /// Scheme and authority the site is reached at, without a trailing slash.
    pub site_origin: String,
    /// 32 bytes; every server key is derived from it (see `crypto::derive`).
    pub secret: [u8; 32],
    /// Bearer token for the admin listener. Empty: the admin listener does not start.
    pub admin_token: String,
    /// Loopback address of the admin listener (reached through an SSH tunnel).
    pub admin_listen: String,
    /// A header carrying the visitor's address, trusted only on requests whose TCP peer is
    /// loopback (a tunnel or reverse proxy on the same host). Empty: the peer is the visitor.
    pub client_ip_header: String,
    /// Extra origins allowed in the CSP connect-src (chain RPC endpoints the browser reads).
    pub connect_src: Vec<String>,
    /// Serve the ready-made sample data and read no chain (spec §十三).
    pub sample: bool,
    /// False: the site is a preview and hands out no way to pay (spec §十一). The chain itself
    /// is not locked by it: anyone can still open an order in Eravon from a listing on chain.
    pub trading: bool,
    /// True: an account can prove an Eravon address its own and review the orders of it (spec §七).
    /// It takes an Eravon that opens `eravon://prove?…` links.
    pub buyer_proofs: bool,
    /// True: an Eravon identity can sign in (spec §5.1). It takes an Eravon that opens
    /// `eravon://login?…` links.
    pub eravon_login: bool,
    /// Offer `eravon://receipt` links beside the receipts of paid orders: on once the Eravon
    /// most sellers have reads them (spec §5.8).
    pub eravon_open: bool,
    /// Write product packages in the form `eravon.goods.bundle/2`, whose drafts are numbered so
    /// that importing one again updates the item: on once the Eravon most sellers have reads it.
    pub eravon_update: bool,
    /// Where Eravon runs as a page for this site's buyers, `https://eravon.<site>`: the one other
    /// origin that may hand in and fetch receipts (spec §5.8). Empty: none.
    pub eravon_web: String,
    /// Where the sample edition of the site runs; the preview notice links to it. Empty: no link.
    pub preview_url: String,
    /// SHA-256 fingerprints of the certificates the Android app is signed with (`AA:BB:…`).
    pub app_certs: Vec<String>,
    pub guild: Guild,
    /// In preference order (the order of the config file).
    pub chains: Vec<Chain>,
    pub referrers: Vec<Referrer>,
    pub backup: Backup,
    pub notify: Notify,
    /// The service reminders by mail go through; None: the site sends no mail.
    pub mail: Option<crate::mail::Mail>,
    pub support: Support,
    /// The account of the judge's page (`[judge]`; spec §5.5.1); None: nobody opens it.
    pub judge: Option<String>,
    /// The model a visitor may ask about using the site; None: there is none to ask.
    pub ai: Option<crate::help::Ai>,
    /// TEST FACILITY: take postings without the market block or the guild as listings.
    pub admit_unmarked: bool,
    /// A site for rehearsals on test networks (spec §十五); None on every other site.
    pub rehearsal: Option<Rehearsal>,
}

/// What a rehearsal site has beside the ordinary one: a token for its state export, and
/// shorter times for the reminders, so a day's wait can be watched in minutes.
#[derive(Clone)]
pub struct Rehearsal {
    pub token: String,
    /// How long before the confirmation window ends the buyer is told, in seconds.
    pub confirm_due: i64,
    /// How long before an item expires its shop is told, the shorter first, in seconds.
    pub expiry_due: [i64; 2],
    /// How long a day is in the times a return allows (`returns`), in seconds.
    pub return_day: i64,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("listen", &self.listen)
            .field("data_dir", &self.data_dir)
            .field("web_dir", &self.web_dir)
            .field("fonts_dir", &self.fonts_dir)
            .field("site_origin", &self.site_origin)
            .field("admin_token", &if self.admin_token.is_empty() { "off" } else { "set" })
            .field("admin_listen", &self.admin_listen)
            .field("client_ip_header", &self.client_ip_header)
            .field("connect_src", &self.connect_src)
            .field("sample", &self.sample)
            .field("trading", &self.trading)
            .field("buyer_proofs", &self.buyer_proofs)
            .field("eravon_login", &self.eravon_login)
            .field("eravon_open", &self.eravon_open)
            .field("eravon_update", &self.eravon_update)
            .field("eravon_web", &self.eravon_web)
            .field("preview_url", &self.preview_url)
            .field("app_certs", &self.app_certs)
            .field("guild", &self.guild)
            .field("chains", &self.chains)
            .field("referrers", &self.referrers)
            .field("backup", &self.backup)
            .field("notify", &self.notify)
            .field("mail", &self.mail)
            .field("support", &self.support)
            .field("judge", &self.judge)
            .field("ai", &self.ai)
            .field("admit_unmarked", &self.admit_unmarked)
            .field("rehearsal", &self.rehearsal.is_some())
            .finish_non_exhaustive()
    }
}

fn default_listen() -> String {
    "127.0.0.1:8750".into()
}
fn default_web_dir() -> PathBuf {
    PathBuf::from("./web")
}
fn default_trading() -> bool {
    true
}

fn default_admin_listen() -> String {
    "127.0.0.1:8751".into()
}
fn default_backup_every() -> u64 {
    168
}
fn default_backup_keep() -> usize {
    8
}

pub fn resolve(v: &str) -> Result<String> {
    match v.strip_prefix("env:") {
        Some(name) => std::env::var(name).map_err(|_| anyhow!("environment variable {name} is not set")),
        None => Ok(v.to_string()),
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Config> {
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        Config::parse(&text).with_context(|| format!("in {}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Config> {
        let raw: Raw = toml::from_str(text)?;
        let site_origin = parse_origin(&resolve(&raw.site_origin)?).context("site_origin")?;
        let secret = parse_secret(&resolve(&raw.secret)?).context("secret")?;
        let admin_token = resolve(&raw.admin_token)?;
        if !admin_token.is_empty() && admin_token.len() < 16 {
            bail!("admin_token: use at least 16 characters, or leave it empty to turn the admin listener off");
        }
        let admin_listen = parse_loopback(&resolve(&raw.admin_listen)?).context("admin_listen")?;
        let client_ip_header = resolve(&raw.client_ip_header)?.trim().to_ascii_lowercase();
        if !client_ip_header.is_empty() && axum::http::HeaderName::from_bytes(client_ip_header.as_bytes()).is_err() {
            bail!("client_ip_header: {client_ip_header:?} is not a header name");
        }
        let backup = parse_backup(raw.backup, &secret).context("backup")?;
        let notify = parse_notify(raw.notify, raw.telegram, &site_origin)?;
        let mail = raw.mail.map(parse_mail).transpose()?;
        let support = parse_support(raw.support)?;
        let judge = match resolve(&raw.judge.account)?.trim() {
            "" => None,
            a => Some(crate::eth::parse_address(a).ok_or_else(|| anyhow!("judge.account is not an address"))?),
        };
        let ai = raw.ai.map(parse_ai).transpose()?;
        let mut connect_src = Vec::new();
        for s in &raw.connect_src {
            connect_src.push(parse_source(&resolve(s)?).with_context(|| format!("connect_src {s}"))?);
        }
        let guild = match raw.guild {
            Some(g) => {
                let d = DepositRule::default();
                let units = |name: &str, v: Option<String>, or: String| -> Result<String> {
                    let v = v.unwrap_or(or);
                    if !crate::num::is_dec(&v) {
                        bail!("guild.{name}: expected a whole number of USDC's smallest unit, in quotes");
                    }
                    Ok(v)
                };
                let bps = |name: &str, v: Option<u64>, or: u64| -> Result<u64> {
                    let v = v.unwrap_or(or);
                    if v > 10_000 {
                        bail!("guild.{name}: at most 10000");
                    }
                    Ok(v)
                };
                let rulings_url = match g.rulings_url {
                    Some(u) => parse_endpoint(&resolve(&u)?).context("guild.rulings_url")?,
                    None => consts::GUILD_RULINGS_URL.into(),
                };
                Guild {
                    address: crate::eth::parse_address(&g.address).ok_or_else(|| anyhow!("guild.address: expected 0x and 40 hexadecimal digits"))?,
                    name: g.name,
                    name_en: g.name_en,
                    rulings_url,
                    deposit: DepositRule {
                        premium_bps: bps("premium_bps", g.premium_bps, d.premium_bps)?,
                        fee_bps: bps("fee_bps", g.fee_bps, d.fee_bps)?,
                        fee_fixed: units("fee_fixed", g.fee_fixed, d.fee_fixed)?,
                        fee_min: units("fee_min", g.fee_min, d.fee_min)?,
                        fee_max: units("fee_max", g.fee_max, d.fee_max)?,
                    },
                }
            }
            None => Guild {
                address: consts::GUILD_ADDRESS.into(),
                name: consts::GUILD_NAME.into(),
                name_en: consts::GUILD_NAME_EN.into(),
                rulings_url: consts::GUILD_RULINGS_URL.into(),
                deposit: DepositRule::default(),
            },
        };
        let mut chains: Vec<Chain> = Vec::new();
        for (key, v) in raw.chains {
            let c: RawChain = v.try_into().with_context(|| format!("chains.{key}"))?;
            let chain = parse_chain(&key, c).with_context(|| format!("chains.{key}"))?;
            if chains.iter().any(|x| x.id == chain.id) {
                bail!("chains.{key}: chain id {} appears twice", chain.id);
            }
            chains.push(chain);
        }
        let mut referrers = Vec::new();
        for r in raw.referrers {
            referrers.push(parse_referrer(r)?);
        }
        let admit_unmarked = raw.test.admit_unmarked;
        if admit_unmarked {
            if let Some(c) = chains.iter().find(|c| consts::PRODUCTION_CHAIN_IDS.contains(&c.id)) {
                bail!(
                    "test.admit_unmarked cannot be on while chain {} ({}) is configured: it is for test networks only",
                    c.key,
                    c.id
                );
            }
        }
        let rehearsal = raw.rehearsal.map(|r| -> Result<Rehearsal> {
            if let Some(c) = chains.iter().find(|c| !consts::TEST_CHAIN_IDS.contains(&c.id)) {
                bail!("a rehearsal reads test networks only: chain {} ({}) is none", c.key, c.id);
            }
            if raw.sample {
                bail!("a rehearsal reads the chains: sample must be off");
            }
            let token = resolve(&r.token)?;
            if token.len() < 32 {
                bail!("token must be at least 32 characters; generate one with: openssl rand -hex 32");
            }
            let expiry_due = r.expiry_due_secs.unwrap_or(crate::notify::EXPIRY_DUE);
            if expiry_due[0] < 1 || expiry_due[1] <= expiry_due[0] {
                bail!("expiry_due_secs is [shorter, longer], in seconds");
            }
            Ok(Rehearsal {
                token,
                confirm_due: r.confirm_due_secs.unwrap_or(crate::notify::CONFIRM_DUE).max(1),
                expiry_due,
                return_day: r.return_day_secs.unwrap_or(86_400).max(1),
            })
        });
        let rehearsal = rehearsal.transpose().context("rehearsal")?;
        let preview_url = raw.preview_url.trim().trim_end_matches('/').to_string();
        if !preview_url.is_empty() && !(preview_url.starts_with("https://") || preview_url.starts_with("http://")) {
            bail!("preview_url is an http or https address");
        }
        let print = |c: &String| {
            c.len() == 95
                && c.split(':')
                    .all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b)))
        };
        if !raw.app_certs.iter().all(print) {
            bail!("app_certs are SHA-256 fingerprints: 32 upper-case hexadecimal pairs with colons between");
        }
        Ok(Config {
            listen: resolve(&raw.listen)?,
            data_dir: raw.data_dir,
            web_dir: raw.web_dir,
            fonts_dir: raw.fonts_dir.filter(|d| !d.as_os_str().is_empty()),
            site_origin,
            secret,
            admin_token,
            admin_listen,
            client_ip_header,
            connect_src,
            sample: raw.sample,
            trading: raw.trading,
            buyer_proofs: raw.buyer_proofs,
            eravon_login: raw.eravon_login,
            eravon_open: raw.eravon_open,
            eravon_update: raw.eravon_update,
            preview_url,
            eravon_web: match resolve(&raw.eravon_web)?.trim() {
                "" => String::new(),
                v => parse_origin(v).context("eravon_web")?,
            },
            app_certs: raw.app_certs,
            guild,
            chains,
            referrers,
            backup,
            notify,
            mail,
            support,
            judge,
            ai,
            admit_unmarked,
            rehearsal,
        })
    }

    /// The CSP connect-src beyond 'self': connect_src, then the origin of every chain's
    /// browser_rpc endpoint, each once.
    pub fn connect_origins(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let browser = self.chains.iter().flat_map(|c| c.browser_rpc.iter().map(|u| origin_of(u)));
        for o in self.connect_src.iter().cloned().chain(browser) {
            if !out.contains(&o) {
                out.push(o);
            }
        }
        out
    }

    pub fn chain(&self, id: u64) -> Option<&Chain> {
        self.chains.iter().find(|c| c.id == id)
    }

    /// `host[:port]` of the site origin: the domain line of the sign-in message.
    pub fn domain(&self) -> &str {
        self.site_origin.split_once("://").map(|(_, a)| a).unwrap_or(&self.site_origin)
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("akhuzan-market.db")
    }
    pub fn img_dir(&self) -> PathBuf {
        self.data_dir.join("img")
    }
    /// The market's Android app as people download it (spec §5.6.1).
    pub fn app_dir(&self) -> PathBuf {
        self.data_dir.join("app")
    }
    pub fn public_dir(&self) -> PathBuf {
        self.data_dir.join("public")
    }
    pub fn backup_dir(&self) -> PathBuf {
        self.data_dir.join("backups")
    }
}

/// `ip:port` with a loopback IP: the admin listener is never reachable from outside the host.
fn parse_loopback(v: &str) -> Result<String> {
    let addr: std::net::SocketAddr = v.trim().parse().map_err(|_| anyhow!("expected a loopback ip:port such as 127.0.0.1:8751"))?;
    if !addr.ip().is_loopback() {
        bail!("{addr} is not a loopback address; the admin listener is reached through an SSH tunnel, never directly");
    }
    Ok(addr.to_string())
}

fn parse_backup(b: RawBackup, secret: &[u8; 32]) -> Result<Backup> {
    if b.keep == 0 {
        bail!("keep must be at least 1");
    }
    if b.every_hours > 24 * 366 {
        bail!("every_hours must be at most a year (8784)");
    }
    let key = resolve(&b.key)?;
    let key = if key.trim().is_empty() {
        None
    } else {
        let k = parse_secret(&key).context("key")?;
        if &k == secret {
            bail!("key must differ from secret: a backup is kept apart from the server, and one leaked value must not open both");
        }
        Some(k)
    };
    Ok(Backup {
        every_hours: b.every_hours,
        keep: b.keep,
        key,
    })
}

fn parse_chain(key: &str, c: RawChain) -> Result<Chain> {
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
        bail!("a chain key is lowercase letters, digits and -");
    }
    let known = consts::known_chain(c.id);
    let usdc = match (c.usdc, known) {
        (Some(u), _) => crate::eth::parse_address(&u).ok_or_else(|| anyhow!("usdc: expected 0x and 40 hexadecimal digits"))?,
        (None, Some(k)) => k.usdc.to_string(),
        (None, None) => bail!("usdc is required for chain id {}", c.id),
    };
    let board_from = c
        .board_from
        .or(known.map(|k| k.board_from))
        .ok_or_else(|| anyhow!("board_from is required for chain id {}", c.id))?;
    let logic_from = c
        .logic_from
        .or(known.map(|k| k.logic_from))
        .ok_or_else(|| anyhow!("logic_from is required for chain id {}", c.id))?;
    let urls = |name: &str, list: Vec<String>, required: bool| -> Result<Vec<String>> {
        if required && list.is_empty() {
            bail!("{name}: give at least one endpoint");
        }
        list.iter()
            .map(|u| parse_endpoint(&resolve(u)?).with_context(|| format!("{name} {u}")))
            .collect()
    };
    let poll_secs = c.poll_secs.unwrap_or(known.map(|k| k.poll_secs).unwrap_or(consts::POLL_SECS_DEFAULT));
    if poll_secs == 0 {
        bail!("poll_secs must be at least 1");
    }
    let tip_poll_ms = c.tip_poll_ms.unwrap_or(1000);
    if tip_poll_ms != 0 && tip_poll_ms < 200 {
        bail!("tip_poll_ms must be 0 (off) or at least 200");
    }
    let eth_usd = match (c.eth_usd.as_deref(), known) {
        (Some(""), _) => None,
        (Some(a), _) => Some(crate::eth::parse_address(a).ok_or_else(|| anyhow!("eth_usd: expected 0x and 40 hexadecimal digits, or \"\" for none"))?),
        (None, Some(k)) => Some(k.eth_usd.to_string()),
        (None, None) => None,
    };
    Ok(Chain {
        key: key.to_string(),
        id: c.id,
        name: c.name,
        name_zh: c.name_zh,
        short: c.short,
        short_zh: c.short_zh,
        explorer: c.explorer.trim_end_matches('/').to_string(),
        usdc,
        logs: urls("logs", c.logs, true)?,
        rpc: urls("rpc", c.rpc, true)?,
        browser_rpc: urls("browser_rpc", c.browser_rpc, false)?,
        board_from,
        logic_from,
        confirmations: c
            .confirmations
            .unwrap_or(known.map(|k| k.confirmations).unwrap_or(consts::CONFIRMATIONS_DEFAULT)),
        poll_secs,
        tip_poll_ms,
        eth_usd,
        op_stack: c.op_stack.unwrap_or(known.is_some_and(|k| k.op_stack)),
    })
}

fn parse_referrer(r: RawReferrer) -> Result<Referrer> {
    let address = crate::eth::parse_address(&r.address).ok_or_else(|| anyhow!("referrers: {} is not an address", r.address))?;
    let mut declarations = Vec::new();
    for d in r.declarations {
        let id = d.id.to_ascii_lowercase();
        if id.len() != 66 || !id.starts_with("0x") || !id[2..].bytes().all(|b| b.is_ascii_hexdigit()) {
            bail!("referrers {address}: declaration id {} is not 0x and 64 hexadecimal digits", d.id);
        }
        if d.bps == 0 || d.bps > 10_000 {
            bail!("referrers {address}: bps must be 1 to 10000");
        }
        for t in [&d.from, &d.until] {
            if crate::db::parse_iso(t).is_none() {
                bail!("referrers {address}: {t} is not a time such as 2026-12-17T08:00:00Z");
            }
        }
        declarations.push(Declaration {
            chain: d.chain,
            id,
            bps: d.bps,
            client_days: d.client_days,
            from: d.from,
            until: d.until,
        });
    }
    Ok(Referrer {
        address,
        name: r.name,
        declarations,
    })
}

/// An http(s) URL with a host; anything after the authority is kept.
fn parse_endpoint(v: &str) -> Result<String> {
    let v = v.trim();
    let rest = v
        .strip_prefix("https://")
        .or_else(|| v.strip_prefix("http://"))
        .ok_or_else(|| anyhow!("expected an http or https URL"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || v.chars().any(|c| c.is_whitespace() || c.is_control()) {
        bail!("expected an http or https URL");
    }
    Ok(v.to_string())
}

/// The scheme and authority of an endpoint URL: what a CSP connect-src needs.
pub fn origin_of(url: &str) -> String {
    let (scheme, rest) = url.split_once("://").unwrap_or(("https", url));
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    format!("{scheme}://{}", authority.to_ascii_lowercase())
}

/// `http(s)://host[:port]`, nothing after the authority (a trailing slash is dropped).
pub fn parse_origin(v: &str) -> Result<String> {
    let v = v.trim().trim_end_matches('/');
    let Some((scheme, authority)) = v.split_once("://") else {
        bail!("expected https://host[:port]");
    };
    if scheme != "https" && scheme != "http" {
        bail!("scheme must be https or http");
    }
    let ok = !authority.is_empty() && authority.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'));
    if !ok {
        bail!("expected https://host[:port] with no path, query or user part");
    }
    Ok(format!("{scheme}://{}", authority.to_ascii_lowercase()))
}

fn parse_secret(v: &str) -> Result<[u8; 32]> {
    let v = v.trim();
    let v = v.strip_prefix("0x").unwrap_or(v);
    let bytes = crate::crypto::hex_decode(v).ok_or_else(|| anyhow!("expected 64 hexadecimal digits"))?;
    bytes
        .try_into()
        .map_err(|_| anyhow!("expected 32 bytes (64 hexadecimal digits); generate one with: openssl rand -hex 32"))
}

/// A CSP source expression for connect-src: a scheme and host, nothing that could end the directive.
fn parse_source(v: &str) -> Result<String> {
    let v = v.trim();
    let scheme_ok = ["https://", "http://", "wss://", "ws://"].iter().any(|p| v.starts_with(p));
    if !scheme_ok || v.chars().any(|c| c.is_whitespace() || c == ';' || c == ',' || c == '\'' || c.is_control()) {
        bail!("expected an origin such as https://rpc.example");
    }
    Ok(v.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "0011223344556677889900112233445566778899001122334455667788990011";

    fn base(extra: &str) -> String {
        format!("data_dir = \"/tmp/x\"\nsite_origin = \"https://Market.Example/\"\nsecret = \"{SECRET}\"\n{extra}")
    }

    #[test]
    fn parses_defaults() {
        let c = Config::parse(&base("")).unwrap();
        assert_eq!(c.listen, "127.0.0.1:8750");
        assert_eq!(c.site_origin, "https://market.example");
        assert_eq!(c.domain(), "market.example");
        assert_eq!(c.web_dir, PathBuf::from("./web"));
        assert!(c.admin_token.is_empty());
    }

    #[test]
    fn env_values() {
        std::env::set_var("AKHUZAN_TEST_SECRET", SECRET);
        let c = Config::parse(&base("").replace(SECRET, "env:AKHUZAN_TEST_SECRET")).unwrap();
        assert_eq!(c.secret[0], 0x00);
        assert_eq!(c.secret[1], 0x11);
        assert!(Config::parse(&base("").replace(SECRET, "env:AKHUZAN_TEST_MISSING")).is_err());
    }

    #[test]
    fn rejects_bad_values() {
        assert!(Config::parse(&base("").replace(SECRET, "abcd")).is_err());
        assert!(Config::parse(&base("").replace("https://Market.Example/", "https://m.example/path")).is_err());
        assert!(Config::parse(&base("").replace("https://Market.Example/", "ftp://m.example")).is_err());
        assert!(Config::parse(&base("connect_src = [\"https://a.example; script-src *\"]")).is_err());
        assert!(Config::parse(&base("admin_token = \"short\"")).is_err());
        assert!(Config::parse(&base("unknown = 1")).is_err());
        let c = Config::parse(&base("listen = \"127.0.0.1:9000\"\nconnect_src = [\"https://rpc.example\"]")).unwrap();
        assert_eq!(c.domain(), "market.example");
        assert_eq!(c.connect_src, vec!["https://rpc.example".to_string()]);
    }

    #[test]
    fn a_rehearsal_reads_test_networks_only() {
        let chain = |id: u64| {
            format!("[chains.x]\nid = {id}\nname = \"X\"\nname_zh = \"X\"\nshort = \"X\"\nshort_zh = \"X\"\nexplorer = \"https://x.example\"\nlogs = [\"https://l.example\"]\nrpc = [\"https://r.example\"]\n")
        };
        let with = |table: &str, id: u64| Config::parse(&base(&format!("{}\n[rehearsal]\n{table}", chain(id))));
        let token = format!("token = \"{}\"", "ab".repeat(16));
        for id in consts::TEST_CHAIN_IDS {
            let c = with(&token, id).unwrap();
            let r = c.rehearsal.unwrap();
            assert_eq!((r.confirm_due, r.expiry_due), (86_400, [86_400, 604_800]));
        }
        for id in consts::PRODUCTION_CHAIN_IDS {
            assert!(with(&token, id).is_err(), "{id}");
        }
        assert!(with("token = \"short\"", 84_532).is_err());
        let c = with(&format!("{token}\nconfirm_due_secs = 120\nexpiry_due_secs = [60, 300]"), 84_532).unwrap();
        assert_eq!(c.rehearsal.map(|r| (r.confirm_due, r.expiry_due)), Some((120, [60, 300])));
        assert!(Config::parse(&base(&chain(8453))).unwrap().rehearsal.is_none());
    }

    #[test]
    fn example_parses() {
        std::env::set_var("AKHUZAN_MARKET_SECRET", SECRET);
        std::env::set_var("AKHUZAN_MARKET_BACKUP_KEY", "77".repeat(32));
        let c = Config::parse(include_str!("../config.example.toml")).unwrap();
        assert_eq!(c.listen, "127.0.0.1:8750");
        assert_eq!(c.admin_listen, "127.0.0.1:8751");
        assert_eq!(c.client_ip_header, "cf-connecting-ip");
        assert_eq!((c.backup.every_hours, c.backup.keep, c.backup.key), (168, 8, Some([0x77; 32])));
        assert_eq!(c.domain(), "market.example");
        assert!(c.admin_token.is_empty());
        assert!(!c.sample && !c.admit_unmarked);
        assert_eq!(
            c.chains.iter().map(|x| (x.key.as_str(), x.id)).collect::<Vec<_>>(),
            vec![("mainnet", 1), ("optimism", 10), ("base", 8453)]
        );
        assert_eq!(c.chains.iter().map(|x| x.confirmations).collect::<Vec<_>>(), vec![2, 3, 30]);
        let base = c.chain(8453).unwrap();
        assert_eq!(base.usdc, "0x833589fcd6edb6e08f4c7c32d4f71b54bda02913");
        assert_eq!((base.board_from, base.logic_from, base.poll_secs), (75_678_669, 75_678_669, 2));
        assert_eq!(c.chains.iter().map(|x| x.poll_secs).collect::<Vec<_>>(), vec![6, 2, 2]);
        assert_eq!(c.guild.address, consts::GUILD_ADDRESS);
    }

    const SEPOLIA: &str = "[chains.sepolia]\nid = 11155111\nname = \"Sepolia\"\nname_zh = \"Sepolia\"\nshort = \"S\"\nshort_zh = \"S\"\n\
                           explorer = \"https://sepolia.etherscan.io/\"\nlogs = [\"https://logs.example/sepolia\"]\nrpc = [\"https://rpc.example\"]\n";

    #[test]
    fn chains_and_test_admission() {
        let c = Config::parse(&base(SEPOLIA)).unwrap();
        let s = &c.chains[0];
        assert_eq!((s.board_from, s.logic_from, s.confirmations), (12_419_355, 12_419_355, 2));
        assert_eq!(s.explorer, "https://sepolia.etherscan.io");
        assert!(
            Config::parse(&base(&format!("{SEPOLIA}[test]\nadmit_unmarked = true\n")))
                .unwrap()
                .admit_unmarked
        );
        let mainnet = SEPOLIA.replace("sepolia]", "mainnet]").replace("11155111", "1");
        let both = format!("{SEPOLIA}{mainnet}[test]\nadmit_unmarked = true\n");
        let e = Config::parse(&base(&both)).unwrap_err().to_string();
        assert!(e.contains("admit_unmarked"), "{e}");
        assert!(Config::parse(&base(&format!("{SEPOLIA}{}", SEPOLIA.replace("sepolia]", "again]")))).is_err());
        let unknown = SEPOLIA.replace("11155111", "31337");
        assert!(Config::parse(&base(&unknown)).is_err());
        let given = unknown.replace(
            "rpc = ",
            "usdc = \"0x1111111111111111111111111111111111111111\"\nboard_from = 5\nlogic_from = 6\nrpc = ",
        );
        let c = Config::parse(&base(&given)).unwrap();
        assert_eq!((c.chains[0].board_from, c.chains[0].confirmations, c.chains[0].poll_secs), (5, 12, 15));
        assert!(Config::parse(&base(&SEPOLIA.replace("logs = [\"https://logs.example/sepolia\"]", "logs = []"))).is_err());
        assert!(Config::parse(&base(&SEPOLIA.replace("https://rpc.example", "ftp://rpc.example"))).is_err());
        assert_eq!(origin_of("https://Rpc.Example:8545/v1/key"), "https://rpc.example:8545");
    }

    #[test]
    fn admin_backup_and_header_settings() {
        let c = Config::parse(&base("")).unwrap();
        assert_eq!(c.admin_listen, "127.0.0.1:8751");
        assert!(c.client_ip_header.is_empty());
        assert_eq!((c.backup.every_hours, c.backup.keep, c.backup.key), (168, 8, None));
        assert_eq!(Config::parse(&base("admin_listen = \"[::1]:9001\"")).unwrap().admin_listen, "[::1]:9001");
        for bad in ["0.0.0.0:8751", "192.168.1.5:8751", "localhost:8751", "127.0.0.1", "[::]:8751"] {
            let e = Config::parse(&base(&format!("admin_listen = \"{bad}\""))).unwrap_err();
            assert!(format!("{e:#}").contains("admin_listen"), "{bad}: {e:#}");
        }
        assert!(Config::parse(&base("client_ip_header = \"bad header\"")).is_err());
        let key = "88".repeat(32);
        let c = Config::parse(&base(&format!("[backup]\nkey = \"{key}\"\nevery_hours = 0\nkeep = 2\n"))).unwrap();
        assert_eq!((c.backup.every_hours, c.backup.keep, c.backup.key), (0, 2, Some([0x88; 32])));
        let same = Config::parse(&base(&format!("[backup]\nkey = \"{SECRET}\"\n"))).unwrap_err();
        assert!(format!("{same:#}").contains("differ from secret"), "{same:#}");
        assert!(Config::parse(&base("[backup]\nkey = \"abcd\"\n")).is_err());
        assert!(Config::parse(&base(&format!("[backup]\nkey = \"{key}\"\nkeep = 0\n"))).is_err());
        assert!(Config::parse(&base("[backup]\nkey = \"env:AKHUZAN_TEST_NO_SUCH_KEY\"\n")).is_err());
        assert!(Config::parse(&base("[backup]\nwhen = 1\n")).is_err());
        // The secret: exactly 32 bytes.
        assert!(Config::parse(&base("").replace(SECRET, &"ab".repeat(31))).is_err());
        assert!(Config::parse(&base("").replace(SECRET, &"ab".repeat(33))).is_err());
    }

    #[test]
    fn origin_with_port() {
        let c = Config::parse(&base("").replace("https://Market.Example/", "http://127.0.0.1:8750")).unwrap();
        assert_eq!(c.domain(), "127.0.0.1:8750");
    }
}
