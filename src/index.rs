//! Following one chain: the board's postings, the logic's revocations, every `Opened`, and
//! the history of each market order instance, stored as read (spec §三, §四).
//!
//! A round reads up to `latest − confirmations`. It starts 64 blocks below the head indexed
//! before, deletes that window's rows and reads them again, so a short reorganisation heals
//! without bookkeeping. Malformed logs are skipped with a warning; a failed call fails the
//! round, which the next one repeats.

use anyhow::{anyhow, Context, Result};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use tokio::task::JoinSet;

use crate::config::{Chain, Config};
use crate::consts::{self, topic};
use crate::crypto::{hex_decode, hex_encode};
use crate::db::{self, Store};
use crate::derive;
use crate::eth::{address_bytes, keccak256};
use crate::listing::Posting;
use crate::num;
use crate::rpc::{http_client, Rpc};

/// Blocks re-read below the previously indexed head in every round.
pub const REWIND: u64 = 64;
/// Addresses per eth_getLogs call when reading instances.
const ADDRESS_BATCH: usize = 100;
/// Concurrent single-value calls (block times, code reads).
const PARALLEL: usize = 8;

/// The endpoints of one chain.
pub struct Net {
    /// Log-index endpoints: eth_getLogs and eth_blockNumber.
    pub logs: Rpc,
    /// Full nodes: eth_call, eth_getCode, eth_getBlockByNumber.
    pub rpc: Rpc,
}

impl Net {
    pub fn new(chain: &Chain) -> Result<Net> {
        // Whole-history log reads can be large; single calls are small.
        let wide = http_client(std::time::Duration::from_secs(120))?;
        let narrow = http_client(std::time::Duration::from_secs(30))?;
        Ok(Net {
            logs: Rpc::new(wide, chain.logs.clone()),
            rpc: Rpc::new(narrow, chain.rpc.clone()),
        })
    }
}

/// A log as JSON-RPC returns it, checked for shape.
struct RawLog {
    address: String,
    topics: Vec<[u8; 32]>,
    data: String,
    block: u64,
    log_index: u64,
    tx: String,
    time: Option<i64>,
}

fn parse_log(v: &Value) -> Option<RawLog> {
    if v.get("removed").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let address = crate::eth::parse_address(v.get("address")?.as_str()?)?;
    let topics = v
        .get("topics")?
        .as_array()?
        .iter()
        .map(|t| {
            let h = crate::crypto::hex_decode(t.as_str()?.strip_prefix("0x")?)?;
            h.try_into().ok()
        })
        .collect::<Option<Vec<[u8; 32]>>>()?;
    let data = v.get("data")?.as_str()?.to_ascii_lowercase();
    crate::crypto::hex_decode(data.strip_prefix("0x")?)?;
    let tx = v.get("transactionHash")?.as_str()?.to_ascii_lowercase();
    if tx.len() != 66 || !tx.starts_with("0x") {
        return None;
    }
    Some(RawLog {
        address,
        topics,
        data,
        block: num::quantity(v.get("blockNumber")?.as_str()?)?,
        log_index: num::quantity(v.get("logIndex")?.as_str()?)?,
        tx,
        time: v.get("blockTimestamp").and_then(Value::as_str).and_then(num::quantity).map(|t| t as i64),
    })
}

fn word_hex(w: &[u8; 32]) -> String {
    num::word_hex(w)
}

/// The document bytes of a `Posted` log's data: offset, length, bytes.
fn posted_document(data: &str) -> Option<Vec<u8>> {
    let raw = crate::crypto::hex_decode(data.strip_prefix("0x")?)?;
    if raw.len() < 64 || num::word_u64(&raw[..32].try_into().ok()?)? != 32 {
        return None;
    }
    let len = num::word_u64(&raw[32..64].try_into().ok()?)? as usize;
    raw.get(64..64usize.checked_add(len)?).map(<[u8]>::to_vec)
}

/// A board `Posted` log as a posting, with the block time the log carries (if any).
pub fn posting_of(chain: u64, v: &Value) -> Result<(Posting, Option<i64>), &'static str> {
    let l = parse_log(v).ok_or("malformed log")?;
    let doc = posted_document(&l.data).ok_or("the data is not one byte string")?;
    if l.address != consts::BOARD || l.topics.len() != 4 || word_hex(&l.topics[0]) != topic(consts::SIG_POSTED) {
        return Err("not the board's Posted log");
    }
    let poster = num::word_address(&l.topics[1]).ok_or("the poster topic is no address")?;
    Ok((
        Posting {
            chain,
            block: l.block,
            log_index: l.log_index,
            tx: l.tx,
            poster,
            key: word_hex(&l.topics[2]),
            hash: word_hex(&l.topics[3]),
            document: doc,
            time: l.time.unwrap_or(0),
        },
        l.time,
    ))
}

/// The address of the order instance that holds a case: CREATE2 by the public deployer, of a
/// proxy to `logic` (EIP-1167), with the case's id as the salt (eravon.standard/1 §1).
pub fn order_address(logic: &str, case_id: &[u8; 32]) -> Option<String> {
    let mut code = hex_decode("3d602d80600a3d3981f3363d3d373d3d3d363d73")?;
    code.extend(address_bytes(logic)?);
    code.extend(hex_decode("5af43d82803e903d91602b57fd5bf3")?);
    let mut b = vec![0xff];
    b.extend(address_bytes(consts::DEPLOYER)?);
    b.extend(case_id);
    b.extend(keccak256(&code));
    Some(format!("0x{}", hex_encode(&keccak256(&b)[12..])))
}

/// An `Opened` log as a row (its time left at 0) and the judge it names. Only a log from the
/// address its case derives is an order's: a contract anyone deploys can carry the proxy's code
/// and emit any log from its constructor, so the code alone proves nothing.
fn opened_of(chain: u64, l: &RawLog) -> Option<(derive::OpenedRow, String)> {
    let w = num::words(&l.data)?;
    if l.topics.len() != 4 || w.len() != 3 || order_address(consts::LOGIC, &l.topics[1])? != l.address {
        return None;
    }
    Some((
        derive::OpenedRow {
            chain,
            block: l.block,
            log_index: l.log_index,
            tx: l.tx.clone(),
            instance: l.address.clone(),
            case_id: word_hex(&l.topics[1]),
            seller: num::word_address(&l.topics[2])?,
            buyer: num::word_address(&l.topics[3])?,
            amount: num::word_dec(&w[1]),
            terms_hash: word_hex(&w[2]),
            time: 0,
        },
        num::word_address(&w[0])?,
    ))
}

/// The market's events read above the settled head: held in memory, never stored (spec §4.1).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TipRows {
    /// The board's postings.
    pub postings: Vec<Posting>,
    /// The logic's revocations: (block, log index, seller, terms hash).
    pub revocations: Vec<(u64, u64, String, String)>,
    pub opened: Vec<derive::OpenedRow>,
    /// (instance, log), in log order.
    pub logs: Vec<(String, derive::InstLog)>,
}

/// Every board `Posted`, every logic `Revoked`, every `Opened` and every instance event in
/// [from, to], in one eth_getLogs by topic; the caller keeps the market's own. The whole range
/// is read afresh each time, so a reorganisation above the settled head needs no undoing.
/// `times` caches block times for endpoints whose logs carry none.
pub async fn tip_rows(net: &Net, chain: u64, from: u64, to: u64, times: &mut HashMap<u64, i64>) -> Result<TipRows> {
    let opened_t = topic(consts::SIG_OPENED);
    let posted_t = topic(consts::SIG_POSTED);
    let revoked_t = topic(consts::SIG_REVOKED);
    let shapes: HashMap<String, (usize, usize)> = consts::INSTANCE_EVENTS.iter().map(|s| (topic(s), instance_shape(s))).collect();
    let mut any: Vec<String> = shapes.keys().cloned().collect();
    any.sort();
    any.extend([opened_t.clone(), posted_t.clone(), revoked_t.clone()]);
    let raw = net
        .logs
        .logs(&net.rpc, &json!({"topics": [any]}), from, to)
        .await
        .context("reading the market's events above the settled head")?;
    let mut out = TipRows::default();
    let mut logs: Vec<(RawLog, &Value)> = raw.iter().filter_map(|v| parse_log(v).map(|l| (l, v))).collect();
    logs.sort_by_key(|(l, _)| (l.block, l.log_index));
    logs.dedup_by_key(|(l, _)| (l.block, l.log_index));
    times.retain(|b, _| *b >= from);
    for (l, v) in logs {
        let t0 = l.topics.first().map(word_hex).unwrap_or_default();
        let time = match l.time.or_else(|| times.get(&l.block).copied()) {
            Some(t) => t,
            None => {
                let t = net.rpc.block_time(l.block).await.with_context(|| format!("the time of block {}", l.block))?;
                times.insert(l.block, t);
                t
            }
        };
        if t0 == posted_t {
            // Anyone may emit a log of that shape; only the board's are postings.
            if let Ok((mut p, _)) = posting_of(chain, v) {
                p.time = time;
                out.postings.push(p);
            }
        } else if t0 == revoked_t {
            if l.address == consts::LOGIC && l.topics.len() == 3 {
                if let Some(seller) = num::word_address(&l.topics[1]) {
                    out.revocations.push((l.block, l.log_index, seller, word_hex(&l.topics[2])));
                }
            }
        } else if t0 == opened_t {
            if let Some((mut row, _)) = opened_of(chain, &l) {
                row.time = time;
                out.opened.push(row);
            }
        } else if let Some(&(words, ntopics)) = shapes.get(&t0) {
            if l.topics.len() == ntopics && num::words(&l.data).map(|w| w.len()) == Some(words) {
                out.logs.push((
                    l.address.clone(),
                    derive::InstLog {
                        block: l.block,
                        log_index: l.log_index,
                        tx: l.tx.clone(),
                        topic0: t0,
                        data: l.data.clone(),
                        time,
                    },
                ));
            }
        }
    }
    Ok(out)
}

/// Whether the address holds the standard's proxy code.
pub async fn standard_code(net: &Net, address: &str) -> Result<bool> {
    let code = net.rpc.code(address).await?;
    Ok(!code.is_empty() && format!("0x{}", hex_encode(&keccak256(&code))) == consts::PROXY_CODE_HASH)
}

/// Words each instance event carries in its data, and its topic count.
fn instance_shape(sig: &str) -> (usize, usize) {
    match sig {
        "Confirmed()" | "Disputed()" => (0, 1),
        "Ruled(uint64,bytes32)" | "Resigned(bytes32,uint8)" => (2, 1),
        "Closed(uint8,uint256,uint256,uint256,uint256)" => (5, 1),
        "Seated(address,bytes32,uint64)" => (1, 3),
        _ => (1, 1),
    }
}

/// What a round did.
#[derive(Debug, Clone, Copy)]
pub struct Round {
    pub head: u64,
    pub latest: u64,
    pub from: u64,
}

/// The state a chain's follower keeps between rounds.
pub struct Follower {
    pub chain: Chain,
    pub net: Arc<Net>,
    /// Whether a stored posting is a record, by (block, log index, hash).
    memo: HashMap<(u64, u64, String), bool>,
}

/// An instance log as stored.
struct InstRow {
    block: u64,
    log_index: u64,
    tx: String,
    instance: String,
    topic0: String,
    data: String,
    time: i64,
}

/// What the database says about this chain's instances.
struct Known {
    /// (instance, block, termsHash) of Opened rows below the window.
    opened: Vec<(String, u64, String)>,
    tracked: HashSet<String>,
    code_known: HashSet<String>,
    /// Instances whose code was read and is not the standard's: never followed.
    foreign: HashSet<String>,
}

struct Rows {
    postings: Vec<Posting>,
    revocations: Vec<(u64, u64, String, String)>,
    opened: Vec<derive::OpenedRow>,
    judges: HashMap<(u64, u64), String>,
    instance_logs: Vec<InstRow>,
}

impl Follower {
    pub fn new(chain: Chain, net: Arc<Net>) -> Follower {
        Follower {
            chain,
            net,
            memo: HashMap::new(),
        }
    }

    /// One round up to `latest − confirmations`, or up to `target` when given (verify).
    pub async fn round(&mut self, store: &Arc<Store>, cfg: &Config, target: Option<u64>) -> Result<Round> {
        let c = self.chain.clone();
        let latest = match target {
            Some(t) => t,
            None => self.net.logs.block_number().await.context("reading the latest block")?,
        };
        let head = match target {
            Some(t) => t,
            None => latest.saturating_sub(c.confirmations),
        };
        let chain_id = c.id;
        let prev: Option<u64> = store
            .read(move |db| {
                Ok::<_, anyhow::Error>(
                    db.query_row("SELECT indexed FROM chain_heads WHERE chain = ?", [chain_id as i64], |r| r.get::<_, i64>(0))
                        .optional()?
                        .map(|v| v as u64),
                )
            })
            .await?;
        let start = c.board_from.min(c.logic_from);
        let from = match prev {
            Some(p) => (p + 1).saturating_sub(REWIND).max(start),
            None => start,
        };
        if prev.is_some_and(|p| head < p) || head < start {
            // The endpoint is behind what was indexed already (or the chain is young): wait.
            self.set_latest(store, latest).await?;
            return Ok(Round {
                head: prev.unwrap_or(0),
                latest,
                from,
            });
        }

        let mut rows = Rows {
            postings: Vec::new(),
            revocations: Vec::new(),
            opened: Vec::new(),
            judges: HashMap::new(),
            instance_logs: Vec::new(),
        };
        let posted_t = topic(consts::SIG_POSTED);
        let revoked_t = topic(consts::SIG_REVOKED);
        let opened_t = topic(consts::SIG_OPENED);
        let mut times: HashMap<u64, i64> = HashMap::new();
        let mut need_time: BTreeSet<u64> = BTreeSet::new();
        let note_time = |l: &RawLog, times: &mut HashMap<u64, i64>, need: &mut BTreeSet<u64>| match l.time {
            Some(t) => {
                times.insert(l.block, t);
            }
            None => {
                need.insert(l.block);
            }
        };

        // The board's postings.
        let b_from = from.max(c.board_from);
        if b_from <= head {
            let raw = self
                .net
                .logs
                .logs(&self.net.rpc, &json!({"address": consts::BOARD, "topics": [posted_t]}), b_from, head)
                .await
                .context("reading the board")?;
            for v in &raw {
                match posting_of(c.id, v) {
                    Ok((p, t)) => {
                        match t {
                            Some(t) => {
                                times.insert(p.block, t);
                            }
                            None => {
                                need_time.insert(p.block);
                            }
                        }
                        rows.postings.push(p);
                    }
                    Err(why) => tracing::warn!(chain = c.id, "skipping a board log: {why}"),
                }
            }
        }
        // The logic's revocations and every Opened.
        let l_from = from.max(c.logic_from);
        if l_from <= head {
            let raw = self
                .net
                .logs
                .logs(&self.net.rpc, &json!({"address": consts::LOGIC, "topics": [revoked_t]}), l_from, head)
                .await
                .context("reading revocations")?;
            for v in &raw {
                let Some(l) = parse_log(v).filter(|l| l.address == consts::LOGIC && l.topics.len() == 3) else {
                    tracing::warn!(chain = c.id, "skipping a malformed revocation log");
                    continue;
                };
                let Some(seller) = num::word_address(&l.topics[1]) else { continue };
                rows.revocations.push((l.block, l.log_index, seller, word_hex(&l.topics[2])));
            }
            let raw = self
                .net
                .logs
                .logs(&self.net.rpc, &json!({"topics": [opened_t]}), l_from, head)
                .await
                .context("reading Opened")?;
            for v in &raw {
                let Some(l) = parse_log(v) else {
                    tracing::warn!(chain = c.id, "skipping a malformed Opened log");
                    continue;
                };
                let Some((row, judge)) = opened_of(c.id, &l) else {
                    tracing::debug!(chain = c.id, block = l.block, "skipping an Opened log that is no order of the standard's");
                    continue;
                };
                note_time(&l, &mut times, &mut need_time);
                rows.judges.insert((l.block, l.log_index), judge);
                rows.opened.push(row);
            }
        }

        // Which terms are records: the stored postings below the window, and the new ones.
        let chain_id = c.id;
        let stored: Vec<(u64, u64, String, String)> = store
            .read(move |db| {
                let mut st = db.prepare("SELECT block, log_index, hash, key FROM postings WHERE chain = ? AND block < ?")?;
                let rows = st
                    .query_map(params![chain_id as i64, from as i64], |r| {
                        Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64, r.get(2)?, r.get(3)?))
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                Ok::<_, anyhow::Error>(rows)
            })
            .await?;
        let missing: Vec<(u64, u64)> = stored
            .iter()
            .filter(|(b, i, h, _)| !self.memo.contains_key(&(*b, *i, h.clone())))
            .map(|(b, i, _, _)| (*b, *i))
            .collect();
        if !missing.is_empty() {
            let chain_id = c.id;
            let docs: Vec<Posting> = store
                .read(move |db| {
                    let mut st = db.prepare("SELECT tx, poster, key, hash, document FROM postings WHERE chain = ? AND block = ? AND log_index = ?")?;
                    let mut out = Vec::new();
                    for (b, i) in missing {
                        let p = st.query_row(params![chain_id as i64, b as i64, i as i64], |r| {
                            Ok(Posting {
                                chain: chain_id,
                                block: b,
                                log_index: i,
                                tx: r.get(0)?,
                                poster: r.get(1)?,
                                key: r.get(2)?,
                                hash: r.get(3)?,
                                document: r.get(4)?,
                                time: 0,
                            })
                        })?;
                        out.push(p);
                    }
                    Ok::<_, anyhow::Error>(out)
                })
                .await?;
            for p in docs {
                let rec = derive::is_record(cfg, &p);
                self.memo.insert((p.block, p.log_index, p.hash.clone()), rec);
            }
        }
        let mut record_terms: HashSet<String> = HashSet::new();
        for (b, i, h, k) in &stored {
            if self.memo.get(&(*b, *i, h.clone())) == Some(&true) {
                record_terms.insert(k.clone());
            }
        }
        for p in &rows.postings {
            let rec = derive::is_record(cfg, p);
            self.memo.insert((p.block, p.log_index, p.hash.clone()), rec);
            if rec {
                record_terms.insert(p.key.clone());
            }
        }

        // Only Opened under a record's terms is the market's: the rest of the chain's Opened
        // logs (anyone can emit them) are not kept.
        rows.opened.retain(|o| record_terms.contains(&o.terms_hash));

        // The market's order instances: opened under a record's terms.
        let chain_id = c.id;
        let known: Known = store
            .read(move |db| {
                let mut st = db.prepare("SELECT instance, block, terms_hash FROM opened WHERE chain = ? AND block < ?")?;
                let o = st
                    .query_map(params![chain_id as i64, from as i64], |r| {
                        Ok((r.get(0)?, r.get::<_, i64>(1)? as u64, r.get(2)?))
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                let mut st = db.prepare("SELECT address, tracked, code_ok IS NOT NULL, code_ok = 0 FROM instances WHERE chain = ?")?;
                let mut tracked = HashSet::new();
                let mut known = HashSet::new();
                let mut foreign = HashSet::new();
                for r in st.query_map([chain_id as i64], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?, r.get::<_, bool>(2)?, r.get::<_, Option<bool>>(3)?))
                })? {
                    let (a, t, k, f) = r?;
                    if f == Some(true) {
                        foreign.insert(a.clone());
                    }
                    if t {
                        tracked.insert(a.clone());
                    }
                    if k {
                        known.insert(a);
                    }
                }
                Ok::<_, anyhow::Error>(Known {
                    opened: o,
                    tracked,
                    code_known: known,
                    foreign,
                })
            })
            .await?;
        let mut relevant: BTreeMap<String, u64> = BTreeMap::new();
        for (inst, block, terms) in known
            .opened
            .iter()
            .cloned()
            .chain(rows.opened.iter().map(|o| (o.instance.clone(), o.block, o.terms_hash.clone())))
        {
            if record_terms.contains(&terms) && !known.foreign.contains(&inst) {
                let e = relevant.entry(inst).or_insert(block);
                *e = (*e).min(block);
            }
        }
        let inst_topics: Vec<String> = consts::INSTANCE_EVENTS.iter().map(|s| topic(s)).collect();
        let shapes: HashMap<String, (usize, usize)> = consts::INSTANCE_EVENTS.iter().map(|s| (topic(s), instance_shape(s))).collect();
        // Followed instances are read over the window; new ones from their opening on.
        let mut old: Vec<String> = Vec::new();
        let mut new: Vec<(u64, String)> = Vec::new();
        for (a, b) in &relevant {
            if known.tracked.contains(a) {
                old.push(a.clone());
            } else {
                new.push((*b, a.clone()));
            }
        }
        new.sort();
        let mut batches: Vec<(Vec<String>, u64)> = Vec::new();
        for chunk in old.chunks(ADDRESS_BATCH) {
            batches.push((chunk.to_vec(), from));
        }
        for chunk in new.chunks(ADDRESS_BATCH) {
            let lo = chunk.iter().map(|(b, _)| *b).min().unwrap_or(from).min(from);
            batches.push((chunk.iter().map(|(_, a)| a.clone()).collect(), lo));
        }
        for (addrs, lo) in batches {
            let raw = self
                .net
                .logs
                .logs(&self.net.rpc, &json!({"address": addrs, "topics": [inst_topics]}), lo, head)
                .await
                .context("reading order instances")?;
            let wanted: HashSet<&String> = addrs.iter().collect();
            for v in &raw {
                let Some(l) = parse_log(v) else {
                    tracing::warn!(chain = c.id, "skipping a malformed instance log");
                    continue;
                };
                let t0 = l.topics.first().map(word_hex).unwrap_or_default();
                let Some(&(words, ntopics)) = shapes.get(&t0) else { continue };
                if !wanted.contains(&l.address) || l.topics.len() != ntopics || num::words(&l.data).map(|w| w.len()) != Some(words) {
                    tracing::warn!(chain = c.id, block = l.block, "skipping an instance log of the wrong shape");
                    continue;
                }
                note_time(&l, &mut times, &mut need_time);
                rows.instance_logs.push(InstRow {
                    block: l.block,
                    log_index: l.log_index,
                    tx: l.tx.clone(),
                    instance: l.address.clone(),
                    topic0: t0,
                    data: l.data.clone(),
                    time: 0,
                });
            }
        }

        // Runtime code of instances not yet checked: the standard's proxy, or not a market order.
        let unknown: Vec<String> = relevant.keys().filter(|a| !known.code_known.contains(*a)).cloned().collect();
        let mut code_ok: Vec<(String, bool)> = Vec::new();
        // Read at the block this round settles, so a node behind it fails the reading (it is
        // taken again next round) and cannot answer "no code" for an instance it has not seen:
        // that answer would be kept for good. A verification of an old head reads the latest
        // state instead, which nodes that keep no history can still answer.
        let code_block = target.is_none().then_some(head);
        for chunk in unknown.chunks(PARALLEL) {
            let mut set = JoinSet::new();
            for a in chunk {
                let net = self.net.clone();
                let a = a.clone();
                set.spawn(async move {
                    let r = net.rpc.code_at(&a, code_block).await;
                    (a, r)
                });
            }
            while let Some(j) = set.join_next().await {
                let (a, r) = j.map_err(|e| anyhow!("code task: {e}"))?;
                match r {
                    Ok(code) => {
                        let ok = !code.is_empty() && format!("0x{}", hex_encode(&keccak256(&code))) == consts::PROXY_CODE_HASH;
                        if !ok {
                            tracing::warn!(chain = c.id, instance = %a, "an Opened log from an address without the standard's code is ignored");
                        }
                        code_ok.push((a, ok));
                    }
                    Err(e) => tracing::warn!(chain = c.id, instance = %a, "reading code: {e:#}"),
                }
            }
        }

        // Block times the logs did not carry, and the head's.
        let chain_id = c.id;
        let want: Vec<u64> = need_time
            .iter()
            .copied()
            .filter(|b| !times.contains_key(b))
            .chain(std::iter::once(head))
            .collect();
        let cached: HashMap<u64, i64> = store
            .read(move |db| {
                let mut st = db.prepare("SELECT time FROM block_times WHERE chain = ? AND block = ?")?;
                let mut out = HashMap::new();
                for b in want {
                    if let Some(t) = st.query_row(params![chain_id as i64, b as i64], |r| r.get::<_, i64>(0)).optional()? {
                        out.insert(b, t);
                    }
                }
                Ok::<_, anyhow::Error>(out)
            })
            .await?;
        times.extend(cached.iter().map(|(b, t)| (*b, *t)));
        let fetch: Vec<u64> = need_time
            .iter()
            .copied()
            .chain(std::iter::once(head))
            .filter(|b| !times.contains_key(b))
            .collect();
        let mut fetched: Vec<(u64, i64)> = Vec::new();
        for chunk in fetch.chunks(PARALLEL) {
            let mut set = JoinSet::new();
            for &b in chunk {
                let net = self.net.clone();
                set.spawn(async move { (b, net.rpc.block_time(b).await) });
            }
            while let Some(j) = set.join_next().await {
                let (b, r) = j.map_err(|e| anyhow!("block time task: {e}"))?;
                let t = r.with_context(|| format!("reading the time of block {b}"))?;
                times.insert(b, t);
                fetched.push((b, t));
            }
        }
        let head_time = *times.get(&head).ok_or_else(|| anyhow!("no time for the head block {head}"))?;
        let time_of = |b: u64| times.get(&b).copied();
        for p in rows.postings.iter_mut() {
            p.time = time_of(p.block).ok_or_else(|| anyhow!("no time for block {}", p.block))?;
        }
        for o in rows.opened.iter_mut() {
            o.time = time_of(o.block).ok_or_else(|| anyhow!("no time for block {}", o.block))?;
        }
        for l in rows.instance_logs.iter_mut() {
            l.time = time_of(l.block).ok_or_else(|| anyhow!("no time for block {}", l.block))?;
        }

        // One transaction: drop the window, write what was read, move the head.
        let chain_id = c.id as i64;
        let tracked_now: Vec<String> = relevant.keys().cloned().collect();
        let now = db::now();
        store
            .write(move |db| {
                let tx = db.transaction()?;
                for t in ["postings", "revocations", "opened", "instance_logs", "block_times"] {
                    tx.execute(&format!("DELETE FROM {t} WHERE chain = ? AND block >= ?"), params![chain_id, from as i64])?;
                }
                {
                    let mut st = tx.prepare(
                        "INSERT OR REPLACE INTO postings (chain, block, log_index, tx, poster, key, hash, document, time) VALUES (?,?,?,?,?,?,?,?,?)",
                    )?;
                    for p in &rows.postings {
                        st.execute(params![chain_id, p.block as i64, p.log_index as i64, p.tx, p.poster, p.key, p.hash, p.document, p.time])?;
                    }
                    let mut st = tx.prepare("INSERT OR REPLACE INTO revocations (chain, block, log_index, seller, terms_hash) VALUES (?,?,?,?,?)")?;
                    for (b, i, s, t) in &rows.revocations {
                        st.execute(params![chain_id, *b as i64, *i as i64, s, t])?;
                    }
                    let mut st = tx.prepare(
                        "INSERT OR REPLACE INTO opened (chain, block, log_index, tx, instance, case_id, seller, buyer, judge, amount, terms_hash, time)
                         VALUES (?,?,?,?,?,?,?,?,?,?,?,?)",
                    )?;
                    for o in &rows.opened {
                        let judge = rows.judges.get(&(o.block, o.log_index)).cloned().unwrap_or_default();
                        st.execute(params![
                            chain_id,
                            o.block as i64,
                            o.log_index as i64,
                            o.tx,
                            o.instance,
                            o.case_id,
                            o.seller,
                            o.buyer,
                            judge,
                            o.amount,
                            o.terms_hash,
                            o.time
                        ])?;
                    }
                    let mut st = tx.prepare(
                        "INSERT OR REPLACE INTO instance_logs (chain, block, log_index, tx, instance, topic0, data, time) VALUES (?,?,?,?,?,?,?,?)",
                    )?;
                    for l in &rows.instance_logs {
                        st.execute(params![chain_id, l.block as i64, l.log_index as i64, l.tx, l.instance, l.topic0, l.data, l.time])?;
                    }
                    let mut st = tx.prepare("INSERT OR REPLACE INTO block_times (chain, block, time) VALUES (?,?,?)")?;
                    for (b, t) in &fetched {
                        st.execute(params![chain_id, *b as i64, t])?;
                    }
                    let mut st = tx.prepare("INSERT INTO instances (chain, address, tracked) VALUES (?, ?, 1) ON CONFLICT (chain, address) DO UPDATE SET tracked = 1")?;
                    for a in &tracked_now {
                        st.execute(params![chain_id, a])?;
                    }
                    let mut st = tx.prepare("UPDATE instances SET code_ok = ? WHERE chain = ? AND address = ?")?;
                    for (a, ok) in &code_ok {
                        st.execute(params![ok, chain_id, a])?;
                    }
                }
                tx.execute(
                    "INSERT INTO chain_heads (chain, indexed, time, latest, updated_at) VALUES (?,?,?,?,?)
                     ON CONFLICT (chain) DO UPDATE SET indexed = excluded.indexed, time = excluded.time, latest = excluded.latest, updated_at = excluded.updated_at",
                    params![chain_id, head as i64, head_time, latest as i64, now],
                )?;
                tx.commit()?;
                Ok::<_, anyhow::Error>(())
            })
            .await?;
        Ok(Round { head, latest, from })
    }

    async fn set_latest(&self, store: &Arc<Store>, latest: u64) -> Result<()> {
        let chain_id = self.chain.id as i64;
        store
            .write(move |db| {
                db.execute(
                    "UPDATE chain_heads SET latest = ?, updated_at = ? WHERE chain = ?",
                    params![latest as i64, db::now(), chain_id],
                )?;
                Ok::<_, anyhow::Error>(())
            })
            .await
    }
}

/// The chain ids the two endpoint lists answer: (logs, rpc).
pub async fn chain_ids(net: &Net) -> Result<(u64, u64)> {
    let a = net.logs.chain_id().await.context("logs endpoints: eth_chainId")?;
    let b = net.rpc.chain_id().await.context("rpc endpoints: eth_chainId")?;
    Ok((a, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posted_data() {
        let doc = b"{\"v\":1}";
        let mut data = String::from("0x");
        data.push_str(&format!("{:064x}", 32));
        data.push_str(&format!("{:064x}", doc.len()));
        let mut padded = doc.to_vec();
        padded.resize(32, 0);
        data.push_str(&hex_encode(&padded));
        assert_eq!(posted_document(&data).unwrap(), doc);
        assert!(posted_document("0x").is_none());
        let bad_len = data.replace(&format!("{:064x}", doc.len()), &format!("{:064x}", 99));
        assert!(posted_document(&bad_len).is_none());
    }

    #[test]
    fn the_code_hash_is_the_proxy_to_the_logic() {
        let code = format!("363d3d373d3d3d363d73{}5af43d82803e903d91602b57fd5bf3", &consts::LOGIC[2..]);
        assert_eq!(format!("0x{}", hex_encode(&keccak256(&hex_decode(&code).unwrap()))), consts::PROXY_CODE_HASH);
    }

    #[test]
    fn instance_shapes_cover_every_event() {
        for s in consts::INSTANCE_EVENTS {
            let (w, t) = instance_shape(s);
            assert!(w <= 5 && (1..=3).contains(&t), "{s}");
        }
    }
}
