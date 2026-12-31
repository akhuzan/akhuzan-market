//! What the guild has put on chain for those who bring sellers (spec §十二), read back from the
//! chain itself: its share declarations and the client notes under them are documents its
//! address publishes on Galeed's registry (`galeed.payout/1`), so nobody copies a number from
//! one program into another. And the judge's page of what is still to be put there.

use anyhow::{Context, Result};
use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use crate::app::App;
use crate::auth::Auth;
use crate::consts::{self, topic};
use crate::crypto::hex_encode;
use crate::db::{self, iso};
use crate::derive::Snapshot;
use crate::error::{ApiError, ApiResult};
use crate::eth::{keccak256, parse_address};
use crate::index::{parse_log, posted_document};
use crate::num;

const KIND: &str = "galeed.payout/1";
/// How often the guild's documents are read while anyone is owed any.
const EVERY: Duration = Duration::from_secs(30);
/// And no oftener than this while the judge looks on.
const AT_MOST: Duration = Duration::from_secs(3);
/// Notes on chain listed at most, newest first.
const DONE_MAX: usize = 60;

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/judge/shares", get(list))
}

/// A share or a client note, as the guild published it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Paper {
    /// A share declared to a broker, in one period per client: the only shape the market keeps.
    Share {
        broker: String,
        bps: u32,
        days: u32,
        from: i64,
        until: i64,
    },
    Client {
        declaration: String,
        client: String,
    },
}

/// Read one document of the guild's. None for whatever is not a share or a note the market keeps
/// a record of: another kind, another chain's, a share in several steps, or a replacement, which
/// stands only once the broker consents (the operator records those by hand).
pub fn paper(doc: &[u8], chain: u64, guild: &str) -> Option<Paper> {
    let v: Value = serde_json::from_slice(doc).ok()?;
    if v["kind"] != KIND || v["guild"] != guild {
        return None;
    }
    let address = |k: &str| parse_address(v[k].as_str()?);
    match v["act"].as_str()? {
        "referral" if v["chainId"].as_u64() == Some(chain) && v.get("replaces").is_none() => {
            let [step] = v["schedule"].as_array()?.as_slice() else { return None };
            let (from, until) = (v["from"].as_i64()?, v["until"].as_i64()?);
            let (bps, days) = (step["bps"].as_u64()?, step["days"].as_u64()?);
            (until > from && (1..=10_000).contains(&bps) && (1..=36_500).contains(&days)).then_some(Paper::Share {
                broker: address("broker")?,
                bps: bps as u32,
                days: days as u32,
                from,
                until,
            })
        }
        "client" => {
            let d = v["declaration"].as_str()?;
            (d.len() == 66 && d.starts_with("0x")).then_some(Paper::Client {
                declaration: d.to_ascii_lowercase(),
                client: address("client")?,
            })
        }
        _ => None,
    }
}

/// One paper with where it is on chain. `word` is the digest of its bytes: a declaration's number.
#[derive(Clone, Debug)]
pub struct Found {
    pub word: String,
    pub tx: String,
    pub at: i64,
    pub paper: Paper,
}

/// Record what was read. Returns how many rows changed.
///
/// A share counts for a promoter while no other of the same promoter's stands on that chain, so a
/// declaration sent twice asks for nothing twice; one the operator took off the record stays off.
pub fn record(c: &Connection, chain: u64, found: &[Found], now: i64) -> Result<usize> {
    let mut n = 0;
    for f in found {
        match &f.paper {
            Paper::Share {
                broker,
                bps,
                days,
                from,
                until,
            } => {
                let wanted: bool = c.query_row(
                    "SELECT EXISTS (SELECT 1 FROM referrers WHERE address = ?1 AND promo = 1)
                        AND NOT EXISTS (SELECT 1 FROM shares_off WHERE id = ?2)
                        AND NOT EXISTS (SELECT 1 FROM referrer_declarations WHERE address = ?1 AND chain = ?3 AND id != ?2 AND from_at <= ?4 AND until_at >= ?4)",
                    params![broker, f.word, chain as i64, iso(now)],
                    |r| r.get(0),
                )?;
                if wanted && *until >= now {
                    n += c.execute(
                        "INSERT OR IGNORE INTO referrer_declarations (id, address, chain, bps, client_days, from_at, until_at, created_at, tx) VALUES (?,?,?,?,?,?,?,?,?)",
                        params![f.word, broker, chain as i64, bps, days, iso(*from), iso(*until), now, f.tx],
                    )?;
                }
                c.execute("UPDATE referrer_declarations SET tx = ? WHERE id = ? AND tx = ''", params![f.tx, f.word])?;
            }
            Paper::Client { declaration, client } => {
                n += c.execute(
                    "UPDATE referral_notes SET status = 'done', tx = ?, error = NULL, done_at = ? WHERE client = ? AND declaration = ? AND chain = ? AND status != 'done'",
                    params![f.tx, f.at, client, declaration, chain as i64],
                )?;
            }
        }
    }
    Ok(n)
}

/// Read the guild's papers on every chain, again and again, while there is a promoter to declare
/// for or a note on its way.
pub async fn run(app: Arc<App>) {
    let mut failing = false;
    loop {
        tokio::time::sleep(AT_MOST).await;
        tokio::select! {
            _ = app.market.look.notified() => {}
            _ = tokio::time::sleep(EVERY) => {}
        }
        match round(&app).await {
            Ok(0) => failing = false,
            Ok(n) => {
                failing = false;
                tracing::info!(records = n, "shares and client notes read from the chain");
                app.market.changed();
            }
            Err(e) => {
                if !std::mem::replace(&mut failing, true) {
                    tracing::warn!("reading the guild's shares: {e:#}");
                }
            }
        }
    }
}

async fn round(app: &Arc<App>) -> Result<usize> {
    let heads: Vec<(u64, u64)> = app
        .store
        .read(|c| {
            let any: bool = c.query_row(
                "SELECT EXISTS (SELECT 1 FROM referrers WHERE promo = 1) OR EXISTS (SELECT 1 FROM referral_notes WHERE status != 'done')",
                [],
                |r| r.get(0),
            )?;
            if !any {
                return Ok(Vec::new());
            }
            Ok::<_, anyhow::Error>(
                c.prepare("SELECT chain, indexed FROM chain_heads")?
                    .query_map([], |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64)))?
                    .collect::<rusqlite::Result<_>>()?,
            )
        })
        .await?;
    let guild = app.cfg.guild.address.clone();
    let mut n = 0;
    for (chain, head) in heads {
        let (Some(net), Some(ch)) = (app.market.nets.get(&chain), app.cfg.chain(chain)) else {
            continue;
        };
        let filter = json!({"address": consts::REGISTRY, "topics": [topic(consts::SIG_PUBLISHED), format!("0x{:0>64}", &guild[2..])]});
        let logs = net
            .logs
            .logs(&net.rpc, &filter, ch.board_from.min(head), head)
            .await
            .with_context(|| format!("chain {chain}"))?;
        let mut found = Vec::new();
        for l in &logs {
            let Some(l) = parse_log(l) else { continue };
            // Nodes that answer loosely are not taken at their word: the registry's, the guild's, the document's own digest.
            let from_guild = l.topics.len() == 3 && num::word_address(&l.topics[1]).as_deref() == Some(guild.as_str());
            if l.address != consts::REGISTRY || !from_guild {
                continue;
            }
            let Some(doc) = posted_document(&l.data) else { continue };
            let word = format!("0x{}", hex_encode(&keccak256(&doc)));
            if word != num::word_hex(&l.topics[2]) {
                continue;
            }
            let Some(paper) = paper(&doc, chain, &guild) else { continue };
            let at = match l.time {
                Some(t) => t,
                None => net.rpc.block_time(l.block).await?,
            };
            found.push(Found { word, tx: l.tx, at, paper });
        }
        if !found.is_empty() {
            n += app
                .store
                .write(move |c| {
                    let tx = c.transaction()?;
                    let n = record(&tx, chain, &found, db::now())?;
                    tx.commit()?;
                    Ok::<_, anyhow::Error>(n)
                })
                .await?;
        }
    }
    Ok(n)
}

/// The guild's program counts as running this long after it last asked what is due, and has as
/// long to do a thing before the judge is reminded of it.
const PROGRAM_ALIVE: i64 = 40 * 60;

fn program_seen(c: &Connection) -> rusqlite::Result<Option<i64>> {
    c.query_row("SELECT seen_at FROM share_program", [], |r| r.get(0)).optional()
}

fn failure(c: &Connection, promoter: &str) -> rusqlite::Result<Option<String>> {
    c.query_row("SELECT error FROM share_failures WHERE promoter = ?", [promoter], |r| r.get(0))
        .optional()
}

/// What the guild's program is to declare (`GET /admin/shares`), and on whose behalf. Asking is
/// how the program shows that it runs.
pub fn due(c: &Connection, snap: Option<&Snapshot>, guild: &str, now: i64) -> Result<Value> {
    c.execute(
        "INSERT INTO share_program (one, seen_at) VALUES (1, ?1) ON CONFLICT (one) DO UPDATE SET seen_at = ?1",
        [now],
    )?;
    let lacking = match snap {
        Some(s) => crate::referrals::undeclared(c, s, now)?,
        None => Vec::new(),
    };
    let declare: Vec<Value> = lacking.iter().map(|l| json!({"promoter": l.promoter, "chains": l.chains})).collect();
    Ok(json!({"guild": guild, "terms": {"bps": consts::PROMO_BPS, "days": consts::PROMO_DAYS}, "declare": declare}))
}

/// The program could not make a promoter's declaration, or has made it after all.
pub fn failed(c: &Connection, promoter: &str, error: Option<&str>, now: i64) -> rusqlite::Result<()> {
    match error {
        Some(e) => c.execute(
            "INSERT INTO share_failures (promoter, error, at) VALUES (?1, ?2, ?3) ON CONFLICT (promoter) DO UPDATE SET error = ?2, at = ?3",
            params![promoter, e, now],
        )?,
        None => c.execute("DELETE FROM share_failures WHERE promoter = ?", [promoter])?,
    };
    Ok(())
}

/// What the judge's page lists: the shares to declare, the clients to add under them, and the
/// clients added.
fn view(c: &Connection, snap: Option<&Snapshot>, now: i64) -> Result<Value> {
    let lacking = match snap {
        Some(s) => crate::referrals::undeclared(c, s, now)?,
        None => Vec::new(),
    };
    let mut declare = Vec::new();
    for l in &lacking {
        declare.push(json!({"promoter": l.promoter, "chains": l.chains, "sellers": l.sellers, "since": iso(l.since), "error": failure(c, &l.promoter)?}));
    }
    let seen = program_seen(c)?;
    let mut st = c.prepare(
        "SELECT n.client, n.referrer, n.bps, n.chain, n.declaration, n.status, n.tx, n.error, n.created_at, n.done_at, n.promo FROM referral_notes n ORDER BY n.id",
    )?;
    let rows: Vec<Value> = st
        .query_map([], |r| {
            Ok(json!({
                "client": r.get::<_, String>(0)?, "referrer": r.get::<_, String>(1)?, "bps": r.get::<_, i64>(2)?, "chain": r.get::<_, i64>(3)?,
                "declaration": r.get::<_, String>(4)?, "status": r.get::<_, String>(5)?, "tx": r.get::<_, Option<String>>(6)?,
                "error": r.get::<_, Option<String>>(7)?, "at": iso(r.get(8)?), "doneAt": r.get::<_, Option<i64>>(9)?.map(iso), "promo": r.get::<_, bool>(10)?,
            }))
        })?
        .collect::<rusqlite::Result<_>>()?;
    // One client under one share is one thing to do, on however many chains.
    let mut groups: BTreeMap<(bool, String), Value> = BTreeMap::new();
    for row in rows {
        let done = row["status"] == "done";
        let one = (done, format!("{}{}{}", row["client"], row["referrer"], row["bps"]));
        let leg = json!({"chain": row["chain"], "tx": row["tx"]});
        let g = groups.entry(one).or_insert_with(|| {
            json!({"client": row["client"], "referrer": row["referrer"], "bps": row["bps"], "promo": row["promo"], "declaration": row["declaration"],
                   "at": row["at"], "doneAt": Value::Null, "error": Value::Null, "chains": []})
        });
        if let Some(a) = g["chains"].as_array_mut() {
            a.push(leg);
        }
        if !row["error"].is_null() {
            g["error"] = row["error"].clone();
        }
        if done {
            g["doneAt"] = row["doneAt"].clone();
        }
    }
    let (mut add, mut done) = (Vec::new(), Vec::new());
    for ((is_done, _), mut g) in groups {
        let client = g["client"].as_str().unwrap_or_default().to_string();
        let account: Option<String> = c
            .query_row(
                "SELECT account FROM account_sellers WHERE seller = ? ORDER BY created_at LIMIT 1",
                [&client],
                |r| r.get(0),
            )
            .optional()?;
        let who = crate::accounts::load(c, account.as_deref().unwrap_or(&client))?;
        g["nickname"] = json!(who.map(|a| a.nickname));
        if is_done { &mut done } else { &mut add }.push(g);
    }
    add.sort_by(|a: &Value, b| a["at"].as_str().cmp(&b["at"].as_str()));
    done.sort_by(|a: &Value, b| b["doneAt"].as_str().cmp(&a["doneAt"].as_str()));
    done.truncate(DONE_MAX);
    Ok(
        json!({"terms": {"bps": consts::PROMO_BPS, "days": consts::PROMO_DAYS}, "declare": declare, "add": add, "done": done,
             "program": seen.map(|t| json!({"seenAt": iso(t), "running": now - t < PROGRAM_ALIVE}))}),
    )
}

async fn list(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    crate::moderate::judge_only(&app, &auth)?;
    app.market.look.notify_one();
    let snap = app.market.snapshot();
    Ok(Json(app.store.read(move |c| Ok::<_, ApiError>(view(c, snap.as_deref(), db::now())?)).await?))
}

/// Tell the judge, once each, of a share to declare and of a client to add. While the guild's
/// program runs, what it is about to do is not worth a reminder: the judge hears of what it
/// failed at, of what it has left lying, and of the clients it has put on chain.
pub fn news(c: &Connection, snap: &Snapshot, judge: &str, now: i64) -> Result<usize> {
    let running = program_seen(c)?.is_some_and(|t| now - t < PROGRAM_ALIVE);
    let its = |since: i64, failed: bool| running && !failed && now - since < PROGRAM_ALIVE;
    let mut keys: Vec<(String, &str)> = Vec::new();
    for l in crate::referrals::undeclared(c, snap, now)? {
        let error = failure(c, &l.promoter)?;
        if !its(l.since, error.is_some()) {
            keys.push((
                format!("sd:{}:{:?}{}", l.promoter, l.chains, if error.is_some() { ":failed" } else { "" }),
                "share",
            ));
        }
    }
    let mut st = c.prepare(
        "SELECT client, referrer, bps, MIN(created_at), MAX(status = 'failed'), MIN(status = 'done'), MAX(done_at)
         FROM referral_notes WHERE created_at > ?1 OR done_at > ?1 GROUP BY client, referrer, bps",
    )?;
    let rows = st
        .query_map([now - 30 * 86_400], |r| {
            Ok((
                format!("{}:{}:{}", r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?),
                r.get::<_, i64>(3)?,
                r.get::<_, bool>(4)?,
                r.get::<_, bool>(5)?,
                r.get::<_, Option<i64>>(6)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (key, at, failed, done, done_at) in rows {
        if done {
            if running && done_at.is_some_and(|t| now - t < 86_400) {
                keys.push((format!("sx:{key}"), "share-done"));
            }
        } else if !its(at, failed) {
            keys.push((format!("sc:{key}{}", if failed { ":failed" } else { "" }), "share"));
        }
    }
    let mut n = 0;
    for (k, kind) in keys {
        n += crate::notify::queue(c, &k, judge, kind, "judge.html#shares", now)? as usize;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: &str = "0x540f1a70c94a37ea7432036e978d4eaaa5a8ae35";
    // As a guild's own Galeed put them on Base Sepolia, 2026-12-29.
    const SHARE: &str = r#"{"act":"referral","broker":"0x24eea0d33c5d9b8d18fc27236c4dee2a6781b1bc","chainId":84532,"from":1798541656,"guild":"0x540f1a70c94a37ea7432036e978d4eaaa5a8ae35","issued":1798541689,"kind":"galeed.payout/1","schedule":[{"bps":3000,"days":180}],"split":{},"until":1814093656}"#;
    const NOTE: &str = r#"{"act":"client","client":"0x49ad552ac39404b9c88e31cfa196a1191e649cca","declaration":"0x29e654a9072ffaf390657df7294263be3bcccb83a7e6aa0f6f83e56c45eb4a16","guild":"0x540f1a70c94a37ea7432036e978d4eaaa5a8ae35","issued":1798541721,"kind":"galeed.payout/1"}"#;
    const BROKER: &str = "0x24eea0d33c5d9b8d18fc27236c4dee2a6781b1bc";
    const CLIENT: &str = "0x49ad552ac39404b9c88e31cfa196a1191e649cca";

    #[test]
    fn papers_as_galeed_writes_them() {
        // The number Galeed gives a declaration is the digest of its bytes.
        let word = format!("0x{}", hex_encode(&keccak256(SHARE.as_bytes())));
        assert_eq!(word, "0x29e654a9072ffaf390657df7294263be3bcccb83a7e6aa0f6f83e56c45eb4a16");
        let share = Paper::Share {
            broker: BROKER.into(),
            bps: 3000,
            days: 180,
            from: 1_798_541_656,
            until: 1_814_093_656,
        };
        assert_eq!(paper(SHARE.as_bytes(), 84532, G), Some(share));
        assert_eq!(
            paper(NOTE.as_bytes(), 84532, G),
            Some(Paper::Client {
                declaration: word,
                client: CLIENT.into()
            })
        );
        for (doc, chain, guild) in [
            (SHARE.to_string(), 1, G),
            (SHARE.to_string(), 84532, BROKER),
            (SHARE.replace("payout/1", "payout/2"), 84532, G),
            (SHARE.replace(r#""days":180}"#, r#""days":180},{"bps":10}"#), 84532, G),
            (SHARE.replace(r#","days":180"#, ""), 84532, G),
            (SHARE.replace(r#""split""#, r#""replaces":"0x01","split""#), 84532, G),
            ("{".to_string(), 84532, G),
        ] {
            assert_eq!(paper(doc.as_bytes(), chain, guild), None, "{doc}");
        }
    }

    #[test]
    fn what_is_read_is_recorded_once() {
        let mut c = Connection::open_in_memory().unwrap();
        db::migrate(&mut c).unwrap();
        let now = 1_798_600_000;
        let found = |word: &str, doc: &str| Found {
            word: word.into(),
            tx: format!("tx-{word}"),
            at: now - 5,
            paper: paper(doc.as_bytes(), 84532, G).unwrap(),
        };
        let word = "0x29e654a9072ffaf390657df7294263be3bcccb83a7e6aa0f6f83e56c45eb4a16";
        let count = |c: &Connection| c.query_row("SELECT COUNT(*) FROM referrer_declarations", [], |r| r.get::<_, i64>(0)).unwrap();
        // Nobody registered that address here: not the market's business.
        assert_eq!(record(&c, 84532, &[found(word, SHARE)], now).unwrap(), 0);
        c.execute("INSERT INTO referrers (address, promo, created_at) VALUES (?, 1, 0)", [BROKER])
            .unwrap();
        assert_eq!(record(&c, 84532, &[found(word, SHARE)], now).unwrap(), 1);
        // Read again, or sent twice: one stands.
        assert_eq!(record(&c, 84532, &[found(word, SHARE), found("0xsecond", SHARE)], now).unwrap(), 0);
        assert_eq!(count(&c), 1);
        // The note goes on record with the time the chain gives it, and once.
        c.execute(
            "INSERT INTO referral_notes (chain, declaration, bps, client, item, referrer, promo, status, error, created_at) VALUES (84532, ?, 3000, ?, 'i', ?, 1, 'failed', 'E', 1)",
            [word, CLIENT, BROKER],
        )
        .unwrap();
        assert_eq!(record(&c, 84532, &[found("0xn", NOTE)], now).unwrap(), 1);
        assert_eq!(record(&c, 84532, &[found("0xm", NOTE)], now).unwrap(), 0);
        let got: (String, String, i64, Option<String>) = c
            .query_row("SELECT status, tx, done_at, error FROM referral_notes", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .unwrap();
        assert_eq!(got, ("done".into(), "tx-0xn".into(), now - 5, None));
        // Off the operator's record it stays off.
        c.execute("DELETE FROM referrer_declarations", []).unwrap();
        c.execute("INSERT INTO shares_off (id) VALUES (?)", [word]).unwrap();
        assert_eq!(record(&c, 84532, &[found(word, SHARE)], now).unwrap(), 0);
        assert_eq!(count(&c), 0);
    }
}
