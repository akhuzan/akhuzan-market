//! The referral queue (spec §十二): client notes for the guild to put on chain.
//!
//! What is owed is derived, not remembered as an event: every listing version that is on sale
//! and passed review, whose market block names a referrer in the configured list, owes one
//! client note — its seller key as the client — under each of that referrer's declarations on
//! the version's chain that is in force now. The queue keeps one row per (seller key,
//! declaration), so a note is queued once however often it is derived: on the first pass, when
//! an item passed before appears on another chain, when a declaration comes into force.
//!
//! The guild adds each client in its own Galeed, by hand from the judge's page or with
//! `tools/referral-signer`, which takes the queued rows through the admin listener; either way
//! the server finds the note on chain by itself (`shares`) and marks the row done.

use anyhow::Result;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::db::{self, iso};
use crate::derive::Snapshot;

/// One client note owed.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Note {
    pub client: String,
    pub declaration: String,
    pub chain: u64,
    pub bps: u32,
    /// The item whose listing owes it (the first, by id, when several do).
    pub item: String,
    pub referrer: String,
    /// Owed to a promoter: queued once per seller key (see `enqueue`).
    pub promo: bool,
    /// The client period the declaration promises, in days.
    pub days: u32,
}

/// The notes the snapshot owes at `now`, one per (client, declaration).
pub fn wanted(snap: &Snapshot, now: i64) -> Vec<Note> {
    let mut out: BTreeSet<Note> = BTreeSet::new();
    for r in snap.records.iter().filter(|r| r.shown) {
        let Some(referrer) = r.block.as_ref().and_then(|b| b.referrer.as_ref()) else {
            continue;
        };
        let Some(listed) = snap.referrers.iter().find(|x| &x.address == referrer) else {
            continue;
        };
        for d in listed.declarations.iter().filter(|d| d.chain == r.l.chain) {
            let from = db::parse_iso(&d.from).unwrap_or(i64::MAX);
            let until = db::parse_iso(&d.until).unwrap_or(i64::MIN);
            if now < from || now > until {
                continue;
            }
            out.insert(Note {
                client: r.l.seller.clone(),
                declaration: d.id.clone(),
                chain: d.chain,
                bps: d.bps,
                item: r.id.clone(),
                referrer: listed.address.clone(),
                promo: false,
                days: d.client_days,
            });
        }
    }
    // Several items of one seller owe the same note: keep the first.
    let mut seen = BTreeSet::new();
    out.into_iter().filter(|n| seen.insert((n.client.clone(), n.declaration.clone()))).collect()
}

/// A seller a promoter brought, with something of its own out on a chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Brought {
    pub promoter: String,
    pub seller: String,
    pub chain: u64,
    /// Its first there, and when it was posted.
    pub item: String,
    pub at: i64,
}

/// The sellers the promoters brought (spec §十二), one per (seller key, chain): the key has a
/// listing that passed review, on sale still or not, or a quote, which waits for no review; its
/// block names an account that binds the key back; and that account arrived by a promoter's link.
/// Who the promoter is comes from the account's row, set when it first arrived, never from the
/// listing: a seller cannot write another in. A stopped key or account brings nothing.
pub fn brought(c: &Connection, snap: &Snapshot) -> Result<Vec<Brought>> {
    let promoters = crate::referrers::promoters(c)?;
    if promoters.is_empty() {
        return Ok(Vec::new());
    }
    let passed: HashSet<String> = c
        .prepare("SELECT key FROM reviews WHERE status = 'pass'")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let stops = crate::agents::stops(c)?;
    let mut st = c.prepare(
        "SELECT a.referred_by FROM accounts a WHERE a.address = ?1
         AND (a.address = ?2 OR EXISTS (SELECT 1 FROM account_sellers s WHERE s.account = a.address AND s.seller = ?2))",
    )?;
    let mut by: HashMap<(String, String), String> = HashMap::new();
    let mut out: BTreeMap<(String, u64), Brought> = BTreeMap::new();
    for r in &snap.records {
        let Some(b) = r.block.as_ref() else { continue };
        let Some(account) = b.account.as_ref() else { continue };
        let quote = r.l.hidden || b.quote.is_some();
        if !(quote || r.shown || passed.contains(&r.key)) || stops.contains(&r.l.seller) || stops.contains(account) {
            continue;
        }
        let key = (account.clone(), r.l.seller.clone());
        if !by.contains_key(&key) {
            let v: Option<Option<String>> = rusqlite::OptionalExtension::optional(st.query_row(params![account, r.l.seller], |x| x.get(0)))?;
            by.insert(key.clone(), v.flatten().unwrap_or_default());
        }
        if !promoters.contains_key(&by[&key]) {
            continue;
        }
        let one = Brought {
            promoter: by[&key].clone(),
            seller: r.l.seller.clone(),
            chain: r.l.chain,
            item: r.id.clone(),
            at: r.l.time,
        };
        let e = out.entry((one.seller.clone(), one.chain)).or_insert_with(|| one.clone());
        if (one.at, &one.item) < (e.at, &e.item) {
            *e = one;
        }
    }
    Ok(out.into_values().collect())
}

fn in_force(d: &crate::config::Declaration, now: i64) -> bool {
    let from = db::parse_iso(&d.from).unwrap_or(i64::MAX);
    let until = db::parse_iso(&d.until).unwrap_or(i64::MIN);
    (from..=until).contains(&now)
}

/// The notes owed to promoters: each seller brought owes one under each of its promoter's
/// declarations in force on the chain.
pub fn promoted(c: &Connection, snap: &Snapshot, now: i64) -> Result<Vec<Note>> {
    let promoters = crate::referrers::promoters(c)?;
    let mut out = Vec::new();
    for b in brought(c, snap)? {
        for d in promoters[&b.promoter].iter().filter(|d| d.chain == b.chain && in_force(d, now)) {
            out.push(Note {
                client: b.seller.clone(),
                declaration: d.id.clone(),
                chain: d.chain,
                bps: d.bps,
                item: b.item.clone(),
                referrer: b.promoter.clone(),
                promo: true,
                days: d.client_days,
            });
        }
    }
    Ok(out)
}

/// A promoter the guild has yet to declare a share for, on the chains where a seller it brought
/// trades.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lacking {
    pub promoter: String,
    pub chains: Vec<u64>,
    pub sellers: usize,
    pub since: i64,
}

/// What is still to be declared: a seller brought, no declaration in force for its promoter on
/// that chain, and the seller still to be promoted (`enqueue` has the same rules).
pub fn undeclared(c: &Connection, snap: &Snapshot, now: i64) -> Result<Vec<Lacking>> {
    let promoters = crate::referrers::promoters(c)?;
    let mut out: BTreeMap<String, (BTreeSet<u64>, BTreeSet<String>, i64)> = BTreeMap::new();
    for b in brought(c, snap)? {
        if promoters[&b.promoter].iter().any(|d| d.chain == b.chain && in_force(d, now)) || spoken_for(c, &b.seller, &b.promoter, b.chain, now)? {
            continue;
        }
        let e = out.entry(b.promoter).or_insert_with(|| (BTreeSet::new(), BTreeSet::new(), b.at));
        e.0.insert(b.chain);
        e.1.insert(b.seller);
        e.2 = e.2.min(b.at);
    }
    Ok(out
        .into_iter()
        .map(|(promoter, (chains, sellers, since))| Lacking {
            promoter,
            chains: chains.into_iter().collect(),
            sellers: sellers.len(),
            since,
        })
        .collect())
}

/// Whether a seller is past being declared for: it is someone else's client, the promoter's note
/// for it stands on this chain already, or the period its first note promised has run out.
fn spoken_for(c: &Connection, seller: &str, promoter: &str, chain: u64, now: i64) -> Result<bool> {
    Ok(c.query_row(
        "SELECT EXISTS (SELECT 1 FROM referral_notes WHERE client = ?1 AND (referrer != ?2 OR chain = ?3))
             OR EXISTS (SELECT 1 FROM referral_notes n JOIN referrer_declarations d ON d.id = n.declaration
                        WHERE n.client = ?1 AND n.promo = 1 AND n.created_at + d.client_days * 86400 < ?4)",
        params![seller, promoter, chain as i64, now],
        |r| r.get(0),
    )?)
}

/// Queue the notes not queued before. Returns how many are new.
///
/// A seller key is promoted once: a promoter's note is left out when the key already has a
/// note under anyone else, and when its first promotion note is older than the period the
/// declaration promises (a chain the seller comes to later, inside that period, still gets
/// its note).
pub fn enqueue(c: &Connection, notes: &[Note], now: i64) -> Result<usize> {
    let mut st = c.prepare(
        "INSERT OR IGNORE INTO referral_notes (chain, declaration, bps, client, item, referrer, promo, status, created_at)
         VALUES (?,?,?,?,?,?,?,'queued',?)",
    )?;
    let mut n = 0;
    for x in notes {
        if x.promo {
            let other: bool = c.query_row(
                "SELECT EXISTS (SELECT 1 FROM referral_notes WHERE client = ? AND referrer != ?)",
                params![x.client, x.referrer],
                |r| r.get(0),
            )?;
            let first: Option<i64> = c.query_row("SELECT MIN(created_at) FROM referral_notes WHERE client = ? AND promo = 1", [&x.client], |r| {
                r.get(0)
            })?;
            if other || first.is_some_and(|f| now > f + i64::from(x.days) * 86_400) {
                continue;
            }
        }
        n += st.execute(params![x.chain as i64, x.declaration, x.bps, x.client, x.item, x.referrer, x.promo, now])?;
    }
    Ok(n)
}

pub const STATUSES: [&str; 3] = ["queued", "done", "failed"];

/// Queue rows as the admin listener answers them, oldest first.
pub fn list(c: &Connection, status: Option<&str>) -> Result<Vec<Value>> {
    let mut st = c.prepare(
        "SELECT id, chain, declaration, bps, client, item, referrer, status, tx, error, created_at, done_at
         FROM referral_notes WHERE ?1 IS NULL OR status = ?1 ORDER BY id",
    )?;
    let rows = st
        .query_map([status], |r| {
            let client: String = r.get(4)?;
            Ok(json!({
                "id": r.get::<_, i64>(0)?, "chain": r.get::<_, i64>(1)?, "declaration": r.get::<_, String>(2)?,
                "bps": r.get::<_, i64>(3)?, "client": client, "seller": client, "item": r.get::<_, String>(5)?,
                "referrer": r.get::<_, String>(6)?, "status": r.get::<_, String>(7)?, "tx": r.get::<_, Option<String>>(8)?,
                "error": r.get::<_, Option<String>>(9)?, "createdAt": iso(r.get::<_, i64>(10)?),
                "doneAt": r.get::<_, Option<i64>>(11)?.map(iso),
            }))
        })?
        .collect::<rusqlite::Result<Vec<Value>>>()?;
    Ok(rows)
}

/// What the signer reports for one row.
pub enum Outcome {
    /// On chain in this transaction.
    Sent(String),
    /// Not sent; the reason, for the operator.
    Failed(String),
    /// The note is on this chain already, and Galeed named no transaction for it: nothing to send.
    Covered,
    /// Back in the queue (after the cause of a failure is fixed).
    Retry,
}

/// Record an outcome. The inner `Err` says why it does not apply to the row (or that there is none).
pub fn settle(c: &Connection, id: i64, outcome: &Outcome, now: i64) -> Result<Result<(), &'static str>> {
    let status: Option<String> = rusqlite::OptionalExtension::optional(c.query_row("SELECT status FROM referral_notes WHERE id = ?", [id], |r| r.get(0)))?;
    let Some(status) = status else {
        return Ok(Err("no such note"));
    };
    match outcome {
        Outcome::Sent(tx) => {
            if status == "done" {
                // The server reads the chain too, and may have seen this very transaction first.
                let same: bool = c.query_row("SELECT COALESCE(tx, ?1) = ?1 FROM referral_notes WHERE id = ?2", params![tx, id], |r| r.get(0))?;
                return Ok(if same { Ok(()) } else { Err("this note is recorded as sent already") });
            }
            c.execute(
                "UPDATE referral_notes SET status = 'done', tx = ?, error = NULL, done_at = ? WHERE id = ?",
                params![tx, now, id],
            )?;
        }
        Outcome::Failed(why) => {
            if status != "queued" {
                return Ok(Err("only a queued note can fail"));
            }
            c.execute(
                "UPDATE referral_notes SET status = 'failed', error = ?, done_at = ? WHERE id = ?",
                params![why, now, id],
            )?;
        }
        Outcome::Covered => {
            if status == "done" {
                return Ok(Ok(()));
            }
            c.execute(
                "UPDATE referral_notes SET status = 'done', tx = NULL, error = NULL, done_at = ? WHERE id = ?",
                params![now, id],
            )?;
        }
        Outcome::Retry => {
            if status != "failed" {
                return Ok(Err("only a failed note goes back to the queue"));
            }
            c.execute("UPDATE referral_notes SET status = 'queued', error = NULL, done_at = NULL WHERE id = ?", [id])?;
        }
    }
    Ok(Ok(()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_once() {
        let mut c = Connection::open_in_memory().unwrap();
        db::migrate(&mut c).unwrap();
        let n = Note {
            client: "0x01".into(),
            declaration: "0xd1".into(),
            chain: 1,
            bps: 5000,
            item: "i".into(),
            referrer: "0xee".into(),
            promo: false,
            days: 90,
        };
        assert_eq!(enqueue(&c, std::slice::from_ref(&n), 10).unwrap(), 1);
        assert_eq!(enqueue(&c, std::slice::from_ref(&n), 11).unwrap(), 0);
        let rows = list(&c, Some("queued")).unwrap();
        assert_eq!(rows.len(), 1);
        let id = rows[0]["id"].as_i64().unwrap();
        assert!(settle(&c, id, &Outcome::Retry, 12).unwrap().is_err());
        settle(&c, id, &Outcome::Failed("E_SEND".into()), 12).unwrap().unwrap();
        assert!(settle(&c, id, &Outcome::Failed("again".into()), 12).unwrap().is_err());
        settle(&c, id, &Outcome::Retry, 13).unwrap().unwrap();
        settle(&c, id, &Outcome::Sent("0xab".into()), 14).unwrap().unwrap();
        assert!(settle(&c, id, &Outcome::Sent("0xcd".into()), 15).unwrap().is_err());
        assert_eq!(list(&c, Some("done")).unwrap()[0]["tx"], "0xab");
        assert!(settle(&c, 99, &Outcome::Retry, 1).unwrap().is_err());
    }

    /// A seller key is promoted once: by the first promoter, for the period promised.
    #[test]
    fn promoted_once() {
        let mut c = Connection::open_in_memory().unwrap();
        db::migrate(&mut c).unwrap();
        const DAY: i64 = 86_400;
        let note = |client: &str, declaration: &str, chain: u64, referrer: &str, promo: bool| Note {
            client: client.into(),
            declaration: declaration.into(),
            chain,
            bps: 2000,
            item: "i".into(),
            referrer: referrer.into(),
            promo,
            days: 90,
        };
        // The first promoter's note, and its note on a chain the seller comes to inside the period.
        assert_eq!(enqueue(&c, &[note("0x01", "0xp1a", 1, "0xp1", true)], 0).unwrap(), 1);
        assert_eq!(enqueue(&c, &[note("0x01", "0xp1b", 2, "0xp1", true)], 89 * DAY).unwrap(), 1);
        // Another promoter does not get this seller, now or after the period.
        assert_eq!(enqueue(&c, &[note("0x01", "0xp2a", 1, "0xp2", true)], DAY).unwrap(), 0);
        assert_eq!(enqueue(&c, &[note("0x01", "0xp2a", 1, "0xp2", true)], 200 * DAY).unwrap(), 0);
        // Nor does the first one again, on a further chain, once the period has run out.
        assert_eq!(enqueue(&c, &[note("0x01", "0xp1c", 3, "0xp1", true)], 91 * DAY).unwrap(), 0);
        // Another seller is its own matter; a seller under a referrer's note is not promoted.
        assert_eq!(enqueue(&c, &[note("0x02", "0xp2a", 1, "0xp2", true)], DAY).unwrap(), 1);
        assert_eq!(enqueue(&c, &[note("0x03", "0xr1", 1, "0xee", false)], DAY).unwrap(), 1);
        assert_eq!(enqueue(&c, &[note("0x03", "0xp1a", 1, "0xp1", true)], 2 * DAY).unwrap(), 0);
        let rows = list(&c, None).unwrap();
        let got: Vec<(&str, &str)> = rows
            .iter()
            .map(|r| (r["client"].as_str().unwrap(), r["declaration"].as_str().unwrap()))
            .collect();
        assert_eq!(got, vec![("0x01", "0xp1a"), ("0x01", "0xp1b"), ("0x02", "0xp2a"), ("0x03", "0xr1")]);
    }
}
