//! Promoters and referrers (spec §十二).
//!
//! A **promoter** registers on the site: a signed-in account names the address its share is
//! to go to, one known to be its holder's (`proofs::holds`), and gets a link. Accounts that arrive by the link keep the promoter
//! (`accounts.referred_by`); when a listing of such an account passes review, its seller key
//! owes a client note under the promoter's declaration, once (`referrals::promoted`). A
//! promoter is not listed in the catalog and its address is shown to nobody but the sellers
//! it brought, on their own listing page.
//!
//! A **referrer** is one the guild has agreed terms with: entered here by hand
//! (`akhuzan-market referrer declare`) or in the config, listed in the catalog, and named by
//! sellers in the market block of what they list (`referrals::wanted`).
//!
//! Either way the guild posts the share declarations on chain in its own Galeed desk and
//! records them here; nothing is owed under a declaration that is not recorded.
//!
//! A promoter's own page shows what its link has brought (`figures`): the accounts that
//! arrived by it, the sellers among them with something on sale, the orders its client
//! notes cover and the share those orders owe it, read from what each order's `Closed` log
//! says the judge was paid.

use anyhow::{bail, Context, Result};
use axum::extract::{Path, State};
use axum::routing::get;
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

use crate::app::App;
use crate::auth::Auth;
use crate::config::{Config, Declaration, Referrer};
use crate::db::{self, iso};
use crate::derive::Snapshot;
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::eth;

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/me/promoter", get(mine).put(register).delete(withdraw))
        .route("/invite/{who}", get(invite))
}

fn declarations(c: &Connection, address: &str) -> rusqlite::Result<Vec<Declaration>> {
    let mut st =
        c.prepare("SELECT chain, id, bps, client_days, from_at, until_at FROM referrer_declarations WHERE address = ? ORDER BY chain, bps DESC, id")?;
    let rows = st.query_map([address], |r| {
        Ok(Declaration {
            chain: r.get::<_, i64>(0)? as u64,
            id: r.get(1)?,
            bps: r.get::<_, i64>(2)? as u32,
            client_days: r.get::<_, i64>(3)? as u32,
            from: r.get(4)?,
            until: r.get(5)?,
        })
    })?;
    rows.collect()
}

/// The promoters and what the guild has declared for each, nothing yet included.
pub fn promoters(c: &Connection) -> Result<std::collections::HashMap<String, Vec<Declaration>>> {
    let mut st = c.prepare("SELECT address FROM referrers WHERE promo = 1")?;
    let rows: Vec<String> = st.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let mut out = std::collections::HashMap::new();
    for address in rows {
        let ds = declarations(c, &address)?;
        out.insert(address, ds);
    }
    Ok(out)
}

/// Who a link names: a promoter's code, eight hexadecimal digits, or its address, which links
/// carried before there were codes.
pub fn inviter(who: &str) -> Option<String> {
    let who = who.trim().to_ascii_lowercase();
    let code = who.len() == 8 && who.bytes().all(|b| b.is_ascii_hexdigit());
    if code {
        Some(who)
    } else {
        eth::parse_address(&who)
    }
}

fn address_of(c: &Connection, who: &str) -> rusqlite::Result<Option<String>> {
    match who.len() {
        8 => c.query_row("SELECT address FROM referrers WHERE code = ?", [who], |r| r.get(0)).optional(),
        _ => Ok(eth::parse_address(who)),
    }
}

/// Record who brought an account: once, for good, and only while it is new to selling. One that
/// has listed something or declared itself an agent is nobody's to claim, and nobody brings
/// themselves.
pub fn claim(c: &Connection, account: &str, who: &str) -> rusqlite::Result<bool> {
    let Some(address) = inviter(who).map(|w| address_of(c, &w)).transpose()?.flatten() else {
        return Ok(false);
    };
    let n = c.execute(
        "UPDATE accounts SET referred_by = ?1 WHERE address = ?2 AND referred_by = '' AND address != ?1
           AND NOT EXISTS (SELECT 1 FROM referrers WHERE address = ?1 AND account = ?2)
           AND NOT EXISTS (SELECT 1 FROM items WHERE account = ?2)
           AND NOT EXISTS (SELECT 1 FROM agents WHERE account = ?2)",
        params![address, account],
    )?;
    Ok(n > 0)
}

/// Whoever a link is from, as the page it opens shows them: the name and picture of their
/// account and the last four of the address, never the address.
async fn invite(State(app): State<Arc<App>>, Path(who): Path<String>) -> ApiResult<Json<Value>> {
    let gone = || ApiError::not_found("no such invitation");
    let who = inviter(&who).ok_or_else(gone)?;
    let v = app
        .store
        .read(move |c| {
            let Some(address) = address_of(c, &who)? else { return Ok(None) };
            let account: Option<Option<String>> = c
                .query_row("SELECT account FROM referrers WHERE address = ?", [&address], |r| r.get(0))
                .optional()?;
            let Some(account) = account else { return Ok(None) };
            let a = match account {
                Some(a) => crate::accounts::load(c, &a)?,
                None => None,
            };
            let (name, picture) = match &a {
                Some(a) if !a.nickname.is_empty() => (a.nickname.clone(), a.avatar.clone()),
                Some(a) => (a.buyer_nickname.clone(), a.buyer_avatar.clone()),
                None => Default::default(),
            };
            Ok::<_, ApiError>(Some(
                json!({"nickname": name, "avatar": picture.as_deref().map(App::img_url), "tail": &address[address.len() - 4..]}),
            ))
        })
        .await?;
    Ok(Json(v.ok_or_else(gone)?))
}

/// The sellers a promoter brought that have listed or quoted something, counted by seller key.
fn sellers_of(c: &Connection, snap: Option<&Snapshot>, promoter: &str) -> Result<usize> {
    let Some(snap) = snap else { return Ok(0) };
    let l = crate::referrals::brought(c, snap)?;
    Ok(l.iter()
        .filter(|b| b.promoter == promoter)
        .map(|b| b.seller.as_str())
        .collect::<std::collections::HashSet<_>>()
        .len())
}

/// An order as the figures need it: chain, seller, buyer, when it opened, what its terminal
/// credited to the judge.
pub type OrderFact = (u64, String, String, i64, Option<u128>);

/// The market's orders as they stand now, the tip included.
fn order_facts(app: &App) -> Vec<OrderFact> {
    let (live, snap) = (app.market.live(), app.market.snapshot());
    let orders = live.as_ref().map(|l| &l.snap.orders).or(snap.as_ref().map(|s| &s.orders));
    orders
        .map(|os| {
            os.iter()
                .map(|o| (o.chain, o.seller.clone(), o.buyer.clone(), o.events[0].time, o.judge_paid))
                .collect()
        })
        .unwrap_or_default()
}

/// What a promoter's link has brought. `orders` are the orders its client notes cover: on
/// the note's chain, with the client a party, opened after the note was sent and within the
/// days the declaration promises each client; where a client has several notes on a chain
/// the earliest counts, as on chain. `due` is the declared share of what those orders'
/// terminals credited to the judge, in the token's units.
fn figures(c: &Connection, snap: Option<&Snapshot>, promoter: &str, orders: &[OrderFact]) -> Result<Value> {
    let accounts: i64 = c.query_row("SELECT COUNT(*) FROM accounts WHERE referred_by = ?", [promoter], |r| r.get(0))?;
    let mut st = c.prepare(
        "SELECT n.client, n.chain, n.bps, n.done_at, d.client_days FROM referral_notes n
         JOIN referrer_declarations d ON d.id = n.declaration
         WHERE n.referrer = ? AND n.promo = 1 AND n.status = 'done' AND n.done_at IS NOT NULL
         ORDER BY n.done_at, n.id",
    )?;
    let mut notes: std::collections::HashMap<(String, u64), (u128, i64, i64)> = std::collections::HashMap::new();
    let rows = st.query_map([promoter], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, i64>(1)? as u64,
            r.get::<_, i64>(2)? as u128,
            r.get::<_, i64>(3)?,
            r.get::<_, i64>(4)?,
        ))
    })?;
    for row in rows {
        let (client, chain, bps, at, days) = row?;
        notes.entry((client, chain)).or_insert((bps, at, at + days * 86_400));
    }
    let (mut count, mut due) = (0u64, 0u128);
    for (chain, seller, buyer, opened, paid) in orders {
        let note = [seller, buyer].into_iter().find_map(|party| notes.get(&(party.clone(), *chain)));
        let Some((bps, from, until)) = note else { continue };
        if opened <= from || opened > until {
            continue;
        }
        count += 1;
        due += paid.unwrap_or(0).saturating_mul(*bps) / 10_000;
    }
    Ok(json!({"accounts": accounts, "sellers": sellers_of(c, snap, promoter)?, "orders": count, "due": due.to_string()}))
}

/// The referrers entered by hand that the guild has declared for: what the catalog lists
/// beside the configured ones. Promoters are not listed.
pub fn listed(c: &Connection) -> Result<Vec<Referrer>> {
    let mut st = c.prepare("SELECT address, name FROM referrers WHERE promo = 0 ORDER BY address")?;
    let rows: Vec<(String, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::new();
    for (address, name) in rows {
        let declarations = declarations(c, &address)?;
        if !declarations.is_empty() {
            out.push(Referrer { address, name, declarations });
        }
    }
    Ok(out)
}

fn declaration_json(d: &Declaration) -> Value {
    json!({"chain": d.chain, "id": d.id, "bps": d.bps, "clientDays": d.client_days, "from": d.from, "until": d.until})
}

/// One registration as its owner sees it; `null` when the account has none.
fn view(c: &Connection, snap: Option<&Snapshot>, account: &str, orders: &[OrderFact]) -> Result<Value> {
    let row: Option<(String, i64, Option<String>)> = c
        .query_row(
            "SELECT address, created_at, code FROM referrers WHERE account = ? AND promo = 1",
            [account],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((address, at, code)) = row else {
        return Ok(json!({ "promoter": null }));
    };
    let mut st = c.prepare("SELECT id, tx FROM referrer_declarations WHERE address = ?")?;
    let txs: std::collections::HashMap<String, String> = st.query_map([&address], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    let ds: Vec<Value> = declarations(c, &address)?
        .iter()
        .map(|d| {
            let mut v = declaration_json(d);
            v["tx"] = txs.get(&d.id).filter(|t| !t.is_empty()).map(|t| json!(t)).unwrap_or(Value::Null);
            v
        })
        .collect();
    let mut p = figures(c, snap, &address, orders)?;
    p["address"] = json!(address);
    p["code"] = json!(code);
    p["at"] = json!(iso(at));
    p["bound"] = json!(crate::proofs::holds(c, account, &address)?);
    p["declarations"] = json!(ds);
    Ok(json!({ "promoter": p }))
}

async fn mine(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    let (a, orders, snap) = (auth.address, order_facts(&app), app.market.snapshot());
    Ok(Json(app.store.read(move |c| Ok::<_, ApiError>(view(c, snap.as_deref(), &a, &orders)?)).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegisterReq {
    address: String,
}

/// `{address}`: register the address the account's share goes to, the wallet or Eravon
/// identity the account signs in with or one it proved (`proofs`). It can change only while
/// the guild has declared nothing for it.
async fn register(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<RegisterReq>) -> ApiResult<Json<Value>> {
    let address = eth::parse_address(&req.address).ok_or_else(|| ApiError::form("the address must be 0x and 40 hexadecimal digits"))?;
    let (account, orders, snap) = (auth.address, order_facts(&app), app.market.snapshot());
    let out = app
        .store
        .write(move |c| {
            let tx = c.transaction()?;
            if !crate::proofs::holds(&tx, &account, &address)? {
                return Err(ApiError::forbidden("prove that this address is yours first"));
            }
            let held: Option<(Option<String>, i64)> = tx
                .query_row("SELECT account, promo FROM referrers WHERE address = ?", [&address], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .optional()?;
            if held.as_ref().is_some_and(|(a, promo)| *promo == 0 || a.as_ref().is_some_and(|a| *a != account)) {
                return Err(ApiError::form("this address is registered already"));
            }
            let own: Option<String> = tx
                .query_row("SELECT address FROM referrers WHERE account = ?", [&account], |r| r.get(0))
                .optional()?;
            let mut code: Option<String> = None;
            if let Some(old) = own.filter(|o| *o != address) {
                if !declarations(&tx, &old)?.is_empty() {
                    return Err(ApiError::form(
                        "the guild has posted declarations for the registered address; it can no longer change",
                    ));
                }
                // The link stays what it was, and whoever it brought comes along.
                code = tx.query_row("DELETE FROM referrers WHERE address = ? RETURNING code", [&old], |r| r.get(0))?;
                tx.execute("UPDATE accounts SET referred_by = ? WHERE referred_by = ?", params![address, old])?;
            }
            // A promoter whose account was deleted is taken up again by whoever registers its address.
            tx.execute(
                "INSERT INTO referrers (address, account, name, promo, created_at, code) VALUES (?,?,'',1,?,COALESCE(?, lower(hex(randomblob(4)))))
                 ON CONFLICT(address) DO UPDATE SET account = excluded.account",
                params![address, account, db::now(), code],
            )?;
            let v = view(&tx, snap.as_deref(), &account, &orders)?;
            tx.commit()?;
            Ok::<_, ApiError>(v)
        })
        .await?;
    Ok(Json(out))
}

/// Withdraw a registration the guild has not declared for.
async fn withdraw(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    let account = auth.address;
    app.store
        .write(move |c| {
            let own: Option<String> = c
                .query_row("SELECT address FROM referrers WHERE account = ?", [&account], |r| r.get(0))
                .optional()?;
            if let Some(address) = own {
                if !declarations(c, &address)?.is_empty() {
                    return Err(ApiError::form(
                        "the guild has posted declarations for this address; they stay on chain and cannot be withdrawn here",
                    ));
                }
                c.execute("DELETE FROM referrers WHERE address = ?", [&address])?;
            }
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(json!({ "promoter": null })))
}

/// The account is being deleted: an application goes with it; a declared referrer stays
/// listed (its declarations are on chain) without an owner.
pub fn forget(c: &Connection, account: &str) -> Result<()> {
    let own: Option<String> = c
        .query_row("SELECT address FROM referrers WHERE account = ?", [account], |r| r.get(0))
        .optional()?;
    if let Some(address) = own {
        if declarations(c, &address)?.is_empty() {
            c.execute("DELETE FROM referrers WHERE address = ?", [&address])?;
        } else {
            c.execute("UPDATE referrers SET account = NULL WHERE address = ?", [&address])?;
        }
    }
    Ok(())
}

pub const CLI_HELP: &str = "akhuzan-market referrer list [--status pending|active] [--json]
akhuzan-market referrer declare <address> --chain <id> --id <declaration id> --bps <1-10000> --client-days <days> --from <time> --until <time> [--tx <transaction hash>] [--name <name>]
akhuzan-market referrer undeclare <declaration id>
akhuzan-market referrer remove <address>

Promoters register on the site; referrers are the ones the guild has agreed terms with.
After posting a share declaration on chain (in the guild's Galeed desk), record it here with
`declare`. On a promoter's address: the sellers that arrived by its link owe client notes,
once each; the promoter stays unlisted. On an address nobody registered: a referrer is
entered by hand and listed in the catalog, and listings that name it owe client notes.
`list` marks each row promoter or referrer, and for a promoter says how many of its sellers
have listed or quoted something. The server reads a promoter's declarations from the chain by
itself; one that `undeclare` takes off the record stays off until it is declared again. `--tx` is the transaction the declaration was posted in; the
promoter's own page links to it. Times are like 2026-12-17T08:00:00Z. `remove` drops a row and what
was recorded for it here; what is on chain stays there.";

fn open(cfg: &Config) -> Result<Connection> {
    db::open_one(&cfg.db_path())
}

/// `akhuzan-market referrer …`.
pub fn run(cfg: &Config, args: &[String]) -> Result<()> {
    let (cmd, rest) = args.split_first().map(|(c, r)| (c.as_str(), r)).unwrap_or(("help", &[]));
    match cmd {
        "list" => {
            let want = rest.iter().position(|a| a == "--status").and_then(|i| rest.get(i + 1)).cloned();
            let json_out = rest.iter().any(|a| a == "--json");
            let c = open(cfg)?;
            let snap = crate::derive::derive(cfg, &crate::derive::load(&c)?);
            let mut st = c.prepare("SELECT address, COALESCE(account, ''), name, created_at, promo FROM referrers ORDER BY created_at, address")?;
            let rows: Vec<(String, String, String, i64, i64)> = st
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
                .collect::<rusqlite::Result<_>>()?;
            for (address, account, name, at, promo) in rows {
                let ds = declarations(&c, &address)?;
                let status = if ds.is_empty() { "pending" } else { "active" };
                if want.as_deref().is_some_and(|w| w != status) {
                    continue;
                }
                let kind = if promo == 1 { "promoter" } else { "referrer" };
                let sellers = if promo == 1 { sellers_of(&c, Some(&snap), &address)? } else { 0 };
                if json_out {
                    println!(
                        "{}",
                        json!({"address": address, "kind": kind, "account": account, "name": name, "at": iso(at), "status": status, "sellers": sellers,
                               "declarations": ds.iter().map(declaration_json).collect::<Vec<_>>()})
                    );
                    continue;
                }
                if promo == 1 {
                    println!("{address}  promoter  {status}  {}  {sellers} seller(s) trading", iso(at));
                } else {
                    println!("{address}  referrer  {status}  {}  {}", iso(at), crate::listing::visible(&name));
                }
                for d in &ds {
                    println!(
                        "    chain {}  {}  {} bps  {} days  {} to {}",
                        d.chain, d.id, d.bps, d.client_days, d.from, d.until
                    );
                }
            }
            Ok(())
        }
        "declare" => {
            let mut it = rest.iter();
            let address =
                eth::parse_address(it.next().context("name the referrer's address")?).context("the referrer's address must be 0x and 40 hexadecimal digits")?;
            let (mut chain, mut id, mut bps, mut days, mut from, mut until, mut name, mut posted) = (None, None, None, None, None, None, None, None);
            while let Some(a) = it.next() {
                let v = it.next().with_context(|| format!("{a} needs a value"))?;
                match a.as_str() {
                    "--chain" => chain = Some(v.parse::<u64>().context("--chain is a chain id")?),
                    "--id" => id = Some(v.to_ascii_lowercase()),
                    "--bps" => bps = Some(v.parse::<u32>().context("--bps is a number")?),
                    "--client-days" => days = Some(v.parse::<u32>().context("--client-days is a number of days")?),
                    "--from" => from = Some(v.clone()),
                    "--until" => until = Some(v.clone()),
                    "--name" => name = Some(crate::accounts::clean(v)),
                    "--tx" => posted = Some(v.to_ascii_lowercase()),
                    other => bail!("unknown argument {other}\n\n{CLI_HELP}"),
                }
            }
            let (chain, id, bps, days) = (
                chain.context("--chain is required")?,
                id.context("--id is required")?,
                bps.context("--bps is required")?,
                days.context("--client-days is required")?,
            );
            let (from, until) = (from.context("--from is required")?, until.context("--until is required")?);
            if cfg.chain(chain).is_none() {
                bail!("chain {chain} is not one of this market's");
            }
            if id.len() != 66 || !id.starts_with("0x") || !id[2..].bytes().all(|b| b.is_ascii_hexdigit()) {
                bail!("--id is 0x and 64 hexadecimal digits");
            }
            if bps == 0 || bps > 10_000 {
                bail!("--bps is 1 to 10000");
            }
            let posted = posted.unwrap_or_default();
            if !posted.is_empty() && (posted.len() != 66 || !posted.starts_with("0x") || !posted[2..].bytes().all(|b| b.is_ascii_hexdigit())) {
                bail!("--tx is 0x and 64 hexadecimal digits");
            }
            let (f, u) = (
                db::parse_iso(&from).context("--from is a time such as 2026-12-17T08:00:00Z")?,
                db::parse_iso(&until).context("--until is a time such as 2027-12-17T08:00:00Z")?,
            );
            if u <= f {
                bail!("--until is later than --from");
            }
            let c = open(cfg)?;
            c.execute(
                "INSERT OR IGNORE INTO referrers (address, account, name, created_at) VALUES (?, NULL, '', ?)",
                params![address, db::now()],
            )?;
            if let Some(n) = name {
                c.execute("UPDATE referrers SET name = ? WHERE address = ?", params![n, address])?;
            }
            c.execute(
                "INSERT OR REPLACE INTO referrer_declarations (id, address, chain, bps, client_days, from_at, until_at, created_at, tx) VALUES (?,?,?,?,?,?,?,?,?)",
                params![id, address, chain as i64, bps, days, from, until, db::now(), posted],
            )?;
            c.execute("DELETE FROM shares_off WHERE id = ?", [&id])?;
            println!("declared {address} chain {chain} {id} {bps} bps");
            Ok(())
        }
        "undeclare" => {
            let id = rest.first().context("name the declaration id")?.to_ascii_lowercase();
            let c = open(cfg)?;
            let n = c.execute("DELETE FROM referrer_declarations WHERE id = ?", [&id])?;
            if n == 0 {
                bail!("no such declaration recorded");
            }
            // It is on chain still: say not to take it up from there.
            c.execute("INSERT OR IGNORE INTO shares_off (id) VALUES (?)", [&id])?;
            println!("undeclared {id}");
            Ok(())
        }
        "remove" => {
            let address =
                eth::parse_address(rest.first().context("name the referrer's address")?).context("the address must be 0x and 40 hexadecimal digits")?;
            let c = open(cfg)?;
            c.execute("DELETE FROM referrer_declarations WHERE address = ?", [&address])?;
            let n = c.execute("DELETE FROM referrers WHERE address = ?", [&address])?;
            if n == 0 {
                bail!("no such referrer");
            }
            println!("removed {address}");
            Ok(())
        }
        _ => {
            println!("{CLI_HELP}");
            Ok(())
        }
    }
}
