//! Real postings from Sepolia's board, read as listings.
//!
//! `fixtures/sepolia-posted.json` is a small cut of the board's `Posted` logs (a raw
//! eth_getLogs answer), posted under Eravon's contracts of before December 2026: as they stand
//! none is a listing of today's market, and with the contracts of today written in they read as
//! they did. The ignored test runs the same checks over a full download:
//! `AKHUZAN_POSTED_FILE=posted.json cargo test --test sepolia -- --ignored --nocapture`.

use akhuzan_market::consts;
use akhuzan_market::index::posting_of;
use akhuzan_market::listing::{self, BlockFault, Posting};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const SEPOLIA: u64 = 11_155_111;
const USDC: &str = "0x1c7d4b196cb0c7b01d743fbc6116a902379c7238";
const GUILD: &str = "0x86d87a330940576b3d33e09add32542412b45931";

struct Tally {
    listings: usize,
    ok: usize,
    other_kinds: usize,
    failures: BTreeMap<String, usize>,
    codes: BTreeMap<String, usize>,
    series: usize,
    /// Listings naming any guild, and naming the Akhuzan guild.
    any_guild: usize,
    guilds: usize,
    /// Goods texts carrying a goods-refs fence, and the pictures that read from them.
    refs_fences: usize,
    refs: usize,
    sellers: std::collections::BTreeSet<String>,
}

/// The logic these postings were made under, and its order proxy's code hash.
const EARLIER: (&str, &str) = (
    "0x63c2c2a4b21ad15d68f2a42e746fedb1d8470875",
    "0x9fcd87aa6d3f7b07234d4eba0cd8277506802498b41c377764ef05b3afb5583f",
);

/// The posting as its seller would make it under today's contracts: their values in the terms
/// and the listing, and the two hashes worked out again.
fn renewed(mut p: Posting) -> Posting {
    let sha = |b: &[u8]| format!("0x{}", Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect::<String>());
    let Ok(mut d) = serde_json::from_slice::<Value>(&p.document) else { return p };
    let same = |v: &Value, w: &str| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(w));
    if !same(&d["logic"], EARLIER.0) || !same(&d["proxyCodeHash"], EARLIER.1) {
        return p;
    }
    let md = d["terms"]["inline_md"].as_str().unwrap().replace(EARLIER.0, consts::LOGIC);
    p.key = sha(md.as_bytes());
    d["logic"] = json!(consts::LOGIC);
    d["proxyCodeHash"] = json!(consts::PROXY_CODE_HASH);
    d["terms"]["hash"] = json!(p.key);
    d["terms"]["inline_md"] = json!(md);
    p.document = serde_json::to_vec(&d).unwrap();
    p.hash = sha(&p.document);
    p
}

fn tally(logs: &[Value], renew: bool) -> Tally {
    let mut t = Tally {
        listings: 0,
        ok: 0,
        other_kinds: 0,
        failures: BTreeMap::new(),
        codes: BTreeMap::new(),
        series: 0,
        any_guild: 0,
        guilds: 0,
        refs_fences: 0,
        refs: 0,
        sellers: Default::default(),
    };
    for v in logs {
        let (p, time) = posting_of(SEPOLIA, v).expect("a board log");
        let p = if renew { renewed(p) } else { p };
        assert!(time.is_some(), "the log index gives every log its block time");
        let kind = serde_json::from_slice::<Value>(&p.document)
            .ok()
            .and_then(|d| d["v"].as_str().map(str::to_string));
        if kind.as_deref() != Some("eravon.listing/1") {
            t.other_kinds += 1;
            continue;
        }
        t.listings += 1;
        match listing::read(&p, USDC, GUILD) {
            Ok(l) => {
                t.ok += 1;
                t.sellers.insert(l.seller.clone());
                t.series += l.series.is_some() as usize;
                let terms = listing::terms_block(serde_json::from_slice::<Value>(&p.document).unwrap()["terms"]["inline_md"].as_str().unwrap()).unwrap();
                t.any_guild += terms["guilds"].as_array().is_some_and(|g| !g.is_empty()) as usize;
                t.refs_fences += l.goods.as_deref().is_some_and(|g| g.contains("```eravon.goods-refs/1")) as usize;
                t.guilds += l.guild_ok as usize;
                t.refs += !l.refs.images.is_empty() as usize;
                for c in l.codes() {
                    *t.codes.entry(c.to_string()).or_default() += 1;
                }
                assert_eq!(l.market, Err(BlockFault::Missing), "no real listing carries the market block yet");
                assert!(l.pay_link().starts_with("eravon://open?e="));
            }
            Err(why) => *t.failures.entry(why.to_string()).or_default() += 1,
        }
    }
    t
}

fn logs_of(text: &str) -> Vec<Value> {
    let v: Value = serde_json::from_str(text).expect("JSON");
    v["result"].as_array().cloned().expect("an eth_getLogs answer")
}

#[test]
fn fixture_postings_read_as_listings() {
    let logs = logs_of(include_str!("fixtures/sepolia-posted.json"));
    let t = tally(&logs, false);
    assert_eq!((t.listings, t.ok), (30, 0), "the earlier contracts' listings are none of today's");
    assert_eq!(t.failures, BTreeMap::from([("rule 3: logic".to_string(), 30)]));
    let t = tally(&logs, true);
    assert_eq!((t.listings, t.other_kinds), (30, 1), "30 listings and one settlement offer");
    // Three postings name another address than the poster as the seller: reposts, which
    // eravon.link/1 §2.7 keeps out of every history and spec §3.1 rule 4 refuses.
    assert_eq!(t.failures, BTreeMap::from([("rule 4: order.sellerKey is not the poster".to_string(), 3)]));
    assert_eq!(t.ok, 27);
    assert_eq!(t.codes.get("M-BLOCK"), Some(&27), "none carries the market block");
    assert_eq!(t.codes.get("M-GUILD"), Some(&27), "none names the Akhuzan guild");
    assert_eq!(t.codes.get("M-TOKEN"), Some(&11), "eleven settle in WETH, sixteen in USDC");
    assert_eq!((t.series, t.any_guild, t.guilds), (6, 6, 0));
    // The one goods-refs fence on Sepolia is `page` with no value and no closing fence: not
    // the block's grammar, so it is plain text and names no picture.
    assert_eq!((t.refs_fences, t.refs), (1, 0));
}

#[test]
#[ignore]
fn full_download() {
    let path = std::env::var("AKHUZAN_POSTED_FILE").expect("set AKHUZAN_POSTED_FILE");
    let t = tally(&logs_of(&std::fs::read_to_string(path).expect("readable")), false);
    println!(
        "{} listings ({} other documents) from {} sellers: {} pass rules 1-6; series {}, any guild {}, the Akhuzan guild {}, pictures {}",
        t.listings,
        t.other_kinds,
        t.sellers.len(),
        t.ok,
        t.series,
        t.any_guild,
        t.guilds,
        t.refs
    );
    println!("machine codes: {:?}", t.codes);
    println!("failures: {:#?}", t.failures);
}
