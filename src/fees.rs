//! Live readings of each chain (spec §5.11): what the market's steps cost right now in
//! dollars, and how fast blocks come (the soonest a transaction is confirmed).
//!
//! A seller choosing the chains to publish on, and a buyer choosing the chain to pay on,
//! weigh the same things. The server reads them once for everyone, every few seconds:
//! the latest block (its base fee and time), the block `SPAN` below it (for the interval),
//! the node's suggested tip, the chain's ETH/USD feed, and on an OP Stack chain the fee its
//! gas price oracle asks for data posted to Ethereum. Each step's cost is its gas (measured
//! from the standard's own history, `tools/gas-measure.py`) times base fee plus tip, plus the
//! data fee for transactions of its size, turned into dollars at the feed's price.
//!
//! Nothing here is trusted by anything else: the numbers are a guide beside a choice, read
//! from public chain state anyone can read again.

use anyhow::{anyhow, Result};
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use crate::app::App;
use crate::config::Chain;
use crate::db::{self, iso};
use crate::index::Net;

/// How often every chain is read.
const EVERY: Duration = Duration::from_secs(8);
/// One chain's round is given up after this long; its last reading stands meanwhile.
const ROUND_MAX: Duration = Duration::from_secs(20);
/// A reading older than this is not served: the page says the chain cannot be read.
pub const STALE_SECS: i64 = 90;
/// The block interval is the average over this many blocks.
const SPAN: u64 = 50;
/// A feed that has not been updated for this long is not used (their heartbeats are a day
/// at most).
const FEED_MAX_AGE: i64 = 2 * 86_400;
/// The CNY/USD feed on Ethereum. A yuan's price does not follow the forex market over a weekend
/// or a holiday, so its answer is good for longer.
const CNY_USD: &str = "0xef8a4af35cd47424672e3c590abd37fbb7a7759a";
const CNY_MAX_AGE: i64 = 5 * 86_400;

/// `latestRoundData()` of a Chainlink aggregator: (roundId, answer, startedAt, updatedAt, …).
const SEL_LATEST_ROUND: &str = "0xfeaf968c";
/// `decimals()`.
const SEL_DECIMALS: &str = "0x313ce567";
/// The OP Stack's gas price oracle, the same predeploy on every such chain.
const L1_ORACLE: &str = "0x420000000000000000000000000000000000000f";
/// `getL1FeeUpperBound(uint256 unsignedTxSize)`.
const SEL_L1_UPPER: &str = "0xf1c7a58b";
/// The two sizes the data fee is asked at; it is linear in the size between and beyond them.
const L1_SIZES: (u64, u64) = (256, 4096);
/// What a transaction carries besides its input: nonce, fees, gas, to, value, chain id.
const TX_OVERHEAD: u64 = 120;

/// One transaction of a step: the gas it uses and the bytes of its input.
pub struct Tx {
    pub gas: u64,
    pub input: u64,
}

/// A step of an order as one side sends it: one transaction or two.
pub struct Step {
    pub key: &'static str,
    /// `buyer` or `seller`.
    pub by: &'static str,
    pub txs: &'static [Tx],
}

/// The market's steps and what each uses: the medians over the standard's thirty most recent
/// orders on Sepolia, rounded up (`tools/gas-measure.py`, 2026-12-20). The logic of
/// December 2026 changed only the judge's calls and the seat views; measured again when one of
/// these steps changes.
pub const STEPS: [Step; 5] = [
    // The buyer's payment: one USDC transfer to the order's address, which has held none before.
    Step {
        key: "pay",
        by: "buyer",
        txs: &[Tx { gas: 62_300, input: 68 }],
    },
    Step {
        key: "confirm",
        by: "buyer",
        txs: &[Tx { gas: 486_000, input: 4 }],
    },
    // Publishing an item: one posting on the board, its listing document as calldata.
    Step {
        key: "post",
        by: "seller",
        txs: &[Tx { gas: 167_000, input: 2_372 }],
    },
    // Opening a case: deploying the order's instance, then opening it.
    Step {
        key: "open",
        by: "seller",
        txs: &[Tx { gas: 281_000, input: 87 }, Tx { gas: 2_709_000, input: 1_956 }],
    },
    Step {
        key: "claim",
        by: "seller",
        txs: &[Tx { gas: 179_000, input: 36 }],
    },
];

/// What was read from one chain in one round.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// When it was read, in seconds.
    pub at: i64,
    pub block: u64,
    /// Milliseconds between blocks, averaged over `SPAN`.
    pub block_ms: u64,
    /// Base fee of the latest block plus the suggested tip, in wei per gas.
    pub gas_wei: u128,
    /// One ETH in dollars × 10^8, from the feed. None without a usable feed.
    pub eth_usd: Option<u128>,
    /// One yuan in dollars × 10^8, read on Ethereum only: what turns a platform's price into
    /// the estimate a buyer sees (spec §5.5).
    pub cny_usd: Option<u128>,
    /// The data fee in wei at the two `L1_SIZES`. None off the OP Stack.
    pub l1: Option<(u128, u128)>,
}

/// The data fee for a transaction of `size` bytes, on the line through the two readings.
pub fn l1_fee(l1: (u128, u128), size: u64) -> u128 {
    let (s1, s2) = (L1_SIZES.0 as i128, L1_SIZES.1 as i128);
    let (f1, f2) = (l1.0 as i128, l1.1 as i128);
    let f = f1 + (f2 - f1) * (size as i128 - s1) / (s2 - s1);
    f.max(0) as u128
}

/// What a step costs in wei under a reading.
pub fn step_wei(r: &Reading, s: &Step) -> u128 {
    s.txs
        .iter()
        .map(|t| t.gas as u128 * r.gas_wei + r.l1.map(|l| l1_fee(l, t.input + TX_OVERHEAD)).unwrap_or(0))
        .sum()
}

/// A feed's answer with `decimals` places as dollars × 10^8.
pub fn price8(answer: u128, decimals: u32) -> u128 {
    if decimals >= 8 {
        answer / 10u128.pow(decimals - 8)
    } else {
        answer.saturating_mul(10u128.pow(8 - decimals))
    }
}

/// Wei as dollars with six decimals, rounded to the nearest. `price` is dollars × 10^8 an ETH.
pub fn usd6(wei: u128, price: u128) -> String {
    // dollars × 10^6 = wei × price / 10^(18 + 8 − 6)
    const DIV: u128 = 10u128.pow(20);
    let micro = wei.saturating_mul(price).saturating_add(DIV / 2) / DIV;
    format!("{}.{:06}", micro / 1_000_000, micro % 1_000_000)
}

/// A price (dollars × 10^8) with two decimals.
fn usd2(price: u128) -> String {
    let cents = (price + 500_000) / 1_000_000;
    format!("{}.{:02}", cents / 100, cents % 100)
}

/// One chain's entry in the answer.
pub fn entry(c: &Chain, r: &Reading) -> Value {
    let mut steps = Map::new();
    for s in &STEPS {
        let wei = step_wei(r, s);
        steps.insert(
            s.key.to_string(),
            json!({"by": s.by, "wei": wei.to_string(), "usd": r.eth_usd.map(|p| usd6(wei, p)), "txs": s.txs.len()}),
        );
    }
    json!({
        "chain": c.id, "at": iso(r.at), "block": r.block,
        "blockMs": r.block_ms,
        "gasWei": r.gas_wei.to_string(), "ethUsd": r.eth_usd.map(usd2), "cnyUsd": r.cny_usd.map(|p| format!("{}.{:08}", p / 100_000_000, p % 100_000_000)), "l1": r.l1.is_some(), "steps": steps,
    })
}

/// The readings held for the endpoint.
#[derive(Default)]
pub struct Fees {
    readings: RwLock<BTreeMap<u64, Reading>>,
    /// In sample mode: the ready-made entries, stamped with the time of asking.
    sample: Option<Vec<Value>>,
}

impl Fees {
    pub fn open(cfg: &crate::config::Config) -> Fees {
        let sample = cfg.sample.then(|| {
            std::fs::read(cfg.data_dir.join("sample").join("live.json"))
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                .and_then(|v| v["chains"].as_array().cloned())
                .unwrap_or_default()
        });
        Fees {
            readings: RwLock::default(),
            sample,
        }
    }

    fn set(&self, chain: u64, r: Reading) {
        self.readings.write().unwrap_or_else(|e| e.into_inner()).insert(chain, r);
    }

    /// The entries to serve now: every chain with a reading young enough, in config order.
    pub fn entries(&self, chains: &[Chain], now: i64) -> Vec<Value> {
        if let Some(s) = &self.sample {
            return s
                .iter()
                .cloned()
                .map(|mut v| {
                    v["at"] = json!(iso(now));
                    v
                })
                .collect();
        }
        let held = self.readings.read().unwrap_or_else(|e| e.into_inner());
        chains
            .iter()
            .filter_map(|c| held.get(&c.id).filter(|r| now - r.at <= STALE_SECS).map(|r| entry(c, r)))
            .collect()
    }
}

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/chains/live", get(live))
}

/// `{now, chains: [entry…]}`. A chain that cannot be read is left out.
async fn live(State(app): State<Arc<App>>, headers: HeaderMap) -> Response {
    crate::market::tagged(&headers, "chains", app.fees.entries(&app.cfg.chains, db::now()))
}

fn word(hex: &str, i: usize) -> Option<u128> {
    let h = hex.strip_prefix("0x").unwrap_or(hex);
    let w = h.get(i * 64..(i + 1) * 64)?;
    // The numbers read here fit 128 bits; one that does not is not a number to use.
    if w[..32].bytes().any(|b| b != b'0') {
        return None;
    }
    u128::from_str_radix(&w[32..], 16).ok()
}

fn quantity(v: &Value) -> Option<u128> {
    u128::from_str_radix(v.as_str()?.strip_prefix("0x")?, 16).ok()
}

/// A block's time in milliseconds and its base fee. Chains with blocks faster than a second
/// give the time to the millisecond (`timestampMs`); the others to the second.
async fn block(net: &Net, n: u64) -> Result<(u128, u128)> {
    let b = net.rpc.call_once("eth_getBlockByNumber", json!([format!("0x{n:x}"), false])).await?;
    let ms = match b.get("timestampMs").and_then(quantity) {
        Some(ms) => ms,
        None => b.get("timestamp").and_then(quantity).ok_or_else(|| anyhow!("block {n}: no timestamp"))? * 1000,
    };
    // A chain before EIP-1559 has no base fee: the tip is then the whole price.
    let base = b.get("baseFeePerGas").and_then(quantity).unwrap_or(0);
    Ok((ms, base))
}

/// What a Chainlink feed answers, in dollars × 10^8; None when it does not, or its answer is
/// older than `max_age`.
async fn feed(net: &Net, address: &str, now: i64, max_age: i64) -> Option<u128> {
    let round = net.rpc.eth_call_once(address, SEL_LATEST_ROUND).await.ok()?;
    let dec = net.rpc.eth_call_once(address, SEL_DECIMALS).await.ok()?;
    let (answer, updated, dec) = (word(&round, 1)?, word(&round, 3)?, word(&dec, 0)?);
    (answer > 0 && dec <= 18 && now - (updated as i64) <= max_age).then(|| price8(answer, dec as u32))
}

/// One round on one chain.
pub async fn read(c: &Chain, net: &Net, now: i64) -> Result<Reading> {
    let latest = net.rpc.call_once("eth_blockNumber", json!([])).await?;
    let latest = quantity(&latest).ok_or_else(|| anyhow!("eth_blockNumber: malformed answer"))? as u64;
    if latest < 2 {
        return Err(anyhow!("the chain has no two blocks to read an interval from"));
    }
    let span = SPAN.min(latest - 1);
    let (t1, base) = block(net, latest).await?;
    let (t0, _) = block(net, latest - span).await?;
    let block_ms = (t1.saturating_sub(t0) / span as u128) as u64;
    // A node without the method, or one that refuses it, leaves the tip at nothing.
    let tip = match net.rpc.call_once("eth_maxPriorityFeePerGas", json!([])).await {
        Ok(v) => quantity(&v).unwrap_or(0),
        Err(_) => 0,
    };
    let eth_usd = match &c.eth_usd {
        Some(f) => feed(net, f, now, FEED_MAX_AGE).await,
        None => None,
    };
    let cny_usd = match c.id {
        1 => feed(net, CNY_USD, now, CNY_MAX_AGE).await,
        _ => None,
    };
    let l1 = if c.op_stack {
        let ask = |size: u64| {
            let data = format!("{SEL_L1_UPPER}{size:064x}");
            async move { net.rpc.eth_call_once(L1_ORACLE, &data).await.ok().and_then(|h| word(&h, 0)) }
        };
        match (ask(L1_SIZES.0).await, ask(L1_SIZES.1).await) {
            (Some(a), Some(b)) => Some((a, b)),
            // Without the data fee the cost would read too low: say nothing rather than that.
            _ => return Err(anyhow!("the gas price oracle did not answer")),
        }
    } else {
        None
    };
    Ok(Reading {
        at: now,
        block: latest,
        block_ms,
        gas_wei: base + tip,
        eth_usd,
        cny_usd,
        l1,
    })
}

/// One task per chain, each reading it every `EVERY` for as long as the server runs.
pub fn start(app: &Arc<App>) -> Vec<tokio::task::JoinHandle<()>> {
    if app.cfg.sample {
        return Vec::new();
    }
    app.cfg
        .chains
        .iter()
        .filter_map(|c| {
            let (app, c, net) = (app.clone(), c.clone(), app.market.nets.get(&c.id)?.clone());
            Some(tokio::spawn(async move {
                let mut tick = tokio::time::interval(EVERY);
                tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                loop {
                    tick.tick().await;
                    match tokio::time::timeout(ROUND_MAX, read(&c, &net, db::now())).await {
                        Ok(Ok(r)) => app.fees.set(c.id, r),
                        Ok(Err(e)) => tracing::debug!(chain = c.id, "live reading: {e:#}"),
                        Err(_) => tracing::debug!(chain = c.id, "live reading: timed out"),
                    }
                }
            }))
        })
        .collect()
}

/// `akhuzan-market chains [--json]`: one reading of every configured chain, printed. True
/// when every chain answered.
pub async fn run_cli(cfg: &crate::config::Config, args: &[String]) -> Result<bool> {
    let as_json = match args {
        [] => false,
        [a] if a == "--json" => true,
        _ => return Err(anyhow!("usage: akhuzan-market chains [--json]")),
    };
    let mut all = true;
    for c in &cfg.chains {
        let net = Net::new(c)?;
        match tokio::time::timeout(ROUND_MAX, read(c, &net, db::now())).await {
            Ok(Ok(r)) => {
                let e = entry(c, &r);
                if as_json {
                    println!("{e}");
                    continue;
                }
                println!(
                    "{} (chain {}): block {}, a block every {:.1} s, {} wei a gas, ETH {}",
                    c.name,
                    c.id,
                    r.block,
                    r.block_ms as f64 / 1000.0,
                    r.gas_wei,
                    e["ethUsd"].as_str().map(|p| format!("${p}")).unwrap_or_else(|| "without a price feed".into()),
                );
                for s in &STEPS {
                    let v = &e["steps"][s.key];
                    println!(
                        "  {:8} {:7} {}",
                        s.key,
                        s.by,
                        v["usd"]
                            .as_str()
                            .map(|u| format!("${u}"))
                            .unwrap_or_else(|| format!("{} wei", v["wei"].as_str().unwrap_or("?")))
                    );
                }
            }
            Ok(Err(e)) => {
                all = false;
                eprintln!("{} (chain {}): {e:#}", c.name, c.id);
            }
            Err(_) => {
                all = false;
                eprintln!("{} (chain {}): no answer within {} s", c.name, c.id, ROUND_MAX.as_secs());
            }
        }
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading() -> Reading {
        Reading {
            at: 0,
            block: 100,
            block_ms: 2000,
            gas_wei: 6_242_748,
            eth_usd: Some(153_753_117_201),
            cny_usd: None,
            l1: None,
        }
    }

    #[test]
    fn dollars_to_six_places() {
        let price = 153_753_117_201; // $1,537.53117201
                                     // 60,000 gas at 6,242,748 wei is 374,564,880,000 wei: $0.000576 at that price.
        assert_eq!(usd6(60_000 * 6_242_748, price), "0.000576");
        // One ETH at the feed's price, rounded to the nearest millionth.
        assert_eq!(usd6(10u128.pow(18), price), "1537.531172");
        assert_eq!(usd6(0, price), "0.000000");
        // Half a millionth rounds up; just under it rounds down.
        assert_eq!(usd6(5 * 10u128.pow(11), 100_000_000), "0.000001");
        assert_eq!(usd6(5 * 10u128.pow(11) - 1, 100_000_000), "0.000000");
        // A feed with eighteen decimals, or with six, reads the same as one with eight.
        assert_eq!(price8(2_000 * 10u128.pow(18), 18), 200_000_000_000);
        assert_eq!(price8(2_000_000_000, 6), 200_000_000_000);
        assert_eq!(usd6(10u128.pow(18), price8(2_000 * 10u128.pow(18), 18)), "2000.000000");
        // A thousand ETH of fees does not overflow.
        assert_eq!(usd6(10u128.pow(21), price), "1537531.172010");
        assert_eq!(usd2(price), "1537.53");
        assert_eq!(usd2(199_999_999_999), "2000.00");
    }

    #[test]
    fn data_fee_is_a_line_through_two_readings() {
        let l1 = (1_000, 16_360);
        assert_eq!(l1_fee(l1, 256), 1_000);
        assert_eq!(l1_fee(l1, 4096), 16_360);
        assert_eq!(l1_fee(l1, 2176), 8_680);
        // Beyond the two sizes it stays on the line, and never goes below nothing.
        assert_eq!(l1_fee(l1, 8192), 32_744);
        assert_eq!(l1_fee((0, 16_000), 0), 0);
        assert_eq!(l1_fee((10, 4_000_000), 0), 0);
    }

    #[test]
    fn a_step_adds_its_transactions() {
        let s = Step {
            key: "x",
            by: "seller",
            txs: &[Tx { gas: 100_000, input: 136 }, Tx { gas: 50_000, input: 3976 }],
        };
        let mut r = reading();
        assert_eq!(step_wei(&r, &s), 150_000 * 6_242_748);
        r.l1 = Some((1_000, 16_360));
        assert_eq!(step_wei(&r, &s), 150_000 * 6_242_748 + 1_000 + 16_360);
    }

    #[test]
    fn words_are_read_whole_or_not_at_all() {
        let h = format!("0x{:064x}{:064x}", 7u128, 153_753_117_201u128);
        assert_eq!((word(&h, 0), word(&h, 1), word(&h, 2)), (Some(7), Some(153_753_117_201), None));
        assert_eq!(word(&format!("0x{}", "f".repeat(64)), 0), None);
    }

    #[test]
    fn every_step_is_measured() {
        for s in &STEPS {
            assert!(!s.txs.is_empty() && s.txs.iter().all(|t| t.gas >= 21_000), "{} has no gas figure", s.key);
            assert!(s.by == "buyer" || s.by == "seller");
        }
    }
}
