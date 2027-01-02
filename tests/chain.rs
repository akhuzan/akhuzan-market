//! End to end on the chain side: two mock chains answering JSON-RPC, the real server
//! following them, the real review command line, and `verify`.

use akhuzan_market::app::{self, App};
use akhuzan_market::config::Config;
use akhuzan_market::consts;
use akhuzan_market::notify::words as notify_words;
use axum::extract::State;
use axum::routing::post;
use axum::{Json, Router};
use image::{DynamicImage, ImageFormat, RgbImage};
use k256::ecdsa::SigningKey;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tiny_keccak::{Hasher, Keccak};

const SECRET: &str = "5f1e0c8a9b7d6e3f2a1b0c9d8e7f6a5b4c3d2e1f0a9b8c7d6e5f4a3b2c1d0e9f";
/// The standard's order instance runtime code, an EIP-1167 proxy to the logic: its keccak256 is
/// the proxyCodeHash.
const PROXY_CODE: &str = "0x363d3d373d3d3d363d73aabe2b547b555d08c26ad09cec4d9436bd5c2f805af43d82803e903d91602b57fd5bf3";
const ALPHA: u64 = 31_337;
const BETA: u64 = 31_338;
const USDC_A: &str = "0xa0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0";
const USDC_B: &str = "0xb0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0";
const T0: i64 = 1_797_000_000;
const BUYER: &str = "0xbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn sha_hex(b: &[u8]) -> String {
    format!("0x{}", hex(&Sha256::digest(b)))
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn keccak(b: &[u8]) -> [u8; 32] {
    let mut k = Keccak::v256();
    k.update(b);
    let mut out = [0u8; 32];
    k.finalize(&mut out);
    out
}
fn topic(sig: &str) -> String {
    format!("0x{}", hex(&keccak(sig.as_bytes())))
}
fn pad(a: &str) -> String {
    format!("{:0>64}", a.trim_start_matches("0x"))
}
fn word(n: u128) -> String {
    format!("{n:064x}")
}
/// What the mock chains charge: a base fee of 1 gwei and a tip of 0.1 gwei.
const MOCK_BASE_FEE: u64 = 1_000_000_000;
const MOCK_TIP: u64 = 100_000_000;
/// Alpha's ETH/USD feed; beta is an OP Stack chain without one.
const FEED: &str = "0x00000000000000000000000000000000000feed0";

fn time_of(block: u64) -> i64 {
    T0 + 12 * block as i64
}

// ------------------------------------------------------------------ the mock chain

#[derive(Clone, Debug)]
struct Log {
    address: String,
    topics: Vec<String>,
    data: String,
    block: u64,
    log_index: u64,
    tx: String,
}

struct ChainState {
    id: u64,
    latest: u64,
    /// Whether logs carry blockTimestamp (the log index does; a plain node does not).
    with_time: bool,
    logs: Vec<Log>,
    code: HashMap<String, String>,
    calls: HashMap<(String, String), String>,
    /// Calldata by transaction; one that is not here the node does not know.
    inputs: HashMap<String, String>,
    tx_seq: u64,
    /// How many blocks the node's state is behind its logs: code deployed in those blocks is
    /// not there yet at "latest", and a reading at one of those blocks is an error.
    behind: u64,
}

type Mock = Arc<Mutex<ChainState>>;

fn q(n: u64) -> String {
    format!("0x{n:x}")
}

fn unq(v: &Value) -> Option<u64> {
    u64::from_str_radix(v.as_str()?.strip_prefix("0x")?, 16).ok()
}

fn one_or_many(v: &Value) -> Option<Vec<String>> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(vec![s.to_ascii_lowercase()]),
        Value::Array(a) => Some(a.iter().filter_map(|x| x.as_str().map(str::to_ascii_lowercase)).collect()),
        _ => None,
    }
}

async fn rpc(State(m): State<Mock>, Json(req): Json<Value>) -> Json<Value> {
    let st = m.lock().unwrap();
    let p = &req["params"];
    let result: Result<Value, &str> = match req["method"].as_str().unwrap_or("") {
        "eth_chainId" => Ok(json!(q(st.id))),
        "eth_blockNumber" => Ok(json!(q(st.latest))),
        "eth_getBlockByNumber" => {
            let b = unq(&p[0]).unwrap();
            if b > st.latest {
                Ok(Value::Null)
            } else {
                Ok(json!({"number": q(b), "timestamp": q(time_of(b) as u64), "baseFeePerGas": q(MOCK_BASE_FEE)}))
            }
        }
        "eth_getCode" => {
            let addr = p[0].as_str().unwrap().to_ascii_lowercase();
            let view = st.latest.saturating_sub(st.behind);
            let at = match p[1].as_str() {
                Some("latest") | None => Some(view),
                Some(_) => unq(&p[1]).filter(|b| *b <= view),
            };
            // The block an address first spoke in stands for the block its code arrived in.
            let born = st.logs.iter().filter(|l| l.address == addr).map(|l| l.block).min().unwrap_or(0);
            match at {
                None => Err("header not found"),
                Some(b) if st.behind > 0 && born > b => Ok(json!("0x")),
                Some(_) => Ok(json!(st.code.get(&addr).cloned().unwrap_or("0x".into()))),
            }
        }
        "eth_call" => {
            let to = p[0]["to"].as_str().unwrap().to_ascii_lowercase();
            let data = p[0]["data"].as_str().unwrap().to_ascii_lowercase();
            st.calls.get(&(to, data)).map(|v| json!(v)).ok_or("execution reverted")
        }
        "eth_getTransactionByHash" => {
            let tx = p[0].as_str().unwrap_or("").to_ascii_lowercase();
            Ok(st.inputs.get(&tx).map(|i| json!({"hash": tx, "input": i})).unwrap_or(Value::Null))
        }
        "eth_getTransactionReceipt" => {
            let tx = p[0].as_str().unwrap_or("").to_ascii_lowercase();
            let logs: Vec<Value> = st
                .logs
                .iter()
                .filter(|l| l.tx == tx && l.block <= st.latest)
                .map(|l| json!({"address": l.address, "topics": l.topics, "data": l.data, "blockNumber": q(l.block), "logIndex": q(l.log_index), "transactionHash": l.tx}))
                .collect();
            if logs.is_empty() {
                Ok(Value::Null)
            } else {
                Ok(json!({"status": "0x1", "transactionHash": tx, "logs": logs}))
            }
        }
        "eth_getLogs" => {
            let f = &p[0];
            let (from, to) = (unq(&f["fromBlock"]).unwrap(), unq(&f["toBlock"]).unwrap());
            let addrs = one_or_many(&f["address"]);
            let t0 = one_or_many(&f["topics"][0]);
            let mut out: Vec<&Log> = st
                .logs
                .iter()
                .filter(|l| l.block >= from && l.block <= to && l.block <= st.latest)
                .filter(|l| addrs.as_ref().is_none_or(|a| a.contains(&l.address)))
                .filter(|l| t0.as_ref().is_none_or(|t| t.contains(&l.topics[0])))
                .collect();
            out.sort_by_key(|l| (l.block, l.log_index));
            Ok(Value::Array(
                out.iter()
                    .map(|l| {
                        let mut v = json!({"address": l.address, "topics": l.topics, "data": l.data, "blockNumber": q(l.block),
                                           "logIndex": q(l.log_index), "transactionHash": l.tx, "removed": false});
                        if st.with_time {
                            v["blockTimestamp"] = json!(q(time_of(l.block) as u64));
                        }
                        v
                    })
                    .collect(),
            ))
        }
        "eth_maxPriorityFeePerGas" => Ok(json!(q(MOCK_TIP))),
        _ => Err("method not found"),
    };
    Json(match result {
        Ok(r) => json!({"jsonrpc": "2.0", "id": req["id"], "result": r}),
        Err(m) => json!({"jsonrpc": "2.0", "id": req["id"], "error": {"code": 3, "message": m}}),
    })
}

async fn start_mock(id: u64, with_time: bool) -> (Mock, String) {
    let m: Mock = Arc::new(Mutex::new(ChainState {
        id,
        latest: 100,
        with_time,
        logs: Vec::new(),
        code: HashMap::new(),
        calls: HashMap::new(),
        inputs: HashMap::new(),
        tx_seq: 0,
        behind: 0,
    }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let r = Router::new().route("/", post(rpc)).with_state(m.clone());
    tokio::spawn(async move { axum::serve(listener, r).await.unwrap() });
    (m, format!("http://{addr}/"))
}

impl ChainState {
    fn next_tx(&mut self) -> String {
        self.tx_seq += 1;
        format!("0x{:064x}", self.id as u128 * 1_000_000 + self.tx_seq as u128)
    }
    fn push(&mut self, address: &str, topics: Vec<String>, data: String, block: u64) -> String {
        let log_index = self.logs.iter().filter(|l| l.block == block).count() as u64;
        let tx = self.next_tx();
        self.logs.push(Log {
            address: address.to_ascii_lowercase(),
            topics,
            data,
            block,
            log_index,
            tx: tx.clone(),
        });
        tx
    }
}

// ------------------------------------------------------------------ listings

#[derive(Clone)]
struct Spec {
    chain: u64,
    seller: String,
    token: String,
    amount: u128,
    goods: Option<String>,
    /// The goods text's hash when `goods` is None; None for one of no text.
    goods_hash: Option<String>,
    delivery: Option<String>,
    expiry: i64,
    series: Option<(String, u64, u64)>,
    guild: bool,
    nonce: u64,
    /// The first rung's note; None for the usual one.
    note: Option<String>,
    /// The share back and the words of every rung; None for the usual three.
    rungs: Option<Vec<(u64, String)>>,
    /// Seconds the buyer waits for the case to open.
    open_window: u64,
    /// Seconds the buyer has to confirm once delivered.
    confirm_window: u64,
}

fn spec(chain: u64, seller: &str, goods: &str) -> Spec {
    Spec {
        chain,
        seller: seller.to_string(),
        token: if chain == ALPHA { USDC_A } else { USDC_B }.to_string(),
        amount: 25_000_000,
        goods: Some(goods.to_string()),
        goods_hash: None,
        delivery: Some("7 天内交付 · 交付后 3 天内确认\n\n寄出并给运单号".to_string()),
        expiry: T0 + 400 * 86_400,
        series: None,
        guild: true,
        nonce: 1,
        note: None,
        rungs: None,
        open_window: 86_400,
        confirm_window: 259_200,
    }
}

fn goods(title: &str, desc: &str, block: &str, images: &[(&str, &str)]) -> String {
    let mut s = format!("{title}\n\n{desc}");
    if !block.is_empty() {
        s.push_str(&format!("\n\n```akhuzan.market/1\n{block}\n```"));
    }
    if !images.is_empty() {
        s.push_str("\n\n```eravon.goods-refs/1\n");
        for (sha, name) in images {
            s.push_str(&format!("image {sha} {name}\n"));
        }
        s.push_str("```");
    }
    s
}

/// The terms text and the listing document of a spec.
fn build(s: &Spec) -> (String, Vec<u8>) {
    let ladder = json!([
        {"buyerBps": 0, "feeBearer": 0, "sellerBps": 10000, "note_md": s.note.as_deref().unwrap_or("照说明交付")},
        {"buyerBps": 5000, "feeBearer": 2, "sellerBps": 5000},
        {"buyerBps": 10000, "feeBearer": 1, "sellerBps": 0, "note_md": "未交付"}
    ]);
    let ladder = match &s.rungs {
        Some(l) => json!(l
            .iter()
            .map(|(b, w)| json!({"buyerBps": b, "feeBearer": 0, "sellerBps": 10000 - b, "note_md": w}))
            .collect::<Vec<_>>()),
        None => ladder,
    };
    let bare: Vec<Value> = ladder
        .as_array()
        .unwrap()
        .iter()
        .map(|r| json!({"buyerBps": r["buyerBps"], "feeBearer": r["feeBearer"], "sellerBps": r["sellerBps"]}))
        .collect();
    let guilds = if s.guild {
        json!([{"amanahHash": format!("0x{}", "11".repeat(32)), "pointer": format!("galeed:guild:{}:{}", s.chain, consts::GUILD_ADDRESS), "quoteHash": format!("0x{}", "22".repeat(32))}])
    } else {
        json!([{"amanahHash": format!("0x{}", "11".repeat(32)), "pointer": format!("galeed:guild:{}:0x{}", s.chain, "77".repeat(20)), "quoteHash": format!("0x{}", "22".repeat(32))}])
    };
    let mut t = json!({
        "amount": s.amount.to_string(), "buyerMayOpen": true, "chainId": s.chain, "confirmWindow": s.confirm_window, "deliveryWindow": 604_800,
        "expiry": s.expiry, "guilds": guilds, "judges": [], "ladder": ladder, "logic": consts::LOGIC, "nonce": s.nonce,
        "openWindow": s.open_window, "sellerFund": s.seller, "sellerKey": s.seller, "sellerPayout": s.seller, "token": s.token,
        "v": "eravon.terms/1",
    });
    match &s.goods {
        Some(g) => t["goods_md"] = json!(g),
        None => t["goodsHash"] = json!(s.goods_hash.clone().unwrap_or_else(|| sha_hex(b"private goods"))),
    }
    match &s.delivery {
        Some(d) => t["delivery_md"] = json!(d),
        None => t["deliveryHash"] = json!(sha_hex(b"private delivery")),
    }
    if let Some((id, stage, stages)) = &s.series {
        t["series"] = json!({"id": id, "stage": stage, "stages": stages});
    }
    let md = format!("```eravon.terms/1\n{t}\n```\n");
    let order = json!({
        "amount": s.amount.to_string(), "buyerMayOpen": true, "confirmWindow": s.confirm_window, "deliveryWindow": 604_800, "expiry": s.expiry,
        "ladder": bare,
        "nonce": s.nonce, "openWindow": s.open_window, "sellerFund": s.seller, "sellerKey": s.seller, "sellerPayout": s.seller,
    });
    let doc = json!({
        "chainId": s.chain, "guilds": [], "judges": [], "logic": consts::LOGIC, "order": order, "proxyCodeHash": consts::PROXY_CODE_HASH,
        "terms": {"hash": sha_hex(md.as_bytes()), "inline_md": md}, "token": s.token, "v": "eravon.listing/1",
    });
    (md, doc.to_string().into_bytes())
}

struct Posted {
    terms_hash: String,
    hash: String,
    tx: String,
    block: u64,
    log_index: u64,
}

fn post_listing(m: &Mock, s: &Spec, block: u64) -> Posted {
    let (md, doc) = build(s);
    let terms_hash = sha_hex(md.as_bytes());
    let hash = sha_hex(&doc);
    let mut padded = doc.clone();
    padded.resize(doc.len().div_ceil(32) * 32, 0);
    let data = format!("0x{}{}{}", word(32), word(doc.len() as u128), hex(&padded));
    let mut st = m.lock().unwrap();
    let tx = st.push(
        consts::BOARD,
        vec![topic(consts::SIG_POSTED), format!("0x{}", pad(&s.seller)), terms_hash.clone(), hash.clone()],
        data,
        block,
    );
    let log_index = st.logs.last().unwrap().log_index;
    Posted {
        terms_hash,
        hash,
        tx,
        block,
        log_index,
    }
}

fn revoke(m: &Mock, seller: &str, terms_hash: &str, block: u64) {
    m.lock().unwrap().push(
        consts::LOGIC,
        vec![topic(consts::SIG_REVOKED), format!("0x{}", pad(seller)), terms_hash.to_string()],
        "0x".into(),
        block,
    );
}

/// Where the order instance of a named case stands: the address its case's id derives.
fn order_at(name: &str) -> String {
    let case = keccak(name.as_bytes());
    let at = akhuzan_market::index::order_address(consts::LOGIC, &case).unwrap();
    known_case(&at, case);
    at
}
fn cases() -> &'static Mutex<HashMap<String, [u8; 32]>> {
    static CASES: std::sync::OnceLock<Mutex<HashMap<String, [u8; 32]>>> = std::sync::OnceLock::new();
    CASES.get_or_init(Default::default)
}
/// The id of the case an address holds; at one `order_at` did not give, an id that is not its own.
fn case_of(at: &str) -> String {
    format!("0x{}", hex(&cases().lock().unwrap().get(at).copied().unwrap_or_else(|| keccak(at.as_bytes()))))
}
fn known_case(at: &str, case: [u8; 32]) {
    cases().lock().unwrap().insert(at.to_string(), case);
}

/// An order instance with the standard's code (or other code), opened under `terms_hash`. At an
/// address `order_at` did not give, it is a forgery: the log names a case that stands elsewhere.
fn open_order(m: &Mock, instance: &str, seller: &str, terms_hash: &str, amount: u128, block: u64, proxy: bool) -> String {
    let mut st = m.lock().unwrap();
    st.code.insert(instance.to_string(), if proxy { PROXY_CODE.into() } else { "0x6000".into() });
    let case_id = case_of(instance);
    let data = format!(
        "0x{}{}{}",
        pad("0x0000000000000000000000000000000000000000"),
        word(amount),
        terms_hash.trim_start_matches("0x")
    );
    st.push(
        instance,
        vec![
            topic(consts::SIG_OPENED),
            case_id.clone(),
            format!("0x{}", pad(seller)),
            format!("0x{}", pad(BUYER)),
        ],
        data,
        block,
    );
    case_id
}

/// The buyer named in the newest `Opened` log.
fn bought_by(m: &Mock, buyer: &str) {
    let mut st = m.lock().unwrap();
    let l = st.logs.iter_mut().rev().find(|l| l.topics[0] == topic(consts::SIG_OPENED)).unwrap();
    l.topics[3] = format!("0x{}", pad(buyer));
}

fn event(m: &Mock, instance: &str, sig: &str, words: &[u128], block: u64) -> String {
    let data = format!("0x{}", words.iter().map(|w| word(*w)).collect::<String>());
    m.lock().unwrap().push(instance, vec![topic(sig)], data, block)
}

fn set_latest(m: &Mock, latest: u64) {
    m.lock().unwrap().latest = latest;
}

// ------------------------------------------------------------------ the server

struct Srv {
    base: String,
    /// The admin listener.
    admin: String,
    app: Option<std::sync::Arc<App>>,
    http: reqwest::Client,
    dir: tempfile::TempDir,
    config: PathBuf,
    cfg_text: String,
}

/// The seed of the account `[judge]` names.
const JUDGE_KEY: u8 = 174;
const ADMIN_TOKEN: &str = "chain-test-admin-token-0123";
/// The listed referrer and its declarations: two on alpha (a high share and a low one), one
/// on beta.
const REFERRER: &str = "0xeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";
fn decl(b: &str) -> String {
    format!("0x{}", b.repeat(32))
}

fn address_of(k: &SigningKey) -> String {
    let p = k.verifying_key().to_sec1_point(false);
    format!("0x{}", hex(&keccak(&p.as_bytes()[1..])[12..]))
}

fn personal_sign(k: &SigningKey, msg: &str) -> String {
    let mut b = format!("\x19Ethereum Signed Message:\n{}", msg.len()).into_bytes();
    b.extend_from_slice(msg.as_bytes());
    let (sig, rid) = k.sign_prehash_recoverable(&keccak(&b));
    let mut raw = sig.to_bytes().to_vec();
    raw.push(27 + rid.to_byte());
    format!("0x{}", hex(&raw))
}

/// What Eravon reads out of a proof link: its five parts, the return address decoded.
fn read_proof_link(link: &str) -> BTreeMap<String, String> {
    let mut parts: BTreeMap<String, String> = link
        .strip_prefix("eravon://prove?")
        .unwrap()
        .split('&')
        .map(|p| p.split_once('=').unwrap())
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let back = base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, &parts["back"]).unwrap();
    parts.insert("back".into(), String::from_utf8(back).unwrap());
    assert_eq!(parts.len(), 5, "{link}");
    parts
}

/// Where Eravon runs as a page for this market's buyers.
const ERAVON_WEB: &str = "https://eravon.market.example";

fn config_text(dir: &Path, site: &str, a: &str, b: &str) -> String {
    let judge = address_of(&SigningKey::from_slice(&[JUDGE_KEY; 32]).unwrap());
    let chain = |key: &str, id: u64, usdc: &str, url: &str| {
        format!(
            "[chains.{key}]\nid = {id}\nname = \"{key}\"\nname_zh = \"{key}链\"\nshort = \"{key}\"\nshort_zh = \"{key}\"\nexplorer = \"https://{key}.example\"\n\
             usdc = \"{usdc}\"\nlogs = [\"{url}\"]\nrpc = [\"{url}\"]\nbrowser_rpc = [\"https://{key}-rpc.example/v1\"]\nboard_from = 10\nlogic_from = 12\n\
             confirmations = 2\npoll_secs = 1\n{}",
            if key == "alpha" { format!("eth_usd = \"{FEED}\"\n") } else { "op_stack = true\n".to_string() }
        )
    };
    format!(
        "data_dir = {:?}\nweb_dir = {:?}\nsite_origin = \"{site}\"\nsecret = \"{SECRET}\"\nadmin_token = \"{ADMIN_TOKEN}\"\nbuyer_proofs = true\nclient_ip_header = \"x-visitor\"\neravon_web = \"{ERAVON_WEB}\"\n[judge]\naccount = \"{judge}\"\n{}{}\
         [[referrers]]\naddress = \"{REFERRER}\"\nname = \"阿中\"\n\
         [[referrers.declarations]]\nchain = {ALPHA}\nid = \"{}\"\nbps = 5000\nclient_days = 90\nfrom = \"2026-11-01T00:00:00Z\"\nuntil = \"2099-12-31T00:00:00Z\"\n\
         [[referrers.declarations]]\nchain = {ALPHA}\nid = \"{}\"\nbps = 1000\nclient_days = 3650\nfrom = \"2026-11-01T00:00:00Z\"\nuntil = \"2099-12-31T00:00:00Z\"\n\
         [[referrers.declarations]]\nchain = {BETA}\nid = \"{}\"\nbps = 3000\nclient_days = 90\nfrom = \"2026-11-01T00:00:00Z\"\nuntil = \"2099-12-31T00:00:00Z\"\n\
         [[referrers.declarations]]\nchain = {ALPHA}\nid = \"{}\"\nbps = 9000\nclient_days = 90\nfrom = \"2026-01-01T00:00:00Z\"\nuntil = \"2026-02-01T00:00:00Z\"\n",
        dir.join("data").to_str().unwrap(),
        dir.join("web").to_str().unwrap(),
        chain("alpha", ALPHA, USDC_A, a),
        chain("beta", BETA, USDC_B, b),
        decl("dd"),
        decl("cc"),
        decl("99"),
        decl("77"),
    )
}

async fn start(a: &str, b: &str) -> Srv {
    start_with(a, b, false).await
}

/// `browser_mock`: the endpoints /api/config hands to browsers (and to the MCP server) are the
/// mock chains themselves.
async fn start_with(a: &str, b: &str, browser_mock: bool) -> Srv {
    start_more(a, b, browser_mock, "").await
}

async fn start_more(a: &str, b: &str, browser_mock: bool, more: &str) -> Srv {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("web")).unwrap();
    std::fs::write(dir.path().join("web/index.html"), "<!doctype html>").unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let admin = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let admin_addr = admin.local_addr().unwrap();
    let mut text = config_text(dir.path(), &format!("http://{addr}"), a, b);
    text.push_str(more);
    if browser_mock {
        text = text.replace("https://alpha-rpc.example/v1", a).replace("https://beta-rpc.example/v1", b);
    }
    let config = dir.path().join("config.toml");
    std::fs::write(&config, &text).unwrap();
    let app = App::open(Config::parse(&text).unwrap()).unwrap();
    tokio::spawn(app::serve(app.clone(), listener, Some(admin), std::future::pending()));
    Srv {
        base: format!("http://{addr}"),
        admin: format!("http://{admin_addr}"),
        app: Some(app),
        http: reqwest::Client::new(),
        dir,
        config,
        cfg_text: text,
    }
}

impl Srv {
    fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }
    async fn get(&self, path: &str) -> (u16, Value) {
        let res = self.http.get(format!("{}{path}", self.base)).send().await.unwrap();
        let s = res.status().as_u16();
        let t = res.text().await.unwrap();
        (s, serde_json::from_str(&t).unwrap_or(Value::String(t)))
    }
    async fn get_json(&self, path: &str, token: &str) -> (u16, Value) {
        let res = self.http.get(format!("{}{path}", self.base)).bearer_auth(token).send().await.unwrap();
        (res.status().as_u16(), res.json().await.unwrap_or(Value::Null))
    }
    fn catalog(&self) -> Value {
        std::fs::read(self.data().join("public/catalog.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(Value::Null)
    }
    fn item(&self, id: &str) -> Option<Value> {
        self.catalog()["items"].as_array()?.iter().find(|i| i["id"] == id).cloned()
    }
    /// Wait until both chains are indexed to `latest − 2`.
    async fn indexed(&self, a: u64, b: u64) {
        wait("indexing", || async {
            let (_, h) = self.get("/api/health").await;
            h["chains"][ALPHA.to_string()]["head"] == a - 2 && h["chains"][BETA.to_string()]["head"] == b - 2
        })
        .await;
    }
    fn cli(&self, args: &[&str]) -> (bool, String, String) {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_akhuzan-market"))
            .arg("--config")
            .arg(&self.config)
            .args(args)
            .output()
            .unwrap();
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }
    /// The pending review key of an item, waiting for the indexer to see it.
    async fn pending_key(&self, item_id: &str) -> String {
        let mut key = String::new();
        wait("a pending review", || {
            let (ok, out, err) = self.cli(&["review", "list", "--status", "pending", "--json"]);
            assert!(ok, "{err}");
            key = out
                .lines()
                .filter_map(|l| serde_json::from_str::<Value>(l).ok())
                .find(|v| v["item"] == item_id)
                .and_then(|v| v["key"].as_str().map(str::to_string))
                .unwrap_or_default();
            let found = !key.is_empty();
            async move { found }
        })
        .await;
        key
    }
    async fn sign_in(&self, seed: u8) -> (String, String) {
        let k = SigningKey::from_slice(&[seed; 32]).unwrap();
        let address = address_of(&k);
        let ch: Value = self
            .http
            .post(format!("{}/api/auth/challenge", self.base))
            .json(&json!({"address": address}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let msg = ch["message"].as_str().unwrap();
        let v: Value = self
            .http
            .post(format!("{}/api/auth/login", self.base))
            .json(&json!({"address": address, "nonce": ch["nonce"], "signature": personal_sign(&k, msg)}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        (address, v["token"].as_str().unwrap().to_string())
    }
    async fn get_as(&self, path: &str, token: &str) -> (u16, Value) {
        let res = self.http.get(format!("{}{path}", self.base)).bearer_auth(token).send().await.unwrap();
        (res.status().as_u16(), res.json().await.unwrap_or(Value::Null))
    }
    async fn admin_get(&self, path: &str) -> Value {
        let res = self.http.get(format!("{}{path}", self.admin)).bearer_auth(ADMIN_TOKEN).send().await.unwrap();
        assert_eq!(res.status().as_u16(), 200);
        res.json().await.unwrap()
    }
    async fn admin_post(&self, path: &str, body: Value) -> (u16, Value) {
        let res = self
            .http
            .post(format!("{}{path}", self.admin))
            .bearer_auth(ADMIN_TOKEN)
            .json(&body)
            .send()
            .await
            .unwrap();
        (res.status().as_u16(), res.json().await.unwrap_or(Value::Null))
    }
    async fn post_json(&self, path: &str, token: &str, body: Value) -> (u16, Value) {
        let res = self
            .http
            .post(format!("{}{path}", self.base))
            .bearer_auth(token)
            .json(&body)
            .send()
            .await
            .unwrap();
        (res.status().as_u16(), res.json().await.unwrap_or(Value::Null))
    }
    async fn upload(&self, token: &str, seed: u32) -> Value {
        let img = RgbImage::from_fn(300, 400, |x, y| image::Rgb([((x + seed) % 256) as u8, ((y * seed) % 256) as u8, 7]));
        let mut out = Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(img).write_to(&mut out, ImageFormat::Jpeg).unwrap();
        self.http
            .post(format!("{}/api/images", self.base))
            .bearer_auth(token)
            .header("content-type", "image/jpeg")
            .body(out.into_inner())
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap()
    }
}

/// Poll until `f` gives a value.
async fn poll<T, F, Fut>(what: &str, mut f: F) -> T
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Option<T>>,
{
    let end = std::time::Instant::now() + Duration::from_secs(40);
    while std::time::Instant::now() < end {
        if let Some(v) = f().await {
            return v;
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    panic!("timed out waiting for {what}");
}

async fn wait<F, Fut>(what: &str, mut f: F)
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    let end = std::time::Instant::now() + Duration::from_secs(40);
    while std::time::Instant::now() < end {
        if f().await {
            // Most conditions read the published files, which the server writes a moment
            // before the view its endpoints answer from: let that follow.
            tokio::time::sleep(Duration::from_millis(400)).await;
            return;
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    panic!("timed out waiting for {what}");
}

fn id_of(seller: &str, item: &str) -> String {
    format!("{}-{item}", &seller[2..18])
}

// ------------------------------------------------------------------ the tests

/// An order: its instance's last byte, its events after Opened, and the refund it ends with.
type Case = (u8, &'static [(&'static str, &'static [u128])], Option<u64>);

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn catalog_from_the_chain() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (b, b_url) = start_mock(BETA, false).await;
    let srv = start(&a_url, &b_url).await;
    srv.indexed(100, 100).await;
    let (_, cfg) = srv.get("/api/config").await;
    assert_eq!(cfg["rpc"][ALPHA.to_string()], json!(["https://alpha-rpc.example/v1"]));
    let res = srv.http.get(format!("{}/api/config", srv.base)).send().await.unwrap();
    let csp = res.headers()["content-security-policy"].to_str().unwrap().to_string();
    assert!(csp.contains("https://alpha-rpc.example") && csp.contains("https://beta-rpc.example"), "{csp}");
    wait("the empty catalog", || async { srv.catalog()["format"] == "akhuzan.market.catalog/1" }).await;
    assert_eq!(srv.catalog()["items"], json!([]));
    assert_eq!(
        srv.catalog()["heads"][ALPHA.to_string()],
        json!({"block": 98, "time": akhuzan_market::db::iso(time_of(98))})
    );

    // A seller uploads two pictures and posts an item on two chains, naming a shop account.
    let (seller, token) = srv.sign_in(7).await;
    let (shop, shop_token) = srv.sign_in(8).await;
    {
        let mut st = a.lock().unwrap();
        let p = pad(&seller);
        st.calls.insert((USDC_A.into(), format!("0x70a08231{p}")), format!("0x{}", word(900_000_000)));
        st.calls.insert(
            (USDC_A.into(), format!("0xdd62ed3e{p}{}", pad(consts::LOGIC))),
            format!("0x{}", word(400_000_000)),
        );
    }
    let p1 = srv.upload(&token, 1).await;
    let p2 = srv.upload(&token, 2).await;
    let (s1, s2) = (p1["sha256"].as_str().unwrap().to_string(), p2["sha256"].as_str().unwrap().to_string());
    let missing = "ab".repeat(32);
    let block = format!(
        "item headset01\ncategory electronics/audio\nship-from CN-SH\naccount {shop}\nreferrer 0x{}\nlimit 3",
        "ee".repeat(20)
    );
    let g = goods(
        "降噪耳机",
        "头戴式，蓝牙 5.3。",
        &block,
        &[(&missing, "缺.jpg"), (&s1, "正面.jpg"), (&s2, "侧面.jpg")],
    );
    let on_a = post_listing(&a, &spec(ALPHA, &seller, &g), 101);
    let on_b = post_listing(&b, &spec(BETA, &seller, &g), 101);
    // The same seller's other postings, each failing one market rule.
    let mut no_block = spec(ALPHA, &seller, &goods("没有标记块", "正文", "", &[(&s1, "a.jpg")]));
    no_block.nonce = 2;
    let bad_block = spec(
        ALPHA,
        &seller,
        &goods("坏标记块", "正文", "item headset02\nitem again\ncategory electronics/audio", &[(&s1, "a.jpg")]),
    );
    let no_guild = Spec {
        guild: false,
        ..spec(
            ALPHA,
            &seller,
            &goods("没有行会", "正文", "item headset03\ncategory electronics/audio", &[(&s1, "a.jpg")]),
        )
    };
    let wrong_token = Spec {
        token: format!("0x{}", "99".repeat(20)),
        ..spec(
            ALPHA,
            &seller,
            &goods("别的币", "正文", "item headset04\ncategory electronics/audio", &[(&s1, "a.jpg")]),
        )
    };
    let no_picture = spec(
        ALPHA,
        &seller,
        &goods("没有图", "正文", "item headset05\ncategory electronics/audio", &[(&missing, "x.jpg")]),
    );
    let bad_category = spec(
        ALPHA,
        &seller,
        &goods("分类不对", "正文", "item headset06\ncategory electronics/tea", &[(&s1, "a.jpg")]),
    );
    let hash_only = Spec {
        goods: None,
        ..spec(ALPHA, &seller, "")
    };
    for (i, s) in [&no_block, &bad_block, &no_guild, &wrong_token, &no_picture, &bad_category, &hash_only]
        .iter()
        .enumerate()
    {
        post_listing(&a, s, 102 + i as u64);
    }
    // Someone else reposting the seller's document is not a record.
    {
        let (_, doc) = build(&spec(ALPHA, &seller, &g));
        let mut st = a.lock().unwrap();
        let mut padded = doc.clone();
        padded.resize(doc.len().div_ceil(32) * 32, 0);
        st.push(
            consts::BOARD,
            vec![topic(consts::SIG_POSTED), format!("0x{}", pad(BUYER)), on_a.terms_hash.clone(), sha_hex(&doc)],
            format!("0x{}{}{}", word(32), word(doc.len() as u128), hex(&padded)),
            109,
        );
    }
    set_latest(&a, 112);
    set_latest(&b, 104);
    srv.indexed(112, 104).await;
    let id = id_of(&seller, "headset01");

    // Machine faults are shown to the seller with their codes; the new listing waits for review.
    let views = poll("the seller's postings", || async {
        let v = srv.get(&format!("/api/seller/{seller}/listings")).await.1;
        v.as_array().is_some_and(|x| x.len() == 9).then_some(v)
    })
    .await;
    let code_of = |title: &str| -> (String, Vec<String>) {
        let v = views
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["title"] == title)
            .unwrap_or_else(|| panic!("{title} in {views}"));
        (
            v["review"]["result"].as_str().unwrap().to_string(),
            serde_json::from_value(v["review"]["codes"].clone()).unwrap(),
        )
    };
    assert_eq!(code_of("没有标记块"), ("invalid".into(), vec!["M-BLOCK".to_string()]));
    assert_eq!(code_of("坏标记块"), ("invalid".into(), vec!["M-BLOCK".to_string()]));
    assert_eq!(code_of("没有行会"), ("invalid".into(), vec!["M-GUILD".to_string()]));
    assert_eq!(code_of("别的币"), ("invalid".into(), vec!["M-TOKEN".to_string()]));
    assert_eq!(code_of("没有图"), ("invalid".into(), vec!["M-IMAGE".to_string()]));
    assert_eq!(code_of("分类不对"), ("invalid".into(), vec!["M-CATEGORY".to_string()]));
    assert_eq!(code_of(""), ("invalid".into(), vec!["M-BLOCK".to_string()]));
    assert_eq!(code_of("降噪耳机"), ("pending".into(), vec![]));
    assert!(views
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v["title"] == "降噪耳机")
        .all(|v| v["item"] == id && v["onSale"] == true));
    let (ok, out, _) = srv.cli(&["review", "list", "--status", "invalid"]);
    assert!(ok && out.contains("M-GUILD") && out.contains("M-IMAGE"), "{out}");
    assert!(srv.item(&id).is_none(), "pending is not public");

    // Review passes it; both chains' versions share the one decision.
    let key = srv.pending_key(&id).await;
    let (ok, show, err) = srv.cli(&["review", "show", &key]);
    assert!(ok, "{err}");
    assert!(
        show.contains("降噪耳机") && show.contains("MISSING") && show.contains("寄出并给运单号") && show.contains("25 USDC"),
        "{show}"
    );
    let (ok, _, err) = srv.cli(&["review", "reject", &key, "--code", "R11"]);
    assert!(!ok && err.contains("R11"));
    let (ok, out, err) = srv.cli(&["review", "pass", &key]);
    assert!(ok, "{err}");
    assert!(out.contains(&key));
    wait("the item in the catalog", || async { srv.item(&id).is_some() }).await;
    let it = srv.item(&id).unwrap();
    assert_eq!(it["title"], "降噪耳机");
    assert_eq!(it["description"], "头戴式，蓝牙 5.3。");
    assert_eq!(
        (it["category"].as_str(), it["sub"].as_str(), it["shipFrom"].as_str()),
        (Some("electronics"), Some("audio"), Some("CN-SH"))
    );
    assert_eq!(it["price"], "25");
    assert_eq!(it["currency"], "USDC");
    assert_eq!(it["chains"], json!([ALPHA, BETA]));
    assert_eq!(
        it["images"],
        json!([{"sha256": s1, "name": "正面.jpg", "w": 300, "h": 400}, {"sha256": s2, "name": "侧面.jpg", "w": 300, "h": 400}])
    );
    assert_eq!(it["docs"]["goods"]["sha256"], sha_hex(g.as_bytes()));
    assert_eq!(it["limit"], json!({"max": 3, "opened": 0, "left": 3}));
    assert_eq!(it["review"]["result"], "pass");
    assert_eq!(it["postedAt"], akhuzan_market::db::iso(time_of(101)));
    let ph = &it["phases"][0];
    assert_eq!(
        ph["tiers"],
        json!([{"buyerBps": 0, "feeBearer": 0, "note": "照说明交付"}, {"buyerBps": 5000, "feeBearer": 2, "note": ""}, {"buyerBps": 10000, "feeBearer": 1, "note": "未交付"}])
    );
    assert_eq!(ph["delivery"]["text"], "7 天内交付 · 交付后 3 天内确认\n\n寄出并给运单号");
    assert_eq!(ph["delivery"]["onBoard"], true);
    let ls = ph["listings"].as_array().unwrap();
    assert_eq!(ls.len(), 2);
    assert_eq!(ls[0]["chain"], ALPHA);
    assert_eq!(ls[0]["termsHash"], on_a.terms_hash);
    assert_eq!(ls[0]["hash"], on_a.hash);
    assert_eq!(ls[0]["tx"], on_a.tx);
    assert_eq!((ls[0]["block"].as_u64(), ls[0]["logIndex"].as_u64()), (Some(on_a.block), Some(on_a.log_index)));
    assert_eq!(ls[1]["termsHash"], on_b.terms_hash);
    assert_eq!(
        ls[1]["postedAt"],
        akhuzan_market::db::iso(time_of(101)),
        "beta's logs carry no time: read from the block"
    );
    let link = format!(
        "{{\"chainId\":{ALPHA},\"hash\":\"{}\",\"tx\":\"{}\",\"v\":\"eravon.link/1\"}}",
        on_a.hash, on_a.tx
    );
    use base64::Engine;
    assert_eq!(
        ls[0]["payLink"],
        format!("eravon://open?e={}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(link))
    );
    let cat = srv.catalog();
    let s = cat["sellers"].as_array().unwrap().iter().find(|s| s["address"] == seller).unwrap().clone();
    assert_eq!(s["account"], shop, "{s}");
    assert_eq!(s["referrer"], format!("0x{}", "ee".repeat(20)));
    assert_eq!(s["funds"], json!({ALPHA.to_string(): seller, BETA.to_string(): seller}));
    assert_eq!(cat["referrers"][0]["declarations"][0]["clientDays"], 90);
    // Published beside the catalog.
    // (The catalog is written first; the files beside it follow within the same pass.)
    wait("reviews.json", || async {
        std::fs::read(srv.data().join("public/reviews.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .is_some_and(|v| v["reviews"][0]["key"] == key.as_str())
    })
    .await;
    wait("the item file", || async { srv.data().join(format!("public/items/{id}.json")).exists() }).await;
    let rv: Value = serde_json::from_slice(&std::fs::read(srv.data().join("public/reviews.json")).unwrap()).unwrap();
    assert_eq!(rv["reviews"][0]["key"], key);
    assert_eq!(rv["reviews"][0]["result"], "pass");
    let one: Value = serde_json::from_slice(&std::fs::read(srv.data().join(format!("public/items/{id}.json"))).unwrap()).unwrap();
    assert_eq!(one["format"], "akhuzan.market.item/1");
    assert_eq!(one["seller"]["address"], seller);
    let search: Value = serde_json::from_slice(&std::fs::read(srv.data().join("public/search.json")).unwrap()).unwrap();
    assert_eq!(search["items"][0]["id"], id);
    assert_eq!(search["items"][0]["shop"], "");

    // The items table follows the catalog. The key names the account on chain; until the
    // account names the key back, the shop has no inbox and no profile.
    let (_, btoken) = srv.sign_in(9).await;
    let ask = || async {
        srv.http
            .post(format!("{}/api/conversations", srv.base))
            .bearer_auth(&btoken)
            .json(&json!({"item": id}))
            .send()
            .await
            .unwrap()
            .status()
    };
    assert_eq!(ask().await, 400);
    let (_, l) = srv.get(&format!("/api/seller/{seller}/listings")).await;
    assert!(
        l.as_array().unwrap().iter().any(|p| p["item"] == id.as_str() && p["account"] == shop.as_str()),
        "{l}"
    );
    let r = srv
        .http
        .put(format!("{}/api/me/sellers/{seller}", srv.base))
        .bearer_auth(&shop_token)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let r = srv
        .http
        .post(format!("{}/api/conversations", srv.base))
        .bearer_auth(&btoken)
        .json(&json!({"item": id}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    // The shop's profile reaches profiles.json and search.json.
    let r = srv
        .http
        .put(format!("{}/api/me", srv.base))
        .bearer_auth(&shop_token)
        .json(&json!({"nickname": "耳机铺", "city": "上海"}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    wait("the shop name in search", || async {
        let s: Value = serde_json::from_slice(&std::fs::read(srv.data().join("public/search.json")).unwrap()).unwrap();
        s["items"][0]["shop"] == "耳机铺"
    })
    .await;
    let pr: Value = serde_json::from_slice(&std::fs::read(srv.data().join("public/profiles.json")).unwrap()).unwrap();
    assert_eq!(
        pr["accounts"][&shop],
        json!({"nickname": "耳机铺", "bio": "", "city": "上海", "avatar": null, "sellers": [seller], "lineage": [],
               "returns": {"give": 0, "send": 0, "check": 0, "days": 0, "freight": "buyer", "fault": "seller", "keep": null, "platform": false, "full": false, "words": ""}})
    );
    // Deposits: min(balance, allowance to the logic).
    wait("state.json", || async {
        let st: Value = std::fs::read(srv.data().join("public/state.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        st["funds"][ALPHA.to_string()][&seller]["available"] == "400000000"
    })
    .await;
    // Beside the readings, the guild's quote: what a deposit must cover when a case opens.
    let st: Value = serde_json::from_slice(&std::fs::read(srv.data().join("public/state.json")).unwrap()).unwrap();
    assert_eq!(
        st["deposit"],
        json!({"premiumBps": 250, "feeBps": 500, "feeFixed": "0", "feeMin": "0", "feeMax": "0"})
    );
    // A ship-from line makes it goods sent from there.
    assert_eq!(srv.item(&id).unwrap()["delivery"], "physical");

    // A newer version on alpha replaces the older one there: a new price.
    let newer = Spec {
        amount: 30_000_000,
        nonce: 9,
        ..spec(ALPHA, &seller, &g)
    };
    let on_a2 = post_listing(&a, &newer, 113);
    set_latest(&a, 115);
    srv.indexed(115, 104).await;
    // A price is not a matter for review: the decision on the goods covers it.
    let (_, waiting, _) = srv.cli(&["review", "list", "--status", "pending"]);
    assert!(!waiting.contains(&id), "{waiting}");
    wait("the newer version", || async {
        srv.item(&id).is_some_and(|i| i["chains"] == json!([ALPHA, BETA]))
    })
    .await;
    let it = srv.item(&id).unwrap();
    assert_eq!(it["phases"][0]["listings"][0]["termsHash"], on_a2.terms_hash);
    assert_eq!(it["price"], "30", "the price is taken on the first chain it can be paid on");
    assert_eq!(it["phases"][0]["listings"][1]["termsHash"], on_b.terms_hash);

    // Orders under both versions count against the limit.
    open_order(&a, &order_at("a1"), &seller, &on_a.terms_hash, 25_000_000, 116, true);
    open_order(&a, &order_at("a2"), &seller, &on_a2.terms_hash, 30_000_000, 116, true);
    open_order(&b, &order_at("b1"), &seller, &on_b.terms_hash, 25_000_000, 105, true);
    // Not the standard's code: ignored.
    open_order(&a, &order_at("a3"), &seller, &on_a2.terms_hash, 30_000_000, 116, false);
    // The standard's code, at an address its case does not derive: a forgery, ignored.
    open_order(
        &a,
        "0x00000000000000000000000000000000000000a4",
        &seller,
        &on_a2.terms_hash,
        30_000_000,
        116,
        true,
    );
    set_latest(&a, 118);
    set_latest(&b, 107);
    wait("the limit", || async {
        srv.item(&id).is_some_and(|i| i["limit"] == json!({"max": 3, "opened": 3, "left": 0}))
    })
    .await;
    let (_, o) = srv.get(&format!("/api/orders?seller={seller}")).await;
    assert_eq!(o["orders"].as_array().unwrap().len(), 3);
    assert!(o["orders"]
        .as_array()
        .unwrap()
        .iter()
        .all(|x| x["order"] != "0x00000000000000000000000000000000000000a3"));

    // A reorganisation inside the rewind window replaces a posting; the catalog follows.
    let other = spec(
        ALPHA,
        &seller,
        &goods("台灯", "暖光。", "item lamp0001\ncategory home/lighting", &[(&s1, "灯.jpg")]),
    );
    let lamp = post_listing(&a, &other, 119);
    set_latest(&a, 121);
    srv.indexed(121, 107).await;
    let lamp_id = id_of(&seller, "lamp0001");
    let k = srv.pending_key(&lamp_id).await;
    srv.cli(&["review", "pass", &k]);
    wait("the lamp", || async { srv.item(&lamp_id).is_some() }).await;
    {
        let mut st = a.lock().unwrap();
        st.logs.retain(|l| l.tx != lamp.tx);
        st.latest = 122;
    }
    let renamed = spec(
        ALPHA,
        &seller,
        &goods("台灯（新）", "暖光。", "item lamp0001\ncategory home/lighting", &[(&s1, "灯.jpg")]),
    );
    post_listing(&a, &renamed, 119);
    let k = srv.pending_key(&lamp_id).await;
    srv.cli(&["review", "pass", &k]);
    wait("the reorganised lamp", || async {
        srv.item(&lamp_id).is_some_and(|i| i["title"] == "台灯（新）")
    })
    .await;
    assert_eq!(srv.item(&lamp_id).unwrap()["phases"][0]["listings"].as_array().unwrap().len(), 1);

    // Revoking takes the lamp off sale.
    let lamp_terms = srv.item(&lamp_id).unwrap()["phases"][0]["listings"][0]["termsHash"]
        .as_str()
        .unwrap()
        .to_string();
    revoke(&a, &seller, &lamp_terms, 123);
    set_latest(&a, 125);
    wait("the revocation", || async { srv.item(&lamp_id).is_none() }).await;
    let (_, views) = srv.get(&format!("/api/seller/{seller}/listings")).await;
    assert!(views
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v["termsHash"] == lamp_terms && v["onSale"] == false && v["review"]["result"] == "pass"));

    // Expiry: an item whose terms expire passes out of the catalog as the head moves past.
    let head_now = time_of(123);
    let soon = Spec {
        expiry: head_now + 12 * 10,
        ..spec(ALPHA, &seller, &goods("快到期", "x", "item expiring1\ncategory books/book", &[(&s1, "a.jpg")]))
    };
    post_listing(&a, &soon, 125);
    set_latest(&a, 127);
    let exp_id = id_of(&seller, "expiring1");
    let k = srv.pending_key(&exp_id).await;
    srv.cli(&["review", "pass", &k]);
    wait("the expiring item", || async { srv.item(&exp_id).is_some() }).await;
    set_latest(&a, 140);
    wait("the expiry", || async { srv.item(&exp_id).is_none() }).await;

    // verify: the published catalog re-derives byte for byte, twice; one changed byte fails.
    srv.indexed(140, 107).await;
    let cfg = Config::parse(&srv.cfg_text).unwrap();
    let path = srv.data().join("public/catalog.json");
    wait("a settled catalog", || async {
        let before = std::fs::read(&path).unwrap();
        tokio::time::sleep(Duration::from_millis(1500)).await;
        before == std::fs::read(&path).unwrap()
    })
    .await;
    assert!(akhuzan_market::verify::run(&cfg, path.to_str().unwrap(), true).await.unwrap());
    assert!(akhuzan_market::verify::run(&cfg, path.to_str().unwrap(), false).await.unwrap());
    let copy = tempfile::tempdir().unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let text = String::from_utf8(bytes).unwrap().replacen("降噪耳机", "降噪耳朵", 1);
    std::fs::write(copy.path().join("catalog.json"), text).unwrap();
    std::fs::copy(srv.data().join("public/reviews.json"), copy.path().join("reviews.json")).unwrap();
    std::fs::copy(srv.data().join("public/stops.json"), copy.path().join("stops.json")).unwrap();
    let bad = copy.path().join("catalog.json");
    assert!(!akhuzan_market::verify::run(&cfg, bad.to_str().unwrap(), false).await.unwrap());
    let (ok, out, _) = srv.cli(&["verify", "--catalog", bad.to_str().unwrap()]);
    assert!(!ok && out.contains("first difference at items[0].phases[0].title"), "{out}");
    let (ok, out, err) = srv.cli(&["verify", "--catalog", &format!("{}/data/catalog.json", srv.base), "--images"]);
    assert!(ok, "{out}{err}");
    assert!(out.contains("identical") && out.contains("pictures: 2 checked"), "{out}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn series_and_orders() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (seller, token) = srv.sign_in(3).await;
    let pic = srv.upload(&token, 5).await["sha256"].as_str().unwrap().to_string();
    let series_id = format!("0x{}", "5e".repeat(32));
    let block = "item website01\ncategory services/dev";
    let stage = |n: u64, title: &str, amount: u128| Spec {
        series: Some((series_id.clone(), n, 3)),
        amount,
        nonce: n,
        // Eravon works a later phase's window out from the one before: weeks, not days.
        open_window: if n == 1 { 86_400 } else { 1_474_201 * (n - 1) },
        ..spec(ALPHA, &seller, &goods(title, "三期：设计、开发、上线。", block, &[(&pic, "图.jpg")]))
    };
    let s1 = post_listing(&a, &stage(1, "官网 第一期", 100_000_000), 101);
    let s2 = post_listing(&a, &stage(2, "官网 第二期", 150_000_000), 101);
    let _s3 = post_listing(&a, &stage(3, "官网 第三期", 50_500_000), 102);
    // A stage of another series under the same item number is dropped.
    let stray = Spec {
        series: Some((format!("0x{}", "77".repeat(32)), 2, 2)),
        ..stage(2, "别的系列", 1)
    };
    post_listing(&a, &stray, 102);
    set_latest(&a, 104);
    srv.indexed(104, 100).await;
    let id = id_of(&seller, "website01");
    // Export the pending entries (as for an AI pre-screen) and import the decisions.
    let (ok, out, err) = srv.cli(&["review", "export"]);
    assert!(ok, "{err}");
    let entries: Vec<Value> = out.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(entries.len(), 4, "one key per stage and the stray: {out}");
    assert!(entries
        .iter()
        .all(|e| e["item"] == id && e["goods"].as_str().unwrap().contains("三期") && e["images"][0]["present"] == true));
    let mut lines = String::new();
    for e in &entries {
        let d = if e["title"] == "别的系列" {
            json!({"key": e["key"], "result": "reject", "codes": ["M-MISMATCH", "R3"], "note": "  不是这件商品\u{7} "})
        } else {
            json!({"key": e["key"], "result": "pass"})
        };
        lines.push_str(&format!("{d}\n"));
    }
    let file = srv.dir.path().join("decisions.jsonl");
    std::fs::write(&file, format!("{}{{\"key\":\"0x00\",\"result\":\"pass\"}}\n", lines)).unwrap();
    let (ok, _, err) = srv.cli(&["review", "import", file.to_str().unwrap()]);
    assert!(
        !ok && err.contains("no listing and no want has the review key 0x00"),
        "an unknown key fails the whole import: {err}"
    );
    let (ok, out, _) = srv.cli(&["review", "list", "--status", "pass"]);
    assert!(ok && !out.contains(&id), "nothing was applied: {out}");
    std::fs::write(&file, lines).unwrap();
    let (ok, out, err) = srv.cli(&["review", "import", file.to_str().unwrap()]);
    assert!(ok, "{err}");
    assert_eq!(out.lines().count(), 4);
    wait("the series", || async {
        srv.item(&id).is_some_and(|i| i["phases"].as_array().map(Vec::len) == Some(3))
    })
    .await;
    let it = srv.item(&id).unwrap();
    assert_eq!(it["price"], "300.5");
    assert_eq!(it["title"], "官网 第一期");
    assert_eq!(it["phases"][1]["title"], "官网 第二期");
    assert_eq!(it["phases"][2]["amount"], "50500000");
    assert_eq!(it["phases"][2]["price"], "50.5");
    assert!(it["phases"].as_array().unwrap().iter().all(|p| p["listings"].as_array().unwrap().len() == 1));

    // One order per outcome, plus open ones. The buyer of a case that was settled, ruled or left
    // to lapse gets 5 USDC of litigation fee back too: that is no part of the refund.
    let mk = |n: u8| order_at(&format!("{n:02x}"));
    const AMOUNT: u128 = 100_000_000;
    let cases: [Case; 6] = [
        (
            0xc0,
            &[
                ("DeliveryClaimed(bytes32)", &[1]),
                ("Refunded(uint8)", &[3]),
                ("Closed(uint8,uint256,uint256,uint256,uint256)", &[0, AMOUNT, 0, 0, 0]),
            ],
            Some(10_000),
        ),
        (
            0xc1,
            &[
                ("DeliveryClaimed(bytes32)", &[1]),
                ("Confirmed()", &[]),
                ("Closed(uint8,uint256,uint256,uint256,uint256)", &[1, 0, AMOUNT, 0, 0]),
            ],
            Some(0),
        ),
        (
            0xc2,
            &[
                ("DeliveryClaimed(bytes32)", &[1]),
                ("Disputed()", &[]),
                ("Settled(uint16)", &[3000]),
                ("Closed(uint8,uint256,uint256,uint256,uint256)", &[2, 35_000_000, 70_000_000, 0, 0]),
            ],
            Some(3000),
        ),
        (
            0xc3,
            &[
                ("DeliveryClaimed(bytes32)", &[1]),
                ("Disputed()", &[]),
                ("Ruled(uint64,bytes32)", &[1, 9]),
                ("Closed(uint8,uint256,uint256,uint256,uint256)", &[3, 55_000_000, 45_000_000, 5_000_000, 0]),
            ],
            Some(5000),
        ),
        (
            0xc4,
            &[
                ("Resigned(bytes32,uint8)", &[0, 1]),
                ("Closed(uint8,uint256,uint256,uint256,uint256)", &[4, AMOUNT + 7, 0, 0, 0]),
            ],
            Some(10_000),
        ),
        (
            0xc5,
            &[
                ("DeliveryClaimed(bytes32)", &[1]),
                // The first judge asked turned the case down; the second never ruled.
                ("Resigned(bytes32,uint8)", &[7, 0]),
                ("Disputed()", &[]),
                ("Lapsed(uint16)", &[5000]),
                ("Closed(uint8,uint256,uint256,uint256,uint256)", &[5, 55_000_000, 50_000_000, 0, 0]),
            ],
            Some(5000),
        ),
    ];
    for (n, evs, _) in &cases {
        let inst = mk(*n);
        open_order(&a, &inst, &seller, &s1.terms_hash, AMOUNT, 105, true);
        for (i, (sig, words)) in evs.iter().enumerate() {
            event(&a, &inst, sig, words, 106 + i as u64);
        }
    }
    // Open: accepted, delivered, disputed.
    let opened = mk(0xd0);
    let case_d0 = open_order(&a, &opened, &seller, &s2.terms_hash, 150_000_000, 105, true);
    let delivered = mk(0xd1);
    open_order(&a, &delivered, &seller, &s1.terms_hash, AMOUNT, 105, true);
    event(&a, &delivered, "DeliveryClaimed(bytes32)", &[5], 107);
    let disputed = mk(0xd2);
    open_order(&a, &disputed, &seller, &s1.terms_hash, AMOUNT, 105, true);
    event(&a, &disputed, "DeliveryClaimed(bytes32)", &[5], 107);
    event(&a, &disputed, "Disputed()", &[], 108);
    {
        let mut st = a.lock().unwrap();
        let status = consts::selector("status()");
        let seat = consts::selector("seatOf(bytes32,uint64)");
        let status_words = |phase: u128, seats: u128, claimed: u128| {
            let mut w = vec![0u128; 16];
            w[0] = phase;
            w[1] = seats;
            w[6] = claimed;
            format!("0x{}", w.iter().map(|x| word(*x)).collect::<String>())
        };
        st.calls.insert((opened.clone(), status.clone()), status_words(1, 1, 0));
        let mut seat_words = vec![0u128; 17];
        seat_words[0] = 32;
        seat_words[7] = time_of(105) as u128;
        st.calls.insert(
            (opened.clone(), format!("{seat}{}{}", case_d0.trim_start_matches("0x"), word(0))),
            format!("0x{}", seat_words.iter().map(|x| word(*x)).collect::<String>()),
        );
        st.calls.insert((delivered.clone(), status.clone()), status_words(2, 1, time_of(107) as u128));
        let case_d1 = case_of(&delivered);
        st.calls.insert(
            (delivered.clone(), format!("{seat}{}{}", case_d1.trim_start_matches("0x"), word(0))),
            format!("0x{}", seat_words.iter().map(|x| word(*x)).collect::<String>()),
        );
    }
    // The seller's account has a linked chat and names its key: what happens to its orders
    // leaves notes (spec §5.6). So does a buyer's account that named the buyer key before
    // these orders; one that names it only now hears nothing of them.
    let (buyer_acct, _) = srv.sign_in(41).await;
    let (late_acct, late_token) = srv.sign_in(42).await;
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        c.execute(
            "INSERT INTO telegram_links (account, chat, lang, created_at) VALUES (?, 950, 'zh', 1)",
            [&seller],
        )
        .unwrap();
        c.execute(
            "INSERT OR IGNORE INTO account_sellers (account, seller, created_at) VALUES (?1, ?1, 1)",
            [&seller],
        )
        .unwrap();
        for (acct, chat) in [(&buyer_acct, 951), (&late_acct, 952)] {
            c.execute(
                "INSERT INTO telegram_links (account, chat, lang, created_at) VALUES (?, ?, 'zh', 1)",
                rusqlite::params![acct, chat],
            )
            .unwrap();
        }
        c.execute("INSERT INTO account_buyers (account, buyer, created_at) VALUES (?, ?, 1)", [&buyer_acct, BUYER])
            .unwrap();
    }
    let put_buyer = |token: String, method: reqwest::Method, key: String| {
        let (http, base) = (srv.http.clone(), srv.base.clone());
        async move {
            let r = http
                .request(method, format!("{base}/api/me/buyers/{key}"))
                .bearer_auth(token)
                .send()
                .await
                .unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap_or(Value::Null))
        }
    };
    let (st, me) = put_buyer(late_token.clone(), reqwest::Method::PUT, BUYER.to_string()).await;
    assert_eq!((st, me["buyers"].clone()), (200, json!([BUYER])), "{me}");
    assert_eq!(put_buyer(late_token.clone(), reqwest::Method::PUT, "0x12".into()).await.0, 400);
    set_latest(&a, 115);
    srv.indexed(115, 100).await;
    let orders = poll("the orders and their deadlines", || async {
        let v = srv.get(&format!("/api/orders?buyer={BUYER}")).await.1;
        let os = v["orders"].as_array().cloned().unwrap_or_default();
        let done = os.len() == 9
            && os.iter().any(|o| o["order"] == opened && !o["deliverBy"].is_null())
            && os.iter().any(|o| o["order"] == delivered && !o["confirmBy"].is_null());
        done.then_some(v)
    })
    .await;
    let os = orders["orders"].as_array().unwrap();
    let find = |inst: &str| os.iter().find(|o| o["order"] == inst).unwrap().clone();
    for ((n, _, bps), outcome) in cases.iter().zip(["refunded", "released", "settled", "ruled", "resigned", "lapsed"]) {
        let o = find(&mk(*n));
        assert_eq!(o["status"], "closed");
        assert_eq!(o["outcome"], outcome);
        assert_eq!(o["refundBps"].as_u64(), *bps, "{outcome}");
        assert!(o["deliverBy"].is_null() && o["confirmBy"].is_null());
        assert_eq!(o["events"].as_array().unwrap().last().unwrap()["k"], "closed");
        assert_eq!(o["item"], id);
        assert_eq!((o["stage"].as_u64(), o["stages"].as_u64()), (Some(1), Some(3)));
        assert_eq!(o["title"], "官网 第一期");
        assert_eq!(o["image"], pic);
        assert_eq!(o["price"], "100");
    }
    assert_eq!(find(&mk(0xc0))["refundCause"], 3);
    assert_eq!(
        (find(&mk(0xc5))["lapseCause"].as_str(), find(&mk(0xc3))["lapseCause"].is_null()),
        (Some("silent"), true)
    );
    assert_eq!(find(&mk(0xc0))["events"][2]["k"], "refunded");
    assert_eq!(find(&mk(0xc4))["resignCause"], "resigned");
    assert_eq!(find(&mk(0xc4))["events"][1]["cause"], "resigned");
    assert!(find(&mk(0xc5))["resignCause"].is_null());
    assert_eq!(find(&mk(0xc5))["events"][2]["cause"], "declined");
    assert_eq!(
        find(&mk(0xc3))["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["k"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["opened", "delivered", "disputed", "ruled", "closed"]
    );
    // A released first stage leads to the second, unless this buyer has that one already.
    assert!(find(&mk(0xc1))["nextStage"].is_null());
    assert!(find(&mk(0xc2))["nextStage"].is_null());
    let o = find(&opened);
    assert_eq!((o["status"].as_str(), o["stage"].as_u64()), (Some("opened"), Some(2)));
    assert_eq!(o["deliverBy"], akhuzan_market::db::iso(time_of(105) + 604_800));
    assert_eq!(find(&delivered)["confirmBy"], akhuzan_market::db::iso(time_of(107) + 259_200));
    assert_eq!(find(&disputed)["status"], "disputed");
    // What the seller was told: every order that opened, the refunds asked for, and each
    // closing with how it closed; once each, however often the chain is read again.
    let told = poll("the seller's notes", || async {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        let mut st = c.prepare("SELECT kind FROM notes WHERE account = ? ORDER BY kind").unwrap();
        let kinds: Vec<String> = st.query_map([&seller], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
        (kinds.iter().filter(|k| *k == "order").count() == 9).then_some(kinds)
    })
    .await;
    let count = |k: &str| told.iter().filter(|x| *x == k).count();
    assert_eq!(count("order"), 9, "{told:?}");
    for outcome in ["refunded", "released", "settled", "ruled", "resigned", "lapsed"] {
        assert_eq!(count(&format!("order-{outcome}")), 1, "{outcome}: {told:?}");
    }
    // Disputed: the open one and the closed orders whose history passed through a dispute.
    let disputes = os
        .iter()
        .filter(|o| o["events"].as_array().unwrap().iter().any(|e| e["k"] == "disputed"))
        .count();
    assert_eq!(count("order-disputed"), disputes, "{told:?}");
    assert_eq!(told.len(), 9 + 6 + disputes, "{told:?}");
    assert_eq!(notify_words("order-released", "zh"), ("圣山市场", "买家已确认收货 · 货款已到账"));
    // The buyer that named its key: every order opened, delivered, and how each closed.
    let buyer_told = poll("the buyer's notes", || async {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        let mut st = c.prepare("SELECT kind FROM notes WHERE account = ? ORDER BY kind").unwrap();
        let kinds: Vec<String> = st.query_map([&buyer_acct], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
        let n = |k: &str| kinds.iter().filter(|x| *x == k).count();
        // Of the orders still waiting for their goods, the judge has accepted one.
        (n("buy-opened") == 9 && n("buy-seated") == 1).then_some(kinds)
    })
    .await;
    let bcount = |k: &str| buyer_told.iter().filter(|x| *x == k).count();
    let delivered_n = os
        .iter()
        .filter(|o| o["events"].as_array().unwrap().iter().any(|e| e["k"] == "delivered"))
        .count();
    assert_eq!(bcount("buy-delivered"), delivered_n, "{buyer_told:?}");
    for outcome in ["refunded", "released", "settled", "ruled", "resigned", "lapsed"] {
        assert_eq!(bcount(&format!("buy-{outcome}")), 1, "{outcome}: {buyer_told:?}");
    }
    assert_eq!(buyer_told.len(), 9 + 1 + delivered_n + 6, "{buyer_told:?}");
    // Named only now: nothing of what came before. Unnamed, the key is gone from the account.
    let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
    let late: i64 = c.query_row("SELECT COUNT(*) FROM notes WHERE account = ?", [&late_acct], |r| r.get(0)).unwrap();
    assert_eq!(late, 0);
    let (st, me) = put_buyer(late_token.clone(), reqwest::Method::DELETE, BUYER.to_string()).await;
    assert_eq!((st, me["buyers"].clone()), (200, json!([])));
    // The seller's record.
    wait("the seller's record", || async {
        let c = srv.catalog();
        c["sellers"][0]["completed"] == 3
    })
    .await;
    let s = &srv.catalog()["sellers"][0];
    let outcomes: Vec<&str> = s["disputes"].as_array().unwrap().iter().map(|d| d["outcome"].as_str().unwrap()).collect();
    assert_eq!(outcomes, ["settled", "ruled", "lapsed"]);
    assert_eq!(s["keys"], json!([seller]));
    // The ruling is on record with its anchor: the rung, the judgment entry's id, the transaction.
    let rl: Value = serde_json::from_slice(&std::fs::read(srv.data().join("public/rulings.json")).unwrap()).unwrap();
    assert_eq!(
        (rl["format"].as_str(), rl["guild"].as_str()),
        (Some("akhuzan.market.rulings/1"), Some("https://akhuzan.xyz/rulings.html"))
    );
    let rs = rl["rulings"].as_array().unwrap();
    assert_eq!(rs.len(), 1, "{rl}");
    assert_eq!(
        (
            rs[0]["order"].as_str(),
            rs[0]["rung"].as_u64(),
            rs[0]["refundBps"].as_u64(),
            rs[0]["entryId"].as_str(),
            rs[0]["item"].as_str()
        ),
        (
            Some(mk(0xc3).as_str()),
            Some(1),
            Some(5000),
            Some(format!("0x{:064x}", 9).as_str()),
            Some(id.as_str())
        ),
        "{rl}"
    );
    let (_, o) = srv.get(&format!("/api/orders?order={}", mk(0xc3))).await;
    assert_eq!(o["orders"][0]["ruling"]["tx"], rs[0]["tx"], "{o}");
    // No delivery line: goods, and no origin named.
    let it = srv.item(&id).unwrap();
    assert_eq!((it["delivery"].as_str(), it["shipFrom"].as_str()), (Some("physical"), None));
    assert_eq!(s["disputes"][1]["refundBps"], 5000);
    let rv: Value = serde_json::from_slice(&std::fs::read(srv.data().join("public/reviews.json")).unwrap()).unwrap();
    let rejected: Vec<&Value> = rv["reviews"].as_array().unwrap().iter().filter(|r| r["result"] == "reject").collect();
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["codes"], json!(["M-MISMATCH", "R3"]));
    assert_eq!(rejected[0]["note"], "不是这件商品");
    assert_eq!(rejected[0]["item"], id);
    let (s_, v) = srv.get("/api/orders?buyer=0x12").await;
    assert_eq!((s_, v["error"]["code"].as_str()), (400, Some("E_FORM")));

    // The judge leaves the seat in the dispute: the order lapses, and is told as a resignation.
    let gone = mk(0xc7);
    open_order(&a, &gone, &seller, &s1.terms_hash, AMOUNT, 116, true);
    for (i, (sig, words)) in [
        ("DeliveryClaimed(bytes32)", &[1u128][..]),
        ("Disputed()", &[]),
        ("Resigned(bytes32,uint8)", &[7, 2]),
        ("Lapsed(uint16)", &[0]),
        ("Closed(uint8,uint256,uint256,uint256,uint256)", &[5, 5_000_000, AMOUNT, 0, 0]),
    ]
    .into_iter()
    .enumerate()
    {
        event(&a, &gone, sig, words, 117 + i as u64);
    }
    set_latest(&a, 125);
    srv.indexed(125, 100).await;
    let o = poll("the order the judge left", || async {
        let o = srv.get(&format!("/api/orders?order={gone}")).await.1["orders"][0].clone();
        (o["status"] == "closed").then_some(o)
    })
    .await;
    assert_eq!(
        (o["outcome"].as_str(), o["lapseCause"].as_str(), o["refundBps"].as_u64()),
        (Some("lapsed"), Some("resigned"), Some(0)),
        "{o}"
    );
    poll("the seller told of the resignation", || async {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        let n: i64 = c
            .query_row("SELECT COUNT(*) FROM notes WHERE account = ? AND kind = 'order-resigned'", [&seller], |r| {
                r.get(0)
            })
            .unwrap();
        (n == 2).then_some(())
    })
    .await;

    // Another buyer's released first stage leads to the second stage's link on the same chain. Paid
    // for and refunded, that stage is bought: no link leads to it again.
    let other = format!("0x{}", "cd".repeat(20));
    let first = mk(0xc8);
    open_order(&a, &first, &seller, &s1.terms_hash, AMOUNT, 126, true);
    bought_by(&a, &other);
    event(&a, &first, "DeliveryClaimed(bytes32)", &[1], 127);
    event(&a, &first, "Confirmed()", &[], 128);
    event(&a, &first, "Closed(uint8,uint256,uint256,uint256,uint256)", &[1, 0, AMOUNT, 0, 0], 128);
    set_latest(&a, 130);
    srv.indexed(130, 100).await;
    let next = || async { srv.get(&format!("/api/orders?order={first}")).await.1["orders"][0]["nextStage"].clone() };
    let n = poll("the next stage", || async {
        let n = next().await;
        (!n.is_null()).then_some(n)
    })
    .await;
    assert_eq!(n["stage"], 2);
    assert_eq!(n["payLink"], srv.item(&id).unwrap()["phases"][1]["listings"][0]["payLink"]);
    assert_eq!(n["openWindow"], 1_474_201, "how long the money may wait");
    let second = mk(0xc9);
    open_order(&a, &second, &seller, &s2.terms_hash, 150_000_000, 131, true);
    bought_by(&a, &other);
    event(&a, &second, "Refunded(uint8)", &[3], 132);
    event(&a, &second, "Closed(uint8,uint256,uint256,uint256,uint256)", &[0, 150_000_000, 0, 0, 0], 132);
    set_latest(&a, 134);
    srv.indexed(134, 100).await;
    wait("the stage bought and refunded", || async { next().await.is_null() }).await;
    assert_eq!(srv.get(&format!("/api/orders?order={second}")).await.1["orders"][0]["outcome"], "refunded");

    // No judge ever had these cases: one was offered to a judge who let it go, one was never drawn
    // within the blocks a draw has. Neither is told as a resignation.
    let (shut, late) = ("Closed(uint8,uint256,uint256,uint256,uint256)", 136 + 257);
    let (let_go, undrawn) = (mk(0xca), mk(0xcb));
    for inst in [&let_go, &undrawn] {
        open_order(&a, inst, &seller, &s1.terms_hash, AMOUNT, 136, true);
    }
    event(&a, &let_go, "Resigned(bytes32,uint8)", &[7, 0], 137);
    for inst in [&let_go, &undrawn] {
        event(&a, inst, "Resigned(bytes32,uint8)", &[0, 3], late - u64::from(*inst == let_go) * 200);
        event(&a, inst, shut, &[4, AMOUNT, 0, 0, 0], late - u64::from(*inst == let_go) * 200);
    }
    set_latest(&a, late + 10);
    srv.indexed(late + 10, 100).await;
    for (inst, cause) in [(&let_go, "declined"), (&undrawn, "undrawn")] {
        let o = poll("an order no judge had", || async {
            let o = srv.get(&format!("/api/orders?order={inst}")).await.1["orders"][0].clone();
            (o["status"] == "closed").then_some(o)
        })
        .await;
        assert_eq!(
            (o["outcome"].as_str(), o["resignCause"].as_str(), o["refundBps"].as_u64()),
            (Some("resigned"), Some(cause), Some(10_000)),
            "{o}"
        );
        let kind = format!("order-{cause}");
        poll("the seller told why it closed", || async {
            let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
            c.busy_timeout(Duration::from_secs(10)).unwrap();
            let n: i64 = c
                .query_row("SELECT COUNT(*) FROM notes WHERE account = ? AND kind = ?", [&seller, &kind], |r| r.get(0))
                .unwrap();
            (n == 1).then_some(())
        })
        .await;
    }

    // An address proven to be the account's is told of by itself, until it is switched off: then it
    // stays off, whatever happens to its orders, and nothing queued goes out.
    let told_by = |acct: String| {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        let n: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM notes WHERE account = ? AND key LIKE ?",
                [&acct, &format!("b:%{opened}:delivered:%")],
                |r| r.get(0),
            )
            .unwrap();
        n
    };
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        c.execute("INSERT INTO proven_addresses (address, account, at) VALUES (?, ?, 1)", [BUYER, &late_acct])
            .unwrap();
    }
    let (st, me) = put_buyer(late_token.clone(), reqwest::Method::DELETE, BUYER.to_string()).await;
    assert_eq!((st, &me["muted"], &me["proven"]), (200, &json!([BUYER]), &json!([BUYER])), "{me}");
    event(&a, &opened, "DeliveryClaimed(bytes32)", &[5], late + 12);
    set_latest(&a, late + 20);
    srv.indexed(late + 20, 100).await;
    poll("the account that added the address", || async {
        (told_by(buyer_acct.clone()) == 1).then_some(())
    })
    .await;
    assert_eq!(told_by(late_acct.clone()), 0, "switched off");
    let (st, me) = put_buyer(late_token.clone(), reqwest::Method::PUT, BUYER.to_string()).await;
    assert_eq!((st, &me["muted"]), (200, &json!([])), "on again: {me}");
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        let now = akhuzan_market::db::now();
        let told = akhuzan_market::accounts::told_of(&c, BUYER, now).unwrap();
        let since = told.iter().find(|t| t.0 == late_acct).unwrap().1;
        assert!(now - since < 60, "told from the moment it was switched on, not of the day before");
    }
    // What went by while it was off is not told late: the next pass over the same orders adds nothing.
    set_latest(&a, late + 24);
    srv.indexed(late + 24, 100).await;
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert_eq!(told_by(late_acct.clone()), 0, "nothing of what it missed");
}

/// `cancel(OrderTerms,bytes)`, or `init`'s same first argument, as an ABI encoder writes it, for the
/// order a receipt makes under these terms.
fn order_calldata(t: &Value, r: &Value) -> String {
    let n = |v: &Value| word(v.as_u64().unwrap() as u128);
    let h = |v: &Value| v.as_str().unwrap().trim_start_matches("0x").to_string();
    let zero = "0x0000000000000000000000000000000000000000";
    let guild = t["guilds"][0]["pointer"].as_str().unwrap().rsplit(':').next().unwrap();
    let ladder = t["ladder"].as_array().unwrap();
    let mut w = vec![
        "f00dcafe".to_string(),
        word(64),
        word(0),
        word(5 * 32),
        pad(r["buyerKey"].as_str().unwrap()),
        pad(r["buyerPayout"].as_str().unwrap()),
        n(&r["openBy"]),
        pad(r["prev"].as_str().unwrap()),
        pad(t["sellerKey"].as_str().unwrap()),
        pad(zero),
        pad(guild),
        pad(t["sellerPayout"].as_str().unwrap()),
        pad(t["sellerFund"].as_str().unwrap()),
        pad(t["token"].as_str().unwrap()),
        word(t["amount"].as_str().unwrap().parse().unwrap()),
        n(&t["deliveryWindow"]),
        n(&t["confirmWindow"]),
        n(&t["openWindow"]),
        word(1),
        word(17 * 32),
        h(&r["termsHash"]),
        h(&t["guilds"][0]["amanahHash"]),
        h(&t["guilds"][0]["quoteHash"]),
        n(&t["nonce"]),
        n(&t["expiry"]),
        word(ladder.len() as u128),
    ];
    for l in ladder {
        w.extend(["buyerBps", "sellerBps", "feeBearer"].map(|k| n(&l[k])));
    }
    w.concat()
}

/// Orders taken back, or paid back, before a case opened: no log names their buyer or the goods.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn orders_that_ended_unopened() {
    use base64::Engine;
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (shop, token) = srv.sign_in(141).await;
    let seller = format!("0x{}", "9e".repeat(20));
    let pic = srv.upload(&token, 63).await["sha256"].as_str().unwrap().to_string();
    let block = format!("item vase0001\ncategory home/tableware\naccount {shop}");
    let of = spec(ALPHA, &seller, &goods("花瓶", "白瓷。", &block, &[(&pic, "图.jpg")]));
    let posted = post_listing(&a, &of, 101);
    let t: Value = serde_json::from_str(build(&of).0.lines().nth(1).unwrap()).unwrap();
    let end = |open_by: u64, cause: u128, paid: u128, at: u64, wrapped: &str| {
        let r = json!({"buyerKey": BUYER, "buyerPayout": BUYER, "candidate": 0, "openBy": open_by, "prev": format!("0x{}", "00".repeat(20)),
                       "sig": format!("0x{}", "33".repeat(65)), "termsHash": posted.terms_hash, "v": "eravon.receipt/1"});
        let text = format!("eravon-receipt:{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(r.to_string()));
        let order = akhuzan_market::receipts::address(t.as_object().unwrap(), &akhuzan_market::receipts::read(&text).unwrap()[0]).unwrap();
        let tx = event(&a, &order, "Refunded(uint8)", &[cause], at);
        let mut st = a.lock().unwrap();
        if paid > 0 {
            st.push(
                USDC_A,
                vec![
                    topic("Transfer(address,address,uint256)"),
                    format!("0x{}", pad(&order)),
                    format!("0x{}", pad(BUYER)),
                ],
                format!("0x{}", word(paid)),
                at,
            );
            st.logs.last_mut().unwrap().tx = tx.clone();
        }
        (order, tx, format!("0x{wrapped}{}", order_calldata(&t, &r)))
    };
    let now = 2_000_000_000;
    // Taken back after paying; called straight. The node does not have this transaction yet.
    let (back, back_tx, back_input) = end(now, 4, 25_000_000, 104, "");
    // Taken back before paying, by a relayer that wraps the call at an odd offset.
    let (never, tx, input) = end(now + 1, 4, 0, 104, "aabbcc");
    a.lock().unwrap().inputs.insert(tx, input);
    // Paid back when the time to open ran out, and once more for money that came in late.
    let (late, tx, input) = end(now + 2, 2, 25_000_000, 105, "");
    a.lock().unwrap().inputs.insert(tx, input.clone());
    let (_, tx, _) = end(now + 2, 2, 0, 106, "");
    a.lock().unwrap().inputs.insert(tx, input.clone());
    // Anyone can write such a log, and quote a real order's terms beside it.
    let forged = format!("0x{}", "66".repeat(20));
    let tx = event(&a, &forged, "Refunded(uint8)", &[4], 106);
    a.lock().unwrap().inputs.insert(tx, input);
    // A case's own refund is not one of these.
    event(&a, &forged, "Refunded(uint8)", &[3], 106);
    set_latest(&a, 110);
    srv.indexed(110, 100).await;
    let mine = || async {
        srv.get(&format!("/api/orders?buyer={BUYER}")).await.1["orders"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    };
    wait("the two the node knows", || async { mine().await.len() == 2 }).await;
    a.lock().unwrap().inputs.insert(back_tx.clone(), back_input);
    wait("the third, once the node has it", || async { mine().await.len() == 3 }).await;
    let all = mine().await;
    let find = |i: &str| all.iter().find(|o| o["order"] == i).unwrap().clone();
    for (o, cause, paid) in [(&back, 4, true), (&never, 4, false), (&late, 2, true)] {
        let o = find(o);
        assert_eq!(
            (o["status"].as_str(), o["outcome"].as_str(), o["refundCause"].as_u64()),
            (Some("closed"), Some("refunded"), Some(cause)),
            "{o}"
        );
        assert_eq!(o["unopened"], json!({"paid": paid}), "{o}");
        assert_eq!((o["title"].as_str(), o["price"].as_str()), (Some("花瓶"), Some("25")));
        assert_eq!((o["seller"].as_str(), o["buyer"].as_str()), (Some(seller.as_str()), Some(BUYER)));
        assert_eq!((o["asks"].clone(), o["nextStage"].is_null()), (json!([]), true));
        let events = o["events"].as_array().unwrap();
        assert_eq!((events.len(), events[0]["k"].as_str()), (1, Some("refunded")), "never opened: {o}");
    }
    assert_eq!(find(&back)["events"][0]["tx"], back_tx);
    // By its address too; the seller had no order, and its record counts none.
    assert_eq!(srv.get(&format!("/api/orders?order={back}")).await.1["orders"][0]["order"], back);
    assert_eq!(srv.get(&format!("/api/orders?seller={seller}")).await.1["orders"], json!([]));
    let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
    c.busy_timeout(Duration::from_secs(10)).unwrap();
    // The buyer's own list, the one an AI reads, has the same three; the shop's has none.
    let (who, bought) = srv.sign_in(142).await;
    c.execute("INSERT INTO proven_addresses (address, account, at) VALUES (?, ?, 1)", [BUYER, &who])
        .unwrap();
    c.execute(
        "INSERT OR IGNORE INTO account_sellers (account, seller, created_at) VALUES (?, ?, 1)",
        [&shop, &seller],
    )
    .unwrap();
    let l = srv.get_as("/api/buying", &bought).await.1["orders"].as_array().unwrap().clone();
    assert_eq!(l.len(), 3, "{l:?}");
    for (o, paid) in [(&back, true), (&never, false), (&late, true)] {
        let o = l.iter().find(|x| x["order"] == o.as_str()).unwrap();
        assert_eq!(
            (&o["unopened"], &o["openedAt"], &o["role"]),
            (&json!({"paid": paid}), &Value::Null, &json!("buyer")),
            "{o}"
        );
        assert!(o["outcome"] == "refunded" && o["closedAt"].is_string() && o["title"] == "花瓶", "{o}");
    }
    assert_eq!(srv.get_as("/api/buying", &token).await.1["orders"], json!([]));
    let mut ai = Ai::register(&srv, "http://localhost/callback").await;
    ai.connect(&srv, &bought, true).await;
    let v = ai.call("list_buying", json!({})).await;
    let why = |i: &str| v["orders"].as_array().unwrap().iter().find(|o| o["order"] == i).unwrap()["refundReason"].clone();
    assert_eq!(why(&back), "the buyer took the order back before the case opened");
    assert!(why(&late).as_str().unwrap().starts_with("the case was not opened in time"), "{v}");
    let states: Vec<(String, i64)> = c
        .prepare("SELECT instance, state FROM unopened ORDER BY block, log_index")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(states.len(), 5, "{states:?}");
    assert!(states.iter().all(|(i, s)| *s == if *i == forged { 2 } else { 1 }), "{states:?}");
}

/// A shop is its account's: the key that signed in and sells under its own name needs no link,
/// and changing the key keeps the orders and disputes. A stranger naming the account gains none.
#[tokio::test]
async fn a_shop_keeps_its_record_over_its_keys() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (account, token) = srv.sign_in(7).await;
    let pic = srv.upload(&token, 5).await["sha256"].as_str().unwrap().to_string();
    let (next, stranger) = (format!("0x{}", "6b".repeat(20)), format!("0x{}", "6c".repeat(20)));
    let sell = |key: &str, item: &str| {
        spec(
            ALPHA,
            key,
            &goods(
                "茶杯",
                "白瓷。",
                &format!("item {item}\ncategory home/tableware\naccount {account}"),
                &[(&pic, "杯.jpg")],
            ),
        )
    };
    let first = post_listing(&a, &sell(&account, "cup00001"), 101);
    set_latest(&a, 104);
    srv.indexed(104, 100).await;
    poll("its own key is its shop, unlinked by hand", || async {
        let me = srv.get_as("/api/me", &token).await.1;
        (me["sellers"] == json!([account])).then_some(())
    })
    .await;
    // The key it signs in with is the account's own: refused in so many words, not answered as done.
    let r = srv
        .http
        .delete(format!("{}/api/me/sellers/{account}", srv.base))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 403);
    assert!(r.text().await.unwrap().contains("signs in with"));

    let order = order_at("d1");
    open_order(&a, &order, &account, &first.terms_hash, 25_000_000, 105, true);
    for (i, (sig, words)) in [
        ("DeliveryClaimed(bytes32)", &[1u128][..]),
        ("Disputed()", &[]),
        ("Settled(uint16)", &[4000]),
        ("Closed(uint8,uint256,uint256,uint256,uint256)", &[2, 10_000_000, 15_000_000, 0, 0]),
    ]
    .into_iter()
    .enumerate()
    {
        event(&a, &order, sig, words, 106 + i as u64);
    }
    // The shop goes on under a new key, linked to the account; a stranger names the account too.
    post_listing(&a, &sell(&next, "cup00002"), 111);
    post_listing(&a, &sell(&stranger, "cup00003"), 111);
    let link = |m: reqwest::Method, k: &str| srv.http.request(m, format!("{}/api/me/sellers/{k}", srv.base)).bearer_auth(&token).send();
    assert_eq!(link(reqwest::Method::PUT, &next).await.unwrap().status(), 200);
    set_latest(&a, 116);
    srv.indexed(116, 100).await;
    for (k, item) in [(&next, "cup00002"), (&stranger, "cup00003")] {
        let key = srv.pending_key(&id_of(k, item)).await;
        assert!(srv.cli(&["review", "pass", &key]).0);
    }
    let shop = |k: String| {
        let c = srv.catalog();
        c["sellers"].as_array().and_then(|l| l.iter().find(|s| s["address"] == k.as_str()).cloned())
    };
    let mut both = [account.clone(), next.clone()];
    both.sort();
    let s = poll("the record under the new key", || async { shop(next.clone()).filter(|s| s["completed"] == 1) }).await;
    assert_eq!((&s["keys"], s["disputes"][0]["order"].as_str()), (&json!(both), Some(order.as_str())), "{s}");
    let other = poll("the stranger's shop", || async { shop(stranger.clone()) }).await;
    assert_eq!(
        (&other["keys"], &other["completed"], &other["disputes"]),
        (&json!([stranger]), &json!(0), &json!([])),
        "{other}"
    );
    // The old key is the account's own and stays linked; trying to be rid of it washes nothing.
    assert_eq!(link(reqwest::Method::DELETE, &account).await.unwrap().status(), 403);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(shop(next.clone()).unwrap()["disputes"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn sample_mode() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    std::fs::create_dir_all(data.join("public")).unwrap();
    std::fs::create_dir_all(data.join("sample")).unwrap();
    std::fs::create_dir_all(dir.path().join("web")).unwrap();
    std::fs::write(dir.path().join("web/index.html"), "x").unwrap();
    let seller = "0x57d92e920699030b3084379239ba8add5c3eef5a";
    let account = "0xde61c9cec9fbffb9316431771482b300bd11fc85";
    let catalog = json!({
        "format": "akhuzan.market.catalog/1", "sample": true, "heads": {}, "chains": [], "contracts": {}, "guild": {}, "categories": [], "referrers": [],
        "sellers": [{"address": seller, "account": account, "referrer": null, "since": "2026-10-03T09:00:00Z", "completed": 1, "funds": {}, "disputes": []}],
        "items": [{"id": "57d92e92-sample-i10", "seller": seller, "item": "sample-i10", "category": "books", "sub": "book", "title": "经济学经典", "price": "32", "chains": [8453],
                   "images": [{"sha256": "2b".repeat(32), "name": "a.jpg", "w": 750, "h": 1000}], "review": {"result": "pass", "at": "2026-12-02T12:00:00Z"},
                   "phases": [{"stage": 1, "title": "经济学经典", "listings": [{"chain": 8453, "termsHash": format!("0x{}", "aa".repeat(32)), "postedAt": "2026-12-01T17:03:00Z", "payLink": "eravon://open?e=sample"}]}],
                   "l10n": {"en": {"title": "Economics classics"}}}],
    });
    let text = format!("{catalog:#}\n");
    std::fs::write(data.join("public/catalog.json"), &text).unwrap();
    std::fs::write(
        data.join("public/profiles.json"),
        json!({"accounts": {account: {"nickname": "一页书店", "sellers": [seller]}}}).to_string(),
    )
    .unwrap();
    let orders = json!({"now": "2026-12-17T00:00:00Z", "orders": [
        {"order": "0x01", "buyer": BUYER, "seller": seller, "status": "opened", "l10n": {"en": {"title": "x"}}},
        {"order": "0x02", "buyer": "0x0000000000000000000000000000000000000001", "seller": seller, "status": "closed"}]});
    std::fs::write(data.join("sample/orders.json"), orders.to_string()).unwrap();
    std::fs::write(
        data.join("sample/live.json"),
        json!({"chains": [{"chain": 8453, "at": "2026-12-17T00:00:00Z", "blockMs": 200, "steps": {"pay": {"by": "buyer", "usd": "0.000579"}}}]}).to_string(),
    )
    .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    // Chains may be configured in sample mode: none is read, but browsers get their nodes.
    let cfg = format!(
        "data_dir = {:?}\nweb_dir = {:?}\nsite_origin = \"http://{addr}\"\nsecret = \"{SECRET}\"\nsample = true\n\
         [chains.base]\nid = 8453\nname = \"Base\"\nname_zh = \"Base\"\nshort = \"Base\"\nshort_zh = \"Base\"\nexplorer = \"https://basescan.org\"\n\
         logs = [\"https://logs.example/base\"]\nrpc = [\"https://rpc.example/base\"]\nbrowser_rpc = [\"https://mainnet.base.org\"]\n",
        data.to_str().unwrap(),
        dir.path().join("web").to_str().unwrap()
    );
    let app = App::open(Config::parse(&cfg).unwrap()).unwrap();
    tokio::spawn(app::serve(app, listener, None, std::future::pending()));
    let srv = Srv {
        base: format!("http://{addr}"),
        admin: String::new(),
        app: None,
        http: reqwest::Client::new(),
        dir,
        config: PathBuf::new(),
        cfg_text: cfg,
    };
    wait("the server", || async { srv.get("/api/health").await.0 == 200 }).await;
    let (_, c) = srv.get("/api/config").await;
    assert_eq!(c["sample"], true);
    assert_eq!(c["rpc"], json!({"8453": ["https://mainnet.base.org"]}));
    let (_, h) = srv.get("/api/health").await;
    assert_eq!(h["chains"], json!({}));
    // The catalog is served as made; its item files and search index are laid out from it.
    assert_eq!(std::fs::read_to_string(data.join("public/catalog.json")).unwrap(), text);
    let one: Value = serde_json::from_slice(&std::fs::read(data.join("public/items/57d92e92-sample-i10.json")).unwrap()).unwrap();
    assert_eq!(one["item"]["l10n"]["en"]["title"], "Economics classics");
    assert_eq!(one["seller"]["account"], account);
    let search: Value = serde_json::from_slice(&std::fs::read(data.join("public/search.json")).unwrap()).unwrap();
    assert_eq!(search["items"][0]["shop"], "一页书店");
    let (_, o) = srv.get(&format!("/api/orders?buyer={BUYER}")).await;
    assert_eq!(o["orders"].as_array().unwrap().len(), 1);
    assert_eq!(o["orders"][0]["l10n"]["en"]["title"], "x");
    let (_, o) = srv.get(&format!("/api/orders?seller={seller}")).await;
    assert_eq!(o["orders"].as_array().unwrap().len(), 2);
    let (_, l) = srv.get(&format!("/api/seller/{seller}/listings")).await;
    assert_eq!(l[0]["item"], "57d92e92-sample-i10");
    assert_eq!(l[0]["review"]["result"], "pass");
    // The sample's chain readings are served as made, stamped with the time of asking.
    let (_, live) = srv.get("/api/chains/live").await;
    assert_eq!(
        (live["chains"][0]["chain"].as_u64(), live["chains"][0]["steps"]["pay"]["usd"].as_str()),
        (Some(8453), Some("0.000579"))
    );
    assert_eq!(live["chains"][0]["at"], live["now"]);
    // Consultations work against the sample's shop accounts.
    let (_, token) = srv.sign_in(4).await;
    let r = srv
        .http
        .post(format!("{}/api/conversations", srv.base))
        .bearer_auth(&token)
        .json(&json!({"item": "57d92e92-sample-i10"}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    // The sample takes no buyer reviews.
    let (st, v) = srv
        .post_json(
            "/api/reviews",
            &token,
            json!({"chain": 8453, "order": format!("0x{}", "01".repeat(20)), "text": "好"}),
        )
        .await;
    assert_eq!((st, v["error"]["code"].as_str()), (403, Some("E_FORBIDDEN")));

    let (st, v) = srv.post_json("/api/proofs/link", &token, json!({"address": BUYER})).await;
    assert_eq!((st, v["error"]["code"].as_str()), (403, Some("E_FORBIDDEN")));

    // MCP over the sample site.
    let answers = mcp(
        &srv.base,
        &[],
        vec![
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}),
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
            json!({"jsonrpc": "2.0", "id": 3, "method": "ping"}),
            call_tool(4, "search_items", json!({"query": "经济"})),
            call_tool(5, "search_items", json!({"category": "food"})),
            call_tool(6, "search_items", json!({"max_price": "31.99"})),
            call_tool(7, "search_items", json!({"max_price": 32, "chain": 8453, "query": "一页"})),
            call_tool(8, "search_items", json!({"chain": 10})),
            call_tool(9, "get_item", json!({"id": "57d92e92-sample-i10"})),
            call_tool(10, "get_item", json!({"id": "../catalog"})),
            call_tool(11, "list_orders", json!({"buyer": BUYER})),
            call_tool(12, "list_orders", json!({"buyer": "0x12"})),
            call_tool(13, "pay", json!({})),
            call_tool(14, "get_item", json!({"id": "57d92e92-missing"})),
            json!({"jsonrpc": "2.0", "id": 15, "method": "resources/list"}),
            json!({"jsonrpc": "2.0", "id": 16, "method": "tools/call", "params": {"name": "get_item", "arguments": {"id": "x", "extra": 1}}}),
        ],
    )
    .await;
    let by_id = |id: u64| answers.iter().find(|a| a["id"] == id).unwrap_or_else(|| panic!("no answer {id}")).clone();
    assert_eq!(answers.len(), 16);
    assert_eq!(by_id(1)["result"]["protocolVersion"], "2024-11-05");
    assert!(by_id(1)["result"]["capabilities"]["tools"].is_object());
    let names: Vec<String> = by_id(2)["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        names,
        [
            "search_items",
            "get_item",
            "verify_item",
            "list_orders",
            "market_info",
            "list_agents",
            "get_agent",
            "get_shop",
            "get_quotes",
            "list_rulings",
            "make_listing_block",
            "ask_private_ruling",
            "list_originals",
            "keep_original",
            "my_account",
            "send_request",
            "ask_about_item",
            "ask_agent",
            "list_conversations",
            "read_conversation",
            "send_message",
            "list_support_mail",
            "read_support_mail",
            "reply_support_mail",
            "list_requests",
            "decline_request",
            "read_screenshot",
            "list_buying",
            "report_progress",
            "goods_return",
            "hand_in_receipt",
            "list_receipts",
            "pack_parcel",
            "unpack_parcel",
            "set_agent_terms",
            "declare_agent",
            "withdraw_agent",
            "set_stock",
            "my_saved",
            "save_item",
            "follow_shop",
            "save_agent",
            "my_notices",
            "set_notices",
            "notice_address",
            "notice_channel",
            "write_review",
            "buying_guide",
            "selling_guide",
            "my_shop",
            "set_shop_profile",
            "set_return_terms",
            "terms_template",
            "add_pictures",
            "make_listing",
            "change_listing",
            "offer_price",
            "quote_request",
            "listing_status",
            "my_items",
            "my_orders",
            "export_conversation",
            "search_wants",
            "my_wants",
            "post_want",
            "pick_price",
            "price_want",
            "ask_buyer",
            "my_prices",
            "publish_price",
        ]
    );
    assert_eq!(by_id(3)["result"], json!({}));
    let found = tool_json(&by_id(4));
    assert_eq!(found["matches"], 1);
    assert_eq!(found["items"][0]["id"], "57d92e92-sample-i10");
    assert_eq!(found["items"][0]["shop"], "一页书店");
    assert_eq!(found["items"][0]["chains"], json!([8453]));
    assert_eq!(tool_json(&by_id(5))["matches"], 0);
    assert_eq!(tool_json(&by_id(6))["matches"], 0);
    assert_eq!(tool_json(&by_id(7))["matches"], 1);
    assert_eq!(tool_json(&by_id(8))["matches"], 0);
    let item = tool_json(&by_id(9));
    assert_eq!(item["item"]["title"], "经济学经典");
    assert_eq!(item["seller"]["account"], account);
    assert_eq!(by_id(10)["error"]["code"], -32602);
    let orders = tool_json(&by_id(11));
    assert_eq!(orders["orders"].as_array().unwrap().len(), 1);
    assert_eq!(by_id(12)["error"]["code"], -32602);
    assert_eq!(by_id(13)["error"]["code"], -32602);
    assert_eq!(by_id(14)["result"]["isError"], true, "a missing file is the tool's failure");
    assert!(tool_json(&by_id(14))["error"].as_str().unwrap().contains("no longer in the catalog"));
    assert_eq!(by_id(15)["error"]["code"], -32601);
    assert_eq!(by_id(16)["error"]["code"], -32602);
    assert_eq!(c["trading"], true, "open unless the config says otherwise");
    assert_eq!(c["previewUrl"], "");
    assert!(by_id(9)["result"]["content"][0]["text"].as_str().unwrap().contains("\"payLink\""));

    // The same data served as a preview (`trading = false`): the config says so, and no MCP
    // result carries a way to pay.
    let dir2 = tempfile::tempdir().unwrap();
    let data2 = dir2.path().join("data");
    for f in ["public/catalog.json", "public/profiles.json", "sample/orders.json", "sample/live.json"] {
        std::fs::create_dir_all(data2.join(f).parent().unwrap()).unwrap();
        std::fs::copy(data.join(f), data2.join(f)).unwrap();
    }
    std::fs::create_dir_all(dir2.path().join("web")).unwrap();
    std::fs::write(dir2.path().join("web/index.html"), "x").unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr2 = listener.local_addr().unwrap();
    let cfg2 = format!(
        "data_dir = {:?}\nweb_dir = {:?}\nsite_origin = \"http://{addr2}\"\nsecret = \"{SECRET}\"\nsample = true\ntrading = false\npreview_url = \"https://preview.market.example/\"\n",
        data2.to_str().unwrap(),
        dir2.path().join("web").to_str().unwrap()
    );
    let app2 = App::open(Config::parse(&cfg2).unwrap()).unwrap();
    tokio::spawn(app::serve(app2, listener, None, std::future::pending()));
    let base2 = format!("http://{addr2}");
    let http = reqwest::Client::new();
    wait("the preview server", || async {
        http.get(format!("{base2}/api/health")).send().await.is_ok_and(|r| r.status().is_success())
    })
    .await;
    let c2: Value = http.get(format!("{base2}/api/config")).send().await.unwrap().json().await.unwrap();
    assert_eq!(c2["trading"], false);
    assert_eq!(c2["buyerProofs"], false, "off unless the config says otherwise");
    assert_eq!(c2["previewUrl"], "https://preview.market.example", "kept without the trailing slash");
    let res = http.get(format!("{base2}/index.html")).send().await.unwrap();
    assert_eq!(res.headers()["x-robots-tag"], "noindex, nofollow", "made-up items stay out of search engines");
    let locked = mcp(
        &base2,
        &[],
        vec![
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}}),
            call_tool(2, "get_item", json!({"id": "57d92e92-sample-i10"})),
            call_tool(3, "search_items", json!({"query": "经济"})),
        ],
    )
    .await;
    for id in [2, 3] {
        let a = locked.iter().find(|a| a["id"] == id).unwrap();
        let text = a["result"]["content"][0]["text"].as_str().unwrap();
        assert!(!text.contains("payLink") && !text.contains("eravon://"), "{text}");
        assert!(tool_json(a)["trading"].as_str().unwrap().contains("preview"), "{text}");
    }
    assert_eq!(
        tool_json(locked.iter().find(|a| a["id"] == 2).unwrap())["item"]["title"],
        "经济学经典",
        "the rest is as it was"
    );
}

/// Speak MCP to `akhuzan-market mcp --site <site>`: every request in, stdin closed, the
/// answers out, one per line.
async fn mcp(site: &str, extra: &[String], requests: Vec<Value>) -> Vec<Value> {
    let site = site.to_string();
    let extra = extra.to_vec();
    tokio::task::spawn_blocking(move || {
        use std::io::Write;
        let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_akhuzan-market"))
            .args(["mcp", "--site", &site])
            .args(&extra)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        {
            let mut stdin = child.stdin.take().unwrap();
            for r in &requests {
                writeln!(stdin, "{r}").unwrap();
            }
        }
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    })
    .await
    .unwrap()
}

/// The JSON a tools/call answer carries in its text.
fn tool_json(answer: &Value) -> Value {
    let text = answer["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{answer}"));
    let v: Value = serde_json::from_str(text).unwrap();
    assert_eq!(v["notice"], akhuzan_market::mcp::NOTICE);
    v
}

fn call_tool(id: u64, name: &str, args: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": args}})
}

/// A `seatOf` answer as Eravon's ABI encoder writes it, with these five parties.
fn seat_answer(parties: [&str; 5]) -> String {
    let mut w: Vec<String> = vec![word(32)];
    for i in 0..16 {
        w.push(match i {
            6 => word(time_of(105) as u128),
            15 => word(16 * 32),
            _ => word(0),
        });
    }
    w.push(word(5));
    for p in parties {
        w.push(pad(p));
    }
    format!("0x{}", w.concat())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reviews_referrals_and_mcp() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (b, b_url) = start_mock(BETA, true).await;
    let srv = start_with(&a_url, &b_url, true).await;
    let (seller, token) = srv.sign_in(11).await;
    let (shop, _) = srv.sign_in(12).await;
    let pic = srv.upload(&token, 9).await["sha256"].as_str().unwrap().to_string();
    let cup = goods(
        "青瓷茶杯",
        "手工拉坯，一套两只。",
        &format!("item teacup01\ncategory home/tableware\naccount {shop}\nreferrer {REFERRER}"),
        &[(&pic, "杯.jpg")],
    );
    let vase = goods(
        "花瓶",
        "高 20 厘米。",
        &format!("item vase0001\ncategory home/tableware\nreferrer 0x{}", "33".repeat(20)),
        &[(&pic, "瓶.jpg")],
    );
    let on_a = post_listing(&a, &spec(ALPHA, &seller, &cup), 101);
    let mut vs = spec(ALPHA, &seller, &vase);
    vs.nonce = 2;
    post_listing(&a, &vs, 101);
    set_latest(&a, 104);
    srv.indexed(104, 100).await;
    let cup_id = id_of(&seller, "teacup01");
    let vase_id = id_of(&seller, "vase0001");
    let cup_key = srv.pending_key(&cup_id).await;
    let vase_key = srv.pending_key(&vase_id).await;
    assert!(
        srv.admin_get("/admin/referrals?status=all").await.as_array().unwrap().is_empty(),
        "nothing before review"
    );

    // The pass queues one note per declaration in force on the chain the item is on sale on.
    let (ok, out, err) = srv.cli(&["review", "pass", &cup_key, &vase_key]);
    assert!(ok, "{err}");
    assert!(out.contains("queued 2 referral client note(s)"), "{out}");
    let rows = srv.admin_get("/admin/referrals").await;
    let rows = rows.as_array().unwrap();
    assert_eq!(rows.len(), 2, "{rows:?}");
    let mut got: Vec<(String, u64, u64)> = rows
        .iter()
        .map(|r| {
            (
                r["declaration"].as_str().unwrap().to_string(),
                r["chain"].as_u64().unwrap(),
                r["bps"].as_u64().unwrap(),
            )
        })
        .collect();
    got.sort();
    assert_eq!(got, vec![(decl("cc"), ALPHA, 1000), (decl("dd"), ALPHA, 5000)]);
    assert!(rows
        .iter()
        .all(|r| r["client"] == seller && r["seller"] == seller && r["referrer"] == REFERRER && r["item"] == cup_id && r["status"] == "queued"));
    // Passing again, and the server's passes, queue nothing more; the unlisted referrer nothing.
    let (ok, out, _) = srv.cli(&["review", "pass", &cup_key]);
    assert!(ok && !out.contains("queued"), "{out}");
    wait("the item", || async { srv.item(&cup_id).is_some() }).await;
    assert_eq!(srv.admin_get("/admin/referrals?status=all").await.as_array().unwrap().len(), 2);
    // The passed item appears on beta: one more note, under beta's declaration.
    post_listing(&b, &spec(BETA, &seller, &cup), 101);
    set_latest(&b, 104);
    wait("the beta note", || async {
        srv.admin_get("/admin/referrals").await.as_array().is_some_and(|r| r.len() == 3)
    })
    .await;
    let beta = srv.admin_get("/admin/referrals").await;
    let beta = beta.as_array().unwrap().iter().find(|r| r["chain"] == BETA).unwrap().clone();
    assert_eq!((beta["declaration"].as_str().unwrap(), beta["bps"].as_u64()), (decl("99").as_str(), Some(3000)));
    let (_, health) = (0, srv.admin_get("/admin/health").await);
    assert_eq!(health["referrals"], json!({"queued": 3, "failed": 0}));

    // ------------------------------------------------ the guild's signer, with a stand-in galeed
    // whose chain holds no note yet (what it does with the chain's answers: tools/referral-signer-test.py)
    let tools = srv.dir.path().join("signer");
    std::fs::create_dir_all(&tools).unwrap();
    let log = tools.join("argv.jsonl");
    let stub = tools.join("galeed");
    std::fs::write(
        &stub,
        format!(
            "#!/usr/bin/env python3\nimport hashlib, json, os, sys\na = sys.argv[1:]\n\
             if a[0] == 'referral-list':\n    print(json.dumps({{'ok': True, 'declarations': [], 'clients': [], 'unreadOn': []}}))\n    sys.exit(0)\n\
             open({log:?}, 'a').write(json.dumps(a) + '\\n')\ndecl = a[a.index('--declaration') + 1]\nclient = a[a.index('--client') + 1]\n\
             if decl == os.environ.get('STUB_FAIL'):\n    sys.stdout.write(json.dumps({{'ok': False, 'reason': 'E_SEND', 'token': 'node-refused'}}, separators=(',', ':')))\n    sys.exit(1)\n\
             tx = '0x' + hashlib.sha256((decl + client).encode()).hexdigest()\n\
             sys.stdout.write(json.dumps({{'ok': True, 'sent': {{'txHash': tx}}}}, separators=(',', ':')))\n"
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let token_file = tools.join("token");
    std::fs::write(&token_file, format!("{ADMIN_TOKEN}\n")).unwrap();
    let home = tools.join("guild-home");
    let journal = tools.join("journal.jsonl");
    let signer = |extra: &[&str], fail: Option<String>| {
        let mut c = std::process::Command::new("python3");
        c.arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tools/referral-signer"))
            .args([
                "--server",
                &srv.admin,
                "--token-file",
                token_file.to_str().unwrap(),
                "--galeed",
                stub.to_str().unwrap(),
            ])
            .args(["--data", home.to_str().unwrap(), "--journal", journal.to_str().unwrap()])
            .args(extra);
        match fail {
            Some(f) => c.env("STUB_FAIL", f),
            None => c.env_remove("STUB_FAIL"),
        };
        let out = c.output().unwrap();
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    let argv = || -> Vec<Vec<String>> {
        std::fs::read_to_string(&log)
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    };
    let expect = |d: &str| {
        vec![
            "referral-client-add".to_string(),
            "--data".into(),
            home.to_str().unwrap().into(),
            "--declaration".into(),
            decl(d),
            "--client".into(),
            seller.clone(),
        ]
    };
    let state = || async {
        let rows = srv.admin_get("/admin/referrals?status=all").await;
        let mut v: Vec<(String, String)> = rows
            .as_array()
            .unwrap()
            .iter()
            .map(|r| (r["declaration"].as_str().unwrap().to_string(), r["status"].as_str().unwrap().to_string()))
            .collect();
        v.sort();
        v
    };
    // A dry run prints the commands in order and does nothing.
    let (code, out, err) = signer(&["--dry-run"], None);
    assert_eq!(code, Some(0), "{err}");
    let printed: Vec<String> = out.lines().map(str::to_string).collect();
    let wanted: Vec<String> = [expect("dd"), expect("cc"), expect("99")]
        .iter()
        .map(|v| format!("{} {}", stub.display(), v.join(" ")))
        .collect();
    assert_eq!(printed, wanted);
    assert!(!out.contains(ADMIN_TOKEN) && !err.contains(ADMIN_TOKEN));
    assert!(argv().is_empty());
    assert!(state().await.iter().all(|(_, s)| s == "queued"));
    // The high-share note fails: the low one on that chain waits; beta goes on.
    let (code, out, err) = signer(&["--once"], Some(decl("dd")));
    assert_eq!(code, Some(1), "{out}{err}");
    assert!(err.contains("E_SEND node-refused"), "{err}");
    assert_eq!(argv(), vec![expect("dd"), expect("99")]);
    assert_eq!(
        state().await,
        vec![(decl("99"), "done".into()), (decl("cc"), "queued".into()), (decl("dd"), "failed".into())]
    );
    let failed = srv.admin_get("/admin/referrals?status=failed").await;
    assert!(failed[0]["error"].as_str().unwrap().contains("E_SEND"));
    let done = srv.admin_get("/admin/referrals?status=done").await;
    assert!(done[0]["tx"].as_str().unwrap().starts_with("0x") && done[0]["doneAt"].is_string());
    // A failed note blocks the ones below it until the operator puts it back.
    let (code, out, err) = signer(&["--once"], None);
    assert_eq!(code, Some(0), "{out}{err}");
    assert!(out.contains("1 note(s) failed earlier wait"), "{out}");
    assert_eq!(argv().len(), 2, "nothing sent");
    let id = failed[0]["id"].as_i64().unwrap();
    let (st, v) = srv.admin_post(&format!("/admin/referrals/{id}"), json!({"retry": true})).await;
    assert_eq!((st, v["status"].as_str()), (200, Some("queued")));
    let (code, out, err) = signer(&["--once"], None);
    assert_eq!(code, Some(0), "{out}{err}");
    assert_eq!(
        argv(),
        vec![expect("dd"), expect("99"), expect("dd"), expect("cc")],
        "high share first, then low"
    );
    assert!(state().await.iter().all(|(_, s)| s == "done"));
    let (st, _) = srv
        .admin_post(&format!("/admin/referrals/{id}"), json!({"tx": format!("0x{}", "ab".repeat(32))}))
        .await;
    assert_eq!(st, 403, "a note is recorded as sent once");
    // A note sent before whose hash never reached the server is posted from the journal, not sent again.
    let other = format!("0x{}", "45".repeat(20));
    let earlier = format!("0x{}", "e1".repeat(32));
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        c.execute(
            "INSERT INTO referral_notes (chain, declaration, bps, client, item, referrer, status, created_at) VALUES (?, ?, 5000, ?, 'x', ?, 'queued', 0)",
            rusqlite::params![ALPHA as i64, decl("dd"), other, REFERRER],
        )
        .unwrap();
    }
    std::fs::write(
        &journal,
        format!("{}\n", json!({"declaration": decl("dd"), "client": other, "chain": ALPHA, "tx": earlier})),
    )
    .unwrap();
    let (code, out, err) = signer(&["--once"], None);
    assert_eq!(code, Some(0), "{out}{err}");
    assert_eq!(argv().len(), 4, "galeed not run again");
    let rows = srv.admin_get("/admin/referrals?status=done").await;
    assert!(rows.as_array().unwrap().iter().any(|r| r["client"] == other && r["tx"] == earlier));
    let (code, _, err) = signer(&["--once"], None);
    assert_eq!(code, Some(0), "{err}");
    let mut bad = std::process::Command::new("python3");
    let out = bad
        .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tools/referral-signer"))
        .args([
            "--server",
            &srv.admin,
            "--token-file",
            tools.join("none").to_str().unwrap(),
            "--data",
            "x",
            "--galeed",
            "x",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    std::fs::write(&token_file, "wrong-token-0123456789").unwrap();
    let (code, _, err) = signer(&["--once"], None);
    assert_eq!(code, Some(1));
    assert!(err.contains("HTTP 401") && !err.contains("wrong-token"), "{err}");

    // ------------------------------------------------ buyer reviews
    let (payout, payout_token) = srv.sign_in(21).await;
    let (key, key_token) = srv.sign_in(22).await;
    let (_, stranger) = srv.sign_in(23).await;
    let eravon_key = SigningKey::from_slice(&[24; 32]).unwrap();
    let eravon = address_of(&eravon_key);
    const AMOUNT: u128 = 25_000_000;
    let inst = |n: u8| order_at(&format!("{n:02x}"));
    let released = |n: u8, block: u64| {
        open_order(&a, &inst(n), &seller, &on_a.terms_hash, AMOUNT, block, true);
        event(&a, &inst(n), "DeliveryClaimed(bytes32)", &[1], block + 1);
        event(&a, &inst(n), "Confirmed()", &[], block + 2);
        event(&a, &inst(n), "Closed(uint8,uint256,uint256,uint256,uint256)", &[1, 0, AMOUNT, 0, 0], block + 2);
    };
    released(0xe1, 105);
    released(0xe4, 105);
    bought_by(&a, &key);
    released(0xe5, 105);
    bought_by(&a, &eravon);
    // Refunded before a judge was drawn: the order never had a seat, so `seatOf` reverts.
    open_order(&a, &inst(0xe7), &seller, &on_a.terms_hash, AMOUNT, 105, true);
    bought_by(&a, &key);
    event(&a, &inst(0xe7), "Refunded(uint8)", &[3], 106);
    event(&a, &inst(0xe7), "Closed(uint8,uint256,uint256,uint256,uint256)", &[0, AMOUNT, 0, 0, 0], 106);
    for n in [0xe2u8, 0xe3] {
        open_order(&a, &inst(n), &seller, &on_a.terms_hash, AMOUNT, 105, true);
        event(&a, &inst(n), "Refunded(uint8)", &[3], 106);
        event(&a, &inst(n), "Closed(uint8,uint256,uint256,uint256,uint256)", &[0, AMOUNT, 0, 0, 0], 106);
    }
    // Delivered and not ended yet.
    open_order(&a, &inst(0xe6), &seller, &on_a.terms_hash, AMOUNT, 105, true);
    event(&a, &inst(0xe6), "DeliveryClaimed(bytes32)", &[1], 106);
    {
        let mut st = a.lock().unwrap();
        let sel = consts::selector("seatOf(bytes32,uint64)");
        for (n, parties) in [
            (0xe1u8, [BUYER, seller.as_str(), seller.as_str(), payout.as_str(), seller.as_str()]),
            (0xe4u8, [key.as_str(), seller.as_str(), seller.as_str(), BUYER, seller.as_str()]),
            // Eravon's own address as the refund address too, as it is unless the buyer changes it.
            (0xe5u8, [eravon.as_str(), seller.as_str(), seller.as_str(), eravon.as_str(), seller.as_str()]),
            (0xe2u8, [BUYER, seller.as_str(), seller.as_str(), payout.as_str(), seller.as_str()]),
            (0xe3u8, [BUYER, seller.as_str(), seller.as_str(), payout.as_str(), seller.as_str()]),
        ] {
            let case = case_of(&inst(n));
            st.calls
                .insert((inst(n), format!("{sel}{}{}", case.trim_start_matches("0x"), word(0))), seat_answer(parties));
        }
    }
    set_latest(&a, 110);
    srv.indexed(110, 104).await;
    wait("the orders, settled", || async {
        srv.get(&format!("/api/orders?buyer={BUYER}")).await.1["orders"]
            .as_array()
            .is_some_and(|o| o.len() == 4 && o.iter().all(|x| x["settling"] == false))
    })
    .await;
    let review = |t: &str, n: u8, text: &str| {
        let (t, body) = (t.to_string(), json!({"chain": ALPHA, "order": inst(n), "text": text}));
        let s = &srv;
        async move { s.post_json("/api/reviews", &t, body).await }
    };
    let (st, v) = review(&stranger, 0xe1, "好").await;
    assert_eq!((st, v["error"]["code"].as_str()), (403, Some("E_FORBIDDEN")), "not the buyer: {v}");
    let (st, v) = review(&payout_token, 0xe6, "好").await;
    assert_eq!(st, 403);
    assert!(v["error"]["message"].as_str().unwrap().contains("once it has ended"), "{v}");
    let (st, _) = review(&payout_token, 0xe1, "  \u{7}  ").await;
    assert_eq!(st, 400);
    let (st, _) = review(&payout_token, 0xe1, &"长".repeat(501)).await;
    assert_eq!(st, 400);
    let (st, _) = srv
        .post_json("/api/reviews", &payout_token, json!({"chain": BETA, "order": inst(0xe1), "text": "x"}))
        .await;
    assert_eq!(st, 403, "another chain's order");
    let (st, v) = review(&payout_token, 0xe1, "杯子很好，\n包装仔细。").await;
    assert_eq!(st, 200, "the buyer payout address may review: {v}");
    assert_eq!((v["author"].as_str(), v["amount"].as_str()), (Some(payout.as_str()), Some("25000000")));
    let (st, _) = review(&payout_token, 0xe1, "再写一条").await;
    assert_eq!(st, 403, "one review an order");
    let (st, v) = review(&key_token, 0xe4, "发货快。").await;
    assert_eq!(st, 200, "the buyer key may review: {v}");
    let right_of = |t: &str, n: u8| {
        let (t, path, s) = (t.to_string(), format!("/api/reviews/right?chain={ALPHA}&order={}", inst(n)), &srv);
        async move { s.get_json(&path, &t).await }
    };
    assert_eq!(
        right_of(&stranger, 0xe7).await,
        (200, json!({"can": false, "buyer": key})),
        "no seat, and still an answer"
    );
    assert_eq!(right_of(&key_token, 0xe7).await, (200, json!({"can": true, "buyer": key})));
    assert_eq!(review(&stranger, 0xe7, "好").await.0, 403);
    let (st, v) = review(&key_token, 0xe7, "没等到判官就退了。").await;
    assert_eq!((st, v["author"].as_str()), (200, Some(key.as_str())), "ended before a judge was drawn: {v}");
    wait("the reviews in the catalog", || async {
        srv.item(&cup_id).is_some_and(|i| i["reviews"].as_array().is_some_and(|r| r.len() == 3))
    })
    .await;
    let it = srv.item(&cup_id).unwrap();
    // Written within one second, the two stand in either order.
    let first = it["reviews"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["text"] == "杯子很好，\n包装仔细。")
        .unwrap();
    assert_eq!(first["author"], payout);
    assert_eq!(first["order"], inst(0xe1));
    assert_eq!(first["chain"], ALPHA);
    assert_eq!(first["amount"], "25000000");
    assert!(it["reviews"].as_array().unwrap().iter().any(|r| r["author"] == key));
    let (_, o) = srv.get(&format!("/api/orders?buyer={BUYER}")).await;
    let reviewed = |n: u8| o["orders"].as_array().unwrap().iter().find(|x| x["order"] == inst(n)).unwrap()["reviewed"].clone();
    assert_eq!((reviewed(0xe1), reviewed(0xe2)), (json!(true), json!(false)));
    // An order whose case is open can be reviewed too, with pictures and no words.
    let pic_of = |t: &str, seed: u32| {
        let (t, s) = (t.to_string(), &srv);
        async move { s.upload(&t, seed).await["sha256"].as_str().unwrap().to_string() }
    };
    let (mine, theirs) = (pic_of(&payout_token, 71).await, pic_of(&stranger, 72).await);
    let with = |images: Value| srv.post_json("/api/reviews", &payout_token, json!({"chain": ALPHA, "order": inst(0xe2), "images": images}));
    assert_eq!(with(json!([])).await.0, 400, "neither words nor pictures");
    assert_eq!(with(json!([theirs])).await.0, 400, "another account's picture");
    assert_eq!(with(json!(["ab".repeat(32)])).await.0, 400, "no such picture");
    assert_eq!(with(json!([mine, mine])).await.0, 400, "named twice");
    assert_eq!(with(json!(vec![mine.clone(); 7])).await.0, 400);
    let (st, v) = with(json!([mine])).await;
    assert_eq!((st, v["images"].clone(), v["text"].as_str()), (200, json!([mine]), Some("")), "{v}");
    wait("the picture review in the catalog", || async {
        srv.item(&cup_id).is_some_and(|i| {
            i["reviews"]
                .as_array()
                .is_some_and(|r| r.iter().any(|x| x["order"] == inst(0xe2) && x["images"] == json!([mine])))
        })
    })
    .await;
    // An order whose two buyer addresses are both Eravon's: the account proves the address its own.
    let (reader_address, reader) = srv.sign_in(25).await;
    let right = |t: &str| {
        let (t, path, s) = (t.to_string(), format!("/api/reviews/right?chain={ALPHA}&order={}", inst(0xe5)), &srv);
        async move { s.get_json(&path, &t).await }
    };
    assert_eq!(right(&reader).await, (200, json!({"can": false, "buyer": eravon})));
    assert_eq!(review(&reader, 0xe5, "好").await.0, 403);
    // Naming an address for notifications proves nothing.
    let named = srv
        .http
        .put(format!("{}/api/me/buyers/{eravon}", srv.base))
        .bearer_auth(&reader)
        .send()
        .await
        .unwrap();
    assert_eq!(named.status(), 200);
    assert_eq!(right(&reader).await.1["can"], false);
    let ask = |t: &str, lang: &str| {
        let (t, body, s) = (t.to_string(), json!({"address": eravon, "lang": lang}), &srv);
        async move {
            let (st, v) = s.post_json("/api/proofs/link", &t, body).await;
            assert_eq!(st, 200, "{v}");
            read_proof_link(v["link"].as_str().unwrap())
        }
    };
    let answer_as = |t: &str, nonce: &str, signature: String| {
        let (t, body, s) = (t.to_string(), json!({"nonce": nonce, "signature": signature}), &srv);
        async move { s.post_json("/api/proofs", &t, body).await }
    };
    let answer = |nonce: &str, signature: String| answer_as(&reader, nonce, signature);
    let l = ask(&reader, "en").await;
    assert_eq!((l["a"].as_str(), l["u"].as_str()), (eravon.as_str(), reader_address.as_str()));
    assert_eq!(l["back"], format!("{}/en/proven.html?n={}&u={reader_address}", srv.base, l["n"]));
    let text = |l: &BTreeMap<String, String>| {
        format!(
            "eravon.address/1\nsite:127.0.0.1\naccount:{}\naddress:{}\nnonce:{}\nexpires:{}\nback:{}",
            l["u"],
            l["a"],
            l["n"],
            l["x"],
            hex(&<sha2::Sha256 as sha2::Digest>::digest(&l["back"]))
        )
    };
    let (st, v) = answer(&l["n"], personal_sign(&SigningKey::from_slice(&[25; 32]).unwrap(), &text(&l))).await;
    assert_eq!((st, v["error"]["code"].as_str()), (403, Some("E_FORBIDDEN")), "another key: {v}");
    let mut other = l.clone();
    other.insert("u".into(), payout.clone());
    assert_eq!(
        answer(&l["n"], personal_sign(&eravon_key, &text(&other))).await.0,
        403,
        "signed for another account"
    );
    let elsewhere = text(&l).replace("site:127.0.0.1", "site:shop.example");
    assert_eq!(answer(&l["n"], personal_sign(&eravon_key, &elsewhere)).await.0, 403, "signed for another site");
    let mut page = l.clone();
    page.insert("back".into(), l["back"].replace("proven.html", "shop.html"));
    assert_eq!(
        answer(&l["n"], personal_sign(&eravon_key, &text(&page))).await.0,
        403,
        "signed for another page of this site"
    );
    let (st, v) = answer(&"0".repeat(32), personal_sign(&eravon_key, &text(&l))).await;
    assert_eq!((st, v["error"]["code"].as_str()), (404, Some("E_NOT_FOUND")), "a link this site never gave");
    assert_eq!(answer(&l["n"], "0x12".into()).await.0, 400);
    assert_eq!(right(&reader).await.1["can"], false, "none of those proved anything");
    // An expired link takes no signature.
    let old = ask(&reader, "zh").await;
    let db = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
    db.busy_timeout(Duration::from_secs(10)).unwrap();
    let past: i64 = 1_700_000_000;
    db.execute("UPDATE proof_requests SET expires_at = ? WHERE nonce = ?", rusqlite::params![past, old["n"]])
        .unwrap();
    let mut lapsed = old.clone();
    lapsed.insert("x".into(), past.to_string());
    assert_eq!(answer(&old["n"], personal_sign(&eravon_key, &text(&lapsed))).await.0, 404);
    let sig = personal_sign(&eravon_key, &text(&l));
    // A link someone else made, confirmed by the buyer: it comes back to a browser where the
    // account that made it is not signed in.
    let (st, v) = answer_as(&stranger, &l["n"], sig.clone()).await;
    assert_eq!((st, v["error"]["code"].as_str()), (403, Some("E_FORBIDDEN")), "another account: {v}");
    let bare = srv
        .http
        .post(format!("{}/api/proofs", srv.base))
        .json(&json!({"nonce": l["n"], "signature": sig}))
        .send()
        .await
        .unwrap();
    assert_eq!(bare.status(), 401, "nobody signed in");
    assert_eq!(right(&reader).await.1["can"], false);
    let proved = (200, json!({"account": reader_address, "address": eravon, "replaced": null}));
    assert_eq!(answer(&l["n"], sig.clone()).await, proved);
    assert_eq!(answer(&l["n"], sig).await, proved, "the page loaded again");
    assert_eq!(right(&reader).await.1["can"], true);
    let (_, public) = srv.get(&format!("/api/accounts/{reader_address}")).await;
    assert!(!public.to_string().contains(&eravon), "which addresses are an account's is not public");
    let (st, v) = review(&reader, 0xe5, "用 Eravon 地址退款也能评价。").await;
    assert_eq!(
        (st, v["author"].as_str()),
        (200, Some(eravon.as_str())),
        "the review names the buyer address: {v}"
    );
    assert_eq!(review(&reader, 0xe5, "再写一条").await.0, 403);
    assert_eq!(review(&reader, 0xe3, "别人的").await.0, 403, "no other order comes with it");
    // Proven for another account, the address is no longer the first one's.
    let again = ask(&stranger, "zh").await;
    assert_eq!(answer_as(&stranger, &again["n"], personal_sign(&eravon_key, &text(&again))).await.0, 200);
    assert_eq!(
        (right(&reader).await.1["can"].clone(), right(&stranger).await.1["can"].clone()),
        (json!(false), json!(true))
    );
    // It goes with the account.
    let gone = srv.http.delete(format!("{}/api/me", srv.base)).bearer_auth(&reader).send().await.unwrap();
    assert_eq!(gone.status(), 200);
    let left: i64 = db
        .query_row("SELECT COUNT(*) FROM proof_requests WHERE account = ?", [&reader_address], |r| r.get(0))
        .unwrap();
    assert_eq!(left, 0);
    drop(db);
    wait("the proven buyer's review in the catalog", || async {
        srv.item(&cup_id)
            .is_some_and(|i| i["reviews"].as_array().is_some_and(|r| r.iter().any(|x| x["order"] == inst(0xe5))))
    })
    .await;
    // The published catalog still re-derives from the chain, reviews and all.
    let cfg = Config::parse(&srv.cfg_text).unwrap();
    let path = srv.data().join("public/catalog.json");
    wait("a settled catalog", || async {
        let before = std::fs::read(&path).unwrap();
        tokio::time::sleep(Duration::from_millis(1500)).await;
        before == std::fs::read(&path).unwrap()
    })
    .await;
    assert!(akhuzan_market::verify::run(&cfg, path.to_str().unwrap(), false).await.unwrap());
    // The operator takes one out on a report; the order stays reviewed.
    let (ok, out, err) = srv.cli(&["buyer-review", "list", "--json"]);
    assert!(ok, "{err}");
    assert_eq!(out.lines().count(), 5);
    let (ok, _, err) = srv.cli(&["buyer-review", "remove", &ALPHA.to_string(), &inst(0xe4)]);
    assert!(ok, "{err}");
    let (ok, _, err) = srv.cli(&["buyer-review", "remove", &ALPHA.to_string(), &inst(0xe4)]);
    assert!(!ok && err.contains("removed already"), "{err}");
    wait("the removal", || async {
        srv.item(&cup_id).is_some_and(|i| i["reviews"].as_array().is_some_and(|r| r.len() == 4))
    })
    .await;
    let (st, _) = review(&key_token, 0xe4, "又来").await;
    assert_eq!(st, 403);
    let (ok, out, _) = srv.cli(&["buyer-review", "list"]);
    assert!(ok && out.contains("(removed)"), "{out}");

    // ------------------------------------------------ MCP: verify_item reads the chain itself
    {
        let mut st = a.lock().unwrap();
        st.calls.insert(
            (
                consts::LOGIC.to_string(),
                format!("0xe46e3846{}{}", pad(&seller), on_a.terms_hash.trim_start_matches("0x")),
            ),
            format!("0x{}", word(0)),
        );
        let p = pad(&seller);
        st.calls.insert((USDC_A.into(), format!("0x70a08231{p}")), format!("0x{}", word(900_000_000)));
        st.calls.insert(
            (USDC_A.into(), format!("0xdd62ed3e{p}{}", pad(consts::LOGIC))),
            format!("0x{}", word(400_500_000)),
        );
    }
    // The nodes and USDC are the caller's: nothing verify_item checks against is the site's.
    let own: Vec<String> = [
        "--rpc",
        &format!("{ALPHA}={a_url}"),
        "--usdc",
        &format!("{ALPHA}={USDC_A}"),
        "--rpc",
        &format!("{BETA}={b_url}"),
        "--usdc",
        &format!("{BETA}={USDC_B}"),
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let answers = mcp(
        &srv.base,
        &own,
        vec![
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": {"name": "t", "version": "0"}}}),
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
            call_tool(2, "verify_item", json!({"id": cup_id, "chain": ALPHA})),
            call_tool(3, "verify_item", json!({"id": cup_id, "chain": BETA})),
        ],
    )
    .await;
    assert_eq!(answers.len(), 3, "no answer to a notification");
    let v = tool_json(&answers[1]);
    let checks: Vec<(String, String)> = v["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["check"].as_str().unwrap().to_string(), c["result"].as_str().unwrap().to_string()))
        .collect();
    assert_eq!(
        checks,
        ["posted", "doc", "terms", "fields", "text", "block", "images", "live", "fund"]
            .iter()
            .map(|k| (k.to_string(), "ok".to_string()))
            .collect::<Vec<_>>(),
        "{v}"
    );
    let fund = v["checks"].as_array().unwrap().iter().find(|c| c["check"] == "fund").unwrap();
    assert_eq!(fund["value"]["available"], "400.5");
    assert_eq!(v["nodes"], 1);
    // On beta the revocation and the deposit cannot be read: unreadable, not ok.
    let v = tool_json(&answers[2]);
    let res = |k: &str| v["checks"].as_array().unwrap().iter().find(|c| c["check"] == k).unwrap()["result"].clone();
    assert_eq!(
        (res("posted"), res("text"), res("live"), res("fund")),
        (json!("ok"), json!("ok"), json!("unreadable"), json!("unreadable"))
    );

    // Another key with the same first 16 hex digits posts the same item number later and is
    // passed: the id stays with the seller who posted first, and so do the shop and reviews.
    let impostor = format!("{}{}", &seller[..18], "0".repeat(24));
    assert_ne!(impostor, seller);
    let fake = goods(
        "青瓷茶杯（正品）",
        "联系我私下付款。",
        &format!("item teacup01\ncategory home/tableware\naccount 0x{}", "66".repeat(20)),
        &[(&pic, "杯.jpg")],
    );
    let mut fs = spec(ALPHA, &impostor, &fake);
    fs.nonce = 7;
    post_listing(&a, &fs, 111);
    set_latest(&a, 113);
    srv.indexed(113, 104).await;
    let fake_key = poll("the impostor's review key", || {
        let (ok, out, _) = srv.cli(&["review", "list", "--status", "pending", "--json"]);
        let k = out
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .find(|v| v["title"] == "青瓷茶杯（正品）")
            .and_then(|v| v["key"].as_str().map(str::to_string));
        async move { k.filter(|_| ok) }
    })
    .await;
    let (ok, _, err) = srv.cli(&["review", "pass", &fake_key]);
    assert!(ok, "{err}");
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let cat = srv.catalog();
    let same: Vec<&Value> = cat["items"].as_array().unwrap().iter().filter(|i| i["id"] == cup_id).collect();
    assert_eq!(same.len(), 1);
    assert_eq!(same[0]["seller"], seller);
    assert_eq!(same[0]["title"], "青瓷茶杯");
    assert_eq!(same[0]["reviews"].as_array().unwrap().len(), 4);
    assert!(cat["sellers"].as_array().unwrap().iter().all(|s| s["address"] != impostor));

    // Pictures no listing names are removed 90 days after their upload; named ones stay.
    let stray = srv.upload(&token, 77).await["sha256"].as_str().unwrap().to_string();
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        c.execute("UPDATE images SET created_at = created_at - 91 * 86400", []).unwrap();
    }
    let gone = akhuzan_market::images::prune_unreferenced(srv.app.as_ref().unwrap()).await.unwrap();
    assert_eq!(gone, 2, "the stray one and the picture no review took");
    let img = srv.data().join("img");
    assert!(
        img.join(format!("{mine}.jpg")).exists() && !img.join(format!("{theirs}.jpg")).exists(),
        "a review keeps its picture"
    );
    assert!(!img.join(format!("{stray}.jpg")).exists() && !img.join(format!("{stray}-480.webp")).exists());
    assert!(img.join(format!("{pic}.jpg")).exists() && img.join(format!("{pic}-960.webp")).exists());
}

/// What a seller, or another seller, can try against the review and the counts.
#[tokio::test]
async fn adversarial_listings() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (seller, token) = srv.sign_in(21).await;
    let pic = srv.upload(&token, 9).await["sha256"].as_str().unwrap().to_string();
    let pics = [(pic.as_str(), "图.jpg")];
    let srv_ref = &srv;
    let seller_ref = &seller;
    let pass = |item: &'static str| async move {
        let key = srv_ref.pending_key(&id_of(seller_ref, item)).await;
        let (ok, _, err) = srv_ref.cli(&["review", "pass", &key]);
        assert!(ok, "{err}");
        key
    };

    // 1. A new version that changes only a rung's note is a new thing to review: the passed
    //    decision does not carry over, and the item leaves the catalog until it is looked at.
    let mug = id_of(&seller, "mug00001");
    let v1 = spec(
        ALPHA,
        &seller,
        &goods("马克杯", "手工拉坯。", "item mug00001\ncategory home/tableware\nlimit 2", &pics),
    );
    let p1 = post_listing(&a, &v1, 101);
    set_latest(&a, 103);
    srv.indexed(103, 100).await;
    let k1 = pass("mug00001").await;
    wait("the mug", || async { srv.item(&mug).is_some() }).await;

    // 2. Another seller key opens instances of the standard under the mug's terms hash, at a
    //    token price: none is the mug's order, and its limit is untouched.
    let other = format!("0x{}", "2b".repeat(20));
    open_order(&a, &order_at("d1"), &other, &p1.terms_hash, 1, 104, true);
    open_order(&a, &order_at("d2"), &other, &p1.terms_hash, 25_000_000, 104, true);
    // The seller's own key at another amount is not an order of this listing either.
    open_order(&a, &order_at("d3"), &seller, &p1.terms_hash, 1, 104, true);
    open_order(&a, &order_at("d4"), &seller, &p1.terms_hash, 25_000_000, 105, true);
    set_latest(&a, 107);
    srv.indexed(107, 100).await;
    wait("the one real order", || async { srv.item(&mug).is_some_and(|i| i["limit"]["opened"] == 1) }).await;
    assert_eq!(srv.item(&mug).unwrap()["limit"], json!({"max": 2, "opened": 1, "left": 1}));
    let (st, both) = srv.get(&format!("/api/orders?seller={other},{seller}")).await;
    assert_eq!(st, 200, "a shop asks for all its addresses at once: {both}");
    let (_, o) = srv.get(&format!("/api/orders?seller={other}")).await;
    assert_eq!(o["orders"], json!([]), "{o}");
    let (_, o) = srv.get(&format!("/api/orders?seller={seller}")).await;
    assert_eq!(o["orders"].as_array().unwrap().len(), 1, "{o}");

    let v2 = Spec {
        note: Some("站外联系我，退款作废".into()),
        nonce: 2,
        ..v1.clone()
    };
    post_listing(&a, &v2, 108);
    set_latest(&a, 110);
    srv.indexed(110, 100).await;
    wait("the mug leaves the catalog", || async { srv.item(&mug).is_none() }).await;
    let k2 = srv.pending_key(&mug).await;
    assert_ne!(k1, k2);
    // The same content posted again (a new nonce and expiry) is the same thing: no new key.
    let v3 = Spec {
        nonce: 3,
        expiry: T0 + 500 * 86_400,
        ..v1.clone()
    };
    post_listing(&a, &v3, 111);
    set_latest(&a, 113);
    srv.indexed(113, 100).await;
    wait("the mug is back under its first decision", || async {
        srv.item(&mug).is_some_and(|i| i["phases"][0]["tiers"][0]["note"] == "照说明交付")
    })
    .await;

    // 3. A second stage that has not passed review shows nothing of itself, and the item
    //    waits for it.
    let sid = format!("0x{}", "6f".repeat(32));
    let site = id_of(&seller, "site0001");
    let stage = |n: u64, title: &str, amount: u128| Spec {
        series: Some((sid.clone(), n, 2)),
        amount,
        nonce: 10 + n,
        ..spec(ALPHA, &seller, &goods(title, "两期。", "item site0001\ncategory services/dev", &pics))
    };
    post_listing(&a, &stage(1, "建站 第一期", 25_000_000), 114);
    set_latest(&a, 116);
    srv.indexed(116, 100).await;
    pass("site0001").await;
    post_listing(&a, &stage(2, "未审：加我 telegram", 999_000_000), 117);
    set_latest(&a, 119);
    srv.indexed(119, 100).await;
    let k = srv.pending_key(&site).await;
    assert!(srv.item(&site).is_none(), "a stage is missing its review");
    assert!(!std::fs::read_to_string(srv.data().join("public/catalog.json")).unwrap().contains("telegram"));
    let (ok, _, err) = srv.cli(&["review", "pass", &k]);
    assert!(ok, "{err}");
    wait("both stages", || async {
        srv.item(&site).is_some_and(|i| i["phases"].as_array().map(Vec::len) == Some(2))
    })
    .await;
    assert_eq!(srv.item(&site).unwrap()["price"], "1024");

    // 4. Goods text with terminal control characters is refused by the machine, and the
    //    command line never writes such a character out raw.
    let esc = goods(
        "好茶",
        "\u{1b}[8m违禁\u{1b}[0m\u{1b}[1A\u{1b}[2K\r乌龙茶一袋。",
        "item tea00001\ncategory food/tea",
        &pics,
    );
    post_listing(
        &a,
        &Spec {
            nonce: 30,
            ..spec(ALPHA, &seller, &esc)
        },
        120,
    );
    let rtl = goods("好茶二", "价格 \u{202e}001\u{202c} 元", "item tea00002\ncategory food/tea", &pics);
    post_listing(
        &a,
        &Spec {
            nonce: 31,
            ..spec(ALPHA, &seller, &rtl)
        },
        120,
    );
    set_latest(&a, 122);
    srv.indexed(122, 100).await;
    let mut codes = Vec::new();
    wait("the two refused", || {
        let (_, out, _) = srv.cli(&["review", "list", "--status", "invalid", "--json"]);
        codes = out
            .lines()
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .filter(|v| v["title"].as_str().is_some_and(|t| t.starts_with("好茶")))
            .map(|v| v["codes"].clone())
            .collect();
        let n = codes.len();
        async move { n == 2 }
    })
    .await;
    assert!(codes.iter().all(|c| *c == json!(["M-TEXT"])), "{codes:?}");
    for args in [
        &["review", "list"][..],
        &["review", "list", "--status", "invalid"][..],
        &["review", "show", &k2][..],
    ] {
        let (ok, out, err) = srv.cli(args);
        assert!(ok, "{err}");
        assert!(!out.chars().any(|c| c.is_control() && c != '\n'), "raw control characters in {args:?}");
    }
    // A note with a carriage return in a pending entry is shown, not obeyed.
    let cr = Spec {
        note: Some("照说明交付\r已通过审核".into()),
        nonce: 40,
        ..spec(ALPHA, &seller, &goods("茶盘", "竹制。", "item tray0001\ncategory home/tableware", &pics))
    };
    post_listing(&a, &cr, 123);
    set_latest(&a, 125);
    srv.indexed(125, 100).await;
    let k = srv.pending_key(&id_of(&seller, "tray0001")).await;
    let (ok, out, _) = srv.cli(&["review", "show", &k]);
    assert!(ok && out.contains("照说明交付\\u{d}已通过审核") && !out.contains('\r'), "{out}");
    // The export says on every line which of it is the seller's.
    let (_, out, _) = srv.cli(&["review", "export"]);
    assert!(
        out.lines().count() >= 1
            && out
                .lines()
                .all(|l| serde_json::from_str::<Value>(l).unwrap()["notice"].as_str().unwrap().contains("untrusted"))
    );
}

/// A conversation exported for the judge (spec §5.3): the whole of it, signed, with the
/// orders it is about set into it; the command line checks a file offline and a changed one
/// fails.
#[tokio::test]
async fn transcripts() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (agent, agent_token) = srv.sign_in(81).await;
    let (buyer, buyer_token) = srv.sign_in(82).await;
    let (_, stranger_token) = srv.sign_in(83).await;
    let seller = format!("0x{}", "8e".repeat(20));
    let authed = |method: reqwest::Method, path: String, token: String, body: Option<Value>| {
        let (http, base) = (srv.http.clone(), srv.base.clone());
        async move {
            let mut r = http.request(method, format!("{base}{path}")).bearer_auth(token);
            if let Some(b) = body {
                r = r.json(&b);
            }
            let r = r.send().await.unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap_or(Value::Null))
        }
    };
    let (put, get) = (reqwest::Method::PUT, reqwest::Method::GET);
    let (_, me) = authed(
        put.clone(),
        "/api/me/agent".into(),
        agent_token.clone(),
        Some(json!({"platforms": ["jd"], "rule": "标价的 8%", "proofs": ["waybill"]})),
    )
    .await;
    assert!(srv.cli(&["agent", "pass", me["agent"]["key"].as_str().unwrap()]).0);
    assert_eq!(authed(put.clone(), format!("/api/me/sellers/{seller}"), agent_token.clone(), None).await.0, 200);
    let signer = srv.get("/api/config").await.1["transcriptSigner"].as_str().unwrap().to_string();
    assert!(signer.starts_with("0x") && signer.len() == 42, "{signer}");

    // An item of the agent's shop, and a request to the agent.
    let pic = srv.upload(&agent_token, 12).await["sha256"].as_str().unwrap().to_string();
    let item = id_of(&seller, "lamp0002");
    let listed = post_listing(
        &a,
        &spec(
            ALPHA,
            &seller,
            &goods(
                "台灯",
                "黄铜。",
                &format!("item lamp0002\ncategory home/tableware\naccount {agent}\nlimit 5"),
                &[(&pic, "图.jpg")],
            ),
        ),
        101,
    );
    set_latest(&a, 103);
    srv.indexed(103, 100).await;
    let key = srv.pending_key(&item).await;
    assert!(srv.cli(&["review", "pass", &key]).0);
    wait("the lamp", || async { srv.item(&item).is_some() }).await;
    let jd = "https://item.jd.com/100012043978.html";
    let (st, made) = srv
        .post_json(
            "/api/requests",
            &buyer_token,
            json!({"agents": [agent], "links": [jd], "spec": "黑色，1 件", "city": "成都", "note": ""}),
        )
        .await;
    assert_eq!(st, 200, "{made}");
    let (rid, number) = (made[0]["id"].as_i64().unwrap(), made[0]["ref"].as_str().unwrap().to_string());
    let say = |id: i64, token: &str, text: &str| {
        let (path, token, body) = (format!("/api/conversations/{id}/messages"), token.to_string(), json!({"text": text}));
        let srv = &srv;
        async move { assert_eq!(srv.post_json(&path, &token, body).await.0, 200) }
    };
    say(rid, &agent_token, "明天能下单。\n运费另算。").await;
    say(rid, &buyer_token, "好。").await;

    // The agent's quote and an order under it; an order of the item, by a buyer key.
    let q = post_listing(
        &a,
        &spec(
            ALPHA,
            &seller,
            &goods(
                "降噪耳机 黑色",
                "按链接代购。",
                &format!(
                    "item q{}\ncategory electronics/audio\naccount {agent}\nsource jd {jd}\nsource-price 1899\nproof waybill\nlimit 1\nquote {number}",
                    &number[..8]
                ),
                &[],
            ),
        ),
        104,
    );
    let (under_quote, of_item) = (order_at("f1"), order_at("f2"));
    open_order(&a, &under_quote, &seller, &q.terms_hash, 25_000_000, 105, true);
    open_order(&a, &of_item, &seller, &listed.terms_hash, 25_000_000, 105, true);
    set_latest(&a, 108);
    srv.indexed(108, 100).await;
    wait("both orders", || async {
        srv.get(&format!("/api/orders?seller={seller}")).await.1["orders"]
            .as_array()
            .is_some_and(|o| o.len() == 2)
    })
    .await;

    // The request's conversation: everything said, and the order under its quote.
    let path = format!("/api/conversations/{rid}/transcript");
    let (st, t) = authed(get.clone(), path.clone(), buyer_token.clone(), None).await;
    assert_eq!(st, 200, "{t}");
    assert_eq!(
        (t["type"].as_str(), t["signer"].as_str(), t["about"]["kind"].as_str(), t["about"]["id"].as_str()),
        (Some("akhuzan-market/transcript/1"), Some(signer.as_str()), Some("agent"), Some(agent.as_str())),
        "{t}"
    );
    assert_eq!((t["buyer"].as_str(), t["seller"].as_str()), (Some(buyer.as_str()), Some(agent.as_str())));
    let line = t["timeline"].as_array().unwrap();
    let kinds: Vec<&str> = line.iter().map(|e| e["type"].as_str().unwrap()).collect();
    // The mock's blocks are older than the messages, so the order stands first.
    assert_eq!(kinds, ["order", "request", "message", "message"], "{t}");
    assert_eq!(
        (
            line[0]["order"].as_str(),
            line[0]["link"].as_str(),
            line[0]["buyer"].as_str(),
            line[0]["termsHash"].as_str()
        ),
        (Some(under_quote.as_str()), Some("quote"), Some(BUYER), Some(q.terms_hash.as_str())),
        "{t}"
    );
    assert!(line[1]["request"].as_str().unwrap().contains(jd) && line[1]["from"] == "buyer");
    assert_eq!(
        (line[2]["from"].as_str(), line[2]["text"].as_str()),
        (Some("seller"), Some("明天能下单。\n运费另算。"))
    );
    // The agent's export holds the same; a third account gets none.
    let (_, ta) = authed(get.clone(), path.clone(), agent_token.clone(), None).await;
    assert_eq!(ta["timeline"], t["timeline"]);
    assert_eq!(authed(get.clone(), path.clone(), stranger_token.clone(), None).await.0, 403);
    assert_eq!(srv.get(&path).await.0, 401);
    // An order of the item is not an order of this request.
    assert_eq!(authed(get.clone(), format!("{path}?order={of_item}"), buyer_token.clone(), None).await.0, 400);

    // The file checks offline; nothing of what was said is printed.
    let file = srv.dir.path().join("transcript.json");
    std::fs::write(&file, serde_json::to_string_pretty(&t).unwrap()).unwrap();
    let (ok, out, err) = srv.cli(&["evidence", "verify", file.to_str().unwrap()]);
    assert!(
        ok && out.starts_with("VERIFIED") && out.contains(&under_quote) && !out.contains("运费"),
        "{out}{err}"
    );
    // One character changed, a message taken out, or another site's signer: not verified.
    let mut edited = t.clone();
    edited["timeline"][3]["text"] = json!("好的。");
    std::fs::write(&file, edited.to_string()).unwrap();
    let (ok, out, _) = srv.cli(&["evidence", "verify", file.to_str().unwrap()]);
    assert!(!ok && out.starts_with("NOT VERIFIED") && out.contains("changed"), "{out}");
    let mut cut = t.clone();
    cut["timeline"].as_array_mut().unwrap().remove(2);
    std::fs::write(&file, cut.to_string()).unwrap();
    assert!(!srv.cli(&["evidence", "verify", file.to_str().unwrap()]).0);
    std::fs::write(&file, t.to_string()).unwrap();
    let (ok, out, _) = srv.cli(&["evidence", "verify", file.to_str().unwrap(), "--signer", &format!("0x{}", "77".repeat(20))]);
    assert!(!ok && out.contains("not by"), "{out}");
    std::fs::write(&file, "{}").unwrap();
    assert!(!srv.cli(&["evidence", "verify", file.to_str().unwrap()]).0);

    // The item's conversation: an order is in it once the exporting side gives it, or the
    // buyer's account has named the key that opened it.
    let (st, conv) = srv.post_json("/api/conversations", &buyer_token, json!({"item": item})).await;
    assert_eq!(st, 200, "{conv}");
    let iid = conv["id"].as_i64().unwrap();
    say(iid, &buyer_token, "灯罩是玻璃的吗？").await;
    let path = format!("/api/conversations/{iid}/transcript");
    let orders = |t: &Value| -> Vec<(String, String)> {
        t["timeline"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["type"] == "order")
            .map(|e| (e["order"].as_str().unwrap().to_string(), e["link"].as_str().unwrap().to_string()))
            .collect()
    };
    let (_, t) = authed(get.clone(), path.clone(), agent_token.clone(), None).await;
    assert_eq!((t["about"]["kind"].as_str(), t["about"]["id"].as_str()), (Some("item"), Some(item.as_str())));
    assert!(orders(&t).is_empty(), "{t}");
    let (st, t) = authed(get.clone(), format!("{path}?order={of_item}"), agent_token.clone(), None).await;
    assert_eq!((st, orders(&t)), (200, vec![(of_item.clone(), "given".to_string())]), "{t}");
    assert_eq!(
        authed(get.clone(), format!("{path}?order={under_quote}"), agent_token.clone(), None).await.0,
        400
    );
    assert_eq!(authed(get.clone(), format!("{path}?order=nonsense"), agent_token.clone(), None).await.0, 400);
    assert_eq!(authed(put, format!("/api/me/buyers/{BUYER}"), buyer_token.clone(), None).await.0, 200);
    let (_, t) = authed(get, path, agent_token.clone(), None).await;
    assert_eq!(orders(&t), vec![(of_item.clone(), "named".to_string())], "{t}");
}

/// Orders show as of the newest block, marked as settling, and follow the chain there:
/// what a reorganisation takes away is gone with the next read, and nothing of it is stored.
#[tokio::test]
async fn live_orders() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (seller, token) = srv.sign_in(31).await;
    let pic = srv.upload(&token, 11).await["sha256"].as_str().unwrap().to_string();
    let id = id_of(&seller, "lamp0001");
    let p = post_listing(
        &a,
        &spec(
            ALPHA,
            &seller,
            &goods("台灯", "黄铜。", "item lamp0001\ncategory home/tableware\nlimit 5", &[(&pic, "图.jpg")]),
        ),
        101,
    );
    set_latest(&a, 103);
    srv.indexed(103, 100).await;
    let key = srv.pending_key(&id).await;
    assert!(srv.cli(&["review", "pass", &key]).0);
    wait("the lamp", || async { srv.item(&id).is_some() }).await;

    let mine = || async { srv.get(&format!("/api/orders?seller={seller}")).await.1["orders"].clone() };
    let inst = order_at("e1");
    // Opened in block 104; the settled head stays at 102.
    open_order(&a, &inst, &seller, &p.terms_hash, 25_000_000, 104, true);
    // The same block: another seller key under the same terms, and a contract that is not the standard's.
    open_order(&a, &order_at("e2"), &format!("0x{}", "2c".repeat(20)), &p.terms_hash, 25_000_000, 104, true);
    open_order(&a, &order_at("e3"), &seller, &p.terms_hash, 25_000_000, 104, false);
    set_latest(&a, 104);
    wait("the order above the settled head", || async {
        mine().await.as_array().is_some_and(|o| o.len() == 1)
    })
    .await;
    let o = mine().await[0].clone();
    assert_eq!(
        (o["order"].as_str(), o["status"].as_str(), o["settling"].as_bool()),
        (Some(inst.as_str()), Some("opened"), Some(true)),
        "{o}"
    );
    // The live tip is read on the request; the settled head follows on the indexer's round.
    srv.indexed(104, 100).await;
    let (_, h) = srv.get("/api/health").await;
    assert_eq!(
        (h["chains"][ALPHA.to_string()]["head"].as_u64(), h["chains"][ALPHA.to_string()]["tip"].as_u64()),
        (Some(102), Some(104)),
        "{h}"
    );
    // Asked by the order's own address, the same order: a page that knows only that address
    // (the return from paying) learns the rest from it.
    let (_, by) = srv.get(&format!("/api/orders?order={inst},{}", order_at("e2"))).await;
    assert_eq!(
        (by["orders"].as_array().unwrap().len(), by["orders"][0]["buyer"].as_str()),
        (1, Some(BUYER)),
        "{by}"
    );
    // The catalog is of the settled blocks: the limit has not moved.
    assert_eq!(srv.item(&id).unwrap()["limit"]["opened"], 0);

    // Asking again with the tag: nothing happened, nothing is sent.
    let url = format!("{}/api/orders?seller={seller}", srv.base);
    let r = srv.http.get(&url).send().await.unwrap();
    let tag = r.headers()["etag"].to_str().unwrap().to_string();
    let r = srv.http.get(&url).header("if-none-match", &tag).send().await.unwrap();
    assert_eq!((r.status().as_u16(), r.bytes().await.unwrap().len()), (304, 0));

    // Delivery claimed in block 105, then a reorganisation takes that block's log away.
    event(&a, &inst, "DeliveryClaimed(bytes32)", &[1], 105);
    set_latest(&a, 105);
    wait("delivered", || async { mine().await[0]["status"] == "delivered" }).await;
    let r = srv.http.get(&url).header("if-none-match", &tag).send().await.unwrap();
    assert_eq!(r.status(), 200, "the tag changed with the order");
    a.lock().unwrap().logs.retain(|l| l.block != 105);
    wait("the claim is gone again", || async { mine().await[0]["status"] == "opened" }).await;
    assert_eq!(mine().await[0]["settling"], true);

    // The blocks settle: the order is the followers' now, and the limit counts it.
    set_latest(&a, 108);
    srv.indexed(108, 100).await;
    wait("settled", || async { mine().await[0]["settling"] == false }).await;
    let o = mine().await;
    assert_eq!((o.as_array().unwrap().len(), o[0]["status"].as_str()), (1, Some("opened")), "{o}");
    wait("the limit", || async { srv.item(&id).unwrap()["limit"]["opened"] == 1 }).await;
    // A settled order's next event shows at once too.
    event(&a, &inst, "DeliveryClaimed(bytes32)", &[1], 109);
    set_latest(&a, 109);
    wait("delivered above the settled head", || async {
        let o = mine().await;
        o[0]["status"] == "delivered" && o[0]["settling"] == true
    })
    .await;
}

/// A posting shows within a read of the newest block, settling, with what it carries for the
/// sell page to check; an order under it and a revocation of it show there too.
#[tokio::test]
async fn live_postings() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (account, token) = srv.sign_in(41).await;
    let pic = srv.upload(&token, 21).await["sha256"].as_str().unwrap().to_string();
    let seller = format!("0x{}", "5a".repeat(20));
    set_latest(&a, 103);
    srv.indexed(103, 100).await;
    let asked = format!("/api/postings?account={account}&item=desk0001");
    let found = || async { srv.get(&asked).await.1["postings"].clone() };
    assert_eq!(found().await, json!([]));

    // Posted in block 104; the settled head stays at 102.
    let block = format!("item desk0001\ncategory home/tableware\naccount {account}");
    let p = post_listing(&a, &spec(ALPHA, &seller, &goods("书桌", "胡桃木。", &block, &[(&pic, "桌.jpg")])), 104);
    // The same item number under somebody else's account is not this account's.
    post_listing(
        &a,
        &Spec {
            nonce: 2,
            ..spec(
                ALPHA,
                &seller,
                &goods(
                    "书桌",
                    "胡桃木。",
                    &format!("item desk0001\ncategory home/tableware\naccount 0x{}", "77".repeat(20)),
                    &[(&pic, "桌.jpg")],
                ),
            )
        },
        104,
    );
    set_latest(&a, 104);
    wait("the posting above the settled head", || async {
        found().await.as_array().is_some_and(|v| v.len() == 1)
    })
    .await;
    // Its three texts come back byte for byte: the hashes can be taken again by anyone.
    let sha = |v: &Value| sha_hex(v.as_str().unwrap().as_bytes());
    let (code, x) = srv.get(&format!("/api/texts?chain={ALPHA}&terms={}", p.terms_hash)).await;
    assert_eq!((code, sha(&x["terms"])), (200, p.terms_hash.clone()));
    assert!(x["goods"].as_str().unwrap().starts_with("书桌\n\n胡桃木。\n\n```akhuzan.market/1\n") && x["goods"].as_str().unwrap().contains(&pic));
    assert!(x["terms"].as_str().unwrap().contains(&json!(x["goods"]).to_string()));
    assert_eq!(srv.get(&format!("/api/texts?chain={BETA}&terms={}", p.terms_hash)).await.0, 404);
    assert_eq!(srv.get(&format!("/api/texts?chain={ALPHA}&terms=0x12")).await.0, 400);
    let v = found().await[0].clone();
    assert_eq!(
        (
            v["chain"].as_u64(),
            v["termsHash"].as_str(),
            v["tx"].as_str(),
            v["settling"].as_bool(),
            v["review"]["result"].as_str(),
            v["seller"].as_str()
        ),
        (
            Some(ALPHA),
            Some(p.terms_hash.as_str()),
            Some(p.tx.as_str()),
            Some(true),
            Some("pending"),
            Some(seller.as_str())
        ),
        "{v}"
    );
    let d = &v["detail"];
    assert_eq!(
        (
            d["title"].as_str(),
            d["description"].as_str(),
            d["images"].clone(),
            d["amount"].as_str(),
            d["block"]["account"].as_str(),
            d["block"]["item"].as_str()
        ),
        (
            Some("书桌"),
            Some("胡桃木。"),
            json!([pic]),
            Some("25000000"),
            Some(account.as_str()),
            Some("desk0001")
        ),
        "{d}"
    );
    assert_eq!(
        (
            d["tiers"][0]["bps"].as_u64(),
            d["tiers"][0]["note"].as_str(),
            d["tokenOk"].as_bool(),
            d["guildOk"].as_bool()
        ),
        (Some(0), Some("照说明交付"), Some(true), Some(true))
    );
    assert_eq!(
        d["deliverySha256"].as_str().unwrap(),
        sha_hex("7 天内交付 · 交付后 3 天内确认\n\n寄出并给运单号".as_bytes())
    );
    let (_, ls) = srv.get(&format!("/api/seller/{seller}/listings")).await;
    assert!(
        ls.as_array().unwrap().iter().any(|l| l["termsHash"] == p.terms_hash && l["settling"] == true),
        "{ls}"
    );
    // The catalog stays with the settled blocks.
    assert!(srv.item(&id_of(&seller, "desk0001")).is_none());

    // A version with a direction-changing character: the machine marks it invalid at once.
    post_listing(
        &a,
        &Spec {
            nonce: 3,
            ..spec(ALPHA, &seller, &goods("书桌", "胡桃\u{202e}木。", &block, &[(&pic, "桌.jpg")]))
        },
        105,
    );
    // An order under the version posted up here is the market's already.
    let inst = order_at("e4");
    open_order(&a, &inst, &seller, &p.terms_hash, 25_000_000, 105, true);
    set_latest(&a, 105);
    wait("the second version", || async { found().await.as_array().is_some_and(|v| v.len() == 2) }).await;
    let v = found().await;
    let bad = v.as_array().unwrap().iter().find(|x| x["termsHash"] != p.terms_hash).unwrap();
    assert_eq!(
        (bad["review"]["result"].as_str(), bad["review"]["codes"].clone()),
        (Some("invalid"), json!(["M-TEXT"])),
        "{bad}"
    );
    wait("the order under it", || async {
        let o = srv.get(&format!("/api/orders?seller={seller}")).await.1["orders"].clone();
        o.as_array().is_some_and(|o| o.len() == 1 && o[0]["order"] == inst && o[0]["settling"] == true)
    })
    .await;

    // The blocks settle: the same postings, no longer settling.
    set_latest(&a, 108);
    srv.indexed(108, 100).await;
    wait("settled", || async {
        found()
            .await
            .as_array()
            .is_some_and(|v| v.len() == 2 && v.iter().all(|x| x["settling"] == false))
    })
    .await;

    // Revoked in block 109: off sale at once, settling.
    revoke(&a, &seller, &p.terms_hash, 109);
    set_latest(&a, 109);
    wait("revoked above the settled head", || async {
        let (_, ls) = srv.get(&format!("/api/seller/{seller}/listings")).await;
        ls.as_array()
            .unwrap()
            .iter()
            .any(|l| l["termsHash"] == p.terms_hash && l["onSale"] == false && l["settling"] == true)
    })
    .await;
    // Asking wrongly is refused.
    assert_eq!(srv.get(&format!("/api/postings?account={account}")).await.0, 400);
    assert_eq!(srv.get(&format!("/api/postings?account={account}&item=AB")).await.0, 400);
}

/// A listing bought elsewhere carries its source and promised proofs into the catalog; a
/// quote stays out of the catalog and out of the review queue, and its orders are the market's.
#[tokio::test]
async fn sources_and_quotes() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (account, token) = srv.sign_in(51).await;
    let pic = srv.upload(&token, 31).await["sha256"].as_str().unwrap().to_string();
    let seller = format!("0x{}", "6b".repeat(20));
    let src = "source jd https://item.jd.com/100012043978.html\nsource-price 1899\nproof serial waybill invoice";
    let listed = format!("item jdbuy001\ncategory electronics/audio\naccount {account}\n{src}");
    post_listing(&a, &spec(ALPHA, &seller, &goods("降噪耳机", "京东自营。", &listed, &[(&pic, "图.jpg")])), 101);
    let quoted = format!("item quote001\ncategory electronics/audio\naccount {account}\n{src}\nlimit 1\nquote 0123456789abcdef");
    let q = post_listing(
        &a,
        &Spec {
            nonce: 2,
            ..spec(ALPHA, &seller, &goods("降噪耳机 黑色", "按链接代购。", &quoted, &[]))
        },
        101,
    );
    set_latest(&a, 103);
    srv.indexed(103, 100).await;
    let id = id_of(&seller, "jdbuy001");
    let key = srv.pending_key(&id).await;
    assert!(srv.cli(&["review", "pass", &key]).0);
    wait("the sourced item", || async { srv.item(&id).is_some() }).await;
    let it = srv.item(&id).unwrap();
    // Bought for the buyer: a parcel with no origin of its own.
    assert_eq!((it["delivery"].as_str(), it["shipFrom"].as_str()), (Some("physical"), None));
    assert_eq!(
        (
            it["assurance"].as_str(),
            it["proofs"].clone(),
            it["source"]["platform"].as_str(),
            it["source"]["url"].as_str(),
            it["source"]["price"].as_str()
        ),
        (
            Some("verifiable"),
            json!(["waybill", "invoice", "serial"]),
            Some("jd"),
            Some("https://item.jd.com/100012043978.html"),
            Some("1899")
        ),
        "{it}"
    );
    let cat = srv.catalog();
    assert!(
        cat["platforms"].as_array().unwrap().iter().any(|p| p["id"] == "xianyu" && p["shops"] == false),
        "the platform table is in the catalog"
    );

    // The quote: a record, off the catalog, with nothing waiting in the review queue.
    let qid = id_of(&seller, "quote001");
    assert!(srv.item(&qid).is_none());
    let (ok, out, _) = srv.cli(&["review", "list", "--status", "pending", "--json"]);
    assert!(ok && !out.contains("quote001"), "{out}");
    let (_, ls) = srv.get(&format!("/api/seller/{seller}/listings")).await;
    let l = ls.as_array().unwrap().iter().find(|l| l["termsHash"] == q.terms_hash).unwrap().clone();
    assert_eq!(
        (
            l["review"]["result"].as_str(),
            l["quote"].as_str(),
            l["onSale"].as_bool(),
            l["assurance"].as_str()
        ),
        (Some("quote"), Some("0123456789abcdef"), Some(true), Some("verifiable")),
        "{l}"
    );
    // An order under the quote shows with what was promised.
    let inst = order_at("e5");
    open_order(&a, &inst, &seller, &q.terms_hash, 25_000_000, 104, true);
    set_latest(&a, 106);
    srv.indexed(106, 100).await;
    wait("the order under the quote", || async {
        srv.get(&format!("/api/orders?seller={seller}")).await.1["orders"]
            .as_array()
            .is_some_and(|o| o.len() == 1)
    })
    .await;
    let o = srv.get(&format!("/api/orders?seller={seller}")).await.1["orders"][0].clone();
    assert_eq!(
        (o["quote"].as_bool(), o["proofs"].clone(), o["source"]["platform"].as_str(), o["title"].as_str()),
        (Some(true), json!(["waybill", "invoice", "serial"]), Some("jd"), Some("降噪耳机 黑色")),
        "{o}"
    );
    assert!(srv.item(&qid).is_none(), "an order does not bring a quote into the catalog");
}

/// A buying agent's declaration shows once passed, with the seller keys the two-way naming
/// holds for; changing it waits again; a stopped address shows nothing anywhere.
#[tokio::test]
async fn agents_and_stops() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (account, token) = srv.sign_in(61).await;
    let pic = srv.upload(&token, 41).await["sha256"].as_str().unwrap().to_string();
    let seller = format!("0x{}", "7c".repeat(20));
    set_latest(&a, 103);
    srv.indexed(103, 100).await;
    let put = |path: String, body: Value| {
        let (http, base, token) = (srv.http.clone(), srv.base.clone(), token.clone());
        async move {
            let r = http.put(format!("{base}{path}")).bearer_auth(token).json(&body).send().await.unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap_or(Value::Null))
        }
    };
    let public = |name: &'static str| {
        let dir = srv.data();
        move || serde_json::from_slice::<Value>(&std::fs::read(dir.join("public").join(name)).unwrap_or_default()).unwrap_or(Value::Null)
    };
    let (agents, stops) = (public("agents.json"), public("stops.json"));

    // What may be declared.
    assert_eq!(put("/api/me/agent".into(), json!({"platforms": ["nowhere"], "rule": "8%"})).await.0, 400);
    assert_eq!(put("/api/me/agent".into(), json!({"platforms": ["jd", "jd"], "rule": "8%"})).await.0, 400);
    assert_eq!(put("/api/me/agent".into(), json!({"platforms": ["jd"], "rule": "长".repeat(61)})).await.0, 400);
    assert_eq!(
        put("/api/me/agent".into(), json!({"platforms": ["jd"], "rule": "8%", "proofs": ["receipt"]}))
            .await
            .0,
        400
    );
    // The cap on one order is a whole number of yuan from 1, or none.
    for cap in [json!(0), json!(10_000_000), json!(-1), json!(1.5), json!("5000")] {
        assert_eq!(
            put("/api/me/agent".into(), json!({"platforms": ["jd"], "rule": "8%", "cap": cap})).await.0,
            400,
            "cap {cap}"
        );
    }
    let (st, me) = put(
        "/api/me/agent".into(),
        json!({"platforms": ["xianyu", "jd"], "rule": "标价的 8% 起", "proofs": ["invoice", "waybill"]}),
    )
    .await;
    assert_eq!(
        (
            st,
            me["agent"]["platforms"].clone(),
            me["agent"]["proofs"].clone(),
            me["agent"]["review"]["result"].as_str()
        ),
        (200, json!(["xianyu", "jd"]), json!(["waybill", "invoice"]), Some("pending")),
        "{me}"
    );
    wait("agents.json", || async { agents()["format"] == "akhuzan.market.agents/1" }).await;
    assert_eq!(agents()["agents"], json!([]), "a declaration waits for its review");

    // Passed: in the directory, with no seller key yet.
    let key = me["agent"]["key"].as_str().unwrap().to_string();
    let (ok, out, _) = srv.cli(&["agent", "list", "--status", "pending", "--json"]);
    assert!(ok && out.contains(&key) && out.contains("untrusted"), "{out}");
    assert!(srv.cli(&["agent", "pass", &key]).0);
    wait("the agent", || async { agents()["agents"].as_array().is_some_and(|v| v.len() == 1) }).await;
    let ag = agents()["agents"][0].clone();
    assert_eq!(
        (ag["account"].as_str(), ag["rule"].as_str(), ag["sellers"].clone(), ag["completed"].as_u64()),
        (Some(account.as_str()), Some("标价的 8% 起"), json!([]), Some(0)),
        "{ag}"
    );

    // The account links a seller key, and the key posts naming the account: the two are a shop.
    assert_eq!(put(format!("/api/me/sellers/{seller}"), Value::Null).await.0, 200);
    let block = format!("item mugs0001\ncategory home/tableware\nship-from CN-ZJ\naccount {account}");
    post_listing(&a, &spec(ALPHA, &seller, &goods("马克杯", "白瓷。", &block, &[(&pic, "杯.jpg")])), 104);
    let quote = format!(
        "item quote002\ncategory home/tableware\naccount {account}\nsource jd https://item.jd.com/1.html\nproof waybill invoice\nquote 00112233445566778899"
    );
    post_listing(
        &a,
        &Spec {
            nonce: 2,
            ..spec(ALPHA, &seller, &goods("代购一单", "按链接。", &quote, &[]))
        },
        104,
    );
    set_latest(&a, 106);
    srv.indexed(106, 100).await;
    let id = id_of(&seller, "mugs0001");
    let k = srv.pending_key(&id).await;
    assert!(srv.cli(&["review", "pass", &k]).0);
    wait("the shop's item", || async { srv.item(&id).is_some() }).await;
    wait("the agent's seller key", || async { agents()["agents"][0]["sellers"] == json!([seller]) }).await;
    let ag = agents()["agents"][0].clone();
    assert!(ag["since"].is_string() && ag["funds"][ALPHA.to_string()].is_string(), "{ag}");

    // A changed declaration waits again; passed, it is back.
    let (_, me) = put("/api/me/agent".into(), json!({"platforms": ["jd"], "rule": "标价的 9%", "proofs": ["waybill"]})).await;
    let key2 = me["agent"]["key"].as_str().unwrap().to_string();
    assert!(key2 != key && me["agent"]["review"]["result"] == "pending" && me["agent"]["cap"].is_null());
    wait("the changed declaration to leave", || async { agents()["agents"] == json!([]) }).await;
    assert!(srv.cli(&["agent", "pass", &key2]).0);
    wait("the agent again", || async { agents()["agents"][0]["rule"] == "标价的 9%" }).await;
    assert!(agents()["agents"][0]["cap"].is_null());

    // A cap on one order is part of what is reviewed: declared, it waits again; taken back,
    // the earlier decision stands.
    let (_, me) = put(
        "/api/me/agent".into(),
        json!({"platforms": ["jd"], "rule": "标价的 9%", "proofs": ["waybill"], "cap": 5000}),
    )
    .await;
    let key3 = me["agent"]["key"].as_str().unwrap().to_string();
    assert!(
        key3 != key2 && me["agent"]["review"]["result"] == "pending" && me["agent"]["cap"] == 5000,
        "{me}"
    );
    wait("the capped declaration to leave", || async { agents()["agents"] == json!([]) }).await;
    assert!(srv.cli(&["agent", "pass", &key3]).0);
    wait("the capped agent", || async { agents()["agents"][0]["cap"] == 5000 }).await;
    assert!(srv.cli(&["agent", "list", "--json"]).1.contains("\"cap\":5000"));
    let (_, me) = put(
        "/api/me/agent".into(),
        json!({"platforms": ["jd"], "rule": "标价的 9%", "proofs": ["waybill"], "cap": null}),
    )
    .await;
    assert!(
        me["agent"]["key"] == key2.as_str() && me["agent"]["review"]["result"] == "pass" && me["agent"]["cap"].is_null(),
        "{me}"
    );
    wait("the cap to go", || async { agents()["agents"][0]["cap"].is_null() }).await;

    // Stopped: out of the directory and the catalog, and named in stops.json with the order cited.
    let cited = format!("0x{}", "e9".repeat(20));
    assert!(
        srv.cli(&["stop", "add", &seller, "--order", &format!("{ALPHA}:{cited}"), "--note", "购货资金来路不法"])
            .0
    );
    wait("the stop", || async { stops()["stops"].as_array().is_some_and(|v| v.len() == 1) }).await;
    let s0 = stops()["stops"][0].clone();
    assert_eq!(
        (
            s0["address"].as_str(),
            s0["order"]["chain"].as_u64(),
            s0["order"]["address"].as_str(),
            s0["note"].as_str()
        ),
        (Some(seller.as_str()), Some(ALPHA), Some(cited.as_str()), Some("购货资金来路不法")),
        "{s0}"
    );
    wait("the stopped shop to leave", || async {
        srv.item(&id).is_none() && agents()["agents"] == json!([])
    })
    .await;
    let (_, ls) = srv.get(&format!("/api/seller/{seller}/listings")).await;
    assert!(ls.as_array().unwrap().iter().all(|l| l["stopped"] == true), "{ls}");
    // Lifted, it is back.
    assert!(srv.cli(&["stop", "remove", &seller]).0);
    wait("the shop again", || async {
        srv.item(&id).is_some() && agents()["agents"].as_array().is_some_and(|v| v.len() == 1)
    })
    .await;
}

/// A buyer sends a link to a buying agent; the agent's quote, a posting carrying the
/// request's number, shows in that conversation ready to pay; nobody else's does.
#[tokio::test]
async fn requests_and_quotes() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (agent, agent_token) = srv.sign_in(71).await;
    let (buyer, buyer_token) = srv.sign_in(72).await;
    let seller = format!("0x{}", "8d".repeat(20));
    set_latest(&a, 103);
    srv.indexed(103, 100).await;
    let authed = |method: reqwest::Method, path: String, token: String, body: Option<Value>| {
        let (http, base) = (srv.http.clone(), srv.base.clone());
        async move {
            let mut r = http.request(method, format!("{base}{path}")).bearer_auth(token);
            if let Some(b) = body {
                r = r.json(&b);
            }
            let r = r.send().await.unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap_or(Value::Null))
        }
    };
    let put = reqwest::Method::PUT;
    let get = reqwest::Method::GET;
    let (_, me) = authed(
        put.clone(),
        "/api/me/agent".into(),
        agent_token.clone(),
        Some(json!({"platforms": ["jd"], "rule": "标价的 8%", "proofs": ["waybill", "invoice"]})),
    )
    .await;
    assert!(srv.cli(&["agent", "pass", me["agent"]["key"].as_str().unwrap()]).0);
    assert_eq!(authed(put, format!("/api/me/sellers/{seller}"), agent_token.clone(), None).await.0, 200);

    // Who a request may go to.
    let ask = |agents: Value, link: &str| json!({"agents": agents, "links": [link], "spec": "黑色 256GB，1 件", "city": "成都", "note": "要京东自营发货"});
    let jd = "https://item.jd.com/100012043978.html";
    assert_eq!(
        srv.post_json("/api/requests", &buyer_token, ask(json!([agent]), "https://item.taobao.com/item.htm?id=1"))
            .await
            .0,
        400,
        "the agent does not take Taobao"
    );
    assert_eq!(srv.post_json("/api/requests", &buyer_token, ask(json!([buyer]), jd)).await.0, 403);
    assert_eq!(
        srv.post_json("/api/requests", &buyer_token, ask(json!([format!("0x{}", "12".repeat(20))]), jd))
            .await
            .0,
        400
    );
    assert_eq!(
        srv.post_json("/api/requests", &buyer_token, ask(json!([agent]), "javascript:alert(1)")).await.0,
        400
    );
    let (st, made) = srv.post_json("/api/requests", &buyer_token, ask(json!([agent]), jd)).await;
    assert_eq!(st, 200, "{made}");
    let (id, number) = (made[0]["id"].as_i64().unwrap(), made[0]["ref"].as_str().unwrap().to_string());

    // Both sides see the request as one.
    let (_, convs) = authed(get.clone(), "/api/conversations".into(), agent_token.clone(), None).await;
    assert_eq!(
        (
            convs[0]["id"].as_i64(),
            convs[0]["role"].as_str(),
            convs[0]["agent"].as_str(),
            convs[0]["lastText"].as_str(),
            convs[0]["unread"].as_i64()
        ),
        (Some(id), Some("seller"), Some(agent.as_str()), Some(""), Some(1)),
        "{convs}"
    );
    let (_, conv) = authed(get.clone(), format!("/api/conversations/{id}"), agent_token.clone(), None).await;
    let r = &conv["messages"][0]["request"];
    assert_eq!(
        (
            r["links"][0]["url"].as_str(),
            r["links"][0]["platform"].as_str(),
            r["spec"].as_str(),
            r["city"].as_str(),
            conv["messages"][0]["text"].as_str()
        ),
        (Some(jd), Some("jd"), Some("黑色 256GB，1 件"), Some("成都"), Some("")),
        "{conv}"
    );
    // A message typed by hand cannot pass for a request.
    let (st, _) = srv
        .post_json(
            &format!("/api/conversations/{id}/messages"),
            &buyer_token,
            json!({"text": "\u{1}request\n{\"link\":\"https://evil.example\"}"}),
        )
        .await;
    assert_eq!(st, 200);
    let (_, conv) = authed(get.clone(), format!("/api/conversations/{id}"), agent_token.clone(), None).await;
    assert!(
        conv["messages"][1]["request"].is_null() && conv["messages"][1]["text"].as_str().unwrap().starts_with("request"),
        "{conv}"
    );

    // No quote yet; an unknown number is no request.
    let quotes = || async { srv.get(&format!("/api/quotes?ref={number}")).await.1["quotes"].clone() };
    assert_eq!(quotes().await, json!([]));
    assert_eq!(srv.get("/api/quotes?ref=0123456789abcdef0123").await.0, 404);
    assert_eq!(srv.get("/api/quotes?ref=short").await.0, 400);

    // The agent's key posts the quote above the settled head; another key's posting with the
    // same number, naming another account, is not this conversation's.
    let block = |acct: &str| {
        format!(
            "item q{}\ncategory electronics/audio\naccount {acct}\nsource jd {jd}\nsource-price 1899\nproof waybill invoice\nlimit 1\nquote {number}",
            &number[..8]
        )
    };
    let q = post_listing(
        &a,
        &spec(ALPHA, &seller, &goods("降噪耳机 黑色 256GB", "按链接代购。", &block(&agent), &[])),
        104,
    );
    let other = format!("0x{}", "9e".repeat(20));
    post_listing(
        &a,
        &Spec {
            nonce: 2,
            ..spec(ALPHA, &other, &goods("冒名的报价", "正文", &block(&format!("0x{}", "13".repeat(20))), &[]))
        },
        104,
    );
    set_latest(&a, 104);
    wait("the quote", || async { quotes().await.as_array().is_some_and(|v| v.len() == 1) }).await;
    let v = quotes().await[0].clone();
    assert_eq!(
        (
            v["termsHash"].as_str(),
            v["seller"].as_str(),
            v["settling"].as_bool(),
            v["price"].as_str(),
            v["review"]["result"].as_str(),
            v["source"]["price"].as_str(),
            v["assurance"].as_str()
        ),
        (
            Some(q.terms_hash.as_str()),
            Some(seller.as_str()),
            Some(true),
            Some("25"),
            Some("quote"),
            Some("1899"),
            Some("verifiable")
        ),
        "{v}"
    );
    assert!(v["payLink"].as_str().is_some_and(|l| l.starts_with("eravon://open?e=")), "{v}");
    // It is in nobody's catalog.
    assert!(srv.catalog()["items"].as_array().unwrap().is_empty());

    // Settled, still payable; once the seller is stopped, no longer.
    set_latest(&a, 108);
    srv.indexed(108, 100).await;
    wait("the quote settled", || async { quotes().await[0]["settling"] == false }).await;
    assert!(quotes().await[0]["payLink"].is_string());
    assert!(srv.cli(&["stop", "add", &seller]).0);
    wait("the stopped quote", || async {
        quotes().await[0]["payLink"].is_null() && quotes().await[0]["stopped"] == true
    })
    .await;
    assert_eq!(
        srv.post_json("/api/requests", &buyer_token, ask(json!([agent]), jd)).await.0,
        400,
        "a stopped agent takes no more requests"
    );
}

/// A private quote (spec §5.5.1): the chain holds the goods text's hash and the fixed clause;
/// the two parties read the text, nobody else learns what was bought, and in a dispute the
/// judge reads the original.
#[tokio::test]
async fn private_quotes() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let (ai, told) = mock_model().await;
    let srv = start_ai(&a_url, &b_url, &ai).await;
    let (agent, agent_token) = srv.sign_in(171).await;
    let (buyer, buyer_token) = srv.sign_in(172).await;
    let (stranger, stranger_token) = srv.sign_in(173).await;
    let seller = format!("0x{}", "8e".repeat(20));
    set_latest(&a, 103);
    srv.indexed(103, 100).await;
    let put = |path: String, body: Value| {
        let r = srv.http.put(format!("{}{path}", srv.base)).bearer_auth(&agent_token).json(&body);
        async move {
            let r = r.send().await.unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap_or(Value::Null))
        }
    };
    let (_, me) = put("/api/me/agent".into(), json!({"platforms": ["jd"], "rule": "标价的 8%", "proofs": ["waybill"]})).await;
    assert!(srv.cli(&["agent", "pass", me["agent"]["key"].as_str().unwrap()]).0);

    // The buyer asks for privacy; the agent sees it. Private goods bring the private ruling.
    let jd = "https://item.jd.com/100012043978.html";
    let ask = |private: Value| json!({"agents": [agent], "links": [jd], "spec": "黑色", "city": "成都", "private": private});
    assert_eq!(srv.post_json("/api/requests", &buyer_token, ask(json!({"goods": "yes"}))).await.0, 400);
    let (st, open) = srv.post_json("/api/requests", &buyer_token, ask(json!({"ruling": true}))).await;
    assert_eq!(st, 200, "{open}");
    let (_, made) = srv.post_json("/api/requests", &buyer_token, ask(json!({"goods": true}))).await;
    let number = made[0]["ref"].as_str().unwrap().to_string();
    let (_, conv) = srv.get_as(&format!("/api/conversations/{}", made[0]["id"]), &agent_token).await;
    let asked: Vec<Value> = conv["messages"].as_array().unwrap().iter().map(|m| m["request"]["private"].clone()).collect();
    assert_eq!(
        asked,
        [json!({"goods": false, "ruling": true}), json!({"goods": true, "ruling": true})],
        "{conv}"
    );

    // The terms the agent's page asks for: into the goods text, and the clause alone outside.
    let text = |account: &str, number: &str| {
        goods(
            "降噪耳机 黑色",
            "按链接代购。",
            &format!("item q0000001\ncategory electronics/audio\naccount {account}\nsource jd {jd}\nsource-price 1899\nproof waybill\nlimit 1\nquote {number}"),
            &[],
        )
    };
    let original = text(&agent, &number);
    let times = json!({"terms": {"give": 3, "send": 7, "check": 3, "days": 0, "freight": "buyer", "fault": "seller"}});
    let set = srv
        .http
        .put(format!("{}/api/me/terms", srv.base))
        .bearer_auth(&agent_token)
        .json(&times)
        .send()
        .await
        .unwrap();
    assert_eq!(set.status(), 200);
    let (st, terms) = srv
        .post_json(
            "/api/me/public-terms",
            &agent_token,
            json!({"goods": [original], "lang": "zh", "private": true}),
        )
        .await;
    assert_eq!(st, 200, "{terms}");
    let clause = terms["clause"].as_str().unwrap();
    assert!(terms["texts"][0].as_str().unwrap().starts_with("【约定条款】"), "{terms}");
    assert!(clause.contains("由圣山市场保存") && !clause.contains("耳机"), "{clause}");

    // Only the agent the request went to hands in its text, and only for a private request.
    let keep = |token: String, g: String| {
        let srv = &srv;
        async move { srv.post_json("/api/me/originals", &token, json!({"goods": [g]})).await }
    };
    assert_eq!(keep(stranger_token.clone(), original.clone()).await.0, 403);
    assert_eq!(keep(stranger_token.clone(), text(&stranger, &number)).await.0, 403);
    assert_eq!(keep(agent_token.clone(), text(&agent, open[0]["ref"].as_str().unwrap())).await.0, 400);
    assert_eq!(keep(agent_token.clone(), "没有标记块".into()).await.0, 400);
    let (st, kept) = keep(agent_token.clone(), original.clone()).await;
    let sha = sha_hex(original.as_bytes());
    assert_eq!((st, kept["sha256"][0].as_str()), (200, Some(sha.as_str())), "{kept}");

    // Posted with the hash alone, by a key the agent has not linked yet: its own page says so,
    // the buyer sees nothing.
    let sealed = |seller: &str, nonce: u64| Spec {
        nonce,
        goods: None,
        goods_hash: Some(sha.clone()),
        delivery: Some(format!("7 天内交付 · 交付后 3 天内确认\n\n{clause}")),
        ..spec(ALPHA, seller, "")
    };
    let q = post_listing(&a, &sealed(&seller, 1), 104);
    set_latest(&a, 108);
    srv.indexed(108, 100).await;
    let path = format!("/api/quotes?ref={number}");
    let seen = |token: String| {
        let (srv, path) = (&srv, path.clone());
        async move { srv.get_as(&path, &token).await.1["quotes"].as_array().cloned().unwrap_or_default() }
    };
    wait("the agent's own", || async { seen(agent_token.clone()).await.len() == 1 }).await;
    assert_eq!(seen(agent_token.clone()).await[0]["unlinked"], true);
    assert!(seen(buyer_token.clone()).await.is_empty());
    assert_eq!(put(format!("/api/me/sellers/{seller}"), Value::Null).await.0, 200);
    wait("the buyer's quote", || async { seen(buyer_token.clone()).await.len() == 1 }).await;
    let v = seen(buyer_token.clone()).await[0].clone();
    assert_eq!(
        (v["original"].as_str(), v["goodsSha"].as_str(), v["title"].as_str(), v["source"]["url"].as_str()),
        (Some(original.as_str()), Some(sha.as_str()), Some("降噪耳机 黑色"), Some(jd)),
        "{v}"
    );
    assert_eq!(
        (v["hidden"].as_bool(), v["ruling"].as_str(), v["unlinked"].as_bool()),
        (Some(true), Some("digest"), Some(false))
    );
    assert!(v["payLink"].is_string() && v["account"] == agent.as_str(), "{v}");
    // Unlinked, the key quotes no more, whoever holds it: the buyer has nothing to pay.
    let link = |on: bool| {
        let r = srv.http.request(
            if on { reqwest::Method::PUT } else { reqwest::Method::DELETE },
            format!("{}/api/me/sellers/{seller}", srv.base),
        );
        r.bearer_auth(&agent_token).send()
    };
    let listed = || async {
        let (_, v) = srv.get_json("/api/conversations", &buyer_token).await;
        let c = v.as_array().unwrap().iter().find(|c| c["peer"]["address"] == agent.as_str()).unwrap().clone();
        (c["quoted"] == true, c["paid"] == true)
    };
    // The mock chain's clock is behind: the quote is the newest thing said.
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        c.execute("UPDATE conversations SET last_at = 1", []).unwrap();
    }
    assert_eq!(listed().await, (true, false));
    assert_eq!(link(false).await.unwrap().status(), 200);
    assert!(seen(buyer_token.clone()).await.is_empty());
    assert_eq!(listed().await, (false, false));
    let own = seen(agent_token.clone()).await[0].clone();
    assert!(own["unlinked"] == true && own["payLink"].is_null(), "{own}");
    assert_eq!(link(true).await.unwrap().status(), 200);
    assert!(seen(buyer_token.clone()).await[0]["payLink"].is_string());
    // A copy of the hash under another key is not the agent's word.
    post_listing(&a, &sealed(&format!("0x{}", "9f".repeat(20)), 2), 109);

    // To anyone else there is no quote, and the seller's postings do not say what it sells.
    let quiet = |v: &Value, what: &str| {
        let s = v.to_string();
        for w in ["耳机", "jd.com", "1899", &number[..], &agent[..], &buyer[..]] {
            assert!(!s.contains(w), "{what} tells {w}: {s}");
        }
    };
    assert!(seen(stranger_token.clone()).await.is_empty());
    assert_eq!(srv.get(&path).await.1["quotes"], json!([]));
    let (_, list) = srv.get(&format!("/api/seller/{seller}/listings")).await;
    quiet(&list, "the listings");
    assert!(list.to_string().contains("\"hidden\":true"), "{list}");
    assert_eq!(srv.get(&format!("/api/postings?account={agent}&item=q0000001")).await.1["postings"], json!([]));
    assert_eq!(
        srv.get_as(&format!("/api/postings?account={agent}&item=q0000001"), &agent_token).await.1["postings"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(srv.catalog()["items"].as_array().unwrap().is_empty());

    // Bought and delivered: not yet the judge's to read.
    let inst = order_at("e5");
    open_order(&a, &inst, &seller, &q.terms_hash, 25_000_000, 110, true);
    event(&a, &inst, "DeliveryClaimed(bytes32)", &[5], 111);
    set_latest(&a, 113);
    let (_, judge_token) = srv.sign_in(JUDGE_KEY).await;
    let order = || async { srv.get(&format!("/api/orders?order={inst}")).await.1["orders"][0].clone() };
    wait("the delivery", || async { order().await["status"] == "delivered" }).await;
    assert_eq!(listed().await, (true, true), "paid, no longer a quote to answer");
    assert_eq!(srv.get_as("/api/judge", &judge_token).await, (200, json!({"orders": []})));
    event(&a, &inst, "Disputed()", &[], 114);
    set_latest(&a, 118);
    wait("the dispute", || async { order().await["status"] == "disputed" }).await;
    let o = order().await;
    quiet(&json!({"orders": o}), "the order");
    // The AI finds it by the buyer's address, as any other visitor would.
    let got = ask_ai(&srv, format!("地址 {BUYER} 的订单")).await;
    let card = &got[0]["orders"][0];
    assert_eq!(got[0]["ask"], true);
    assert_eq!(
        (card["order"].as_str(), &card["hidden"], &card["title"], card["status"].as_str()),
        (Some(inst.as_str()), &json!(true), &json!(""), Some("disputed"))
    );
    quiet(&json!(*told.lock().unwrap()), "what the model was told");
    quiet(&json!(got), "what the visitor was shown");
    assert_eq!(
        (o["hidden"].as_bool(), o["quote"].as_bool(), o["digest"].as_str()),
        (Some(true), Some(true), Some("digest")),
        "{o}"
    );
    assert_eq!(o["goodsSha"], sha.as_str());
    // The judge's page: this order with its original, for the one account the configuration names.
    let (st, v) = srv.get_as("/api/judge", &buyer_token).await;
    assert_eq!((st, v["orders"].is_null()), (404, true), "{v}");
    assert_eq!(srv.get("/api/judge").await.0, 401);
    let (st, v) = srv.get_as("/api/judge", &judge_token).await;
    assert_eq!((st, v["orders"].as_array().map(Vec::len)), (200, Some(1)), "{v}");
    let j = &v["orders"][0];
    assert_eq!(
        (
            j["order"].as_str(),
            j["original"].as_str(),
            j["goodsSha"].as_str(),
            j["title"].as_str(),
            j["status"].as_str()
        ),
        (
            Some(inst.as_str()),
            Some(original.as_str()),
            Some(sha.as_str()),
            Some("降噪耳机 黑色"),
            Some("disputed")
        ),
        "{j}"
    );
    assert!(j["disputedAt"].is_string());

    // Both sides read back what it was; a stranger has none.
    for (token, role) in [(&buyer_token, "buyer"), (&agent_token, "seller")] {
        let l = srv.get_as("/api/me/originals", token).await.1["originals"][0].clone();
        assert_eq!(
            (
                l["sha256"].as_str(),
                l["role"].as_str(),
                l["title"].as_str(),
                l["text"].as_str(),
                l["ref"].as_str()
            ),
            (
                Some(sha.as_str()),
                Some(role),
                Some("降噪耳机 黑色"),
                Some(original.as_str()),
                Some(number.as_str())
            ),
            "{l}"
        );
    }
    assert_eq!(srv.get_as("/api/me/originals", &stranger_token).await.1["originals"], json!([]));
    assert_eq!(srv.get("/api/me/originals").await.0, 401);

    // Ruled on: the public record names no goods. The whole is derived again from the chain
    // alone, without the texts, to the same catalog.
    event(&a, &inst, "Ruled(uint64,bytes32)", &[1, 9], 127);
    set_latest(&a, 131);
    let rulings = || serde_json::from_slice::<Value>(&std::fs::read(srv.data().join("public/rulings.json")).unwrap_or_default()).unwrap_or_default();
    wait("the ruling", || async { rulings()["rulings"].as_array().is_some_and(|r| !r.is_empty()) }).await;
    quiet(&rulings(), "the rulings");
    // What is kept is sealed.
    let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
    let body: Vec<u8> = c.query_row("SELECT body FROM originals WHERE sha = ?", [&sha], |r| r.get(0)).unwrap();
    assert!(!body.windows(6).any(|w| w == "耳机".as_bytes()));
}

/// Abroad (spec §5.4, §5.5): an agent names where it sends; a buyer abroad sends several
/// links to agents that send there; the agent answers with a goods quote to its warehouse
/// and, once packed, a freight quote, both under the request's number.
#[tokio::test]
async fn requests_abroad() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (agent, agent_token) = srv.sign_in(73).await;
    let (buyer, buyer_token) = srv.sign_in(74).await;
    let seller = format!("0x{}", "8e".repeat(20));
    set_latest(&a, 103);
    srv.indexed(103, 100).await;
    // Both have a channel for reminders (a linked chat), so what happens to them leaves notes.
    let notes = |account: &str| -> Vec<(String, String)> {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        let mut st = c.prepare("SELECT kind, link FROM notes WHERE account = ? ORDER BY at, key").unwrap();
        st.query_map([account], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        for (n, account) in [&agent, &buyer].into_iter().enumerate() {
            c.execute(
                "INSERT INTO telegram_links (account, chat, lang, created_at) VALUES (?, ?, 'zh', 1)",
                rusqlite::params![account, 900 + n as i64],
            )
            .unwrap();
        }
    }
    let call = |method: reqwest::Method, path: String, token: String, body: Option<Value>| {
        let (http, base) = (srv.http.clone(), srv.base.clone());
        async move {
            let mut r = http.request(method, format!("{base}{path}")).bearer_auth(token);
            if let Some(b) = body {
                r = r.json(&b);
            }
            let r = r.send().await.unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap_or(Value::Null))
        }
    };
    let declare = |ship: Value| {
        call(
            reqwest::Method::PUT,
            "/api/me/agent".into(),
            agent_token.clone(),
            Some(json!({"platforms": ["jd", "weidian"], "rule": "标价的 10%，运费照实", "proofs": ["waybill"], "ship": ship})),
        )
    };
    for bad in [
        json!({"to": [], "channels": ["express"]}),
        json!({"to": ["CN"], "channels": ["express"]}),
        json!({"to": ["us"], "channels": ["express"]}),
        json!({"to": ["US", "US"], "channels": ["express"]}),
        json!({"to": ["US"], "channels": []}),
        json!({"to": ["US"], "channels": ["boat"]}),
        json!({"to": ["US"], "channels": ["express"], "storage": 366}),
        json!({"to": ["US"], "channels": ["express"], "forwarder": "长".repeat(41)}),
        json!({"to": ["US"], "channels": ["express"], "inspect": true}),
    ] {
        assert_eq!(declare(bad.clone()).await.0, 400, "{bad}");
    }
    // Kept in one written form: destinations sorted, channels in the table's order.
    let (st, me) = declare(json!({"to": ["US", "DE"], "channels": ["line", "express"], "forwarder": " 某某集运 ", "merge": true, "storage": 30})).await;
    assert_eq!(
        (st, me["agent"]["ship"].clone()),
        (
            200,
            json!({"to": ["DE", "US"], "channels": ["express", "line"], "forwarder": "某某集运", "merge": true, "storage": 30})
        ),
        "{me}"
    );
    let key = me["agent"]["key"].as_str().unwrap().to_string();
    // A change of where it sends is a new declaration to review; the same one keeps its key.
    let (_, home) = declare(Value::Null).await;
    assert_ne!(home["agent"]["key"].as_str(), Some(key.as_str()));
    assert!(home["agent"]["ship"].is_null());
    assert_eq!((home["agent"]["home"].as_bool(), home["agent"]["scope"].as_str()), (Some(true), Some("home")));
    // Abroad only is its own declaration; neither at home nor abroad is none.
    let scoped = |home: bool, ship: Value| {
        call(
            reqwest::Method::PUT,
            "/api/me/agent".into(),
            agent_token.clone(),
            Some(json!({"platforms": ["jd", "weidian"], "rule": "标价的 10%，运费照实", "proofs": ["waybill"], "home": home, "ship": ship})),
        )
    };
    let sends = json!({"to": ["DE", "US"], "channels": ["express", "line"], "forwarder": "某某集运", "merge": true, "storage": 30});
    assert_eq!(scoped(false, Value::Null).await.0, 400);
    let (_, only) = scoped(false, sends.clone()).await;
    assert_eq!(
        (only["agent"]["home"].as_bool(), only["agent"]["scope"].as_str()),
        (Some(false), Some("abroad"))
    );
    let abroad_key = only["agent"]["key"].as_str().unwrap().to_string();
    assert_ne!(abroad_key, key);
    let (_, again) = declare(json!({"to": ["DE", "US"], "channels": ["express", "line"], "forwarder": "某某集运", "merge": true, "storage": 30})).await;
    assert_eq!(again["agent"]["key"].as_str(), Some(key.as_str()));
    assert_eq!(again["agent"]["scope"].as_str(), Some("both"));
    // Someone waits for an agent that sends to the United States, and one that sends to Venezuela.
    let (_, waiter) = srv.sign_in(75).await;
    let waiter_at = srv
        .http
        .get(format!("{}/api/me", srv.base))
        .bearer_auth(&waiter)
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap()["address"]
        .as_str()
        .unwrap()
        .to_string();
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        c.execute(
            "INSERT INTO telegram_links (account, chat, lang, created_at) VALUES (?, 950, 'es', 1)",
            [&waiter_at],
        )
        .unwrap();
    }
    let place = |m: reqwest::Method, cc: &str| call(m, "/api/me/places".into(), waiter.clone(), Some(json!({"country": cc})));
    for bad in ["CN", "ve", "", "VEN"] {
        assert_eq!(place(reqwest::Method::PUT, bad).await.0, 400, "{bad}");
    }
    place(reqwest::Method::PUT, "US").await;
    place(reqwest::Method::PUT, "US").await;
    place(reqwest::Method::PUT, "FR").await;
    assert_eq!(place(reqwest::Method::PUT, "VE").await.1, json!({"waiting": ["FR", "US", "VE"]}));
    assert_eq!(place(reqwest::Method::DELETE, "FR").await.1, json!({"waiting": ["US", "VE"]}));
    let (_, open) = srv.get("/api/places").await;
    assert_eq!(open["places"], json!([{"country": "US", "waiting": 1}, {"country": "VE", "waiting": 1}]));
    assert!(notes(&waiter_at).is_empty(), "nobody sends there yet");

    assert!(srv.cli(&["agent", "pass", &key]).0);
    let dir = srv.data().join("public").join("agents.json");
    let agents = || serde_json::from_slice::<Value>(&std::fs::read(&dir).unwrap_or_default()).unwrap_or(Value::Null);
    wait("the agent", || async { agents()["agents"].as_array().is_some_and(|v| v.len() == 1) }).await;
    assert_eq!(agents()["agents"][0]["ship"]["to"], json!(["DE", "US"]));
    wait("the waiting buyer is told", || async { !notes(&waiter_at).is_empty() }).await;
    assert_eq!(notes(&waiter_at), [("place".to_string(), "agents.html?to=US".to_string())]);
    let (_, open) = srv.get("/api/places").await;
    assert_eq!(open["places"], json!([{"country": "VE", "waiting": 1}]), "told once; the other still waits");
    assert_eq!(
        (agents()["agents"][0]["home"].as_bool(), agents()["agents"][0]["scope"].as_str()),
        (Some(true), Some("both"))
    );
    assert_eq!(
        call(reqwest::Method::PUT, format!("/api/me/sellers/{seller}"), agent_token.clone(), None)
            .await
            .0,
        200
    );

    // What a request abroad may ask.
    let jd = "https://item.jd.com/100012043978.html";
    let wd = "https://weidian.com/item.html?itemID=7";
    let ask = |links: Value, country: &str| json!({"agents": [agent], "links": links, "country": country, "spec": "各 1 件", "city": "Austin"});
    let post = |body: Value| srv.post_json("/api/requests", &buyer_token, body);
    assert_eq!(post(ask(json!([jd, wd]), "FR")).await.0, 400, "the agent does not send to France");
    assert_eq!(post(ask(json!([jd]), "us")).await.0, 400);
    assert_eq!(
        post(ask(json!([jd, "https://item.taobao.com/item.htm?id=1"]), "US")).await.0,
        400,
        "nor takes Taobao"
    );
    assert_eq!(post(ask(json!([]), "US")).await.0, 400);
    let eleven: Vec<String> = (0..11).map(|i| format!("https://item.jd.com/{i}.html")).collect();
    assert_eq!(post(ask(json!(eleven), "US")).await.0, 400);
    let (st, made) = post(ask(json!([jd, wd, jd]), "US")).await;
    assert_eq!(st, 200, "{made}");
    let (id, number) = (made[0]["id"].as_i64().unwrap(), made[0]["ref"].as_str().unwrap().to_string());
    let (_, conv) = call(reqwest::Method::GET, format!("/api/conversations/{id}"), agent_token.clone(), None).await;
    assert_eq!(
        conv["messages"][0]["request"],
        json!({"links": [{"url": jd, "platform": "jd"}, {"url": wd, "platform": "weidian"}], "country": "US", "spec": "各 1 件", "city": "Austin", "note": "", "ref": number}),
        "repeated links once, in order"
    );
    // Something without a link says what it is.
    assert_eq!(post(ask(json!([{"qty": 1}]), "US")).await.0, 400);
    // The language the buyer reads goes along, one the site has.
    let mut spoken = ask(json!([{"spec": "mochila"}]), "US");
    spoken["lang"] = json!("de");
    assert_eq!(post(spoken.clone()).await.0, 400);
    spoken["lang"] = json!("id");
    let (st, said) = post(spoken).await;
    assert_eq!(st, 200, "{said}");
    let (_, c) = call(reqwest::Method::GET, format!("/api/conversations/{}", said[0]["id"]), agent_token.clone(), None).await;
    assert_eq!(c["messages"].as_array().unwrap().last().unwrap()["request"]["lang"], "id");
    assert_eq!(post(ask(json!([{"url": "", "spec": "  "}]), "US")).await.0, 400);
    let (st, found) = post(ask(json!([{"spec": "黑色双肩包，40 升", "qty": 2}]), "US")).await;
    assert_eq!(st, 200, "{found}");
    let (_, c) = call(
        reqwest::Method::GET,
        format!("/api/conversations/{}", found[0]["id"]),
        agent_token.clone(),
        None,
    )
    .await;
    assert_eq!(
        c["messages"].as_array().unwrap().last().unwrap()["request"]["links"],
        json!([{"spec": "黑色双肩包，40 升", "qty": 2}])
    );
    // At home, as before: the country may be left out.
    assert_eq!(post(json!({"agents": [agent], "links": [jd]})).await.0, 200);

    // The goods to the agent's warehouse, then the freight once packed and weighed.
    let goods_block = format!(
        "item g{n}\ncategory electronics/audio\naccount {agent}\nsource jd {jd}\nsource weidian {wd}\nsource-price 2199\nproof waybill\nlimit 1\nquote {number}\nship-to US\nstage goods\nrate express 500 17 500 6.5\nrate-until 2099-12-31\nstorage 30",
        n = &number[..8]
    );
    let freight_block = format!(
        "item f{n}\ncategory services/shipping\naccount {agent}\nproof waybill\nlimit 1\nquote {number}\nship-to US\nstage freight\nweight 2400\nparcel 00112233445566778899",
        n = &number[..8]
    );
    post_listing(
        &a,
        &spec(ALPHA, &seller, &goods("代购：耳机与支架", "两件，入库后寄美国。", &goods_block, &[])),
        104,
    );
    post_listing(
        &a,
        &Spec {
            nonce: 2,
            ..spec(ALPHA, &seller, &goods("国际运费 · 寄往美国 · 2.4 kg", "国际快递。", &freight_block, &[]))
        },
        104,
    );
    set_latest(&a, 104);
    let quotes = || async { srv.get(&format!("/api/quotes?ref={number}")).await.1["quotes"].clone() };
    wait("both quotes", || async { quotes().await.as_array().is_some_and(|v| v.len() == 2) }).await;
    let all = quotes().await;
    let by = |stage: &str| all.as_array().unwrap().iter().find(|v| v["ship"]["stage"] == stage).cloned().unwrap();
    let (g, f) = (by("goods"), by("freight"));
    assert_eq!(
        (
            g["source"]["more"].clone(),
            g["source"]["price"].as_str(),
            g["ship"]["to"].as_str(),
            g["assurance"].as_str()
        ),
        (json!([{"platform": "weidian", "url": wd}]), Some("2199"), Some("US"), Some("sourced")),
        "{g}"
    );
    assert_eq!(
        (f["source"].clone(), f["ship"].clone(), f["proofs"].clone()),
        (
            Value::Null,
            json!({"to": "US", "stage": "freight", "freight": null, "weight": 2400, "dutyPaid": false, "dutyNote": null, "rate": null, "storage": null, "parcel": "00112233445566778899"}),
            json!(["waybill"])
        ),
        "{f}"
    );
    assert!(g["payLink"].is_string() && f["payLink"].is_string());
    assert!(srv.catalog()["items"].as_array().unwrap().is_empty(), "quotes stay out of the catalog");
    // What each was told: the agent that its declaration passed and that a request came in,
    // the buyer that quotes reached the chain. A reminder names a page, never the content.
    let told = notes(&agent);
    assert!(told.contains(&("agent-pass".into(), "seller-agent.html".into())), "{told:?}");
    assert!(
        told.iter().any(|(k, l)| k == "request" && l == &format!("seller-messages.html#c={id}")),
        "{told:?}"
    );

    // ------------------------------------------------ MCP: agents and quotes, read by anyone
    let got = mcp(
        &srv.base,
        &[],
        vec![
            call_tool(1, "list_agents", json!({"link": jd, "country": "US"})),
            call_tool(2, "list_agents", json!({"country": "FR"})),
            call_tool(3, "get_agent", json!({"account": agent})),
            call_tool(4, "get_quotes", json!({"ref": number})),
            call_tool(5, "market_info", json!({})),
            call_tool(
                6,
                "make_listing_block",
                json!({"item": "quote-9001", "category": "electronics/audio", "account": agent, "sources": [jd, wd], "source_price": "2199",
                       "proofs": ["waybill"], "quote": number, "ship_to": "US", "stage": "goods", "limit": 1,
                       "rate": "express 500 17 500 6.5", "rate_until": "2099-12-31", "volume": 6000, "storage": 30}),
            ),
            call_tool(
                7,
                "make_listing_block",
                json!({"item": "quote-9001", "category": "electronics/audio", "sources": [jd], "ship_from": "CN-ZJ", "proofs": ["waybill"]}),
            ),
            call_tool(8, "my_account", json!({})),
            call_tool(9, "list_rulings", json!({})),
            call_tool(10, "list_agents", json!({"platforms": ["nope"]})),
        ],
    )
    .await;
    let found = tool_json(&got[0]);
    assert_eq!(found["agents"].as_array().unwrap().len(), 1, "{found}");
    assert_eq!(
        (found["agents"][0]["account"].as_str(), found["platforms"].clone()),
        (Some(agent.as_str()), json!(["jd"]))
    );
    assert_eq!(found["agents"][0]["page"], format!("{}/agent.html?a={agent}", srv.base));
    assert!(tool_json(&got[1])["agents"].as_array().unwrap().is_empty());
    assert_eq!(tool_json(&got[2])["agent"]["scope"], "both");
    for a in [&found, &tool_json(&got[2])] {
        assert!(a["units"].as_str().is_some_and(|u| u.contains("fee.min and cap are Chinese yuan (CNY)")), "{a}");
    }
    assert_eq!(tool_json(&got[3])["quotes"].as_array().unwrap().len(), 2);
    let info = tool_json(&got[4]);
    assert!(info["platforms"].as_array().is_some_and(|p| p.iter().any(|x| x["id"] == "jd")) && info["categories"].is_array());
    // The block a tool builds is one the market's parser takes, as written.
    let built = tool_json(&got[5]);
    let block = built["block"].as_str().unwrap();
    assert_eq!(
        block,
        format!("```akhuzan.market/1\nitem quote-9001\ncategory electronics/audio\naccount {agent}\nlimit 1\nsource jd {jd}\nsource weidian {wd}\nsource-price 2199\nproof waybill\nquote {number}\nship-to US\nstage goods\nrate express 500 17 500 6.5\nrate-until 2099-12-31\nvolume 6000\nstorage 30\n```")
    );
    assert_eq!(
        (built["reads"]["delivery"].as_str(), built["reads"]["ship"]["stage"].as_str()),
        (Some("physical"), Some("goods"))
    );
    assert!(akhuzan_market::listing::market_block(&format!("t\n\n{block}")).is_ok());
    assert_eq!(got[6]["result"]["isError"], true, "goods bought for the buyer name no origin");
    assert_eq!(got[7]["result"]["isError"], true);
    assert!(got[7]["result"]["content"][0]["text"].as_str().unwrap().contains("--token-file"));
    assert!(tool_json(&got[8])["rulings"].is_array());
    assert_eq!(got[9]["error"]["code"], -32602);

    // ------------------------------------------------ MCP: with an agent token, for the buyer
    let (st, made) = srv.post_json("/api/me/tokens", &buyer_token, json!({"label": "mcp"})).await;
    assert_eq!(st, 200, "{made}");
    let times = json!({"terms": {"give": 3, "send": 7, "check": 3, "days": 0, "freight": "buyer", "fault": "seller"}});
    let set = srv
        .http
        .put(format!("{}/api/me/terms", srv.base))
        .bearer_auth(&buyer_token)
        .json(&times)
        .send()
        .await
        .unwrap();
    assert_eq!(set.status(), 200);
    let token_path = srv.data().join("agent-token");
    std::fs::write(&token_path, format!("{}\n", made["token"].as_str().unwrap())).unwrap();
    let with = vec!["--token-file".to_string(), token_path.to_str().unwrap().to_string()];
    let got = mcp(
        &srv.base,
        &with,
        vec![
            json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {}}),
            call_tool(1, "my_account", json!({})),
            call_tool(2, "send_request", json!({"agents": [agent], "links": [wd], "country": "US", "spec": "2 件"})),
            call_tool(3, "send_request", json!({"agents": [agent], "links": [wd], "country": "FR"})),
            call_tool(4, "list_conversations", json!({})),
            call_tool(5, "read_conversation", json!({"id": id})),
            call_tool(6, "send_message", json!({"id": id, "text": "运费单什么时候开？"})),
            call_tool(
                7,
                "write_review",
                json!({"chain": ALPHA, "order": format!("0x{}", "ab".repeat(20)), "text": "好"}),
            ),
            call_tool(
                8,
                "make_listing_block",
                json!({"item": "quote-9002", "category": "electronics/audio", "sources": [jd], "proofs": ["waybill"], "quote": number, "lang": "en"}),
            ),
        ],
    )
    .await;
    let built = tool_json(&got[8]);
    assert!(
        built["public_terms"]
            .as_str()
            .unwrap()
            .starts_with("[Public terms]\nProof handed over: waybill number.\nReturns: the buyer asks"),
        "{built}"
    );
    assert_eq!(built["own_heading"], "[Additional notes]");
    assert!(got[0]["result"]["instructions"].as_str().unwrap().contains("act for the account"));
    assert_eq!(tool_json(&got[1])["address"], buyer.as_str());
    let sent = tool_json(&got[2]);
    assert_eq!(sent["requests"][0]["agent"], agent.as_str());
    assert_eq!(sent["requests"][0]["ref"].as_str().unwrap().len(), 20);
    assert_eq!(got[3]["result"]["isError"], true, "the agent does not send to France");
    assert!(got[3]["result"]["content"][0]["text"].as_str().unwrap().contains("the site refused (E_FORM)"));
    assert_eq!(tool_json(&got[4])["conversations"].as_array().unwrap().len(), 1, "one with the agent");
    let conv = tool_json(&got[5]);
    assert_eq!(conv["messages"][0]["request"]["country"], "US");
    assert!(tool_json(&got[6])["id"].is_number());
    assert_eq!(got[7]["result"]["isError"], true, "not an order of the market");
    // The token never appears in what the server says.
    assert!(!got.iter().any(|a| a.to_string().contains(made["token"].as_str().unwrap())));

    // An agent that only sends abroad takes no request delivered at home.
    assert_eq!(scoped(false, sends).await.0, 200);
    assert!(srv.cli(&["agent", "pass", &abroad_key]).0);
    wait("abroad only", || async { agents()["agents"][0]["scope"] == "abroad" }).await;
    assert_eq!(post(json!({"agents": [agent], "links": [jd]})).await.0, 400, "not at home");
    assert_eq!(post(ask(json!([jd]), "US")).await.0, 200);

    // Once the quotes' block has settled, the buyer is told of each, once.
    set_latest(&a, 108);
    wait("the quote reminders", || async {
        notes(&buyer)
            .iter()
            .filter(|(k, l)| k == "quote" && l == &format!("messages.html#c={id}"))
            .count()
            == 2
    })
    .await;
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert_eq!(
        notes(&buyer).iter().filter(|(k, _)| k == "quote").count(),
        2,
        "told once, however often the chain is read"
    );
}

/// Goods bought abroad's way (spec §5.13): three goods orders, the steps the agent reports,
/// the parcel the buyer asks for, the freight quote checked against the promised rate, and
/// the parcel's own steps. Beside it, what a request carries link by link, a request turned
/// down, and an agent's service figures.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn parcels_and_progress() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (agent, agent_token) = srv.sign_in(75).await;
    let (buyer, buyer_token) = srv.sign_in(76).await;
    let (_, other_token) = srv.sign_in(77).await;
    let seller = format!("0x{}", "8f".repeat(20));
    set_latest(&a, 103);
    srv.indexed(103, 100).await;
    let call = |method: &str, path: String, token: String, body: Value| {
        let (http, base) = (srv.http.clone(), srv.base.clone());
        let method: reqwest::Method = method.parse().unwrap();
        async move {
            let mut r = http.request(method, format!("{base}{path}")).bearer_auth(token);
            if !body.is_null() {
                r = r.json(&body);
            }
            let r = r.send().await.unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap_or(Value::Null))
        }
    };
    let by_agent = |method: &str, path: &str, body: Value| call(method, path.to_string(), agent_token.clone(), body);
    let by_buyer = |method: &str, path: &str, body: Value| call(method, path.to_string(), buyer_token.clone(), body);
    let notes = |account: &str| -> Vec<String> {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        let mut st = c.prepare("SELECT kind FROM notes WHERE account = ? ORDER BY at, key").unwrap();
        st.query_map([account], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap()
    };
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        for (n, account) in [&agent, &buyer].into_iter().enumerate() {
            c.execute(
                "INSERT INTO telegram_links (account, chat, lang, created_at) VALUES (?, ?, 'zh', 1)",
                rusqlite::params![account, 950 + n as i64],
            )
            .unwrap();
        }
    }

    // ------------------------------------------------ the agent's figures
    let row = json!({"to": ["US"], "rate": {"channel": "express", "first": 500, "firstPrice": "17", "step": 500, "stepPrice": "6.5", "volume": null}, "days": [5, 9]});
    assert_eq!(
        by_agent("PUT", "/api/me/agent/terms", json!({"paused": true})).await.0,
        400,
        "no declaration yet"
    );
    let decl = json!({"platforms": ["jd"], "rule": "", "proofs": ["waybill"], "ship": {"to": ["US", "JP"], "channels": ["express"], "storage": 30}});
    assert_eq!(
        by_agent("PUT", "/api/me/agent", decl.clone()).await.0,
        400,
        "neither numbers nor a line on the markup"
    );
    let mut with_fee = decl.clone();
    with_fee["fee"] = json!({"bps": 800, "min": "20"});
    let (st, me) = by_agent("PUT", "/api/me/agent", with_fee.clone()).await;
    assert_eq!((st, me["agent"]["terms"]["fee"].clone()), (200, json!({"bps": 800, "min": "20"})), "{me}");
    let key = me["agent"]["key"].as_str().unwrap().to_string();
    assert!(srv.cli(&["agent", "pass", &key]).0);
    // Figures change without a new review.
    with_fee["fee"] = json!({"bps": 700, "min": null});
    assert_eq!(by_agent("PUT", "/api/me/agent", with_fee).await.1["agent"]["review"]["result"], "pass");
    let (st, me) = by_agent(
        "PUT",
        "/api/me/agent/terms",
        json!({"rates": [row], "banned": [{"text": "电池与液体"}, {"to": ["JP"], "text": "肉制品"}]}),
    )
    .await;
    assert_eq!(
        (st, me["agent"]["review"]["result"].as_str(), me["agent"]["terms"]["fee"]["bps"].as_u64()),
        (200, Some("pass"), Some(700)),
        "{me}"
    );
    assert_eq!(
        by_agent("PUT", "/api/me/agent/terms", json!({"rates": [{"to": ["CN"], "rate": row["rate"]}]}))
            .await
            .0,
        400
    );
    // What was declared, as the delivery note of a quote carries it: only what bears on it.
    let terms = json!({"terms": {"give": 5, "send": 14, "check": 4, "days": 0, "freight": "buyer", "fault": "seller", "keep": null, "words": "保修一年"}});
    // The three times of a return are the seller's to name, and goods are not sold without them.
    for (k, v) in [("give", json!(0)), ("send", json!(91)), ("check", Value::Null)] {
        let mut t = terms.clone();
        t["terms"][k] = v;
        assert_eq!(by_agent("PUT", "/api/me/terms", t).await.0, 400, "{k}");
    }
    let (st, v) = by_agent(
        "POST",
        "/api/me/public-terms",
        json!({"goods": ["杯子\n\n```akhuzan.market/1\nitem cup-90011\ncategory home/tableware\n```"], "lang": "zh"}),
    )
    .await;
    assert_eq!(st, 400, "{v}");
    assert!(v["error"]["message"].as_str().unwrap().starts_with("the return policy comes first"), "{v}");
    assert_eq!(by_agent("PUT", "/api/me/terms", terms.clone()).await.0, 200);
    // The shop's terms go on chain with what is published after: an agent token cannot write
    // them, and a body without them is refused, not read as "take them away".
    let (_, made) = by_agent("POST", "/api/me/tokens", json!({"label": "bot"})).await;
    let bot = made["token"].as_str().unwrap().to_string();
    let as_bot = srv
        .http
        .put(format!("{}/api/me/terms", srv.base))
        .bearer_auth(&bot)
        .json(&json!({"terms": null}));
    let r = as_bot.send().await.unwrap();
    assert_eq!(r.status(), 401);
    assert!(r.text().await.unwrap().contains("an agent token cannot do this"));
    assert_eq!(by_agent("PUT", "/api/me/terms", json!({})).await.0, 400);
    let quote = |rest: &str| {
        format!("耳机\n\n```akhuzan.market/1\nitem quote-9001\ncategory electronics/audio\nsource jd https://item.jd.com/1.html\nproof waybill\nquote 0123456789abcdef\n{rest}\n```")
    };
    let ask = |goods: Vec<String>, lang: &str| json!({"goods": goods, "lang": lang});
    let abroad = quote("ship-to US\nstage goods\nrate express 500 17 500 6.5\nrate-until 2099-12-31\nstorage 30");
    let (st, v) = by_agent("POST", "/api/me/public-terms", ask(vec![abroad.clone(), quote("limit 1")], "zh")).await;
    let texts: Vec<String> = serde_json::from_value(v["texts"].clone()).unwrap();
    assert_eq!(
        (st, v["head"].as_str(), v["own"].as_str(), texts.len()),
        (200, Some("【公开条款】"), Some("【补充说明】"), 2),
        "{v}"
    );
    for line in [
        "代购加价：平台标价的 7%。",
        "时效：寄出后国际快递约 5 至 9 天。",
        "禁寄物品：电池与液体。",
        "交付凭证：运单号。",
        "商品与描述不符：买家寄回后全额退款，寄回运费由卖家承担。",
        "其他条款：保修一年。",
        "退货：买家在确认期限内提出，卖家在 5 天内于案内消息中提供退货地址；买家收到地址后 14 天内寄出，卖家收到退货后 4 天内核对并退款。只退一部分的，卖家在 5 天内答复，双方同意后 4 天内发出和解。退回途中丢失或损坏的，由买家承担。进入争议后，退货的期限以圣山契约行会的约法为准。",
    ] {
        assert!(texts[0].lines().any(|l| l == line), "{line}\n{}", texts[0]);
    }
    assert!(
        !texts[0].contains("肉制品") && !texts[0].contains("无理由退货") && !texts[1].contains("禁寄物品") && texts[1].contains("代购加价"),
        "{texts:?}"
    );
    let (st, v) = by_agent("POST", "/api/me/public-terms", ask(vec![abroad], "en")).await;
    assert!(
        st == 200
            && v["texts"][0]
                .as_str()
                .unwrap()
                .starts_with("[Public terms]\nAgent’s markup: 7% of the platform’s price."),
        "{v}"
    );
    for bad in [ask(vec!["no block".into()], "zh"), ask(vec![], "zh"), ask(vec![quote("limit 1")], "fr")] {
        assert_eq!(by_agent("POST", "/api/me/public-terms", bad).await.0, 400);
    }
    assert_eq!(by_agent("PUT", &format!("/api/me/sellers/{seller}"), Value::Null).await.0, 200);
    let public = || serde_json::from_slice::<Value>(&std::fs::read(srv.data().join("public/agents.json")).unwrap_or_default()).unwrap_or(Value::Null);
    wait("the agent's figures in public", || async {
        let ag = public()["agents"][0].clone();
        ag["rates"] == json!([row]) && ag["banned"][1]["to"] == json!(["JP"]) && ag["paused"] == false && ag["reply"].is_null()
    })
    .await;

    // ------------------------------------------------ a request, link by link
    let jd = |n: u32| format!("https://item.jd.com/{n}.html");
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(2400, 300).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let up = |token: String, bytes: Vec<u8>| {
        let (http, base) = (srv.http.clone(), srv.base.clone());
        async move {
            let r = http
                .post(format!("{base}/api/shots"))
                .bearer_auth(token)
                .header("content-type", "image/png")
                .body(bytes)
                .send()
                .await
                .unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap_or(Value::Null))
        }
    };
    let (st, shot) = up(buyer_token.clone(), png.get_ref().clone()).await;
    assert_eq!((st, shot["w"].as_u64(), shot["h"].as_u64()), (200, Some(1600), Some(200)), "{shot}");
    assert_eq!(up(buyer_token.clone(), b"not a picture".to_vec()).await.0, 400);
    let shot = shot["id"].as_str().unwrap().to_string();
    let see = |token: String| {
        let (http, url) = (srv.http.clone(), format!("{}/api/shots/{shot}", srv.base));
        async move {
            let r = http.get(url).bearer_auth(token).send().await.unwrap();
            (r.status().as_u16(), r.bytes().await.unwrap().to_vec())
        }
    };
    assert_eq!(see(agent_token.clone()).await.0, 404, "not sent to the agent yet");
    let ask = |links: Value| json!({"agents": [agent], "links": links, "country": "US", "city": "Austin"});
    let item = |n: u32, qty: u32, shots: Value| json!({"url": jd(n), "spec": " 黑色 ", "qty": qty, "shots": shots});
    for bad in [
        json!([item(1, 0, json!([]))]),
        json!([item(1, 1000, json!([]))]),
        json!([item(1, 1, json!(["nope"]))]),
        json!([item(1, 1, json!(["0".repeat(32)]))]),
        json!([{"url": jd(1), "price": "9"}]),
    ] {
        assert_eq!(by_buyer("POST", "/api/requests", ask(bad.clone())).await.0, 400, "{bad}");
    }
    let (st, made) = by_buyer("POST", "/api/requests", ask(json!([item(1, 2, json!([shot])), item(2, 1, json!([])), jd(3)]))).await;
    assert_eq!(st, 200, "{made}");
    let (id, number) = (made[0]["id"].as_i64().unwrap(), made[0]["ref"].as_str().unwrap().to_string());
    let (_, conv) = by_agent("GET", &format!("/api/conversations/{id}"), Value::Null).await;
    assert_eq!(
        conv["messages"][0]["request"]["links"],
        json!([{"url": jd(1), "platform": "jd", "spec": "黑色", "qty": 2, "shots": [shot]}, {"url": jd(2), "platform": "jd", "spec": "黑色", "qty": 1}, {"url": jd(3), "platform": "jd"}])
    );
    let (st, bytes) = see(agent_token.clone()).await;
    assert!(st == 200 && bytes.starts_with(b"RIFF") && see(buyer_token.clone()).await.0 == 200);
    assert_eq!(see(other_token.clone()).await.0, 404, "a third account is told nothing");
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        let stored: Vec<u8> = c.query_row("SELECT body FROM shots", [], |r| r.get(0)).unwrap();
        assert!(!stored.windows(4).any(|w| w == b"WEBP"), "sealed at rest");
    }

    // ------------------------------------------------ turned down, and paused
    let (_, second) = by_buyer("POST", "/api/requests", ask(json!([jd(9)]))).await;
    let no = second[0]["ref"].as_str().unwrap().to_string();
    assert_eq!(second[0]["id"].as_i64(), Some(id), "one conversation for the buyer and the agent");
    assert_eq!(
        by_buyer("POST", &format!("/api/requests/{no}/decline"), json!({})).await.0,
        403,
        "the buyer cannot"
    );
    assert_eq!(
        by_agent("POST", &format!("/api/requests/{no}/decline"), json!({"note": "这款暂时买不到"}))
            .await
            .0,
        200
    );
    assert_eq!(by_agent("POST", &format!("/api/requests/{no}/decline"), json!({})).await.0, 400, "once");
    assert_eq!(call("POST", format!("/api/requests/{no}/decline"), other_token.clone(), json!({})).await.0, 404);
    let (_, conv) = by_buyer("GET", &format!("/api/conversations/{id}"), Value::Null).await;
    let line = conv["messages"].as_array().unwrap();
    assert_eq!(
        (
            line.len(),
            line[0]["request"]["ref"].as_str(),
            line[1]["request"]["ref"].as_str(),
            line[2]["declined"].clone()
        ),
        (3, Some(number.as_str()), Some(no.as_str()), json!({"ref": no, "note": "这款暂时买不到"})),
        "{conv}"
    );
    let (_, list) = by_buyer("GET", "/api/conversations", Value::Null).await;
    assert_eq!((list.as_array().unwrap().len(), list[0]["declined"].as_bool()), (1, Some(true)));
    let (_, asked) = by_agent("GET", "/api/requests", Value::Null).await;
    assert_eq!(
        (
            asked[0]["ref"].as_str(),
            asked[0]["declined"].as_bool(),
            asked[1]["ref"].as_str(),
            asked[1]["declined"].as_bool(),
            asked[1]["quotes"].as_u64()
        ),
        (Some(no.as_str()), Some(true), Some(number.as_str()), Some(false), Some(0)),
        "{asked}"
    );
    assert_eq!(
        (asked[1]["role"].as_str(), asked[1]["request"]["links"][0]["qty"].as_u64()),
        (Some("seller"), Some(2))
    );
    assert!(notes(&buyer).contains(&"declined".to_string()));
    assert_eq!(by_agent("PUT", "/api/me/agent/terms", json!({"paused": true})).await.0, 200);
    assert_eq!(by_buyer("POST", "/api/requests", ask(json!([jd(1)]))).await.0, 400, "paused");
    assert_eq!(by_agent("PUT", "/api/me/agent/terms", json!({"paused": false})).await.0, 200);

    // ------------------------------------------------ three goods orders
    let goods_quote = |n: u32, rate: &str| {
        let block = format!(
            "item goods{n:03}\ncategory electronics/audio\naccount {agent}\nsource jd {}\nsource-price 100\nproof waybill\nlimit 1\nquote {number}\nship-to US\nstage goods\n{rate}\nrate-until 2099-12-31\nstorage 30",
            jd(n)
        );
        Spec {
            nonce: n as u64,
            ..spec(ALPHA, &seller, &goods(&format!("第 {n} 件"), "入库后合箱。", &block, &[]))
        }
    };
    let rate = "rate express 500 17 500 6.5";
    let posted: Vec<Posted> = (1..=3).map(|n| post_listing(&a, &goods_quote(n, rate), 104)).collect();
    let at = |n: usize| order_at(&format!("c{n}"));
    for (i, p) in posted.iter().enumerate() {
        open_order(&a, &at(i + 1), &seller, &p.terms_hash, 25_000_000, 105, true);
    }
    set_latest(&a, 108);
    let under_way = |token: String| {
        let r = call("GET", "/api/buying".into(), token, Value::Null);
        async move { r.await.1 }
    };
    wait("the three orders", || async {
        under_way(buyer_token.clone()).await["orders"].as_array().is_some_and(|v| v.len() == 3)
    })
    .await;
    let all = under_way(buyer_token.clone()).await;
    let o = all["orders"].as_array().unwrap().iter().find(|o| o["order"] == at(1).as_str()).unwrap().clone();
    assert_eq!(
        (
            o["kind"].as_str(),
            o["role"].as_str(),
            o["conversation"].as_i64(),
            o["ship"]["storage"].as_u64(),
            o["steps"].clone(),
            o["peer"]["address"].as_str()
        ),
        (Some("goods"), Some("buyer"), Some(id), Some(30), json!([]), Some(agent.as_str())),
        "{o}"
    );
    assert_eq!(o["request"]["links"][0]["qty"], 2, "what was asked, to ask for it again");
    assert_eq!(under_way(agent_token.clone()).await["orders"][0]["role"], "seller");
    assert_eq!(under_way(other_token.clone()).await["orders"], json!([]));

    // Steps: only the agent, only this order's steps, a weight when goods reach the warehouse.
    let step = |n: usize, step: &str, more: Value| {
        let mut b = json!({"chain": ALPHA, "order": at(n), "step": step});
        for (k, v) in more.as_object().cloned().unwrap_or_default() {
            b[k] = v;
        }
        b
    };
    assert_eq!(by_buyer("PUT", "/api/progress", step(1, "ordered", json!({}))).await.0, 403);
    assert_eq!(
        by_agent("PUT", "/api/progress", step(1, "sent", json!({}))).await.0,
        400,
        "the parcel is sent, not the goods order"
    );
    assert_eq!(by_agent("PUT", "/api/progress", step(1, "stored", json!({}))).await.0, 400, "no weight");
    assert_eq!(
        by_agent("PUT", "/api/progress", step(1, "ordered", json!({"link": "javascript:alert(1)"})))
            .await
            .0,
        400
    );
    assert_eq!(by_agent("PUT", "/api/progress", step(9, "ordered", json!({}))).await.0, 404);
    let ordered = step(
        1,
        "ordered",
        json!({"note": "京东自营", "number": "JD 001", "link": "https://www.kuaidi100.com/"}),
    );
    assert_eq!(by_agent("PUT", "/api/progress", ordered.clone()).await.0, 200);
    assert_eq!(by_agent("PUT", "/api/progress", ordered).await.0, 200, "said again");
    assert_eq!(notes(&buyer).iter().filter(|k| *k == "step-ordered").count(), 1, "reminded once");
    let pack = |orders: Vec<usize>| json!({"orders": orders.iter().map(|n| json!({"chain": ALPHA, "order": at(*n)})).collect::<Vec<_>>()});
    assert_eq!(by_buyer("POST", "/api/parcels", pack(vec![1, 2])).await.0, 400, "not in the warehouse");
    for (n, w) in [(1, 900), (2, 700), (3, 600)] {
        assert_eq!(by_agent("PUT", "/api/progress", step(n, "stored", json!({"weight": w}))).await.0, 200);
    }
    let all = under_way(buyer_token.clone()).await;
    let o = all["orders"].as_array().unwrap().iter().find(|o| o["order"] == at(1).as_str()).unwrap().clone();
    assert_eq!(
        (
            o["steps"][0]["step"].as_str(),
            o["steps"][0]["note"].as_str(),
            o["steps"][0]["number"].as_str(),
            o["steps"][1]["weight"].as_u64()
        ),
        (Some("ordered"), Some("京东自营"), Some("JD 001"), Some(900)),
        "{o}"
    );
    assert!(o["storedUntil"].as_str().unwrap() > o["steps"][1]["at"].as_str().unwrap());

    // ------------------------------------------------ one parcel of two
    assert_eq!(call("POST", "/api/parcels".into(), other_token.clone(), pack(vec![1])).await.0, 404);
    assert_eq!(by_buyer("POST", "/api/parcels", pack(vec![1, 1])).await.0, 400);
    let (st, made) = by_buyer("POST", "/api/parcels", pack(vec![1, 2, 3])).await;
    assert_eq!(st, 200, "{made}");
    assert!(notes(&agent).contains(&"parcel".to_string()));
    assert_eq!(by_agent("POST", "/api/parcels", pack(vec![3])).await.0, 400, "in a parcel already");
    assert_eq!(by_agent("DELETE", "/api/progress", step(3, "stored", json!({}))).await.0, 400, "packed");
    assert_eq!(
        call(
            "DELETE",
            format!("/api/parcels/{}", made["number"].as_str().unwrap()),
            other_token.clone(),
            Value::Null
        )
        .await
        .0,
        404
    );
    assert_eq!(
        by_buyer("DELETE", &format!("/api/parcels/{}", made["number"].as_str().unwrap()), Value::Null)
            .await
            .0,
        200,
        "taken apart"
    );
    assert_eq!(
        by_agent("DELETE", "/api/progress", step(3, "stored", json!({}))).await.0,
        200,
        "a step taken back"
    );
    let (_, made) = by_buyer("POST", "/api/parcels", pack(vec![1, 2])).await;
    let parcel = made["number"].as_str().unwrap().to_string();

    // The freight, quoted for this parcel: 1.7 kg at the rate promised is 17 + 3 × 6.5.
    let freight_quote = |n: u32, amount: u128| {
        let block = format!(
            "item freight{n}\ncategory services/shipping\naccount {agent}\nproof waybill\nlimit 1\nquote {number}\nship-to US\nstage freight\nweight 1700\nparcel {parcel}"
        );
        Spec {
            nonce: 10 + n as u64,
            amount,
            ..spec(ALPHA, &seller, &goods("国际运费 · 寄往美国", "国际快递。", &block, &[]))
        }
    };
    let dear = post_listing(&a, &freight_quote(1, 50_000_000), 109);
    set_latest(&a, 109);
    let quote_of = |hash: String| {
        let (srv, path) = (&srv, format!("/api/quotes?ref={number}"));
        async move {
            srv.get(&path).await.1["quotes"]
                .as_array()
                .and_then(|l| l.iter().find(|q| q["termsHash"] == hash.as_str()).cloned())
        }
    };
    wait("the freight quote", || async { quote_of(dear.terms_hash.clone()).await.is_some() }).await;
    let q = quote_of(dear.terms_hash.clone()).await.unwrap();
    assert_eq!(
        (
            q["price"].as_str(),
            q["agreed"]["price"].as_str(),
            q["agreed"]["expired"].as_bool(),
            q["parcelOrders"].as_u64()
        ),
        (Some("50"), Some("36.5"), Some(false), Some(2)),
        "{q}"
    );
    assert_eq!(
        by_buyer("DELETE", &format!("/api/parcels/{parcel}"), Value::Null).await.0,
        400,
        "the freight is quoted"
    );
    let fair = post_listing(&a, &freight_quote(2, 36_500_000), 110);
    open_order(&a, &at(7), &seller, &fair.terms_hash, 36_500_000, 111, true);
    set_latest(&a, 115);
    wait("the freight order", || async {
        under_way(buyer_token.clone()).await["orders"].as_array().is_some_and(|v| v.len() == 4)
    })
    .await;
    let q = quote_of(fair.terms_hash.clone()).await.unwrap();
    assert_eq!((q["order"].as_str(), q["payLink"].is_null()), (Some(at(7).as_str()), true), "paid once");
    assert!(q["state"]["status"].is_string(), "how that order stands, for the quote's card: {q}");
    let (st, both) = srv.get(&format!("/api/quotes?ref={no},{number}")).await;
    assert_eq!((st, both["quotes"].as_array().unwrap().len()), (200, 5), "several requests in one call");
    let sent = step(
        7,
        "sent",
        json!({"number": "EA123456789CN", "link": "https://t.17track.net/zh-cn#nums=EA123456789CN"}),
    );
    assert_eq!(by_agent("PUT", "/api/progress", sent).await.0, 200);
    let all = under_way(buyer_token.clone()).await;
    let f = all["orders"].as_array().unwrap().iter().find(|o| o["order"] == at(7).as_str()).unwrap().clone();
    assert_eq!(
        (f["kind"].as_str(), f["ship"]["parcel"].as_str(), f["steps"][0]["number"].as_str()),
        (Some("freight"), Some(parcel.as_str()), Some("EA123456789CN")),
        "{f}"
    );
    let p = &all["parcels"][0];
    assert_eq!(
        (
            p["number"].as_str(),
            p["orders"].as_array().unwrap().len(),
            p["quotes"].as_array().unwrap().len()
        ),
        (Some(parcel.as_str()), 2, 2),
        "{p}"
    );
    assert!(notes(&buyer).contains(&"step-sent".to_string()));

    // Lost on the way: only a parcel sent and not received, and it stands down when it turns up.
    assert_eq!(
        by_agent("PUT", "/api/progress", step(1, "lost", json!({}))).await.0,
        400,
        "a goods order is not sent by itself"
    );
    let steps = || async {
        let all = under_way(buyer_token.clone()).await;
        let f = all["orders"].as_array().unwrap().iter().find(|o| o["order"] == at(7).as_str()).unwrap().clone();
        f["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["step"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        by_agent("PUT", "/api/progress", step(7, "lost", json!({"note": "承运商确认丢失"}))).await.0,
        200
    );
    assert_eq!(steps().await, ["sent", "lost"]);
    assert!(notes(&buyer).contains(&"step-lost".to_string()));
    assert_eq!(by_agent("PUT", "/api/progress", step(7, "received", json!({}))).await.0, 200);
    assert_eq!(steps().await, ["sent", "received"]);
    assert_eq!(by_agent("PUT", "/api/progress", step(7, "lost", json!({}))).await.0, 400, "received already");
    assert_eq!(by_agent("DELETE", "/api/progress", step(7, "received", json!({}))).await.0, 200);

    // The same through an agent's token.
    let (_, tok) = by_agent("POST", "/api/me/tokens", json!({"label": "mcp"})).await;
    let path = srv.data().join("agent-token-2");
    std::fs::write(&path, tok["token"].as_str().unwrap()).unwrap();
    let got = mcp(
        &srv.base,
        &["--token-file".to_string(), path.to_str().unwrap().to_string()],
        vec![
            call_tool(1, "list_buying", json!({})),
            call_tool(
                2,
                "report_progress",
                json!({"chain": ALPHA, "order": at(7), "step": "customs", "note": "预计 2 天"}),
            ),
            call_tool(
                3,
                "report_progress",
                json!({"chain": ALPHA, "order": at(7), "step": "customs", "take_back": true}),
            ),
            call_tool(4, "read_screenshot", json!({"id": shot})),
            call_tool(5, "set_agent_terms", json!({"paused": true})),
            call_tool(6, "list_requests", json!({})),
            call_tool(7, "pack_parcel", json!({"orders": [{"chain": ALPHA, "order": at(1)}]})),
        ],
    )
    .await;
    assert_eq!(tool_json(&got[0])["orders"].as_array().unwrap().len(), 4);
    for i in [1, 2, 4, 5] {
        assert_eq!(got[i]["result"]["isError"], false, "{}", got[i]);
    }
    assert_eq!(
        (
            got[3]["result"]["content"][1]["type"].as_str(),
            got[3]["result"]["content"][1]["mimeType"].as_str()
        ),
        (Some("image"), Some("image/webp"))
    );
    assert_eq!(tool_json(&got[4])["terms"]["paused"], true);
    assert_eq!(got[6]["result"]["isError"], true, "packed already");

    // A closed order takes no more steps.
    event(&a, &at(3), "Closed(uint8,uint256,uint256,uint256,uint256)", &[1, 0, 25_000_000, 0, 0], 116);
    set_latest(&a, 120);
    wait("the closed order", || async {
        under_way(buyer_token.clone()).await["orders"]
            .as_array()
            .unwrap()
            .iter()
            .any(|o| o["order"] == at(3).as_str() && o["status"] == "closed")
    })
    .await;
    assert_eq!(by_agent("PUT", "/api/progress", step(3, "checked", json!({}))).await.0, 400);
}

/// An item in variants and freight tiers (spec §3.3): each combination is its own posting on
/// each chain, one review covers them all, a new price needs none, a combination the newest
/// posting drops goes, and stock is counted by variant whatever the freight.
#[tokio::test]
async fn variants_and_freight() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (account, token) = srv.sign_in(93).await;
    let seller = format!("0x{}", "9b".repeat(20));
    let red = srv.upload(&token, 51).await["sha256"].as_str().unwrap().to_string();
    let blue = srv.upload(&token, 52).await["sha256"].as_str().unwrap().to_string();
    let shape = "title 帆布鞋\noption 颜色=红|蓝";
    let mut nonce = 0;
    let mut one = |chain: u64, first: &str, part: &str, all: &str, more: &str, usdc: u128| {
        nonce += 1;
        let block = format!("item shoe0001\ncategory apparel/shoes\nship-from CN-GD\naccount {account}\n{shape}\npart {part}\nparts {all}\n{more}");
        Spec {
            nonce,
            amount: usdc * 1_000_000,
            ..spec(chain, &seller, &goods(first, "尺码偏大。", &block, &[(&red, "红.jpg"), (&blue, "蓝.jpg")]))
        }
    };
    let all = "1-1 2-1 1-2 2-2";
    let first = [
        ("帆布鞋 · 红", "1-1", "pic 1\nserves CN\nelsewhere ask", 30),
        ("帆布鞋 · 蓝", "2-1", "pic 2\nserves CN\nelsewhere ask", 28),
        ("帆布鞋 · 红 · 含运费 6 USDC", "1-2", "pic 1\nserves JP KR\npostage 6\nelsewhere ask", 36),
        ("帆布鞋 · 蓝 · 含运费 6 USDC", "2-2", "pic 2\nserves JP KR\npostage 6\nelsewhere ask", 34),
    ];
    let mut posted = Vec::new();
    for (title, part, more, usdc) in first {
        posted.push(post_listing(&a, &one(ALPHA, title, part, all, more, usdc), 101));
    }
    post_listing(&b, &one(BETA, "帆布鞋 · 红", "1-1", all, "pic 1\nserves CN\nelsewhere ask", 30), 101);
    set_latest(&a, 103);
    set_latest(&b, 103);
    srv.indexed(103, 103).await;
    let id = id_of(&seller, "shoe0001");
    let key = srv.pending_key(&id).await;
    let (_, waiting, _) = srv.cli(&["review", "list", "--status", "pending"]);
    assert_eq!(waiting.matches("shoe0001").count(), 1, "one review for all: {waiting}");
    assert!(srv.cli(&["review", "pass", &key]).0);
    wait("the item", || async { srv.item(&id).is_some() }).await;
    let it = srv.item(&id).unwrap();
    assert_eq!(
        (
            it["title"].as_str(),
            it["price"].as_str(),
            it["priceTo"].as_str(),
            it["options"].clone(),
            it["elsewhere"].as_str()
        ),
        (
            Some("帆布鞋"),
            Some("28"),
            Some("36"),
            json!([{"name": "颜色", "values": ["红", "蓝"]}]),
            Some("ask")
        ),
        "{it}"
    );
    let ids = |it: &Value| -> Vec<String> { it["parts"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap().to_string()).collect() };
    assert_eq!(ids(&it), ["1-1", "2-1", "1-2", "2-2"]);
    let part = |it: &Value, id: &str| it["parts"].as_array().unwrap().iter().find(|p| p["id"] == id).cloned().unwrap();
    let p = part(&it, "1-2");
    assert_eq!(
        (
            p["price"].as_str(),
            p["freight"].clone(),
            p["pic"].as_u64(),
            p["option"].as_str(),
            p["listings"].as_array().unwrap().len()
        ),
        (Some("36"), json!({"serves": ["JP", "KR"], "postage": "6"}), Some(1), Some("1"), 1),
        "{p}"
    );
    assert_eq!(part(&it, "1-1")["listings"].as_array().unwrap().len(), 2, "on both chains");
    assert_eq!(it["phases"][0]["price"], "28", "shown by the lowest price");

    // A new price for one combination: on sale at once, no new review, the others untouched.
    let cheaper = post_listing(&a, &one(ALPHA, "帆布鞋 · 蓝", "2-1", all, "pic 2\nserves CN\nelsewhere ask", 25), 104);
    set_latest(&a, 107);
    wait("the new price", || async { srv.item(&id).is_some_and(|i| i["price"] == "25") }).await;
    assert_eq!(ids(&srv.item(&id).unwrap()).len(), 4);
    assert!(srv.cli(&["review", "list", "--status", "pending"]).1.trim().is_empty());

    // Orders count by combination; the order carries the variant's words and its picture.
    let inst = order_at("d4");
    open_order(&a, &inst, &seller, &posted[3].terms_hash, 34_000_000, 108, true);
    set_latest(&a, 111);
    wait("the order", || async { srv.item(&id).is_some_and(|i| i["opened"] == 1) }).await;
    let o = srv.get(&format!("/api/orders?order={inst}")).await.1["orders"][0].clone();
    assert_eq!(
        (o["title"].as_str(), o["image"].as_str(), o["item"].as_str()),
        (Some("帆布鞋 · 蓝 · 含运费 6 USDC"), Some(blue.as_str()), Some(id.as_str())),
        "{o}"
    );
    let put = |body: Value| {
        let (http, url, token) = (srv.http.clone(), format!("{}/api/me/stock", srv.base), token.clone());
        async move {
            let r = http.put(url).bearer_auth(token).json(&body).send().await.unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap_or(Value::Null))
        }
    };
    let linked = srv
        .http
        .put(format!("{}/api/me/sellers/{seller}", srv.base))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(linked.status(), 200);
    assert_eq!(put(json!({"item": id, "left": 5})).await.0, 400, "which variant");
    assert_eq!(put(json!({"item": id, "option": "3", "left": 5})).await.0, 404);
    let (st, v) = put(json!({"item": id, "option": "2", "left": 5})).await;
    assert_eq!((st, v["opened"].as_u64()), (200, Some(1)), "both freight tiers of the blue one: {v}");

    // The seller gets the whole of it back to edit or copy; nobody else does.
    let (st, c) = srv.get_as(&format!("/api/me/items/{id}"), &token).await;
    assert_eq!(st, 200, "{c}");
    let parts: Vec<(String, String, u64)> = c["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["id"].as_str().unwrap().into(),
                p["price"].as_str().unwrap().into(),
                p["opened"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        parts,
        [
            ("1-1".into(), "30".into(), 0),
            ("1-2".into(), "36".into(), 0),
            ("2-1".into(), "25".into(), 0),
            ("2-2".to_string(), "34".to_string(), 1)
        ]
    );
    assert_eq!(
        (
            c["title"].as_str(),
            c["how"].as_str(),
            c["images"].as_array().unwrap().len(),
            c["chains"].clone()
        ),
        (Some("帆布鞋"), Some("physical"), 2, json!([ALPHA, BETA])),
        "{c}"
    );
    let (_, stranger) = srv.sign_in(94).await;
    assert_eq!(srv.get_as(&format!("/api/me/items/{id}"), &stranger).await.0, 404);

    // The last blue one goes in the tier for the mainland, and Eravon takes that posting down: the
    // tier for abroad shares the piece, so nothing is left of it either.
    assert_eq!(put(json!({"item": id, "option": "2", "left": 1})).await.0, 200);
    open_order(&a, &order_at("d5"), &seller, &cheaper.terms_hash, 25_000_000, 112, true);
    revoke(&a, &seller, &cheaper.terms_hash, 113);
    set_latest(&a, 116);
    wait("the tier taken down", || async {
        srv.item(&id).is_some_and(|i| ids(&i) == ["1-1", "1-2", "2-2"])
    })
    .await;
    // The item's own file, which get_item reads, is written after the catalog.
    wait("the item's own file", || async {
        std::fs::read_to_string(srv.data().join(format!("public/items/{id}.json"))).is_ok_and(|f| f.contains("\"optionOpened\": 2"))
    })
    .await;
    let blue_left = part(&srv.item(&id).unwrap(), "2-2");
    assert_eq!((&blue_left["opened"], &blue_left["optionOpened"]), (&json!(1), &json!(2)), "{blue_left}");
    let got = mcp(
        &srv.base,
        &[],
        vec![json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "get_item", "arguments": {"id": id}}})],
    )
    .await;
    let got: Value = serde_json::from_str(got.last().unwrap()["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    let got = &got["item"];
    let p = part(got, "2-2");
    assert!(p["left"] == 0 && p["soldOut"] == true && p["listings"][0]["payLink"].is_null(), "{p}");
    assert!(part(got, "1-1")["listings"][0]["payLink"].is_string());

    // The newest posting on the chain says what is offered: red alone, without tiers.
    post_listing(&a, &one(ALPHA, "帆布鞋 · 红", "1-1", "1-1", "pic 1\nserves CN", 31), 118);
    set_latest(&a, 121);
    wait("what was dropped", || async {
        srv.item(&id).is_some_and(|i| i["parts"].as_array().is_some_and(|p| p.len() == 1))
    })
    .await;
    let it = srv.item(&id).unwrap();
    assert_eq!(
        (it["price"].as_str(), it["elsewhere"].as_str(), it["opened"].as_u64()),
        (Some("31"), Some("no"), Some(2)),
        "{it}"
    );
    let (_, l) = srv.get(&format!("/api/seller/{seller}/listings")).await;
    assert_eq!(l.as_array().unwrap().iter().filter(|x| x["onSale"] == true).count(), 2, "one on each chain");
    assert!(l[0]["expiry"].is_string() && l[0]["itemTitle"] == "帆布鞋");
}

/// A shop's own goods after the sale and before the next (spec §5.5, §5.6, §5.13): the shop
/// reports an ordinary order's progress, whoever proved the buyer address reads all of it and
/// anyone else only how far it is; an offer in an enquiry is quoted and found by its number;
/// buyers hear of new, cheaper and restocked goods, the shop of what is about to expire.
#[tokio::test]
async fn own_orders_offers_and_reminders() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (shop, shop_token) = srv.sign_in(95).await;
    let (buyer, buyer_token) = srv.sign_in(96).await;
    let (_, other) = srv.sign_in(97).await;
    let seller = format!("0x{}", "9c".repeat(20));
    let pic = srv.upload(&shop_token, 61).await["sha256"].as_str().unwrap().to_string();
    let linked = srv
        .http
        .put(format!("{}/api/me/sellers/{seller}", srv.base))
        .bearer_auth(&shop_token)
        .send()
        .await
        .unwrap();
    assert_eq!(linked.status(), 200);
    let block = |item: &str, more: &str| format!("item {item}\ncategory home/tableware\nship-from CN-GD\naccount {shop}\n{more}serves CN");
    let mut nonce = 0;
    let mut one = |item: &str, title: &str, more: &str, usdc: u128| {
        nonce += 1;
        Spec {
            nonce,
            amount: usdc * 1_000_000,
            ..spec(ALPHA, &seller, &goods(title, "白瓷。", &block(item, more), &[(&pic, "图.jpg")]))
        }
    };
    let cup = post_listing(&a, &one("cup00001", "茶杯", "limit 1\n", 25), 101);
    set_latest(&a, 103);
    srv.indexed(103, 100).await;
    let cup_id = id_of(&seller, "cup00001");
    let key = srv.pending_key(&cup_id).await;
    assert!(srv.cli(&["review", "pass", &key]).0);
    wait("the cup", || async { srv.item(&cup_id).is_some() }).await;

    // The buyer saves the cup, follows the shop, and has a browser to be told in.
    let put = |path: String, token: String, body: Value| {
        let (http, url) = (srv.http.clone(), format!("{}{path}", srv.base));
        async move {
            let r = http.put(url).bearer_auth(token).json(&body).send().await.unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap_or(Value::Null))
        }
    };
    assert_eq!(put(format!("/api/me/fav/{cup_id}"), buyer_token.clone(), Value::Null).await.0, 200);
    assert_eq!(put(format!("/api/me/follow/{seller}"), buyer_token.clone(), Value::Null).await.0, 200);
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(5)).unwrap();
        for (who, chat) in [(&buyer, 961), (&shop, 962)] {
            c.execute(
                "INSERT INTO telegram_links (account, chat, lang, created_at) VALUES (?, ?, 'zh', 1)",
                rusqlite::params![who, chat],
            )
            .unwrap();
        }
        c.execute("INSERT INTO account_buyers (account, buyer, created_at) VALUES (?, ?, 1)", [&buyer, BUYER])
            .unwrap();
        c.execute("INSERT INTO proven_addresses (address, account, at) VALUES (?, ?, 1)", [BUYER, &buyer])
            .unwrap();
    }
    let notes = |who: String| {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        let mut st = c.prepare("SELECT kind FROM notes WHERE account = ? ORDER BY kind").unwrap();
        st.query_map([who], |r| r.get::<_, String>(0)).unwrap().map(|r| r.unwrap()).collect::<Vec<_>>()
    };

    // Its one piece is sold: the shop reports the sending.
    let inst = order_at("d5");
    open_order(&a, &inst, &seller, &cup.terms_hash, 25_000_000, 104, true);
    set_latest(&a, 107);
    wait("the order", || async { srv.item(&cup_id).is_some_and(|i| i["opened"] == 1) }).await;
    let step = |s: &str| json!({"chain": ALPHA, "order": inst, "step": s, "number": "SF1234567890", "link": "https://www.sf-express.com/x", "note": "顺丰"});
    assert_eq!(put("/api/progress".into(), other.clone(), step("shipped")).await.0, 403);
    assert_eq!(
        put("/api/progress".into(), shop_token.clone(), step("ordered")).await.0,
        400,
        "a shop's own goods are not bought first"
    );
    let (st, v) = put("/api/progress".into(), shop_token.clone(), step("shipped")).await;
    assert_eq!(st, 200, "{v}");
    let (_, o) = srv.get(&format!("/api/orders?order={inst}")).await;
    let steps = o["orders"][0]["steps"].as_array().unwrap().clone();
    assert_eq!(
        (steps.len(), steps[0]["step"].as_str(), steps[0].get("number")),
        (1, Some("shipped"), None),
        "how far it is, and no more: {o}"
    );
    let mine = srv.get_as("/api/buying", &buyer_token).await.1["orders"][0].clone();
    assert_eq!(
        (mine["kind"].as_str(), mine["role"].as_str(), mine["steps"][0]["number"].as_str()),
        (Some("own"), Some("buyer"), Some("SF1234567890")),
        "{mine}"
    );
    assert_eq!(srv.get_as("/api/buying", &shop_token).await.1["orders"][0]["role"], "seller");
    assert_eq!(srv.get_as("/api/buying", &other).await.1["orders"], json!([]));
    assert!(notes(buyer.clone()).contains(&"step-shipped".to_string()), "{:?}", notes(buyer.clone()));

    // Cheaper, back in stock (two may be sold, one was), and something new; then all three muted.
    wait("sold out", || async { srv.item(&cup_id).is_some_and(|i| i["limit"]["left"] == 0) }).await;
    post_listing(&a, &one("cup00001", "茶杯", "limit 3\n", 20), 108);
    set_latest(&a, 111);
    wait("told", || async {
        ["price-drop", "restock"].iter().all(|k| notes(buyer.clone()).iter().any(|x| x == k))
    })
    .await;
    post_listing(&a, &one("pot00001", "茶壶", "", 40), 112);
    set_latest(&a, 115);
    let pot_id = id_of(&seller, "pot00001");
    let key = srv.pending_key(&pot_id).await;
    assert!(srv.cli(&["review", "pass", &key]).0);
    wait("the new one told", || async { notes(buyer.clone()).iter().any(|x| x == "shop-new") }).await;
    let (st, v) = put("/api/me/notify".into(), buyer_token.clone(), json!({"off": ["watch"]})).await;
    assert_eq!((st, v["off"].clone()), (200, json!(["watch"])), "{v}");
    assert_eq!(
        put("/api/me/notify".into(), buyer_token.clone(), json!({"off": ["message"]})).await.0,
        400,
        "messages cannot be turned off one by one"
    );

    // An enquiry about the cup, answered with an offer the shop then posts.
    let (st, conv) = srv.post_json("/api/conversations", &buyer_token, json!({"item": cup_id})).await;
    assert_eq!(st, 200, "{conv}");
    let path = format!("/api/conversations/{}/offer", conv["id"]);
    let ask = json!({"qty": 2, "price": "38", "place": "CN-ZJ", "note": "两只一起寄"});
    assert_eq!(srv.post_json(&path, &buyer_token, ask.clone()).await.0, 403, "only the shop offers");
    assert_eq!(srv.post_json(&path, &shop_token, json!({"qty": 2, "price": "0"})).await.0, 400);
    let (st, v) = srv.post_json(&path, &shop_token, ask).await;
    assert_eq!(st, 200, "{v}");
    let number = v["ref"].as_str().unwrap().to_string();
    let (_, read) = srv.get_as(&format!("/api/conversations/{}", conv["id"]), &buyer_token).await;
    let card = &read["messages"][0]["request"];
    assert_eq!(
        (card["kind"].as_str(), card["qty"].as_u64(), card["country"].as_str()),
        (Some("offer"), Some(2), Some("CN-ZJ")),
        "{read}"
    );
    assert_eq!(srv.get_as("/api/requests", &shop_token).await.1, json!([]), "an offer is no request to answer");
    let q = post_listing(&a, &one("offer001", "茶杯 × 2", &format!("limit 1\nquote {number}\n"), 38), 116);
    set_latest(&a, 119);
    wait("the offer on chain", || async {
        srv.get(&format!("/api/quotes?ref={number}")).await.1["quotes"][0]["termsHash"] == q.terms_hash.as_str()
    })
    .await;
    assert!(srv.item(&id_of(&seller, "offer001")).is_none(), "never in the catalog");

    // Paid, and the case not open yet: the shop has the receipt, nothing is left to pay.
    let ask = || async { srv.get(&format!("/api/quotes?ref={number}")).await.1["quotes"][0].clone() };
    let before = ask().await;
    assert!(before["paid"] == false && before["payLink"].is_string(), "{before}");
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(5)).unwrap();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
        c.execute(
            "INSERT INTO receipts (chain, address, terms_hash, seller, account, open_by, at, sealed_at, nonce, body, paid_at) VALUES (?, ?, ?, ?, ?, ?, ?7, ?7, x'', x'', ?7)",
            rusqlite::params![
                ALPHA as i64,
                format!("0x{}", "e9".repeat(20)),
                q.terms_hash,
                seller,
                shop,
                now + 86_400,
                now
            ],
        )
        .unwrap();
    }
    let after = ask().await;
    assert!(after["paid"] == true && after["payLink"].is_null() && after["order"].is_null(), "{after}");
}

/// An order's receipt reaches the shop (spec §5.8): it takes the buyer's signature, may come before
/// the money, is the shop's when the price is at the address the server works out itself, is given
/// back to the buyer's key and nobody else, and is gone once the case opens.
#[tokio::test]
async fn receipts_reach_the_shop() {
    use base64::Engine;
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (shop, shop_token) = srv.sign_in(131).await;
    let (_, other) = srv.sign_in(132).await;
    let seller = format!("0x{}", "9d".repeat(20));
    let pic = srv.upload(&shop_token, 62).await["sha256"].as_str().unwrap().to_string();
    let block = format!("item vase0001\ncategory home/tableware\naccount {shop}");
    let posted = post_listing(&a, &spec(ALPHA, &seller, &goods("花瓶", "白瓷。", &block, &[(&pic, "图.jpg")])), 101);
    set_latest(&a, 103);
    srv.indexed(103, 100).await;
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(5)).unwrap();
        c.execute("INSERT INTO telegram_links (account, chat, lang, created_at) VALUES (?, 971, 'zh', 1)", [&shop])
            .unwrap();
    }

    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    // The address is the server's own working out, and what the buyer signs.
    let t: Value = {
        let (md, _) = build(&spec(ALPHA, &seller, &goods("花瓶", "白瓷。", &block, &[(&pic, "图.jpg")])));
        serde_json::from_str(md.lines().nth(1).unwrap()).unwrap()
    };
    let buyer = SigningKey::from_slice(&[0x5b; 32]).unwrap();
    let me = address_of(&buyer);
    let receipt = |open_by: u64, terms: &str, sig: Option<&str>| {
        let text = |sig: &str| {
            let doc = json!({"buyerKey": me, "buyerPayout": BUYER, "candidate": 0, "openBy": open_by, "prev": format!("0x{}", "00".repeat(20)),
                             "sig": sig, "termsHash": terms, "v": "eravon.receipt/1"});
            format!("eravon-receipt:{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(doc.to_string()))
        };
        if let Some(s) = sig {
            return text(s);
        }
        let case = akhuzan_market::receipts::case_id(t.as_object().unwrap(), &akhuzan_market::receipts::read(&text("")).unwrap()[0]).unwrap();
        let (s, rid) = buyer.sign_prehash_recoverable(&akhuzan_market::receipts::order_digest(ALPHA, &case).unwrap());
        text(&format!("0x{}{:02x}", hex(&s.to_bytes()), 27 + rid.to_byte()))
    };
    let hand = |text: String| {
        let (http, url) = (srv.http.clone(), format!("{}/api/receipts", srv.base));
        async move {
            let r = http.post(url).json(&json!({"receipt": text})).send().await.unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap_or(Value::Null))
        }
    };
    let good = receipt(now + 86_400, &posted.terms_hash, None);
    assert_eq!(hand("eravon-receipt:xx".into()).await.0, 400);
    assert_eq!(
        hand(receipt(now + 86_400, &format!("0x{}", "ab".repeat(32)), None)).await.0,
        404,
        "terms of no shop here"
    );
    assert_eq!(hand(good.clone()).await.0, 500, "a chain that does not answer is not an unpaid order");

    let forged = receipt(now + 86_400, &posted.terms_hash, Some(&format!("0x{}", "33".repeat(65))));
    assert_eq!(
        hand(forged).await,
        (
            400,
            json!({"error": {"code": "E_FORM", "message": "the receipt is not signed by the buyer it names"}})
        )
    );

    let order = akhuzan_market::receipts::address(t.as_object().unwrap(), &akhuzan_market::receipts::read(&good).unwrap()[0]).unwrap();
    known_case(
        &order,
        akhuzan_market::receipts::case_id(t.as_object().unwrap(), &akhuzan_market::receipts::read(&good).unwrap()[0]).unwrap(),
    );
    let fund_at = |order: &str, v: u128| {
        a.lock()
            .unwrap()
            .calls
            .insert((USDC_A.to_string(), format!("0x70a08231{}", pad(order))), format!("0x{}", word(v)));
    };
    let fund = |v: u128| fund_at(&order, v);
    // Too little there, or nothing: kept, and nothing the shop hears of.
    fund(24_999_999);
    assert_eq!(hand(good.clone()).await.0, 404, "the account has not said the seller key is its own");
    let linked = srv.http.put(format!("{}/api/me/sellers/{seller}", srv.base)).bearer_auth(&shop_token);
    assert_eq!(linked.send().await.unwrap().status(), 200);
    for _ in 0..2 {
        let (st, v) = hand(good.clone()).await;
        let o = &v["orders"][0];
        assert_eq!((st, o["state"].as_str(), o["kept"].as_bool()), (200, Some("unpaid"), Some(true)), "{v}");
        assert_eq!(o["got"], "24.999999", "what is there, for the page to say how much is missing");
    }
    let notes = || {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.query_row("SELECT COUNT(*) FROM notes WHERE kind = 'order-paid' AND account = ?", [&shop], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
    };
    let told = || async { srv.get(&format!("/api/receipts?order={order}")).await.1["told"].clone() };
    assert_eq!(srv.get_as("/api/me/receipts", &shop_token).await.1["receipts"], json!([]));
    assert_eq!((told().await, notes()), (json!([]), 0));
    // One whose buyer consents by a call on chain says so only by paying.
    let by_call = receipt(now + 86_401, &posted.terms_hash, Some(""));
    let at = akhuzan_market::receipts::address(t.as_object().unwrap(), &akhuzan_market::receipts::read(&by_call).unwrap()[0]).unwrap();
    fund_at(&at, 0);
    let v = hand(by_call).await.1;
    assert_eq!(
        (v["orders"][0]["state"].as_str(), v["orders"][0]["kept"].as_bool()),
        (Some("unpaid"), Some(false)),
        "{v}"
    );

    // A buyer left with the key alone asks for its receipts.
    let post = |path: &str, body: Value| {
        let (http, url) = (srv.http.clone(), format!("{}/api/receipts/{path}", srv.base));
        async move {
            let r = http.post(url).json(&body).send().await.unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap())
        }
    };
    let ask = |k: SigningKey| async move {
        let who = address_of(&k);
        let q = post("challenge", json!({"address": who})).await.1;
        let text = format!(
            "eravon.receipts/1\nsite:127.0.0.1\naddress:{who}\nnonce:{}\nexpires:{}",
            q["nonce"].as_str().unwrap(),
            q["expires"]
        );
        json!({"address": who, "nonce": q["nonce"], "expires": q["expires"], "sig": personal_sign(&k, &text)})
    };
    let q = ask(buyer.clone()).await;
    let want = |state: &str| json!({"receipts": [{"chain": ALPHA, "order": order, "receipt": good, "state": state}]});
    assert_eq!(post("fetch", q.clone()).await, (200, want("unpaid")));
    let stranger = ask(SigningKey::from_slice(&[0x5c; 32]).unwrap()).await;
    assert_eq!(post("fetch", stranger.clone()).await, (200, json!({"receipts": []})));
    let mut bad = stranger;
    bad["address"] = q["address"].clone();
    assert_eq!(post("fetch", bad).await.0, 400, "somebody else's signature");
    let mut late = q.clone();
    late["expires"] = json!(q["expires"].as_i64().unwrap() + 1);
    assert_eq!(post("fetch", late).await.0, 400);
    let mut next = q.clone();
    next["after"] = json!(format!("{ALPHA}:{order}"));
    assert_eq!(post("fetch", next).await.1["receipts"], json!([]), "the page after the last");

    // The money comes and nobody hands anything in again: the shop hears all the same.
    fund(25_000_000);
    wait("the shop hears of the money", || async { notes() == 1 }).await;
    assert_eq!(told().await, json!([order]));
    assert_eq!(post("fetch", q).await.1, want("told"));

    for _ in 0..2 {
        let (st, v) = hand(good.clone()).await;
        assert_eq!(
            (st, v["orders"][0]["state"].as_str(), v["orders"][0]["order"].as_str()),
            (200, Some("told"), Some(order.as_str())),
            "{v}"
        );
        assert_eq!(
            (v["orders"][0]["title"].as_str(), v["orders"][0]["price"].as_str()),
            (Some("花瓶"), Some("25")),
            "{v}"
        );
        assert!(v["orders"][0].get("receipt").is_none());
    }
    // Past the time to open: money to take back, or, with nothing paid, none.
    let old = receipt(now - 10, &posted.terms_hash, None);
    let at = akhuzan_market::receipts::address(t.as_object().unwrap(), &akhuzan_market::receipts::read(&old).unwrap()[0]).unwrap();
    for (paid, state) in [(25_000_000, "late"), (1, "late"), (0, "lapsed")] {
        fund_at(&at, paid);
        assert_eq!(hand(old.clone()).await.1["orders"][0]["state"], state);
    }

    // Kept past the time to open, in full or in part, while the money is there: for the buyer's key
    // alone. The rest is gone, and all of it after a year.
    let past = |id: u8, open_by: i64, part: u128| {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(5)).unwrap();
        let at = format!("0x{}", hex(&[id; 20]));
        fund_at(&at, part);
        c.execute(
            "INSERT INTO receipts SELECT chain, ?1, terms_hash, seller, account, ?2, at, sealed_at, nonce, body, NULL, 0, buyer FROM receipts WHERE address = ?3",
            rusqlite::params![at, open_by, order],
        )
        .unwrap();
        at
    };
    let (t0, year) = (now as i64, 365 * 86_400);
    let (stays, empty, old_one) = (past(0xe1, t0 - 1000, 1), past(0xe2, t0 - 1000, 0), past(0xe3, t0 - year - 60, 25_000_000));
    let q = ask(buyer.clone()).await;
    let rows = || {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        let mut st = c.prepare("SELECT address FROM receipts ORDER BY address").unwrap();
        let r = st.query_map([], |r| r.get::<_, String>(0)).unwrap().map(Result::unwrap).collect::<Vec<_>>();
        r
    };
    wait("only the one with money is left", || async {
        !rows().contains(&empty) && !rows().contains(&old_one)
    })
    .await;
    let got = post("fetch", q.clone()).await.1["receipts"].clone();
    let late: Vec<&str> = got
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["state"] == "late")
        .map(|r| r["order"].as_str().unwrap())
        .collect();
    assert_eq!((late, got.as_array().unwrap().len()), (vec![stays.as_str()], 2), "{got}");
    assert_eq!(
        srv.get(&format!("/api/receipts?order={stays}")).await.1["told"],
        json!([]),
        "the shop does not have it"
    );
    assert_eq!(srv.get_as("/api/me/receipts", &shop_token).await.1["receipts"].as_array().unwrap().len(), 1);
    // Taken back: gone at the next look, an hour later.
    fund_at(&stays, 0);
    rusqlite::Connection::open(srv.data().join("akhuzan-market.db"))
        .unwrap()
        .execute("UPDATE receipts SET looked_at = looked_at - 3600 WHERE address = ?", [&stays])
        .unwrap();
    wait("the money is taken back", || async { !rows().contains(&stays) }).await;

    // The buyer's page asks whether the shop has it, whoever handed it in; it learns that alone.
    let (st, v) = srv.get(&format!("/api/receipts?order={order},{BUYER}")).await;
    assert_eq!((st, v["told"].clone(), v.as_object().unwrap().len()), (200, json!([order]), 2), "{v}");
    for bad in ["", "?order=", "?order=0x12", "?buyer=x"] {
        assert_eq!(srv.get(&format!("/api/receipts{bad}")).await.0, 400, "{bad}");
    }

    let mine = srv.get_as("/api/me/receipts", &shop_token).await.1;
    assert_eq!(mine["receipts"].as_array().unwrap().len(), 1, "{mine}");
    assert_eq!(
        (mine["receipts"][0]["receipt"].as_str(), mine["receipts"][0]["order"].as_str()),
        (Some(good.as_str()), Some(order.as_str()))
    );
    assert_eq!(srv.get_as("/api/me/receipts", &other).await.1["receipts"], json!([]), "nobody else's");
    assert_eq!(srv.get("/api/me/receipts").await.0, 401);
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        assert_eq!(notes(), 1, "told once");
        let body: Vec<u8> = c.query_row("SELECT body FROM receipts", [], |r| r.get(0)).unwrap();
        assert!(!body.windows(15).any(|w| w == b"eravon-receipt:"), "sealed");
    }
    // Through the tools: a buyer's agent without an account, the shop's with its token.
    let told = tool_json(&mcp(&srv.base, &[], vec![call_tool(1, "hand_in_receipt", json!({"receipt": good}))]).await[0]);
    assert_eq!(told["orders"][0]["state"], "told", "{told}");
    assert_eq!(
        told["page"],
        format!("{}/en/orders.html#receipt={good}", srv.base),
        "what the person opens on a phone"
    );

    // Deployed and not opened yet, the money there: still the shop's to open. Then the ways an
    // order that never opens ends: taken back by the buyer, or refunded with the time run out.
    let status = |phase: u128, seats: u128| {
        let mut w = [0u128; 16];
        (w[0], w[1]) = (phase, seats);
        let mut st = a.lock().unwrap();
        st.code.insert(order.clone(), PROXY_CODE.into());
        st.calls.insert(
            (order.clone(), consts::selector("status()")),
            format!("0x{}", w.iter().map(|x| word(*x)).collect::<String>()),
        );
    };
    for (phase, seats, held, want) in [(0, 0, 25_000_000, "told"), (0, 0, 0, "refunded"), (4, 0, 0, "refunded"), (4, 1, 0, "opened")] {
        status(phase, seats);
        fund(held);
        let v = hand(good.clone()).await.1;
        assert_eq!(v["orders"][0]["state"], want, "phase {phase}, {seats} seats, {held}");
    }
    status(1, 1);
    open_order(&a, &order, &seller, &posted.terms_hash, 25_000_000, 104, true);
    set_latest(&a, 107);
    wait("the order opened", || async {
        srv.get_as("/api/me/receipts", &shop_token).await.1["receipts"] == json!([])
    })
    .await;
    assert_eq!(hand(good).await.1["orders"][0]["state"], "opened");
}

/// Eravon's page for this market's buyers hands in and fetches receipts from its own address, reads
/// refusals too, and gets nothing else of the interface; no other site gets that much.
#[tokio::test]
async fn receipts_from_eravons_page() {
    let (_a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let call = |m: reqwest::Method, path: &str, origin: &str| {
        let r = srv
            .http
            .request(m, format!("{}{path}", srv.base))
            .header("origin", origin)
            .header("content-type", "application/json")
            .body("{}");
        async move {
            let r = r.send().await.unwrap();
            let h = |k: &str| r.headers().get(k).map(|v| v.to_str().unwrap().to_string());
            (r.status().as_u16(), h("access-control-allow-origin"), h("access-control-allow-headers"))
        }
    };
    let (web, yes) = (Some(ERAVON_WEB.to_string()), Some("content-type".to_string()));
    use reqwest::Method;
    for path in ["/api/receipts", "/api/receipts/challenge", "/api/receipts/fetch"] {
        assert_eq!(call(Method::OPTIONS, path, ERAVON_WEB).await, (204, web.clone(), yes.clone()), "{path}");
        assert_eq!(call(Method::POST, path, ERAVON_WEB).await, (400, web.clone(), yes.clone()), "{path}");
        assert_eq!(call(Method::POST, path, "https://market.example.evil").await, (400, None, None), "{path}");
    }
    assert_eq!(call(Method::OPTIONS, "/api/me/receipts", ERAVON_WEB).await.1, None);
    assert_eq!(call(Method::POST, "/api/auth/challenge", ERAVON_WEB).await.1, None);
    let mut last = (0, None, None);
    for _ in 0..40 {
        last = call(Method::POST, "/api/receipts", ERAVON_WEB).await;
    }
    assert_eq!(last, (429, web, yes), "too many, and the page can read that");
}

/// Signing in on a phone (spec §5.1): the page opens an errand, the wallet app's browser signs, the
/// page with the secret is signed in once it brings the six digits shown there.
#[tokio::test]
async fn a_wallet_app_signs_for_the_browser() {
    let (_a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let post = |path: String, ip: &str, token: Option<&str>, body: Value| {
        let mut r = srv.http.post(format!("{}/api{path}", srv.base)).header("x-visitor", ip).json(&body);
        if let Some(t) = token {
            r = r.bearer_auth(t);
        }
        async move {
            let r = r.send().await.unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap())
        }
    };
    let (home, away) = ("203.0.113.5", "198.51.100.9");
    let key = SigningKey::from_slice(&[0x61; 32]).unwrap();
    let who = address_of(&key);

    let e = post("/auth/wallet".into(), home, None, json!({"lang": "en"})).await.1;
    let (id, secret) = (e["id"].as_str().unwrap().to_string(), e["secret"].clone());
    assert_eq!(e["url"], format!("{}/w/{id}", srv.base));
    let page = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap();
    let r = page.get(e["url"].as_str().unwrap()).send().await.unwrap();
    assert_eq!(r.headers()["location"], format!("/wallet.html?h={id}&l=en&f=").as_str());
    let to = |what: &str| format!("/auth/wallet/{id}/{what}");
    let take = json!({"secret": secret});
    assert_eq!(post(to("take"), home, None, take.clone()).await, (200, json!({"state": "waiting"})));

    let ask = || async {
        post(to("ask"), home, None, json!({"address": who})).await.1["message"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let sig = personal_sign(&key, &ask().await);
    let other = personal_sign(&SigningKey::from_slice(&[0x62; 32]).unwrap(), &ask().await);
    assert_eq!(
        post(to("sign"), home, None, json!({"signature": other})).await.1["error"]["code"],
        "E_FORBIDDEN"
    );
    assert_eq!(
        post(to("sign"), home, None, json!({"signature": sig})).await.0,
        404,
        "a text is good for one attempt"
    );
    let sig = personal_sign(&key, &ask().await);
    let (st, v) = post(to("sign"), home, None, json!({"signature": sig})).await;
    assert_eq!((st, &v["account"]), (200, &Value::Null), "{v}");
    // The same network says nothing of who it is: digits are wanted there too.
    assert_eq!(post(to("take"), home, None, take.clone()).await, (200, json!({"state": "code"})));
    let take = json!({"secret": secret, "code": v["code"]});

    assert_eq!(
        post(to("take"), home, None, json!({"secret": "00"})).await.0,
        404,
        "the page that opened it, no other"
    );
    let (st, v) = post(to("take"), away, None, take.clone()).await;
    assert_eq!((st, v["account"]["address"].as_str()), (200, Some(who.as_str())), "{v}");
    let token = v["token"].as_str().unwrap().to_string();
    assert_eq!(srv.get_as("/api/me", &token).await.0, 200);
    assert_eq!(post(to("take"), home, None, take).await.0, 404, "once");

    // Linking another address to the account signed in.
    let second = SigningKey::from_slice(&[0x63; 32]).unwrap();
    assert_eq!(post("/proofs/phone".into(), home, None, json!({})).await.0, 401);
    let e = post("/proofs/phone".into(), home, Some(&token), json!({})).await.1;
    let to = |what: &str| format!("/auth/wallet/{}/{what}", e["id"].as_str().unwrap());
    let q = post(to("ask"), home, None, json!({"address": address_of(&second)})).await.1;
    let text = q["message"].as_str().unwrap();
    assert!(text.contains("asks you to confirm that this address is yours"), "{text}");
    let s = post(to("sign"), home, None, json!({"signature": personal_sign(&second, text)})).await.1;
    assert_eq!(s["account"].as_str(), Some(who.as_str()), "the page says whose account it will be");
    let bare = post(to("take"), home, Some(&token), json!({"secret": e["secret"]})).await;
    assert_eq!(bare, (200, json!({"state": "code"})), "not linked without the digits");
    assert_eq!(srv.get_as("/api/me", &token).await.1["proven"], json!([]));
    let v = post(to("take"), home, Some(&token), json!({"secret": e["secret"], "code": s["code"]})).await.1;
    assert_eq!(
        (v["address"].as_str(), v["account"].as_str()),
        (Some(address_of(&second).as_str()), Some(who.as_str())),
        "{v}"
    );
    assert_eq!(srv.get_as("/api/me", &token).await.1["proven"], json!([address_of(&second)]));
}

/// The two halves of a phone's sign-in on two networks: the page with the secret is told that digits
/// are wanted, has five tries, and gets nothing without them.
#[tokio::test]
async fn a_wallet_app_on_another_network() {
    let (_a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let post = |path: String, ip: &str, body: Value| {
        let r = srv.http.post(format!("{}/api{path}", srv.base)).header("x-visitor", ip).json(&body);
        async move {
            let r = r.send().await.unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap())
        }
    };
    let (home, away) = ("203.0.113.6", "198.51.100.10");
    let key = SigningKey::from_slice(&[0x64; 32]).unwrap();
    let who = address_of(&key);
    for guess in [false, true] {
        let e = post("/auth/wallet".into(), home, json!({"from": "grok"})).await.1;
        let (id, secret) = (e["id"].as_str().unwrap().to_string(), e["secret"].clone());
        let to = |what: &str| format!("/auth/wallet/{id}/{what}");
        let text = post(to("ask"), away, json!({"address": who})).await.1["message"].as_str().unwrap().to_string();
        let v = post(to("sign"), away, json!({"signature": personal_sign(&key, &text)})).await.1;
        let code = v["code"].as_str().unwrap().to_string();
        assert!(code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()), "{code}");
        assert_eq!(post(to("take"), home, json!({"secret": secret})).await, (200, json!({"state": "code"})));
        assert_eq!(
            post(to("take"), home, json!({"secret": "00", "code": code})).await.0,
            404,
            "digits without the secret"
        );
        let wrong = if code == "000000" { "000001" } else { "000000" };
        for n in 1..=if guess { 5 } else { 1 } {
            let st = post(to("take"), home, json!({"secret": secret, "code": wrong})).await.0;
            assert_eq!(st, if n < 5 { 403 } else { 404 }, "try {n}");
        }
        let (st, v) = post(to("take"), home, json!({"secret": secret, "code": code})).await;
        if guess {
            assert_eq!(st, 404, "five tries and no more");
        } else {
            assert_eq!((st, v["account"]["address"].as_str()), (200, Some(who.as_str())), "{v}");
        }
    }
}

/// A node behind the log index (spec §4.1): an order's code is read at the block being settled,
/// so the node that has not reached it cannot answer "no code" and have the order dropped for
/// good; once it catches up the order is there.
#[tokio::test]
async fn a_node_behind_the_logs() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (seller, token) = srv.sign_in(33).await;
    let pic = srv.upload(&token, 12).await["sha256"].as_str().unwrap().to_string();
    let id = id_of(&seller, "vase0001");
    let p = post_listing(
        &a,
        &spec(
            ALPHA,
            &seller,
            &goods("花瓶", "青瓷。", "item vase0001\ncategory home/tableware", &[(&pic, "图.jpg")]),
        ),
        101,
    );
    set_latest(&a, 103);
    srv.indexed(103, 100).await;
    let key = srv.pending_key(&id).await;
    assert!(srv.cli(&["review", "pass", &key]).0);
    wait("the vase", || async { srv.item(&id).is_some() }).await;

    // The order opens in block 104 and settles at 105, while the node's state stops at 102.
    let inst = order_at("e7");
    a.lock().unwrap().behind = 5;
    open_order(&a, &inst, &seller, &p.terms_hash, 25_000_000, 104, true);
    set_latest(&a, 107);
    srv.indexed(107, 100).await;
    let mine = || async { srv.get(&format!("/api/orders?seller={seller}")).await.1["orders"].clone() };
    // Several rounds pass with the node behind: the order is not shown, and not given up on.
    tokio::time::sleep(std::time::Duration::from_millis(3500)).await;
    assert_eq!(mine().await, json!([]));
    // The node catches up: the order is read, settled.
    a.lock().unwrap().behind = 0;
    wait("the order once the node has caught up", || async {
        mine().await.as_array().is_some_and(|o| o.len() == 1)
    })
    .await;
    let o = mine().await[0].clone();
    assert_eq!(
        (o["order"].as_str(), o["status"].as_str(), o["settling"].as_bool()),
        (Some(inst.as_str()), Some("opened"), Some(false)),
        "{o}"
    );
}

/// Live readings (spec §5.11): each chain's steps in dollars to six places and the block
/// interval; a chain without a feed gives wei alone, an OP Stack chain
/// adds the data fee, and a chain whose oracle is silent is left out.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chains_live() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (b, b_url) = start_mock(BETA, true).await;
    let word = |n: u128| format!("{n:064x}");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as u128;
    // Alpha's feed: $2,000 an ETH with eight decimals, updated now.
    {
        let mut st = a.lock().unwrap();
        st.calls.insert(
            (FEED.into(), "0xfeaf968c".into()),
            format!("0x{}{}{}{}{}", word(7), word(200_000_000_000), word(now), word(now), word(7)),
        );
        st.calls.insert((FEED.into(), "0x313ce567".into()), format!("0x{}", word(8)));
    }
    let srv = start(&a_url, &b_url).await;
    // Beta's oracle has not answered yet: alpha alone is served.
    let live = poll("alpha's reading", || async {
        let (st, v) = srv.get("/api/chains/live").await;
        (st == 200 && v["chains"].as_array().is_some_and(|c| !c.is_empty())).then_some(v)
    })
    .await;
    let chains = live["chains"].as_array().unwrap();
    assert_eq!(chains.len(), 1, "{live}");
    let al = &chains[0];
    assert_eq!(
        (al["chain"].as_u64(), al["block"].as_u64(), al["blockMs"].as_u64()),
        (Some(ALPHA), Some(100), Some(12_000)),
        "{al}"
    );
    assert_eq!(
        (al["gasWei"].as_str(), al["ethUsd"].as_str(), al["l1"].as_bool()),
        (Some("1100000000"), Some("2000.00"), Some(false))
    );
    // 62,300 gas at 1.1 gwei is 0.00006853 ETH: $0.137060 at $2,000. Opening is two transactions.
    assert_eq!(al["steps"]["pay"], json!({"by": "buyer", "txs": 1, "wei": "68530000000000", "usd": "0.137060"}));
    assert_eq!(
        al["steps"]["open"],
        json!({"by": "seller", "txs": 2, "wei": "3289000000000000", "usd": "6.578000"})
    );
    for k in ["confirm", "post", "claim"] {
        assert!(
            al["steps"][k]["usd"]
                .as_str()
                .is_some_and(|u| u.split('.').nth(1).is_some_and(|d| d.len() == 6)),
            "{k}: {al}"
        );
    }
    assert!(live["now"].as_str().is_some() && al["at"].as_str().is_some());

    // Beta's oracle answers: the data fee is on the line through its two readings, and
    // without a feed the cost is given in wei alone.
    {
        let mut st = b.lock().unwrap();
        let oracle = "0x420000000000000000000000000000000000000f".to_string();
        st.calls
            .insert((oracle.clone(), format!("0xf1c7a58b{}", word(256))), format!("0x{}", word(1_000_000_000)));
        st.calls
            .insert((oracle, format!("0xf1c7a58b{}", word(4096))), format!("0x{}", word(16_360_000_000)));
    }
    let both = poll("beta's reading", || async {
        let (_, v) = srv.get("/api/chains/live").await;
        (v["chains"].as_array().is_some_and(|c| c.len() == 2)).then_some(v)
    })
    .await;
    let be = &both["chains"][1];
    assert_eq!(
        (be["chain"].as_u64(), be["l1"].as_bool(), be["ethUsd"].is_null()),
        (Some(BETA), Some(true), true),
        "{be}"
    );
    // 188 bytes of transaction: 1 gwei less 68 bytes at 4,000,000 wei a byte.
    assert_eq!(be["steps"]["pay"], json!({"by": "buyer", "txs": 1, "wei": "68530728000000", "usd": null}));

    // Asked again with the tag it was given, the answer is 304 until a new round is read.
    let res = srv.http.get(format!("{}/api/chains/live", srv.base)).send().await.unwrap();
    let tag = res.headers()["etag"].to_str().unwrap().to_string();
    let again = srv
        .http
        .get(format!("{}/api/chains/live", srv.base))
        .header("if-none-match", &tag)
        .send()
        .await
        .unwrap();
    assert!(again.status() == 304 || again.headers()["etag"].to_str().unwrap() != tag);

    // The command line reads the same chains once.
    let (ok, out, _) = srv.cli(&["chains"]);
    assert!(ok && out.contains("pay      buyer   $0.137060") && out.contains("68530728000000 wei"), "{out}");
    let (ok, out, _) = srv.cli(&["chains", "--json"]);
    assert!(
        ok && out.lines().count() == 2 && out.lines().all(|l| serde_json::from_str::<Value>(l).is_ok()),
        "{out}"
    );
}

#[tokio::test]
async fn stock_and_sold_out() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (account, token) = srv.sign_in(91).await;
    let (nosy, stranger) = srv.sign_in(92).await;
    let seller = format!("0x{}", "9a".repeat(20));
    let pic = srv.upload(&token, 41).await["sha256"].as_str().unwrap().to_string();
    let block = |item: &str, limit: u64| format!("item {item}\ncategory home/tableware\naccount {account}\nlimit {limit}");
    // One piece of the cup, two of the pot.
    let cup = post_listing(
        &a,
        &spec(ALPHA, &seller, &goods("茶杯", "白瓷。", &block("cup00001", 1), &[(&pic, "图.jpg")])),
        101,
    );
    let pot = post_listing(
        &a,
        &Spec {
            nonce: 2,
            ..spec(ALPHA, &seller, &goods("茶壶", "紫砂。", &block("pot00001", 2), &[(&pic, "图.jpg")]))
        },
        101,
    );
    set_latest(&a, 103);
    srv.indexed(103, 100).await;
    let (cup_id, pot_id) = (id_of(&seller, "cup00001"), id_of(&seller, "pot00001"));
    for id in [&cup_id, &pot_id] {
        let key = srv.pending_key(id).await;
        assert!(srv.cli(&["review", "pass", &key]).0);
    }
    wait("both items", || async { srv.item(&cup_id).is_some() && srv.item(&pot_id).is_some() }).await;
    let it = srv.item(&cup_id).unwrap();
    assert_eq!(
        (it["opened"].as_u64(), it["soldOut"].as_bool(), it["limit"]["left"].as_u64()),
        (Some(0), Some(false), Some(1)),
        "{it}"
    );

    // The seller's own count of pieces left: set by the account its key and it name each other.
    let put = |token: &str, body: Value| {
        let (http, url, token) = (srv.http.clone(), format!("{}/api/me/stock", srv.base), token.to_string());
        async move {
            let r = http.put(url).bearer_auth(token).json(&body).send().await.unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap_or(Value::Null))
        }
    };
    assert_eq!(put(&token, json!({"item": pot_id, "left": 5})).await.0, 403, "the key is not linked yet");
    assert_eq!(
        srv.http
            .put(format!("{}/api/me/sellers/{seller}", srv.base))
            .bearer_auth(&token)
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    assert_eq!(put(&stranger, json!({"item": pot_id, "left": 5})).await.0, 403);
    // Saying that somebody else's key is one's own takes no proof, and opens nothing: not the
    // stock, not what the seller wrote, not word of the shop's orders.
    let claim = srv.http.put(format!("{}/api/me/sellers/{seller}", srv.base)).bearer_auth(&stranger);
    assert_eq!(claim.send().await.unwrap().status(), 200);
    assert_eq!(put(&stranger, json!({"item": pot_id, "left": 99})).await.0, 403);
    assert_eq!(srv.get_as(&format!("/api/me/items/{pot_id}"), &stranger).await.0, 404);
    assert_eq!(srv.get_as(&format!("/api/me/items/{pot_id}"), &token).await.0, 200);
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        for (who, chat) in [(&account, 961), (&nosy, 962)] {
            c.execute(
                "INSERT INTO telegram_links (account, chat, lang, created_at) VALUES (?, ?, 'zh', 1)",
                rusqlite::params![who, chat],
            )
            .unwrap();
        }
    }
    assert_eq!(put(&token, json!({"item": "nope", "left": 5})).await.0, 404);
    assert_eq!(put(&token, json!({"item": pot_id, "left": 100_001})).await.0, 400);
    let (st, v) = put(&token, json!({"item": pot_id, "left": 5})).await;
    assert_eq!((st, v["left"].as_u64(), v["opened"].as_u64()), (200, Some(5), Some(0)), "{v}");
    let stock_file = srv.data().join("public").join("stock.json");
    let stock = || serde_json::from_slice::<Value>(&std::fs::read(&stock_file).unwrap_or_default()).unwrap_or(Value::Null);
    wait("stock.json", || async { stock()["stock"][&pot_id]["left"] == 5 }).await;
    let item = |id: String| {
        let base = srv.base.clone();
        async move { tool_json(&mcp(&base, &[], vec![call_tool(1, "get_item", json!({"id": id}))]).await[0])["item"].clone() }
    };
    let it = item(pot_id.clone()).await;
    assert_eq!(
        (it["left"].as_u64(), it["soldOut"].as_bool(), it.get("limit")),
        (Some(5), Some(false), None),
        "one number, the one that counts: {it}"
    );
    assert!(it["phases"][0]["listings"][0]["payLink"].is_string());
    assert_eq!(stock()["format"], "akhuzan.market.stock/1");
    assert_eq!(stock()["stock"][&pot_id]["opened"], 0);
    assert!(stock()["stock"].get(&cup_id).is_none());

    // One order each. The cup's limit is used up; it is still on sale until taken down.
    open_order(&a, &order_at("c1"), &seller, &cup.terms_hash, 25_000_000, 104, true);
    open_order(&a, &order_at("c2"), &seller, &pot.terms_hash, 25_000_000, 104, true);
    set_latest(&a, 107);
    wait("the orders counted", || async {
        srv.item(&cup_id).is_some_and(|i| i["opened"] == 1) && srv.item(&pot_id).is_some_and(|i| i["opened"] == 1)
    })
    .await;
    let it = srv.item(&cup_id).unwrap();
    assert_eq!((it["limit"]["left"].as_u64(), it["soldOut"].as_bool()), (Some(0), Some(false)));
    assert!(it["phases"][0]["listings"][0]["payLink"].is_string());

    // Both taken down. The cup had sold its one piece: it stays, sold out, with nothing to
    // pay through. The pot had a piece left: it is gone, as any item taken down is.
    revoke(&a, &seller, &cup.terms_hash, 108);
    revoke(&a, &seller, &pot.terms_hash, 108);
    set_latest(&a, 111);
    wait("the pot gone", || async { srv.item(&pot_id).is_none() }).await;
    let it = srv.item(&cup_id).expect("the sold-out cup stays");
    assert_eq!((it["soldOut"].as_bool(), it["opened"].as_u64()), (Some(true), Some(1)), "{it}");
    assert!(it["phases"][0]["listings"][0]["payLink"].is_null());
    // The catalog still re-derives from the chain, sold-out item and all.
    let cfg = Config::parse(&srv.cfg_text).unwrap();
    let path = srv.data().join("public/catalog.json");
    wait("a settled catalog", || async {
        let before = std::fs::read(&path).unwrap();
        tokio::time::sleep(Duration::from_millis(1500)).await;
        before == std::fs::read(&path).unwrap()
    })
    .await;
    assert!(akhuzan_market::verify::run(&cfg, path.to_str().unwrap(), false).await.unwrap());

    // The seller's number can be taken away again.
    let (st, _) = put(&token, json!({"item": cup_id, "left": 0})).await;
    assert_eq!(st, 200);
    wait("the cup's stock", || async { stock()["stock"][&cup_id]["left"] == 0 }).await;
    assert_eq!(stock()["stock"][&cup_id]["opened"], 1, "the orders opened when it was set");
    // What an AI is told of it is what the page shows: out of stock, no payment link, and no other count.
    let it = item(cup_id.clone()).await;
    assert_eq!(
        (it["left"].as_u64(), it["soldOut"].as_bool(), it.get("limit")),
        (Some(0), Some(true), None),
        "{it}"
    );
    assert!(it["phases"][0]["listings"].as_array().unwrap().iter().all(|l| l["payLink"].is_null()), "{it}");
    let src = it["images"][0]["url"].as_str().unwrap().to_string();
    assert_eq!(src, format!("{}/img/{pic}.jpg", srv.base));
    assert_eq!(srv.http.get(&src).send().await.unwrap().status(), 200, "the picture is there");
    assert_eq!(put(&token, json!({"item": cup_id, "left": null})).await.0, 200);
    wait("the number gone", || async { stock()["stock"].get(&cup_id).is_none() }).await;

    // A listing may make a buyer wait three days for its case to open, no longer (the first
    // phase: `series_and_orders` has later ones that open when the phase before has ended).
    let listed = |open_window: u64, nonce: u64, item: &str, at: u64| {
        post_listing(
            &a,
            &Spec {
                nonce,
                open_window,
                ..spec(ALPHA, &seller, &goods("慢开案", "试。", &block(item, 1), &[(&pic, "图.jpg")]))
            },
            at,
        )
    };
    let slow = listed(akhuzan_market::consts::OPEN_WINDOW_MAX + 1, 3, "slow0001", 112);
    let fine = listed(akhuzan_market::consts::OPEN_WINDOW_MAX, 4, "fine0001", 112);
    set_latest(&a, 115);
    let result_of = |terms: String| {
        let (http, url) = (srv.http.clone(), format!("{}/api/seller/{seller}/listings", srv.base));
        async move {
            let v: Value = http.get(url).send().await.unwrap().json().await.unwrap_or(Value::Null);
            let list = v.as_array().cloned().or_else(|| v["listings"].as_array().cloned()).unwrap_or_default();
            list.iter()
                .find(|x| x["termsHash"] == terms.as_str())
                .map(|x| x["review"]["result"].as_str().unwrap_or_default().to_string())
        }
    };
    wait("both read", || async {
        result_of(slow.terms_hash.clone()).await.is_some() && result_of(fine.terms_hash.clone()).await.is_some()
    })
    .await;
    assert_eq!(result_of(slow.terms_hash.clone()).await.as_deref(), Some("invalid"));
    let (_, ls) = srv.get(&format!("/api/seller/{seller}/listings")).await;
    let codes = ls.as_array().unwrap().iter().find(|x| x["termsHash"] == slow.terms_hash.as_str()).unwrap()["review"]["codes"].clone();
    assert_eq!(codes, json!(["M-OPEN"]));
    assert_eq!(result_of(fine.terms_hash.clone()).await.as_deref(), Some("pending"));
    // The shop heard of its orders; the one that only claimed its key did not.
    let told = |who: &str| -> i64 {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        c.query_row("SELECT COUNT(*) FROM notes WHERE account = ? AND kind LIKE 'order%'", [who], |r| r.get(0))
            .unwrap()
    };
    wait("the shop told of an order", || async { told(&account) > 0 }).await;
    assert_eq!(told(&nosy), 0);
}

/// Promotion: anyone registers as a promoter and gets a link; accounts that arrive by it keep
/// the promoter; a seller key bound to such an account owes the promoter a client note once
/// the guild's declaration is recorded, and only once. None of it shows in the catalog.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn promotion() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (seller, token) = srv.sign_in(21).await;
    let (promoter, ptoken) = srv.sign_in(22).await;
    let (shop, stoken) = srv.sign_in(23).await;
    let (promoter2, p2token) = srv.sign_in(24).await;
    let (shop2, s2token) = srv.sign_in(25).await;
    let (seller2, token2) = srv.sign_in(26).await;
    let call = |method: reqwest::Method, path: &str, token: &str, body: Option<Value>| {
        let (http, url, token) = (srv.http.clone(), format!("{}{path}", srv.base), token.to_string());
        async move {
            let mut rb = http.request(method, url).bearer_auth(token);
            if let Some(b) = body {
                rb = rb.json(&b);
            }
            let res = rb.send().await.unwrap();
            (res.status().as_u16(), res.json::<Value>().await.unwrap_or(Value::Null))
        }
    };
    use reqwest::Method as M;

    // Registering gives the promoter its own record and nothing public.
    let (st, v) = call(M::GET, "/api/me/promoter", &ptoken, None).await;
    assert_eq!((st, v["promoter"].is_null()), (200, true));
    let (st, v) = call(
        M::PUT,
        "/api/me/promoter",
        &ptoken,
        Some(json!({"address": promoter.to_uppercase().replace("0X", "0x")})),
    )
    .await;
    assert_eq!(st, 200, "{v}");
    assert_eq!(
        (
            v["promoter"]["address"].as_str(),
            v["promoter"]["sellers"].as_i64(),
            v["promoter"]["declarations"].as_array().map(Vec::len)
        ),
        (Some(promoter.as_str()), Some(0), Some(0))
    );
    let (st, v) = call(M::PUT, "/api/me/promoter", &p2token, Some(json!({"address": promoter}))).await;
    assert_eq!((st, v["error"]["code"].as_str()), (403, Some("E_FORBIDDEN")), "somebody else's: {v}");
    let (st, _) = call(M::PUT, "/api/me/promoter", &p2token, Some(json!({"address": "0x12"}))).await;
    assert_eq!(st, 400);
    let (st, _) = call(M::PUT, "/api/me/promoter", &p2token, Some(json!({"address": promoter2}))).await;
    assert_eq!(st, 200);

    // A shop arrives by the promoter's link (kept once), binds its seller key and lists. The
    // listing says nothing of a promoter.
    let (_, v) = call(M::PUT, "/api/me/records", &stoken, Some(json!({"referredBy": promoter}))).await;
    assert_eq!(v["referredBy"], promoter.as_str());
    let (_, v) = call(M::PUT, "/api/me/records", &stoken, Some(json!({"referredBy": promoter2}))).await;
    assert_eq!(v["referredBy"], promoter.as_str(), "the first link stays");
    let (st, _) = call(M::PUT, &format!("/api/me/sellers/{seller}"), &stoken, None).await;
    assert_eq!(st, 200);
    let pic = srv.upload(&token, 9).await["sha256"].as_str().unwrap().to_string();
    let vase = goods(
        "花瓶",
        "高 20 厘米。",
        &format!("item vase0001\ncategory home/tableware\naccount {shop}"),
        &[(&pic, "瓶.jpg")],
    );
    let vase_posted = post_listing(&a, &spec(ALPHA, &seller, &vase), 101);
    set_latest(&a, 104);
    srv.indexed(104, 100).await;
    let vase_id = id_of(&seller, "vase0001");
    let key = srv.pending_key(&vase_id).await;
    // No declaration recorded yet: nothing is owed.
    let (ok, out, err) = srv.cli(&["review", "pass", &key]);
    assert!(ok && !out.contains("queued"), "{out}{err}");
    wait("the item", || async { srv.item(&vase_id).is_some() }).await;
    let (ok, out, _) = srv.cli(&["referrer", "list"]);
    assert!(
        ok && out
            .lines()
            .any(|l| l.contains(&promoter) && l.contains("promoter") && l.contains("pending") && l.contains("1 seller(s) trading")),
        "{out}"
    );

    // The guild posts its declaration and records it: the seller is the promoter's client.
    let declare = |who: &str, id: String| {
        srv.cli(&[
            "referrer",
            "declare",
            who,
            "--chain",
            &ALPHA.to_string(),
            "--id",
            &id,
            "--bps",
            "2000",
            "--client-days",
            "90",
            "--from",
            "2026-11-01T00:00:00Z",
            "--until",
            "2099-12-31T00:00:00Z",
            "--tx",
            &format!("0x{}", "d1".repeat(32)),
        ])
    };
    let (ok, out, err) = declare(&promoter, decl("ab"));
    assert!(ok && out.contains("declared"), "{out}{err}");
    let notes = || async { srv.admin_get("/admin/referrals?status=all").await.as_array().cloned().unwrap_or_default() };
    wait("the promoter's client note", || async {
        notes()
            .await
            .iter()
            .any(|n| n["declaration"] == decl("ab").as_str() && n["client"] == seller.as_str() && n["referrer"] == promoter.as_str() && n["bps"] == 2000)
    })
    .await;
    let (_, v) = call(M::GET, "/api/me/promoter", &ptoken, None).await;
    assert_eq!(
        (v["promoter"]["sellers"].as_i64(), v["promoter"]["declarations"][0]["bps"].as_u64()),
        (Some(1), Some(2000))
    );
    assert_eq!(
        (
            v["promoter"]["accounts"].as_i64(),
            v["promoter"]["orders"].as_u64(),
            v["promoter"]["due"].as_str()
        ),
        (Some(1), Some(0), Some("0")),
        "{v}"
    );
    assert_eq!(v["promoter"]["declarations"][0]["tx"], format!("0x{}", "d1".repeat(32)).as_str());
    // What is declared can no longer be withdrawn (nor moved: `promoters_prove_their_address`).
    let (st, _) = call(M::DELETE, "/api/me/promoter", &ptoken, None).await;
    assert_eq!(st, 400);

    // The catalog names no promoter, and re-derives for anyone.
    let cat = srv.catalog();
    assert!(cat["referrers"].as_array().unwrap().iter().all(|r| r["address"] != promoter.as_str()));
    assert!(cat["sellers"].as_array().unwrap().iter().find(|s| s["address"] == seller.as_str()).unwrap()["referrer"].is_null());
    assert!(!cat.to_string().contains(&promoter[2..]));

    // Once only. The same seller key under another account that arrived by another promoter's
    // link earns that promoter nothing; a seller key of its own does.
    let (ok, _, err) = declare(&promoter2, decl("ac"));
    assert!(ok, "{err}");
    call(M::PUT, "/api/me/records", &s2token, Some(json!({"referredBy": promoter2}))).await;
    call(M::PUT, &format!("/api/me/sellers/{seller}"), &s2token, None).await;
    call(M::PUT, &format!("/api/me/sellers/{seller2}"), &s2token, None).await;
    let cup = goods(
        "茶杯",
        "一套两只。",
        &format!("item teacup01\ncategory home/tableware\naccount {shop2}"),
        &[(&pic, "杯.jpg")],
    );
    let mut again = spec(ALPHA, &seller, &cup);
    again.nonce = 2;
    post_listing(&a, &again, 105);
    let pic2 = srv.upload(&token2, 9).await["sha256"].as_str().unwrap().to_string();
    let bowl = goods(
        "茶碗",
        "一只。",
        &format!("item teabowl1\ncategory home/tableware\naccount {shop2}"),
        &[(&pic2, "碗.jpg")],
    );
    post_listing(&a, &spec(ALPHA, &seller2, &bowl), 105);
    set_latest(&a, 108);
    srv.indexed(108, 100).await;
    let (k1, k2) = (
        srv.pending_key(&id_of(&seller, "teacup01")).await,
        srv.pending_key(&id_of(&seller2, "teabowl1")).await,
    );
    let (ok, out, err) = srv.cli(&["review", "pass", &k1, &k2]);
    assert!(ok && out.contains("queued 1 referral client note(s)"), "{out}{err}");
    let all = notes().await;
    assert_eq!(all.len(), 2, "{all:?}");
    assert!(all
        .iter()
        .any(|n| n["declaration"] == decl("ac").as_str() && n["client"] == seller2.as_str() && n["referrer"] == promoter2.as_str()));
    assert!(!all.iter().any(|n| n["client"] == seller.as_str() && n["referrer"] == promoter2.as_str()));

    // The figures on the promoter's own page. The note goes on chain; the orders the seller
    // opens from then on count, and what their terminals credit to the judge owes the share.
    let id = all.iter().find(|n| n["declaration"] == decl("ab").as_str()).unwrap()["id"].as_i64().unwrap();
    let (st, _) = srv
        .admin_post(&format!("/admin/referrals/{id}"), json!({"tx": format!("0x{}", "ab".repeat(32))}))
        .await;
    assert_eq!(st, 200);
    rusqlite::Connection::open(srv.data().join("akhuzan-market.db"))
        .unwrap()
        .execute("UPDATE referral_notes SET done_at = ?1 WHERE id = ?2", rusqlite::params![time_of(110), id])
        .unwrap();
    let inst = |b: &str| order_at(b);
    const CLOSED: &str = "Closed(uint8,uint256,uint256,uint256,uint256)";
    // Before the note: not covered, whatever it paid.
    open_order(&a, &inst("c1"), &seller, &vase_posted.terms_hash, 25_000_000, 109, true);
    event(&a, &inst("c1"), CLOSED, &[1, 0, 25_000_000, 625_000, 0], 111);
    // After it: one closed with the judge paid 0.625 USDC, one ruled with the buyer's fee on top, one still open.
    open_order(&a, &inst("c2"), &seller, &vase_posted.terms_hash, 25_000_000, 111, true);
    event(&a, &inst("c2"), CLOSED, &[1, 0, 25_000_000, 625_000, 0], 112);
    open_order(&a, &inst("c3"), &seller, &vase_posted.terms_hash, 25_000_000, 111, true);
    event(&a, &inst("c3"), CLOSED, &[3, 12_500_000, 12_500_000, 1_875_000, 0], 113);
    open_order(&a, &inst("c4"), &seller, &vase_posted.terms_hash, 25_000_000, 112, true);
    set_latest(&a, 116);
    srv.indexed(116, 100).await;
    let figures = poll("the promoter's figures", || async {
        let (_, v) = call(M::GET, "/api/me/promoter", &ptoken, None).await;
        (v["promoter"]["orders"].as_u64() == Some(3)).then(|| v["promoter"].clone())
    })
    .await;
    assert_eq!(
        (figures["due"].as_str(), figures["accounts"].as_i64(), figures["sellers"].as_i64()),
        (Some("500000"), Some(1), Some(1)),
        "{figures}"
    );
    // The other promoter's note is not on chain yet: nothing counts for it.
    let (_, v) = call(M::GET, "/api/me/promoter", &p2token, None).await;
    assert_eq!(
        (
            v["promoter"]["orders"].as_u64(),
            v["promoter"]["due"].as_str(),
            v["promoter"]["accounts"].as_i64()
        ),
        (Some(0), Some("0"), Some(1)),
        "{v}"
    );

    // Someone with nothing configured re-derives the same catalog.
    let path = srv.data().join("public/catalog.json");
    wait("a settled catalog", || async {
        let before = std::fs::read(&path).unwrap();
        tokio::time::sleep(Duration::from_millis(1500)).await;
        before == std::fs::read(&path).unwrap() && srv.catalog()["items"].as_array().unwrap().len() == 3
    })
    .await;
    let bare = srv.cfg_text.split("[[referrers]]").next().unwrap().to_string();
    let cfg = Config::parse(&bare).unwrap();
    assert!(akhuzan_market::verify::run(&cfg, path.to_str().unwrap(), false).await.unwrap());

    // The account goes; the declared promoter stays on record without an owner, and only
    // whoever holds its address takes it up. An application goes with its account.
    let res = srv.http.delete(format!("{}/api/me", srv.base)).bearer_auth(&ptoken).send().await.unwrap();
    assert_eq!(res.status().as_u16(), 200);
    let (ok, out, _) = srv.cli(&["referrer", "list", "--json"]);
    assert!(
        ok && out
            .lines()
            .any(|l| l.contains(&promoter) && l.contains("\"account\":\"\"") && l.contains("\"kind\":\"promoter\"")),
        "{out}"
    );
    let (_, stranger) = srv.sign_in(27).await;
    let (st, _) = call(M::PUT, "/api/me/promoter", &stranger, Some(json!({"address": promoter}))).await;
    assert_eq!(st, 403);
    let (_, fresh) = srv.sign_in(22).await;
    let (st, v) = call(M::PUT, "/api/me/promoter", &fresh, Some(json!({"address": promoter}))).await;
    assert_eq!((st, v["promoter"]["declarations"].as_array().map(Vec::len)), (200, Some(1)), "{v}");
    let (lone, pending) = srv.sign_in(28).await;
    assert_eq!(call(M::PUT, "/api/me/promoter", &pending, Some(json!({"address": lone}))).await.0, 200);
    srv.http.delete(format!("{}/api/me", srv.base)).bearer_auth(&pending).send().await.unwrap();
    let (_, out, _) = srv.cli(&["referrer", "list"]);
    assert!(!out.contains(&lone), "{out}");

    // A referrer the guild entered by hand is another matter: listed, and not a promoter's address to take.
    let (agreed, newcomer) = srv.sign_in(29).await;
    let (ok, _, err) = srv.cli(&[
        "referrer",
        "declare",
        &agreed,
        "--chain",
        &ALPHA.to_string(),
        "--id",
        &decl("ad"),
        "--bps",
        "5000",
        "--client-days",
        "90",
        "--from",
        "2026-11-01T00:00:00Z",
        "--until",
        "2099-12-31T00:00:00Z",
        "--name",
        "老朋友",
    ]);
    assert!(ok, "{err}");
    wait("the referrer listed", || async {
        srv.catalog()["referrers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["address"] == agreed.as_str() && r["name"] == "老朋友")
    })
    .await;
    let (st, _) = call(M::PUT, "/api/me/promoter", &newcomer, Some(json!({"address": agreed}))).await;
    assert_eq!(st, 400);

    // A shop that signed in with its seller key and linked nothing by hand is a shop all the
    // same, and its promoter's client; so is one already on sale from before that rule.
    let before = call(M::GET, "/api/me/promoter", &p2token, None).await.1["promoter"]["sellers"].as_i64();
    let (own, otoken) = srv.sign_in(28).await;
    call(M::PUT, "/api/me/records", &otoken, Some(json!({"referredBy": promoter2}))).await;
    let pic3 = srv.upload(&otoken, 9).await["sha256"].as_str().unwrap().to_string();
    let dish = goods(
        "盘子",
        "一只。",
        &format!("item dish0001\ncategory home/tableware\naccount {own}"),
        &[(&pic3, "盘.jpg")],
    );
    post_listing(&a, &spec(ALPHA, &own, &dish), 121);
    set_latest(&a, 124);
    srv.indexed(124, 100).await;
    let k3 = srv.pending_key(&id_of(&own, "dish0001")).await;
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        c.execute("DELETE FROM account_sellers WHERE account = ?", [&own]).unwrap();
    }
    assert!(srv.cli(&["review", "pass", &k3]).0);
    wait("the note for a shop that is its own key", || async {
        notes()
            .await
            .iter()
            .any(|n| n["declaration"] == decl("ac").as_str() && n["client"] == own.as_str() && n["referrer"] == promoter2.as_str())
    })
    .await;
    wait("counted among the promoter's sellers", || async {
        call(M::GET, "/api/me/promoter", &p2token, None).await.1["promoter"]["sellers"].as_i64() == before.map(|n| n + 1)
    })
    .await;
}

/// A document the guild publishes on Galeed's registry, as its Galeed writes it. Returns its number.
fn publish_paper(m: &Mock, by: &str, doc: &Value, block: u64) -> String {
    let doc = serde_json::to_vec(doc).unwrap();
    let word_of = format!("0x{}", hex(&akhuzan_market::eth::keccak256(&doc)));
    let mut padded = doc.clone();
    padded.resize(doc.len().div_ceil(32) * 32, 0);
    let data = format!("0x{}{}{}", word(32), word(doc.len() as u128), hex(&padded));
    let topics = vec![topic(consts::SIG_PUBLISHED), format!("0x{}", pad(by)), word_of.clone()];
    m.lock().unwrap().push(consts::REGISTRY, topics, data, block);
    word_of
}

/// Promotion end to end, with nothing copied by hand: an agent that only quotes is a seller
/// brought; the judge hears there is a share to declare and sees for whom; the declaration and
/// the client note the guild publishes are found on chain; the order opened after them owes the share.
#[tokio::test]
async fn shares_read_from_the_chain() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let ((promoter, ptoken), (agent, atoken), (_, jtoken)) = (srv.sign_in(31).await, srv.sign_in(32).await, srv.sign_in(JUDGE_KEY).await);
    let (seller, _) = srv.sign_in(33).await;
    let (stranger, _) = srv.sign_in(34).await;
    let put = |path: &str, token: &str, body: Value| {
        let rb = srv.http.put(format!("{}{path}", srv.base)).bearer_auth(token.to_string()).json(&body);
        async move { rb.send().await.unwrap().status().as_u16() }
    };
    assert_eq!(put("/api/me/promoter", &ptoken, json!({"address": promoter})).await, 200);
    assert_eq!(put("/api/me/records", &atoken, json!({"referredBy": promoter})).await, 200);
    assert_eq!(put(&format!("/api/me/sellers/{seller}"), &atoken, json!({})).await, 200);
    {
        // A channel for the judge, so that it can be told.
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        let judge = address_of(&SigningKey::from_slice(&[JUDGE_KEY; 32]).unwrap());
        c.execute("INSERT INTO telegram_links (account, chat, lang, created_at) VALUES (?, 1, 'zh', 0)", [&judge])
            .unwrap();
    }
    let told = || {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        c.query_row("SELECT COUNT(*) FROM notes WHERE kind = 'share' AND link = 'judge.html#shares'", [], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
    };
    let shares = || async { srv.get_json("/api/judge/shares", &jtoken).await.1 };
    assert_eq!(srv.get_json("/api/judge/shares", &atoken).await.0, 404, "the judge's alone");
    assert_eq!(shares().await["declare"], json!([]));

    // A quote waits for no review and is in no catalog: it brings the seller all the same. One
    // that claims an account that never named its key brings nobody.
    let quote = |n: u8, account: &str| {
        goods(
            "降噪耳机",
            "按链接。",
            &format!("item quote00{n}\ncategory electronics/audio\naccount {account}\nsource jd https://item.jd.com/1.html\nproof waybill\nlimit 1\nquote 0123456789abcdef"),
            &[],
        )
    };
    let posted = post_listing(&a, &spec(ALPHA, &seller, &quote(1, &agent)), 101);
    post_listing(&a, &spec(ALPHA, &stranger, &quote(2, &agent)), 101);
    set_latest(&a, 104);
    srv.indexed(104, 100).await;
    let v = poll("the share to declare", || async {
        let v = shares().await;
        (v["declare"].as_array().is_some_and(|l| l.len() == 1)).then_some(v)
    })
    .await;
    assert_eq!(v["terms"], json!({"bps": 3000, "days": 180}));
    assert_eq!(
        (&v["declare"][0]["promoter"], &v["declare"][0]["chains"], &v["declare"][0]["sellers"]),
        (&json!(promoter), &json!([ALPHA]), &json!(1)),
        "{v}"
    );
    wait("the judge told of the share", || async { told() == 1 }).await;

    // The guild's program asks what is due, and says why it could not do it.
    assert_eq!(shares().await["program"], Value::Null);
    let asked = srv.admin_get("/admin/shares").await;
    assert_eq!(
        asked,
        json!({"guild": consts::GUILD_ADDRESS, "terms": {"bps": 3000, "days": 180}, "declare": [{"promoter": promoter, "chains": [ALPHA]}]})
    );
    let (st, _) = srv.admin_post("/admin/shares", json!({"promoter": promoter, "error": "no gas"})).await;
    assert_eq!(st, 200);
    let v = shares().await;
    assert_eq!((&v["declare"][0]["error"], &v["program"]["running"]), (&json!("no gas"), &json!(true)), "{v}");
    wait("the judge told of the failure", || async { told() == 2 }).await;
    assert_eq!(srv.admin_post("/admin/shares", json!({"promoter": "x", "error": null})).await.0, 400);
    assert_eq!(srv.admin_post("/admin/shares", json!({"promoter": promoter, "error": null})).await.0, 200);
    assert_eq!(shares().await["declare"][0]["error"], Value::Null);
    let (_, mine) = srv.get_json("/api/me/promoter", &ptoken).await;
    assert_eq!(
        (mine["promoter"]["sellers"].as_i64(), mine["promoter"]["declarations"].as_array().map(Vec::len)),
        (Some(1), Some(0))
    );

    // The guild declares. What someone else publishes in its name, or for another chain, is nothing.
    let guild = consts::GUILD_ADDRESS;
    let paper = |chain: u64, issued: u64| {
        json!({"act": "referral", "broker": promoter, "chainId": chain, "from": 1_700_000_000, "guild": guild, "issued": issued, "kind": "galeed.payout/1",
               "schedule": [{"bps": 3000, "days": 180}], "split": {}, "until": 4_000_000_000u64})
    };
    publish_paper(&a, &stranger, &paper(ALPHA, 1), 105);
    publish_paper(&a, guild, &paper(BETA, 2), 105);
    let declared = publish_paper(&a, guild, &paper(ALPHA, 3), 105);
    publish_paper(&a, guild, &paper(ALPHA, 4), 105);
    set_latest(&a, 108);
    srv.indexed(108, 100).await;
    let v = poll("the client to add", || async {
        let v = shares().await;
        (v["add"].as_array().is_some_and(|l| l.len() == 1)).then_some(v)
    })
    .await;
    assert_eq!(v["declare"], json!([]));
    assert_eq!((&v["add"][0]["client"], &v["add"][0]["declaration"]), (&json!(seller), &json!(declared)), "{v}");
    // While the program runs, what it is about to do is not worth a reminder.
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(told(), 2);
    // Once it has not asked for a while, it is.
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        c.execute("UPDATE share_program SET seen_at = seen_at - 3600", []).unwrap();
    }
    assert_eq!(shares().await["program"]["running"], json!(false));
    wait("the judge told of the client", || async { told() == 3 }).await;
    let (_, mine) = srv.get_json("/api/me/promoter", &ptoken).await;
    assert_eq!(
        mine["promoter"]["declarations"].as_array().map(Vec::len),
        Some(1),
        "sent twice, it counts once: {mine}"
    );

    // It adds the client; the order opened after that owes the share.
    let note = json!({"act": "client", "client": seller, "declaration": declared, "guild": guild, "issued": 5, "kind": "galeed.payout/1"});
    publish_paper(&a, guild, &note, 109);
    let inst = order_at("c7");
    open_order(&a, &inst, &seller, &posted.terms_hash, 25_000_000, 111, true);
    event(&a, &inst, "Closed(uint8,uint256,uint256,uint256,uint256)", &[1, 0, 25_000_000, 625_000, 0], 112);
    set_latest(&a, 116);
    srv.indexed(116, 100).await;
    let v = poll("the client added", || async {
        let v = shares().await;
        (v["done"].as_array().is_some_and(|l| l.len() == 1)).then_some(v)
    })
    .await;
    assert_eq!(
        (&v["add"], &v["done"][0]["doneAt"]),
        (&json!([]), &json!(akhuzan_market::db::iso(time_of(109)))),
        "{v}"
    );
    let due = poll("the share owed", || async {
        let (_, v) = srv.get_json("/api/me/promoter", &ptoken).await;
        (v["promoter"]["orders"] == 1).then(|| v["promoter"]["due"].clone())
    })
    .await;
    assert_eq!(due, "187500");

    // The signer, arriving with the very transaction, is told all is well.
    let row = srv.admin_get("/admin/referrals?status=done").await[0].clone();
    let (st, _) = srv.admin_post(&format!("/admin/referrals/{}", row["id"]), json!({"tx": row["tx"]})).await;
    assert_eq!(st, 200);
    // A declaration the operator takes off the record is not taken up from the chain again.
    let (ok, _, err) = srv.cli(&["referrer", "undeclare", &declared]);
    assert!(ok, "{err}");
    shares().await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    let (_, mine) = srv.get_json("/api/me/promoter", &ptoken).await;
    assert!(
        mine["promoter"]["declarations"]
            .as_array()
            .unwrap()
            .iter()
            .all(|d| d["id"] != declared.as_str()),
        "{mine}"
    );
}

/// What is reported reaches the judge, who acts on it from one page; whoever reported it hears.
#[tokio::test]
async fn reports_reach_the_judge() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let ((shop, stoken), (r1, t1), (_, t2), (judge, jtoken)) = (
        srv.sign_in(41).await,
        srv.sign_in(42).await,
        srv.sign_in(43).await,
        srv.sign_in(JUDGE_KEY).await,
    );
    let db = || {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        c
    };
    for (i, who) in [&judge, &r1].into_iter().enumerate() {
        db().execute(
            "INSERT INTO telegram_links (account, chat, lang, created_at) VALUES (?, ?, 'zh', 0)",
            rusqlite::params![who, i as i64 + 1],
        )
        .unwrap();
    }
    let told = |who: &str, kind: &str| {
        db().query_row("SELECT COUNT(*) FROM notes WHERE account = ? AND kind = ?", [who, kind], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    let pic = srv.upload(&stoken, 9).await["sha256"].as_str().unwrap().to_string();
    let vase = goods(
        "花瓶",
        "高 20 厘米。",
        &format!("item vase0001\ncategory home/tableware\naccount {shop}"),
        &[(&pic, "瓶.jpg")],
    );
    post_listing(&a, &spec(ALPHA, &shop, &vase), 101);
    set_latest(&a, 104);
    srv.indexed(104, 100).await;
    let id = id_of(&shop, "vase0001");
    let key = srv.pending_key(&id).await;
    assert!(srv.cli(&["review", "pass", &key]).0);
    wait("the item", || async { srv.item(&id).is_some() }).await;

    let report = |t: &str, kind: &str, target: &str, reason: &str, note: &str| {
        let (t, body) = (t.to_string(), json!({"kind": kind, "target": target, "reason": reason, "note": note}));
        let s = &srv;
        async move { assert_eq!(s.post_json("/api/reports", &t, body).await.0, 200) }
    };
    let list = || async { srv.get_json("/api/judge/reports", &jtoken).await.1 };
    let settle = |body: Value| srv.post_json("/api/judge/reports", &jtoken, body);
    let ids = |g: &Value| g["ids"].clone();
    assert_eq!(srv.get_json("/api/judge/reports", &t1).await.0, 404, "the judge's alone");
    assert_eq!(
        srv.post_json("/api/judge/reports", &t1, json!({"kind": "item", "target": id, "ids": [1], "result": "keep"}))
            .await
            .0,
        404
    );

    // Two people report one item: one matter, one reminder.
    report(&t1, "item", &id, "mismatch", "图是网图").await;
    report(&t2, "item", &id, "scam", "").await;
    assert_eq!(told(&judge, "report"), 1);
    let v = list().await;
    let g = v["open"][0].clone();
    assert_eq!(
        (v["open"].as_array().map(Vec::len), g["reports"].as_array().map(Vec::len)),
        (Some(1), Some(2)),
        "{v}"
    );
    assert_eq!(
        (&g["subject"]["title"], &g["subject"]["state"], &g["subject"]["acts"]),
        (&json!("花瓶"), &json!("up"), &json!(["down", "stop"])),
        "{g}"
    );
    assert!(!v.to_string().contains(&r1[2..]), "who reported it stays out");
    // It needs a reason; a report that comes in meanwhile stays open.
    let act = |g: &Value, result: &str, codes: Value| json!({"kind": g["kind"], "target": g["target"], "ids": g["ids"], "result": result, "codes": codes, "note": "图文不符"});
    assert_eq!(settle(act(&g, "down", json!([]))).await.0, 400);
    report(&t1, "item", &id, "other", "又看到了").await;
    assert_eq!(settle(act(&g, "down", json!(["M-MISMATCH"]))).await.0, 200);
    wait("the item gone", || async { srv.item(&id).is_none() }).await;
    assert_eq!(told(&r1, "report-done"), 1);
    assert_eq!(settle(act(&g, "down", json!(["M-MISMATCH"]))).await.0, 404, "settled once");
    let v = poll("the matter settled", || async {
        let v = list().await;
        (v["open"][0]["subject"]["state"] == "down").then_some(v)
    })
    .await;
    assert_eq!(
        (&v["settled"][0]["outcome"], ids(&v["open"][0]).as_array().map(Vec::len)),
        (&json!("down"), Some(1)),
        "{v}"
    );
    assert_eq!(settle(act(&v["open"][0], "keep", json!([]))).await.0, 200);
    assert_eq!(list().await["settled"].as_array().map(Vec::len), Some(2));
    assert_eq!((told(&r1, "report-done"), told(&r1, "report-kept")), (2, 0), "it is down: that was acted on");

    // A shop: stopped, in public, and back.
    report(&t1, "shop", &shop, "scam", "要求私下转账").await;
    let g = list().await["open"][0].clone();
    assert_eq!(settle(act(&g, "stop", json!([]))).await.0, 200);
    let stopped = || async {
        srv.get("/data/stops.json").await.1["stops"]
            .as_array()
            .map(|l| l.iter().any(|s| s["address"] == shop.as_str()))
    };
    wait("on the stop list", || async { stopped().await == Some(true) }).await;
    let g = list().await["settled"][0].clone();
    assert_eq!((&g["outcome"], &g["subject"]["state"]), (&json!("stop"), &json!("down")));
    let undo = json!({"kind": g["kind"], "target": g["target"], "ids": g["ids"], "result": "undo"});
    assert_eq!(settle(undo.clone()).await.0, 200);
    wait("off the stop list", || async { stopped().await == Some(false) }).await;
    assert_eq!(settle(undo).await.0, 404, "undone once");

    // A buyer's review: removed, and put back.
    let order = format!("0x{}", "e7".repeat(20));
    db().execute(
        "INSERT INTO buyer_reviews (chain, instance, item, author, text, amount, at) VALUES (?, ?, ?, ?, '加微信领返现', '1', 5)",
        rusqlite::params![ALPHA as i64, order, id, r1],
    )
    .unwrap();
    report(&t2, "review", &format!("{ALPHA}:{order}"), "scam", "").await;
    let g = list().await["open"][0].clone();
    assert_eq!((&g["subject"]["text"], &g["subject"]["acts"]), (&json!("加微信领返现"), &json!(["remove"])));
    let removed = || {
        db().query_row("SELECT removed_at IS NOT NULL FROM buyer_reviews WHERE instance = ?", [&order], |r| {
            r.get::<_, bool>(0)
        })
        .unwrap()
    };
    assert_eq!(settle(act(&g, "stop", json!([]))).await.0, 404, "not a thing to do about a review");
    assert_eq!(settle(act(&g, "remove", json!([]))).await.0, 200);
    assert!(removed());
    assert_eq!(
        settle(json!({"kind": g["kind"], "target": g["target"], "ids": g["ids"], "result": "undo"}))
            .await
            .0,
        200
    );
    assert!(!removed());

    // A want: refused like any other, and its buyer sees why.
    let (st, w) = srv.post_json("/api/wants", &t2, json!({"title": "求购手工布包", "country": "CN"})).await;
    assert_eq!(st, 200, "{w}");
    let want = w["id"].as_str().unwrap().to_string();
    let wkey = db()
        .query_row("SELECT key FROM wants WHERE id = ?", [&want], |r| r.get::<_, String>(0))
        .unwrap();
    assert!(srv.cli(&["review", "pass", &wkey]).0);
    report(&t1, "want", &want, "prohibited", "").await;
    let g = list().await["open"][0].clone();
    assert_eq!(
        (&g["subject"]["title"], &g["subject"]["acts"]),
        (&json!("求购手工布包"), &json!(["down"])),
        "{g}"
    );
    assert_eq!(settle(act(&g, "down", json!(["R9"]))).await.0, 200);
    let (_, v) = srv.get_json(&format!("/api/wants/{want}"), &t2).await;
    assert_eq!(v["want"]["state"], "rejected", "{v}");
    let (_, v) = srv.get_json("/api/me/wants", &t2).await;
    assert!(v.to_string().contains("R9"), "{v}");

    // One that names nothing here is settled as such, and nothing breaks over it.
    report(&t1, "item", "no-such-item", "other", "").await;
    let g = list().await["open"][0].clone();
    assert_eq!(g["subject"]["state"], "gone");
    assert_eq!(settle(act(&g, "keep", json!([]))).await.0, 200);
    // A shop nobody finds fault with is kept, and whoever reported it hears that.
    report(&t1, "shop", &shop, "other", "").await;
    let g = list().await["open"][0].clone();
    assert_eq!(settle(act(&g, "keep", json!([]))).await.0, 200);
    assert_eq!(told(&r1, "report-kept"), 1);
    assert_eq!(list().await["open"], json!([]));
}

/// The model, played: it looks up the number in the question, shows what it found, and answers.
async fn mock_model() -> (String, Arc<Mutex<Vec<Value>>>) {
    async fn messages(State(s): State<Arc<Mutex<Vec<Value>>>>, Json(b): Json<Value>) -> impl axum::response::IntoResponse {
        let last = b["messages"].as_array().unwrap().last().unwrap()["content"].clone();
        let can_show = b["tools"].as_array().unwrap().len() >= 2;
        let rounds = b["messages"].as_array().unwrap().iter().filter(|m| m["content"].is_array()).count();
        s.lock().unwrap().push(b);
        let ask = |name: &str, input: Value| (Some((name.to_string(), input)), "tool_use");
        let (tool, why) = if let Some(q) = last.as_str() {
            // `TOOL <name> <input>` has it use that tool.
            let named = q.strip_prefix("TOOL ").and_then(|t| t.split_once(' '));
            let n = q.split_whitespace().find(|w| w.starts_with("0x"));
            named
                .map(|(n, i)| ask(n, serde_json::from_str(i).unwrap()))
                .or(n.map(|n| ask("find_orders", json!({"number": n}))))
                .unwrap_or((None, "end_turn"))
        } else {
            let found: Value = serde_json::from_str(last[0]["content"].as_str().unwrap().lines().next().unwrap()).unwrap_or(Value::Null);
            match found["orders"]
                .as_array()
                .filter(|l| can_show && !l.is_empty() && rounds == 2 && found["card"].is_null())
            {
                Some(l) => ask(
                    "show_orders",
                    json!({"orders": l.iter().map(|o| o["order"].clone()).collect::<Vec<_>>(), "ask": true}),
                ),
                None => (None, "end_turn"),
            }
        };
        let ev = |v: Value| format!("event: x\ndata: {v}\n\n");
        let mut out = ev(json!({"type": "message_start", "message": {"usage": {"input_tokens": 10, "output_tokens": 1}}}));
        out += &ev(json!({"type": "content_block_start", "index": 0, "content_block": {"type": "thinking", "thinking": "", "signature": ""}}));
        out += &ev(json!({"type": "content_block_delta", "index": 0, "delta": {"type": "signature_delta", "signature": "SIGNED"}}));
        out += &ev(json!({"type": "content_block_stop", "index": 0}));
        if let Some((name, input)) = tool {
            let (l, r) = {
                let t = input.to_string();
                let i = t.len() / 2;
                (t[..i].to_string(), t[i..].to_string())
            };
            out += &ev(json!({"type": "content_block_start", "index": 1, "content_block": {"type": "tool_use", "id": "toolu_1", "name": name, "input": {}}}));
            for part in [l, r] {
                out += &ev(json!({"type": "content_block_delta", "index": 1, "delta": {"type": "input_json_delta", "partial_json": part}}));
            }
        } else {
            out += &ev(json!({"type": "content_block_start", "index": 1, "content_block": {"type": "text", "text": ""}}));
            out += &ev(json!({"type": "content_block_delta", "index": 1, "delta": {"type": "text_delta", "text": "是这张吗？"}}));
        }
        out += &ev(json!({"type": "content_block_stop", "index": 1}));
        out += &ev(json!({"type": "message_delta", "delta": {"stop_reason": why}, "usage": {"output_tokens": 5}}));
        out + &ev(json!({"type": "message_stop"}))
    }
    let seen: Arc<Mutex<Vec<Value>>> = Default::default();
    let router = axum::Router::new()
        .route("/v1/messages", axum::routing::post(messages))
        .with_state(seen.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, router).await });
    (origin, seen)
}

async fn start_ai(a: &str, b: &str, ai: &str) -> Srv {
    let more = format!("[ai]\nkey = \"sk-test\"\nper_day = 9\napi = \"{ai}\"\n");
    let srv = start_more(a, b, false, &more).await;
    for p in ["start.html", "seller-start.html", "legal.html"] {
        std::fs::write(srv.dir.path().join("web").join(p), "<main><p>指南</p></main>").unwrap();
    }
    srv
}

/// A question put to the AI, and the pieces of its answer.
async fn ask_ai(srv: &Srv, q: String) -> Vec<Value> {
    let r = srv
        .http
        .post(format!("{}/api/support/ask", srv.base))
        .json(&json!({"lang": "zh", "turns": [{"from": "me", "text": q}]}));
    let t = r.send().await.unwrap().text().await.unwrap();
    t.lines()
        .filter_map(|l| l.strip_prefix("data: "))
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

/// Asked about an order, the AI is given what the chain shows and nothing else: no party, no
/// account, no parcel. (Of a private order not what it bought: `private_quotes`.)
#[tokio::test(flavor = "multi_thread")]
async fn the_ai_looks_up_orders_on_chain() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let (ai, seen) = mock_model().await;
    let srv = start_ai(&a_url, &b_url, &ai).await;
    let (seller, _) = srv.sign_in(41).await;
    let block = format!("item lamp0001\ncategory home/tableware\naccount {seller}");
    let lamp = post_listing(&a, &spec(ALPHA, &seller, &goods("台灯", "黄铜。", &block, &[])), 101);
    let one = order_at("e1");
    let case = open_order(&a, &one, &seller, &lamp.terms_hash, 25_000_000, 102, true);
    set_latest(&a, 108);
    srv.indexed(108, 100).await;

    // By the case ID: its card at once, then the answer.
    let got = ask_ai(&srv, format!("我的订单 {case} 怎么样了")).await;
    assert_eq!(got.len(), 3, "{got:?}");
    let card = &got[0]["orders"][0];
    assert_eq!(
        (card["order"].as_str(), card["title"].as_str(), card["status"].as_str(), card["seller"].as_str()),
        (Some(one.as_str()), Some("台灯"), Some("opened"), Some(seller.as_str()))
    );
    assert_eq!(got[0]["ask"], false);
    assert_eq!((&got[1]["t"], &got[2]["end"]), (&json!("是这张吗？"), &json!("ok")));
    let sent = std::mem::take(&mut *seen.lock().unwrap());
    assert_eq!(sent.len(), 2);
    // The model's own blocks go back as they came, its signed thinking included.
    assert_eq!(
        sent[1]["messages"][1]["content"],
        json!([{"type": "thinking", "thinking": "", "signature": "SIGNED"}, {"type": "tool_use", "id": "toolu_1", "name": "find_orders", "input": {"number": case}}])
    );
    let told = sent[1].to_string();
    assert!(!told.contains(BUYER) && !told.contains(&seller), "{told}");
    assert!(told.contains("台灯") && told.contains("已开案"), "{told}");

    // Nothing found: no card, and the model is told so.
    let got = ask_ai(&srv, format!("订单 0x{} 呢", "77".repeat(20))).await;
    assert!(got.iter().all(|x| x.get("orders").is_none()), "{got:?}");
    let sent = seen.lock().unwrap().pop().unwrap();
    assert!(sent["messages"][2]["content"][0]["content"].as_str().unwrap().contains("\"found\":0"), "{sent}");
}

/// A Telegram that hands out what is typed and pressed, and keeps what the bot sends.
#[derive(Clone, Default)]
struct Tg {
    updates: Arc<Mutex<Vec<Value>>>,
    said: Arc<Mutex<Vec<(String, Value)>>>,
    n: Arc<Mutex<i64>>,
}

impl Tg {
    async fn start() -> (String, Tg) {
        async fn bot(State(s): State<Tg>, axum::extract::Path((_, m)): axum::extract::Path<(String, String)>, Json(b): Json<Value>) -> Json<Value> {
            if m == "getUpdates" {
                let got = std::mem::take(&mut *s.updates.lock().unwrap());
                if got.is_empty() {
                    tokio::time::sleep(std::time::Duration::from_millis(30)).await;
                }
                return Json(json!({"ok": true, "result": got}));
            }
            if m != "setMyCommands" && m != "sendChatAction" {
                s.said.lock().unwrap().push((m, b));
            }
            Json(json!({"ok": true, "result": {}}))
        }
        let tg = Tg::default();
        let router = axum::Router::new().route("/{bot}/{method}", axum::routing::post(bot)).with_state(tg.clone());
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", l.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(l, router).await });
        (origin, tg)
    }
    /// What the bot sent once `n` messages are there, notices over a key left out.
    async fn wait(&self, n: usize) -> Vec<Value> {
        for _ in 0..300 {
            let got: Vec<Value> = {
                let s = self.said.lock().unwrap();
                s.iter().filter(|x| x.0 != "answerCallbackQuery").map(|x| x.1.clone()).collect()
            };
            if got.len() >= n {
                // Nothing more comes after.
                tokio::time::sleep(std::time::Duration::from_millis(80)).await;
                assert_eq!(self.said.lock().unwrap().iter().filter(|x| x.0 != "answerCallbackQuery").count(), n, "{got:#?}");
                self.said.lock().unwrap().clear();
                return got;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        panic!("waited for {n}: {:#?}", self.said.lock().unwrap());
    }
    fn update(&self, mut v: Value) {
        let mut n = self.n.lock().unwrap();
        *n += 1;
        v["update_id"] = json!(*n);
        self.updates.lock().unwrap().push(v);
    }
    async fn write(&self, chat: i64, text: &str, n: usize) -> Vec<Value> {
        self.update(json!({"message": {"chat": {"id": chat, "type": "private"}, "from": {"language_code": "zh-hans"}, "text": text}}));
        self.wait(n).await
    }
    async fn press(&self, chat: i64, data: &str, n: usize) -> Vec<Value> {
        self.update(json!({"callback_query": {"id": "q", "data": data, "from": {"language_code": "zh-hans"}, "message": {"message_id": 5, "chat": {"id": chat, "type": "private"}}}}));
        self.wait(n).await
    }
}

fn words(m: &Value) -> &str {
    m["text"].as_str().or(m["caption"].as_str()).unwrap_or_default()
}

/// The Telegram bot from end to end: by its keys, by plain words, and through the AI.
#[tokio::test(flavor = "multi_thread")]
async fn the_telegram_bot() {
    use akhuzan_market::bot_words::w;
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let (ai, seen) = mock_model().await;
    let (tg_url, tg) = Tg::start().await;
    let token = format!("123456:{}", "A".repeat(35));
    let more = format!(
        "[ai]\nkey = \"sk-test\"\nper_day = 50\napi = \"{ai}\"\n[notify]\ncontact = \"mailto:ops@example.org\"\n[telegram]\nbot = \"akhuzan_test_bot\"\ntoken = \"{token}\"\napi = \"{tg_url}\"\n"
    );
    let srv = start_more(&a_url, &b_url, false, &more).await;
    for p in ["start.html", "seller-start.html", "legal.html"] {
        std::fs::write(srv.dir.path().join("web").join(p), "<main><p>指南</p></main>").unwrap();
    }
    let db = || rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
    let (seller, seller_token) = srv.sign_in(41).await;
    let block = format!("item lamp0001\ncategory home/tableware\naccount {seller}");
    let lamp = post_listing(&a, &spec(ALPHA, &seller, &goods("台灯", "黄铜。", &block, &[])), 101);
    let pic = srv.upload(&seller_token, 9).await["sha256"].as_str().unwrap().to_string();
    let pot = goods("陶壶", "陶土。", &block.replace("lamp0001", "pots0001"), &[(&pic, "图.jpg")]);
    post_listing(&a, &spec(ALPHA, &seller, &pot), 101);
    let one = order_at("e1");
    let case = open_order(&a, &one, &seller, &lamp.terms_hash, 25_000_000, 102, true);
    set_latest(&a, 108);
    srv.indexed(108, 100).await;

    // The menu, with the AI across the whole first row.
    let m = tg.write(7, "/start", 1).await.remove(0);
    assert!(words(&m).contains(w("hello", "zh")), "{m}");
    let keys = &m["reply_markup"]["inline_keyboard"];
    assert_eq!((keys[0].as_array().unwrap().len(), keys[0][0]["callback_data"].as_str()), (1, Some("m:ask")));

    // An order by its number, found in a block explorer's address: a card without codes.
    let m = tg.write(7, &format!("https://explorer.example/address/{one}"), 1).await.remove(0);
    let t = words(&m);
    assert!(t.contains("台灯") && t.contains("25 USDC") && t.contains(w("st-opened", "zh")), "{m}");
    assert!(!t.contains("0x") && !m.to_string().contains(BUYER), "{m}");
    assert!(m["reply_markup"].to_string().contains("orders.html"), "{m}");
    assert_eq!(words(&tg.write(7, &format!("0x{}", "77".repeat(20)), 1).await[0]), w("no-order", "zh"));

    let id = id_of(&seller, "pots0001");
    let k = srv.pending_key(&id).await;
    srv.cli(&["review", "pass", &k]);
    wait("the pot", || async { srv.item(&id).is_some() }).await;
    // Goods by a word; other words ask what to do with them.
    tg.press(7, "m:search", 1).await;
    let m = tg.write(7, "陶壶", 1).await.remove(0);
    assert!(words(&m).contains("陶壶") && m.to_string().contains("item.html?id="), "{m}");
    assert_eq!(words(&tg.write(7, "怎么付款", 1).await[0]), w("what-to-do", "zh"));

    // A shop's link: where to; then the request page, the link behind the #.
    let m = tg.write(7, "看看这个 https://item.jd.com/100012043978.html", 1).await.remove(0);
    assert!(m.to_string().contains("\"to:DE\""), "{m}");
    let m = tg.press(7, "to:DE", 1).await.remove(0);
    assert!(words(&m).contains("德国"), "{m}");

    // The AI: nothing goes to it before consent; the question kept then is answered.
    assert!(seen.lock().unwrap().is_empty());
    let q = format!("订单 {case} 怎么样了");
    let m = tg.write(7, &format!("/ask {q}"), 1).await.remove(0);
    assert_eq!(words(&m), w("consent", "zh"));
    assert!(seen.lock().unwrap().is_empty());
    let kept: Vec<u8> = db().query_row("SELECT body FROM telegram_chats", [], |r| r.get(0)).unwrap();
    assert!(!String::from_utf8_lossy(&kept).contains(&case));
    let got = tg.press(7, "ai:yes", 2).await;
    assert_eq!(words(&got[0]), "是这张吗？");
    assert!(words(&got[1]).contains("台灯"), "{got:?}");
    let sent = std::mem::take(&mut *seen.lock().unwrap());
    assert_eq!(sent.len(), 2);
    assert!(!sent[1].to_string().contains(BUYER) && !sent[1].to_string().contains(&seller));

    // From then on plain words are for the AI, and it uses the bot's own tools.
    let got = tg.write(7, r#"TOOL search_goods {"query": "陶壶"}"#, 2).await;
    assert!(words(&got[1]).contains("陶壶"), "{got:?}");
    // The turns before go along.
    assert!(seen.lock().unwrap()[0]["messages"].as_array().unwrap().len() >= 3);
    let got = tg
        .write(7, r#"TOOL make_request {"link": "https://item.jd.com/1.html", "country": "德国"}"#, 2)
        .await;
    let url = got[1]["reply_markup"]["inline_keyboard"][0][0]["url"].as_str().unwrap();
    // No agent ships there: no request to send, but a key to be told of one.
    assert!(url.ends_with("agents.html?to=DE"), "{url}");
    let got = tg.write(7, r#"TOOL make_request {"link": "https://item.jd.com/1.html"}"#, 2).await;
    let url = got[1]["reply_markup"]["inline_keyboard"][0][0]["url"].as_str().unwrap();
    assert!(url.ends_with("request.html#link=https%3A%2F%2Fitem.jd.com%2F1.html"), "{url}");
    let got = tg.write(7, "TOOL my_orders {}", 2).await;
    assert_eq!(words(&got[1]), w("need-link", "zh"));

    // Linked, it shows the shop's orders to the chat; the model hears only that it did.
    let (_, v) = srv.post_json("/api/me/telegram", &seller_token, json!({"lang": "zh"})).await;
    let code = v["link"].as_str().unwrap().split_once("start=").unwrap().1.to_string();
    let got = tg.write(7, &format!("/start {code}"), 3).await;
    assert_eq!(words(&got[0]), w("linked", "zh"));
    seen.lock().unwrap().clear();
    tg.press(7, "m:ask", 1).await;
    let got = tg.write(7, "TOOL my_orders {}", 2).await;
    assert!(words(&got[1]).contains("台灯") && words(&got[1]).contains(w("t-deliver", "zh")), "{got:?}");
    let last = seen.lock().unwrap().last().unwrap()["messages"].as_array().unwrap().last().unwrap().to_string();
    assert!(last.contains("shown to the user") && !last.contains("台灯"), "{last}");
    // The kinds of notices, by the AI and by a key; deadlines ask first.
    tg.write(7, r#"TOOL set_notices {"kinds": ["watch"], "on": false}"#, 1).await;
    tg.press(7, "n:messages", 1).await;
    assert_eq!(words(&tg.press(7, "n:due", 1).await[0]), w("due-sure", "zh"));
    let (_, v) = srv.get_json("/api/me/notify", &seller_token).await;
    assert_eq!(v["off"], json!(["messages", "watch"]));
    // The language, by the AI: what follows is in it.
    let got = tg.write(7, r#"TOOL set_language {"language": "id"}"#, 1).await;
    assert!(got[0]["reply_markup"].to_string().contains(w("menu", "id")), "{got:?}");
    let m = tg.write(7, "/menu", 1).await.remove(0);
    assert!(words(&m).contains(w("hello", "id")), "{m}");

    // Everything of the chat goes when it says so.
    tg.press(7, "del:ask", 1).await;
    assert_eq!(words(&tg.press(7, "del:yes", 1).await[0]), w("deleted", "id"));
    for t in ["telegram_chats", "telegram_links", "ai_chats", "ai_turns"] {
        let n: i64 = db().query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0, "{t}");
    }
    // A group is not answered, and a chat that writes too much is told once.
    tg.update(json!({"message": {"chat": {"id": -9, "type": "group"}, "from": {}, "text": "/start"}}));
    for _ in 0..35 {
        tg.update(json!({"message": {"chat": {"id": 8, "type": "private"}, "from": {"language_code": "en"}, "text": "/menu"}}));
    }
    let got = tg.wait(31).await;
    assert!(got.iter().all(|m| m["chat_id"] == 8));
    assert_eq!(got.iter().filter(|m| words(m) == w("slow", "en")).count(), 1);
}

/// A key a shop unlinks keeps its unfinished orders in the shop's sight until they close; one who
/// linked somebody else's key and let it go sees nothing of it.
#[tokio::test(flavor = "multi_thread")]
async fn an_unlinked_key_s_orders_stay() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (shop, token) = srv.sign_in(41).await;
    let (_, other) = srv.sign_in(42).await;
    let seller = format!("0x{}", "5e".repeat(20));
    let link = |t: String, on: bool| {
        let m = if on { reqwest::Method::PUT } else { reqwest::Method::DELETE };
        srv.http.request(m, format!("{}/api/me/sellers/{seller}", srv.base)).bearer_auth(t).send()
    };
    for t in [&token, &other] {
        assert_eq!(link(t.clone(), true).await.unwrap().status(), 200);
    }
    let block = format!("item lamp0001\ncategory home/tableware\naccount {shop}");
    let pic = srv.upload(&token, 9).await["sha256"].as_str().unwrap().to_string();
    let text = goods("台灯", "黄铜。", &block, &[(&pic, "图.jpg")]);
    let lamp = post_listing(&a, &spec(ALPHA, &seller, &text), 101);
    let one = order_at("e1");
    open_order(&a, &one, &seller, &lamp.terms_hash, 25_000_000, 102, true);
    set_latest(&a, 108);
    srv.indexed(108, 100).await;

    let former = |t: String| {
        let srv = &srv;
        async move { srv.get_json("/api/me/former", &t).await.1["former"].clone() }
    };
    assert_eq!(former(token.clone()).await, json!([]), "still linked");
    for t in [&token, &other] {
        assert_eq!(link(t.clone(), false).await.unwrap().status(), 200);
    }
    assert_eq!(former(token.clone()).await, json!([{"address": seller, "open": 1}]));
    assert_eq!(former(other.clone()).await, json!([]));
    let (_, v) = srv.get_json("/api/buying", &token).await;
    assert_eq!(
        (v["orders"][0]["order"].as_str(), v["orders"][0]["role"].as_str()),
        (Some(one.as_str()), Some("seller")),
        "{v}"
    );
    assert_eq!(srv.get_json("/api/buying", &other).await.1["orders"], json!([]));
    let step = json!({"chain": ALPHA, "order": one, "step": "shipped", "number": "SF100200300"});
    let put = |t: String| srv.http.put(format!("{}/api/progress", srv.base)).bearer_auth(t).json(&step).send();
    assert_eq!(put(token.clone()).await.unwrap().status(), 200);
    assert_eq!(put(other.clone()).await.unwrap().status(), 403);
}

/// The Android app is offered from the data directory: published by the operator, the package
/// kept by its version, never an unsigned or an older one.
#[tokio::test(flavor = "multi_thread")]
async fn the_android_app_is_offered() {
    let (_a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    assert_eq!(srv.get("/app/latest.json").await.0, 404);
    let file = srv.dir.path().join("x.apk");
    let path = file.to_str().unwrap().to_string();
    let publish = |bytes: &[u8], code: &str, name: &str| {
        std::fs::write(&file, bytes).unwrap();
        srv.cli(&["app", "publish", &path, "--code", code, "--name", name]).0
    };
    let signed = |n: u8| [b"PK\x03\x04".as_slice(), &[n; 40], b"APK Sig Block 42"].concat();
    assert!(!publish(b"PK\x03\x04 not signed", "1", "0.1.0"));
    assert!(!publish(&signed(1), "1", "../x"));
    assert_eq!(srv.get("/app/latest.json").await.0, 404);
    assert!(publish(&signed(1), "1", "0.1.0"));
    let (st, v) = srv.get("/app/latest.json").await;
    let url = format!("{}/app/akhuzan-market-0.1.0.apk?v={}", srv.base, &sha_hex(&signed(1))[2..14]);
    assert_eq!((st, v["code"].as_u64(), v["url"].as_str()), (200, Some(1), Some(url.as_str())), "{v}");
    let res = srv.http.get(&url).send().await.unwrap();
    assert_eq!(res.headers()["content-type"], "application/vnd.android.package-archive");
    let got = res.bytes().await.unwrap();
    assert_eq!(
        (sha_hex(&got)[2..].to_string(), got.len() as u64),
        (v["sha256"].as_str().unwrap().to_string(), v["size"].as_u64().unwrap())
    );
    let part = |r: &'static str| srv.http.get(&url).header("range", r).send();
    let res = part("bytes=50-").await.unwrap();
    assert_eq!(
        (res.status().as_u16(), res.headers()["content-range"].to_str().unwrap()),
        (206, "bytes 50-59/60")
    );
    assert_eq!(res.bytes().await.unwrap(), got.slice(50..));
    assert_eq!(part("bytes=60-").await.unwrap().status(), 416);
    assert_eq!(part("bytes=1-2").await.unwrap().status(), 200);
    assert!(!publish(&signed(2), "1", "0.1.1"), "no newer a code");
    assert!(publish(&signed(2), "2", "0.1.1") && publish(&signed(3), "3", "0.1.2"));
    for (name, st) in [
        ("akhuzan-market-0.1.2.apk", 200),
        ("akhuzan-market-0.1.1.apk", 200),
        ("akhuzan-market-0.1.0.apk", 404),
        ("x.apk", 404),
        (".latest.json.part", 404),
    ] {
        assert_eq!(srv.http.get(format!("{}/app/{name}", srv.base)).send().await.unwrap().status(), st, "{name}");
    }
    // Another build under the same version name has an address of its own.
    let was = srv.get("/app/latest.json").await.1["url"].clone();
    assert!(publish(&signed(4), "4", "0.1.2"));
    let v = srv.get("/app/latest.json").await.1;
    assert_eq!((v["code"].as_u64(), v["name"].as_str()), (Some(4), Some("0.1.2")));
    assert_ne!(v["url"], was);
    let got = srv.http.get(v["url"].as_str().unwrap()).send().await.unwrap().bytes().await.unwrap();
    assert_eq!(sha_hex(&got)[2..], *v["sha256"].as_str().unwrap());
}

/// Goods going back (spec §5.14): each side in its turn, what the terms promise, what is let
/// pass, and who hears of it.
#[tokio::test(flavor = "multi_thread")]
async fn returns_between_the_two_sides() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (shop, shop_t) = srv.sign_in(71).await;
    let (buyer, buyer_t) = srv.sign_in(72).await;
    let (_, other_t) = srv.sign_in(73).await;
    let seller = format!("0x{}", "7e".repeat(20));
    let linked = srv
        .http
        .put(format!("{}/api/me/sellers/{seller}", srv.base))
        .bearer_auth(&shop_t)
        .send()
        .await
        .unwrap();
    assert_eq!(linked.status(), 200);
    let block = |item: &str| format!("item {item}\ncategory home/tableware\naccount {shop}");
    let pic = srv.upload(&shop_t, 9).await["sha256"].as_str().unwrap().to_string();
    let text = |item: &str| goods("台灯", "黄铜。", &block(item), &[(&pic, "图.jpg")]);
    let sold = |item: &str, delivery: &str, confirm_window: u64| Spec {
        delivery: Some(delivery.to_string()),
        confirm_window,
        ..spec(ALPHA, &seller, &text(item))
    };
    const LONG: u64 = 400 * 86_400;
    let week = "【公开条款】\n无理由退货：签收后 7 天内，寄回运费由买家承担。";
    let plain = post_listing(
        &a,
        &sold(
            "lamp0001",
            "【公开条款】\n退货：买家在确认期限内提出，卖家在 5 天内于案内消息中提供退货地址；买家收到地址后 14 天内寄出，卖家收到退货后 6 天内核对并退款。\n商品与描述不符：买家寄回后全额退款。",
            LONG,
        ),
        101,
    );
    let kind = post_listing(&a, &sold("lamp0002", week, LONG), 101);
    let short = post_listing(&a, &sold("lamp0003", week, 259_200), 101);
    let (one, two, late, fresh, some) = (order_at("71"), order_at("72"), order_at("73"), order_at("74"), order_at("75"));
    for (o, p) in [(&one, &plain), (&two, &kind), (&late, &short), (&fresh, &plain), (&some, &plain)] {
        open_order(&a, o, &seller, &p.terms_hash, 25_000_000, 102, true);
    }
    for o in [&one, &two, &late, &some] {
        event(&a, o, "DeliveryClaimed(bytes32)", &[1], 104);
    }
    set_latest(&a, 108);
    srv.indexed(108, 100).await;
    let db = || {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        c
    };
    for (who, chat) in [(&shop, 71), (&buyer, 72)] {
        db().execute(
            "INSERT INTO telegram_links (account, chat, lang, created_at) VALUES (?, ?, 'zh', 1)",
            rusqlite::params![who, chat],
        )
        .unwrap();
    }
    let told = |who: &str| -> Vec<String> {
        let c = db();
        let mut st = c
            .prepare("SELECT kind FROM notes WHERE account = ? AND kind LIKE 'return-%' ORDER BY kind")
            .unwrap();
        let l = st.query_map([who], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
        l
    };
    let ask = |t: &str, order: &str, reason: &str| {
        let (t, body) = (t.to_string(), json!({"chain": ALPHA, "order": order, "reason": reason, "note": "杯沿有裂纹"}));
        let srv = &srv;
        async move { srv.post_json("/api/returns", &t, body).await }
    };
    let act = |t: &str, id: i64, body: Value| {
        let r = srv.http.put(format!("{}/api/returns/{id}", srv.base)).bearer_auth(t).json(&body).send();
        async move {
            let r = r.await.unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap_or(Value::Null))
        }
    };

    // Whoever has not shown the buyer address to be its own asks for nothing.
    assert_eq!(ask(&buyer_t, &one, "broken").await.0, 403);
    db().execute("INSERT INTO proven_addresses (address, account, at) VALUES (?, ?, 1)", [BUYER, &buyer])
        .unwrap();
    assert_eq!(ask(&other_t, &one, "broken").await.0, 403);
    assert_eq!(ask(&shop_t, &one, "broken").await.0, 403);
    assert_eq!(ask(&buyer_t, &one, "bored").await.0, 400, "no such reason");
    assert_eq!(ask(&buyer_t, &fresh, "broken").await.0, 400, "not delivered yet");
    assert_eq!(ask(&buyer_t, &late, "broken").await.0, 400, "the time to confirm has run out");
    let to_platform = json!({"chain": ALPHA, "order": one, "reason": "broken", "platform": true});
    assert_eq!(
        srv.post_json("/api/returns", &buyer_t, to_platform).await.0,
        400,
        "the terms offer no such thing"
    );

    // The way through: asked, address given, sent, received.
    let (st, v) = ask(&buyer_t, &one, "broken").await;
    assert_eq!(
        (st, v["return"]["phase"].as_str(), v["return"]["note"].as_str()),
        (200, Some("asked"), Some("杯沿有裂纹")),
        "{v}"
    );
    let id = v["return"]["id"].as_i64().unwrap();
    assert_eq!(ask(&buyer_t, &one, "size").await.0, 400, "one at a time");
    let mine = |t: String, order: String| {
        let srv = &srv;
        async move {
            let (_, v) = srv.get_json("/api/buying", &t).await;
            v["orders"]
                .as_array()
                .unwrap()
                .iter()
                .find(|o| o["order"] == order)
                .cloned()
                .unwrap_or(Value::Null)
        }
    };
    let seen = mine(shop_t.clone(), one.clone()).await;
    assert_eq!(
        (seen["return"]["reason"].as_str(), seen["return"]["canDecline"].as_bool()),
        (Some("broken"), Some(true)),
        "{seen}"
    );
    assert_eq!(act(&other_t, id, json!({"do": "given"})).await.0, 404);
    assert_eq!(act(&buyer_t, id, json!({"do": "given"})).await.0, 400, "the seller's to do");
    assert_eq!(act(&shop_t, id, json!({"do": "got"})).await.0, 400, "nothing sent yet");
    assert_eq!(act(&buyer_t, id, json!({"do": "sent", "number": "SF1"})).await.0, 400, "no address yet");
    let (st, v) = act(&shop_t, id, json!({"do": "given"})).await;
    assert_eq!((st, v["return"]["phase"].as_str()), (200, Some("given")), "{v}");
    assert_eq!(act(&buyer_t, id, json!({"do": "sent"})).await.0, 400, "a tracking number is needed");
    let (_, v) = act(
        &buyer_t,
        id,
        json!({"do": "sent", "number": "SF1002003", "link": "https://www.sf-express.com/x"}),
    )
    .await;
    let first = v["return"]["sentAt"].clone();
    let (_, v) = act(&buyer_t, id, json!({"do": "sent", "number": "SF1002004"})).await;
    assert_eq!(
        (&v["return"]["sentAt"], v["return"]["number"].as_str()),
        (&first, Some("SF1002004")),
        "corrected, same day"
    );
    assert_eq!(act(&buyer_t, id, json!({"do": "cancel"})).await.0, 400, "already sent");
    let (_, v) = act(&shop_t, id, json!({"do": "got"})).await;
    assert_eq!(
        (v["return"]["phase"].as_str(), v["return"]["over"].as_bool()),
        (Some("got"), Some(false)),
        "{v}"
    );
    assert_eq!(told(&shop), ["return-asked", "return-sent"]);
    assert_eq!(told(&buyer), ["return-given", "return-got"]);
    assert_eq!(act(&shop_t, id, json!({"do": "object"})).await.0, 400, "what is wrong is due");
    // Part of the price: the seller's to offer, within the whole, and told anew when it changes.
    for (who, bps) in [(&buyer_t, json!(5129)), (&shop_t, json!(0)), (&shop_t, json!(10_000)), (&shop_t, Value::Null)] {
        assert_eq!(act(who, id, json!({"do": "offer", "bps": bps})).await.0, 400, "{bps}");
    }
    let offers = || told(&buyer).iter().filter(|k| *k == "return-offer").count();
    let (_, v) = act(&shop_t, id, json!({"do": "offer", "bps": 5129})).await;
    assert_eq!(
        (v["return"]["offer"]["bps"].as_i64(), &v["return"]["due"], offers()),
        (Some(5129), &Value::Null, 1),
        "{v}"
    );
    assert_eq!(act(&shop_t, id, json!({"do": "offer", "bps": 5129})).await.0, 400, "the same share again");
    let (_, v) = act(&shop_t, id, json!({"do": "offer", "bps": 6000})).await;
    assert_eq!((v["return"]["offer"]["bps"].as_i64(), offers()), (Some(6000), 2));
    assert_eq!(mine(buyer_t.clone(), one.clone()).await["return"]["offer"]["bps"], 6000, "the buyer reads it");
    // The buyer agrees to the share standing, and only to that one.
    let agree = |t: &str, id: i64, bps: i64| act(t, id, json!({"do": "agree", "bps": bps}));
    assert_eq!(agree(&buyer_t, id, 5129).await.0, 400, "no longer the share offered");
    assert_eq!(agree(&shop_t, id, 6000).await.0, 400, "its own offer");
    let (_, v) = agree(&buyer_t, id, 6000).await;
    assert_eq!((v["return"]["phase"].as_str(), v["return"]["due"].is_string()), (Some("settle"), true), "{v}");
    assert_eq!(act(&shop_t, id, json!({"do": "offer", "bps": 4000})).await.0, 400, "both agreed");
    // Without a share the refund falls due. Not refunded within its days: the buyer hears it once.
    db().execute(
        "UPDATE returns SET offer_bps = NULL, offered_at = NULL, agreed_bps = NULL, agreed_at = NULL WHERE id = ?",
        [id],
    )
    .unwrap();
    let back = |days: i64| db().execute("UPDATE returns SET got_at = got_at - ? * 86400 WHERE id = ?", [days, id]).unwrap();
    back(4);
    let v = mine(buyer_t.clone(), one.clone()).await;
    assert_eq!(
        (
            v["return"]["over"].as_bool(),
            v["promise"]["give"].as_u64(),
            v["promise"]["send"].as_u64(),
            v["promise"]["check"].as_u64()
        ),
        (Some(false), Some(5), Some(14), Some(6)),
        "the order's own days: {v}"
    );
    back(3);
    let step = |n: u64| {
        set_latest(&a, n);
        srv.indexed(n, 100)
    };
    step(110).await;
    wait("the buyer hears of no refund", || async {
        told(&buyer).contains(&"return-no-refund".to_string())
    })
    .await;
    event(&a, &one, "Refunded(uint8)", &[3], 111);
    event(&a, &one, "Closed(uint8,uint256,uint256,uint256,uint256)", &[0, 25_000_000, 0, 0, 0], 111);
    step(114).await;
    wait("the return ends with its order", || async {
        mine(buyer_t.clone(), one.clone()).await["return"]["phase"] == "ended"
    })
    .await;
    assert_eq!(told(&buyer).iter().filter(|k| *k == "return-no-refund").count(), 1);

    // Seven days promised: no turning down within them, nor while nobody says when it arrived.
    let seen = mine(buyer_t.clone(), two.clone()).await;
    assert_eq!(
        seen["promise"],
        json!({"give": 3, "send": 7, "check": 3, "days": 7, "platform": false}),
        "no times named: the covenant's"
    );
    let id = ask(&buyer_t, &two, "unwanted").await.1["return"]["id"].as_i64().unwrap();
    let no = json!({"do": "decline", "note": "已拆封"});
    assert_eq!(act(&shop_t, id, no.clone()).await.0, 400);
    let got = json!({"chain": ALPHA, "order": two, "step": "received"});
    let put = srv
        .http
        .put(format!("{}/api/progress", srv.base))
        .bearer_auth(&shop_t)
        .json(&got)
        .send()
        .await
        .unwrap();
    assert_eq!(put.status(), 200);
    assert_eq!(act(&shop_t, id, no.clone()).await.0, 400, "within the days");
    db().execute("UPDATE order_steps SET at = at - 8 * 86400 WHERE address = ? AND step = 'received'", [&two])
        .unwrap();
    // The seal is bound to its own time, not to this one: the step still opens.
    assert_eq!(mine(shop_t.clone(), two.clone()).await["return"]["canDecline"], true);
    assert_eq!(act(&shop_t, id, json!({"do": "decline"})).await.0, 400, "a reason is due");
    let (_, v) = act(&shop_t, id, no).await;
    assert_eq!(
        (v["return"]["phase"].as_str(), v["return"]["why"].as_str()),
        (Some("declined"), Some("已拆封")),
        "{v}"
    );

    // Asked again: an address too late is said, and still counts; sent too late closes it.
    let id = ask(&buyer_t, &two, "differs").await.1["return"]["id"].as_i64().unwrap();
    db().execute("UPDATE returns SET asked_at = asked_at - 4 * 86400 WHERE id = ?", [id]).unwrap();
    assert_eq!(mine(buyer_t.clone(), two.clone()).await["return"]["over"], true);
    step(116).await;
    wait("the buyer hears of no address", || async {
        told(&buyer).contains(&"return-no-address".to_string())
    })
    .await;
    assert_eq!(act(&shop_t, id, json!({"do": "given"})).await.0, 200);
    db().execute("UPDATE returns SET given_at = given_at - 8 * 86400 WHERE id = ?", [id]).unwrap();
    assert_eq!(act(&buyer_t, id, json!({"do": "sent", "number": "SF9"})).await.0, 400, "past its days");
    step(118).await;
    wait("the seller hears it lapsed", || async { told(&shop).contains(&"return-lapsed".to_string()) }).await;
    let (st, v) = ask(&buyer_t, &two, "differs").await;
    assert_eq!((st, v["return"]["phase"].as_str()), (200, Some("asked")), "a lapsed one leaves room: {v}");
    let id = v["return"]["id"].as_i64().unwrap();
    let (_, v) = act(&buyer_t, id, json!({"do": "cancel"})).await;
    assert_eq!(v["return"]["phase"], "ended", "{v}");
    // What came back is not what was sent: said with a reason, and the buyer hears it.
    let id = ask(&buyer_t, &two, "wrong").await.1["return"]["id"].as_i64().unwrap();
    assert_eq!(act(&shop_t, id, json!({"do": "object", "note": "空盒"})).await.0, 400, "nothing came back yet");
    for (t, b) in [(&shop_t, json!({"do": "given"})), (&buyer_t, json!({"do": "sent", "number": "SF7"}))] {
        assert_eq!(act(t, id, b).await.0, 200);
    }
    let (_, v) = act(&shop_t, id, json!({"do": "object", "note": "空盒"})).await;
    assert_eq!(
        (v["return"]["phase"].as_str(), v["return"]["why"].as_str()),
        (Some("objected"), Some("空盒")),
        "{v}"
    );
    assert!(told(&buyer).contains(&"return-object".to_string()));
    let kept: Vec<u8> = db().query_row("SELECT body FROM returns ORDER BY id LIMIT 1", [], |r| r.get(0)).unwrap();
    assert!(!String::from_utf8_lossy(&kept).contains("SF1002004"), "sealed");
    // Part of the price, nothing sent back: asked for with a share, answered with another, agreed to.
    let part = |bps: Value, platform: bool| {
        let body = json!({"chain": ALPHA, "order": &some, "reason": "missing", "note": "少一只灯泡", "bps": bps, "platform": platform});
        srv.post_json("/api/returns", &buyer_t, body)
    };
    for (bps, platform) in [(json!(0), false), (json!(10_001), false), (json!(3000), true)] {
        assert_eq!(part(bps, platform).await.0, 400);
    }
    let (st, v) = part(json!(3000), false).await;
    let r = &v["return"];
    assert_eq!(
        (
            st,
            r["part"].as_bool(),
            r["phase"].as_str(),
            r["offer"]["bps"].as_i64(),
            r["canDecline"].as_bool()
        ),
        (200, Some(true), Some("asked"), Some(3000), Some(true)),
        "{v}"
    );
    let id = r["id"].as_i64().unwrap();
    assert!(told(&shop).contains(&"return-part".to_string()));
    assert_eq!(mine(buyer_t.clone(), some.clone()).await["asks"], json!([]), "one at a time");
    assert_eq!(act(&shop_t, id, json!({"do": "given"})).await.0, 400, "nothing goes back");
    assert_eq!(agree(&buyer_t, id, 3000).await.0, 400, "its own share");
    db().execute("UPDATE returns SET offered_at = offered_at - 6 * 86400 WHERE id = ?", [id])
        .unwrap();
    step(120).await;
    wait("the buyer hears of no answer", || async {
        told(&buyer).contains(&"return-no-answer".to_string())
    })
    .await;
    let (_, v) = act(&shop_t, id, json!({"do": "offer", "bps": 2000})).await;
    assert_eq!(
        (v["return"]["phase"].as_str(), v["return"]["offer"]["own"].as_bool()),
        (Some("bid"), Some(false)),
        "{v}"
    );
    let (_, v) = agree(&buyer_t, id, 2000).await;
    assert_eq!(v["return"]["phase"], "settle", "{v}");
    assert!(told(&shop).contains(&"return-agree".to_string()));
    assert_eq!(act(&buyer_t, id, json!({"do": "cancel"})).await.0, 400, "both agreed");
    // Brought before the judge all the same: the desk says the two are settling it, until they are late.
    let (_, judge_t) = srv.sign_in(JUDGE_KEY).await;
    event(&a, &some, "Disputed()", &[], 121);
    step(124).await;
    let desk = || async {
        let l = srv.get_as("/api/judge", &judge_t).await.1["orders"].as_array().cloned().unwrap_or_default();
        l.into_iter().find(|o| o["order"] == some.as_str()).unwrap_or(Value::Null)
    };
    wait("the dispute", || async { desk().await["status"] == "disputed" }).await;
    let t = desk().await["talks"].clone();
    assert_eq!((t["state"].as_str(), t["bps"].as_i64()), (Some("settling"), Some(2000)), "{t}");
    db().execute("UPDATE returns SET agreed_at = agreed_at - 4 * 86400 WHERE id = ?", [id]).unwrap();
    assert_eq!(desk().await["talks"]["state"], "overdue");
    db().execute("UPDATE returns SET agreed_at = NULL, agreed_bps = NULL WHERE id = ?", [id])
        .unwrap();
    assert_eq!(desk().await["talks"]["state"], "offered");
    db().execute("DELETE FROM returns WHERE id = ?", [id]).unwrap();
    assert_eq!(desk().await["talks"], Value::Null, "nothing agreed: the judge's to rule");
    // What the page offers is what is taken: in a dispute a share is still the two sides' to settle.
    assert_eq!(mine(buyer_t.clone(), some.clone()).await["asks"], json!(["part"]));
    assert_eq!(srv.get(&format!("/api/orders?order={some}")).await.1["orders"][0]["asks"], json!(["part"]));
    let (st, v) = part(json!(3000), false).await;
    assert_eq!((st, v["return"]["phase"].as_str()), (200, Some("asked")), "{v}");
    // Both agree and the seller posts the settlement on the board: it is the buyer's to accept now,
    // however late the seller was. What anyone else posts under the case, or at another share, is nothing.
    let id = v["return"]["id"].as_i64().unwrap();
    let (_, v) = agree(&shop_t, id, 3000).await;
    assert_eq!(
        (v["return"]["phase"].as_str(), &v["return"]["settlement"]),
        (Some("settle"), &Value::Null),
        "{v}"
    );
    db().execute("UPDATE returns SET agreed_at = agreed_at - 4 * 86400 WHERE id = ?", [id]).unwrap();
    let post = |by: &str, bps: u64, block: u64| {
        let doc = json!({"buyerBps": bps, "chainId": ALPHA, "expiry": 4_000_000_000u64, "instance": some, "sig": "0x", "v": "eravon.settle/1"}).to_string();
        let mut padded = doc.clone().into_bytes();
        padded.resize(doc.len().div_ceil(32) * 32, 0);
        let topics = vec![topic(consts::SIG_POSTED), format!("0x{}", pad(by)), case_of(&some), sha_hex(doc.as_bytes())];
        let data = format!("0x{}{}{}", word(32), word(doc.len() as u128), hex(&padded));
        a.lock().unwrap().push(consts::BOARD, topics, data, block);
    };
    post(BUYER, 3000, 125);
    post(&seller, 2000, 125);
    step(128).await;
    let v = mine(shop_t.clone(), some.clone()).await;
    assert_eq!((&v["return"]["settlement"], v["return"]["over"].as_bool()), (&Value::Null, Some(true)), "{v}");
    assert_eq!(v["caseId"], case_of(&some), "what Eravon's advance asks for: {v}");
    post(&seller, 3000, 129);
    step(132).await;
    let v = poll("the settlement", || async {
        Some(mine(shop_t.clone(), some.clone()).await).filter(|v| v["return"]["settlement"].is_object())
    })
    .await;
    assert_eq!(
        (v["return"]["settlement"]["until"].as_str(), v["return"]["over"].as_bool(), &v["return"]["due"]),
        (Some("2096-10-02T07:06:40Z"), Some(false), &Value::Null),
        "{v}"
    );
    assert_eq!(desk().await["talks"]["state"], "settling");
    // Asked for nowhere here, it is the buyer's to accept just the same; and what the buyer asks for
    // after it is the seller's to answer.
    assert_eq!(v["settlement"]["bps"], 3000, "{v}");
    db().execute("DELETE FROM returns WHERE id = ?", [id]).unwrap();
    let v = mine(shop_t.clone(), some.clone()).await;
    assert_eq!((&v["return"], v["settlement"]["bps"].as_i64()), (&Value::Null, Some(3000)), "{v}");
    assert_eq!(
        (&desk().await["talks"]["state"], &desk().await["talks"]["bps"]),
        (&json!("offered"), &json!(3000))
    );
    let (st, v) = part(json!(5000), false).await;
    assert_eq!(st, 200, "{v}");
    db().execute(
        "UPDATE returns SET asked_at = 3000000000, offered_at = 3000000000 WHERE chain = ? AND address = ?",
        rusqlite::params![ALPHA as i64, some],
    )
    .unwrap();
    let v = mine(shop_t.clone(), some.clone()).await;
    assert_eq!((&v["settlement"], v["return"]["phase"].as_str()), (&Value::Null, Some("asked")), "{v}");
    // The buyer's AI reads how to accept it where it reads the order.
    db().execute("DELETE FROM returns WHERE chain = ? AND address = ?", rusqlite::params![ALPHA as i64, some])
        .unwrap();
    let mut ai = Ai::register(&srv, "http://localhost/callback").await;
    ai.connect(&srv, &buyer_t, true).await;
    let v = ai.call("list_buying", json!({})).await;
    let next = |i: &str| v["orders"].as_array().unwrap().iter().find(|o| o["order"] == i).unwrap()["next"].clone();
    let how = next(&some);
    let how = how.as_str().unwrap();
    assert!(
        how.contains("30%") && how.contains("buyer-settle") && how.contains("no newline") && how.contains(&some),
        "{how}"
    );
    assert_eq!(next(&two), Value::Null, "nothing sent there");
    // Strangers see none of it.
    let (_, v) = srv.get(&format!("/api/orders?order={two}")).await;
    assert_eq!(v["orders"][0]["shop"]["address"], shop, "the shop as both sides name it: {v}");
    assert!(!v.to_string().contains("\"return\"") && !v.to_string().contains("differs"), "{v}");
}

// ---------------------------------------------------------------- an AI app connected by address

/// An app as its maker's servers behave: it registers, sends the person here, and keeps its token.
struct Ai {
    base: String,
    http: reqwest::Client,
    client: String,
    redirect: String,
    access: String,
    renew: String,
}

fn b64url(b: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

/// The parameters of an address.
fn params_of(url: &str) -> HashMap<String, String> {
    reqwest::Url::parse(url).unwrap().query_pairs().into_owned().collect()
}

impl Ai {
    async fn register(srv: &Srv, redirect: &str) -> Ai {
        let http = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap();
        // Without a token the site says where to get one.
        let r = http
            .post(format!("{}/mcp", srv.base))
            .json(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize"}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 401);
        let say = r.headers()["www-authenticate"].to_str().unwrap().to_string();
        let at = say.split("resource_metadata=\"").nth(1).unwrap().split('"').next().unwrap().to_string();
        let meta: Value = http.get(at).send().await.unwrap().json().await.unwrap();
        assert_eq!(meta["resource"], format!("{}/mcp", srv.base));
        let server = format!("{}/.well-known/oauth-authorization-server", meta["authorization_servers"][0].as_str().unwrap());
        let server: Value = http.get(server).send().await.unwrap().json().await.unwrap();
        assert_eq!(server["code_challenge_methods_supported"], json!(["S256"]));
        let r = http
            .post(server["registration_endpoint"].as_str().unwrap())
            .json(&json!({"client_name": "Claude Code", "redirect_uris": [redirect], "token_endpoint_auth_method": "none"}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 201);
        let client = r.json::<Value>().await.unwrap()["client_id"].as_str().unwrap().to_string();
        Ai {
            base: srv.base.clone(),
            http,
            client,
            redirect: redirect.into(),
            access: String::new(),
            renew: String::new(),
        }
    }

    /// Open the consent page: its address.
    async fn ask(&self, verifier: &str, redirect: &str, state: &str) -> String {
        let r = self
            .http
            .get(format!("{}/oauth/authorize", self.base))
            .query(&[
                ("response_type", "code"),
                ("client_id", self.client.as_str()),
                ("redirect_uri", redirect),
                ("state", state),
                ("code_challenge", b64url(&Sha256::digest(verifier.as_bytes())).as_str()),
                ("code_challenge_method", "S256"),
                ("resource", format!("{}/mcp", self.base).as_str()),
                ("scope", "read act"),
            ])
            .header("accept-language", "zh-CN,zh;q=0.9")
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 302);
        r.headers()["location"].to_str().unwrap().to_string()
    }

    async fn token(&self, form: &[(&str, &str)]) -> (u16, Value) {
        let r = self.http.post(format!("{}/oauth/token", self.base)).form(form).send().await.unwrap();
        (r.status().as_u16(), r.json().await.unwrap())
    }

    /// The whole of it: the person signed in with `session` agrees.
    async fn connect(&mut self, srv: &Srv, session: &str, acts: bool) {
        let verifier = "v".repeat(60);
        let page = self.ask(&verifier, &self.redirect.clone(), "st 1").await;
        let id = page
            .strip_prefix("/connect-ai.html?r=")
            .expect("the page in the browser's language")
            .to_string();
        let (st, v) = srv.get(&format!("/api/connect/{id}")).await;
        assert_eq!((st, v["maker"].as_str()), (200, Some("here")), "{v}");
        let (st, v) = srv.post_json(&format!("/api/connect/{id}"), session, json!({"acts": acts})).await;
        assert_eq!(st, 200, "{v}");
        let back = params_of(v["to"].as_str().unwrap());
        assert_eq!((back["state"].as_str(), back["iss"].as_str()), ("st 1", self.base.as_str()));
        let form = [
            ("grant_type", "authorization_code"),
            ("code", back["code"].as_str()),
            ("client_id", self.client.as_str()),
            ("redirect_uri", self.redirect.as_str()),
            ("code_verifier", verifier.as_str()),
        ];
        let (st, v) = self.token(&form).await;
        assert_eq!(st, 200, "{v}");
        self.access = v["access_token"].as_str().unwrap().into();
        self.renew = v["refresh_token"].as_str().unwrap().into();
        assert_eq!(v["scope"], if acts { "read act" } else { "read" });
        let (st, v) = self.token(&form).await;
        assert_eq!((st, v["error"].as_str()), (400, Some("invalid_grant")), "a code is good once");
    }

    async fn rpc(&self, method: &str, params: Value) -> Value {
        let r = self
            .http
            .post(format!("{}/mcp", self.base))
            .bearer_auth(&self.access)
            .header("mcp-protocol-version", "2025-11-25")
            .json(&json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
        r.json().await.unwrap()
    }

    async fn call(&self, name: &str, args: Value) -> Value {
        let v = self.rpc("tools/call", json!({"name": name, "arguments": args})).await;
        assert!(v["error"].is_null(), "{name}: {v}");
        let out = tool_json(&v);
        assert_eq!(v["result"]["isError"], false, "{name}: {out}");
        out
    }

    async fn fails(&self, name: &str, args: Value) -> String {
        let v = self.rpc("tools/call", json!({"name": name, "arguments": args})).await;
        if let Some(m) = v["error"]["message"].as_str() {
            return m.to_string();
        }
        assert_eq!(v["result"]["isError"], true, "{name}: {v}");
        tool_json(&v)["error"].as_str().unwrap().to_string()
    }
}

/// What Eravon would publish of a package's draft.
fn as_published(seller: &str, d: &Value, nonce: u64, chain: u64) -> Spec {
    let s = |k: &str| d[k].as_str().unwrap_or_default().to_string();
    let (whole, frac) = d["price"]
        .as_str()
        .unwrap()
        .split_once('.')
        .map(|(a, b)| (a.to_string(), format!("{b:0<6}")))
        .unwrap_or((s("price"), "000000".into()));
    Spec {
        nonce,
        amount: format!("{whole}{frac}").parse().unwrap(),
        delivery: Some(format!("7 天内交付 · 交付后 30 天内确认\n\n{}", s("deliveryNote"))),
        rungs: Some(
            d["ladder"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| {
                    (
                        (r["pct"].as_str().unwrap().parse::<f64>().unwrap() * 100.0) as u64,
                        r["name"].as_str().unwrap().to_string(),
                    )
                })
                .collect(),
        ),
        confirm_window: 30 * 86_400,
        series: d["seriesId"]
            .as_str()
            .map(|id| (id.to_string(), s("stage").parse().unwrap(), s("stages").parse().unwrap())),
        ..spec(chain, seller, &format!("{}\n\n{}", s("name"), s("description")))
    }
}

/// The files in a package: `bundle.json` read, the pictures by name.
fn unzip(b: &[u8]) -> (Value, Vec<(String, Vec<u8>)>) {
    let n = |at: usize, k: usize| b[at..at + k].iter().rev().fold(0usize, |a, x| a << 8 | *x as usize);
    let (mut at, mut out) = (0, Vec::new());
    while n(at, 4) == 0x0403_4b50 {
        let (len, name) = (n(at + 18, 4), n(at + 26, 2));
        let from = at + 30 + name + n(at + 28, 2);
        out.push((String::from_utf8(b[at + 30..at + 30 + name].to_vec()).unwrap(), b[from..from + len].to_vec()));
        at = from + len;
    }
    let doc = serde_json::from_slice(&out.remove(0).1).unwrap();
    (doc, out)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_ai_runs_a_shop_by_address() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (shop, session) = srv.sign_in(41).await;
    let (buyer, buyer_token) = srv.sign_in(42).await;
    let seller = format!("0x{}", "4a".repeat(20));
    set_latest(&a, 103);
    srv.indexed(103, 100).await;

    let mut ai = Ai::register(&srv, "http://localhost/callback").await;
    ai.redirect = "http://localhost:51234/callback".into();
    ai.connect(&srv, &session, true).await;
    let v = ai
        .rpc(
            "initialize",
            json!({"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}),
        )
        .await;
    assert_eq!(v["result"]["protocolVersion"], "2025-11-25");
    // Who it is, for the app to show: the site's own icon, of the same origin, PNG first.
    let icons = v["result"]["serverInfo"]["icons"].as_array().unwrap().clone();
    assert!(
        icons.iter().all(|i| i["src"].as_str().unwrap().starts_with(&format!("{}/icon", srv.base))),
        "{icons:?}"
    );
    assert_eq!(icons[0]["mimeType"], "image/png");
    let v = ai.rpc("tools/list", json!({})).await;
    let tools = v["result"]["tools"].as_array().unwrap().clone();
    let tool = |n: &str| tools.iter().find(|t| t["name"] == n);
    assert!(tool("verify_item").is_none(), "a check of the site is not asked of the site");
    assert!(tool("reply_support_mail").is_none(), "the desk's tools are the desk's");
    assert_eq!(tool("search_items").unwrap()["annotations"]["readOnlyHint"], true);
    assert_eq!(
        tool("send_message").unwrap()["annotations"],
        json!({"title": "Send message", "readOnlyHint": false, "destructiveHint": true, "idempotentHint": false, "openWorldHint": false})
    );
    assert!(!v.to_string().contains("Needs --token-file."), "nobody here has a file");

    // The site itself answers about a receipt, also through a connector.
    let why = ai.fails("hand_in_receipt", json!({"receipt": "eravon-receipt:no"})).await;
    assert!(why.contains("E_FORM") && why.contains("receipt text"), "{why}");

    // A shop from nothing: what is missing is said, and set.
    let v = ai.call("my_shop", json!({})).await;
    let todo = v["todo"].to_string();
    assert!(
        todo.contains("No Eravon seller address") && todo.contains("No return policy") && todo.contains("no name"),
        "{v}"
    );
    let v = ai.call("add_pictures", json!({})).await;
    let photo = {
        let img = RgbImage::from_fn(2400, 1800, |x, y| image::Rgb([(x % 251) as u8, (y % 241) as u8, 9]));
        let mut out = Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(img).write_to(&mut out, ImageFormat::Png).unwrap();
        out.into_inner()
    };
    let up = v["upload"].as_str().unwrap().to_string();
    let r = srv.http.post(&up).body(photo).send().await.unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(srv.http.post(&up).body("not a picture").send().await.unwrap().status(), 400);
    let v = ai.call("add_pictures", json!({"key": v["key"]})).await;
    let pic = v["pictures"][0]["sha256"].as_str().unwrap().to_string();
    let v = ai
        .call("add_pictures", json!({"urls": ["https://127.0.0.1/a.jpg", "http://x.example/a.jpg"]}))
        .await;
    assert!(v["pictures"].as_array().unwrap().iter().all(|p| p["error"].is_string()), "{v}");
    let v = ai
        .call("set_shop_profile", json!({"name": "山脚杂货", "about": "手作陶器", "picture": pic}))
        .await;
    assert!(v["shop"]["name"] == "山脚杂货" && v["shop"]["picture"].is_string(), "{v}");

    // Without the policy no goods; then it is set, and kept whole when one number changes.
    let cup = json!({
        "name": "白瓷杯", "description": "手作，容量 200 毫升。", "category": "home/tableware", "pictures": [pic], "ship_from": "CN-JX",
        "shipping": [{"to": ["CN"], "freight": "0"}, {"to": ["*"], "freight": 6.5}], "price": 25, "stock": 4, "deliver_within": "7d", "chains": [ALPHA], "language": "zh"
    });
    let v = ai.call("make_listing", cup.clone()).await;
    assert_eq!(v["problems"][0]["field"], "return_terms", "{v}");
    ai.call("set_return_terms", json!({"give": 3, "send": 7, "check": 3})).await;
    let v = ai.call("set_return_terms", json!({"days": 7})).await;
    assert_eq!((v["terms"]["give"].as_u64(), v["terms"]["days"].as_u64()), (Some(3), Some(7)), "{v}");
    let mut bad = cup.clone();
    (bad["price"], bad["category"], bad["deliver_within"]) = (json!("0"), json!("x/y"), json!("soon"));
    let v = ai.call("make_listing", bad).await;
    let fields: Vec<&str> = v["problems"].as_array().unwrap().iter().map(|p| p["field"].as_str().unwrap()).collect();
    assert_eq!(fields, ["category", "price", "deliver_within"], "all at once: {v}");
    let mut look = cup.clone();
    look["check_only"] = json!(true);
    let v = ai.call("make_listing", look).await;
    assert!(v["packages"].is_null() && v["listings"].as_array().unwrap().len() == 2, "{v}");
    assert!(
        !v["listings"].to_string().contains("```") && v["listings"][0]["deliver_within"] == "7d",
        "in words: {v}"
    );
    assert!(v["filled"].to_string().contains("confirm_within 90d"), "what was left out is said: {v}");
    let looked = v["code"].clone();
    let mut cup = cup;
    cup["code"] = looked.clone();

    // The package, taken by its link alone, is what the site then reads on chain.
    let v = ai.call("make_listing", cup).await;
    assert_eq!(v["review"], "needed");
    assert_eq!(v["code"], looked, "the code shown is the code kept");
    let code = v["code"].as_str().unwrap().to_string();
    assert!(
        ai.fails("change_listing", json!({"item": code, "price": 24}))
            .await
            .contains("not published yet"),
        "and why it cannot be changed yet"
    );
    let url = v["packages"][0]["url"].as_str().unwrap().to_string();
    let zip = srv.http.get(&url).send().await.unwrap().bytes().await.unwrap();
    let (doc, files) = unzip(&zip);
    assert_eq!(
        (doc["v"].as_str(), doc["chains"].clone(), files.len()),
        (Some("eravon.goods.bundle/1"), json!([ALPHA]), 1)
    );
    assert_eq!(sha_hex(&files[0].1), format!("0x{pic}"));
    assert_eq!(
        srv.http.get(url.replace("/api/packages/", "/api/packages/0")).send().await.unwrap().status(),
        404
    );
    let v = ai.call("listing_status", json!({"code": code})).await;
    assert!(v["say"].as_str().unwrap().starts_with("Nothing of it is on chain"), "{v}");
    for (n, d) in doc["drafts"].as_array().unwrap().iter().enumerate() {
        post_listing(&a, &as_published(&seller, d, n as u64 + 1, ALPHA), 104);
    }
    set_latest(&a, 107);
    wait("seen on chain", || async {
        ai.call("listing_status", json!({"code": code})).await["listings"].as_array().unwrap().len() == 2
    })
    .await;
    let v = ai.call("listing_status", json!({"code": code})).await;
    assert!(v["say"].as_str().unwrap().contains("has not linked"), "{v}");
    assert_eq!(
        srv.http
            .put(format!("{}/api/me/sellers/{seller}", srv.base))
            .bearer_auth(&ai.access)
            .send()
            .await
            .unwrap()
            .status(),
        401,
        "linking an address is the person's own to do"
    );
    assert_eq!(
        srv.http
            .put(format!("{}/api/me/sellers/{seller}", srv.base))
            .bearer_auth(&session)
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    let id = id_of(&seller, &code);
    let key = srv.pending_key(&id).await;
    wait("under review", || async {
        ai.call("listing_status", json!({"code": code})).await["say"]
            .as_str()
            .unwrap()
            .contains("under review")
    })
    .await;
    assert!(srv.cli(&["review", "reject", &key, "--codes", "M-IMAGE", "--note", "图太暗"]).0);
    wait("turned down", || async {
        ai.call("my_items", json!({})).await["items"][0]["state"] == "turned down"
    })
    .await;
    let v = ai.call("my_items", json!({})).await;
    assert!(
        v["items"][0]["review"]["note"] == "图太暗" && v["items"][0]["review"]["reasons"][0]["why"].as_str().unwrap().contains("picture"),
        "{v}"
    );
    assert!(srv.cli(&["review", "pass", &key]).0);
    wait("on the shelf", || async {
        ai.call("my_items", json!({})).await["items"][0]["state"] == "on the shelf"
    })
    .await;

    // Cheaper: only the price is said, everything else is read back, and no new review.
    let v = ai.call("change_listing", json!({"item": id, "price": "22.5"})).await;
    assert_eq!((v["review"].as_str(), v["code"].as_str()), (Some("kept"), Some(code.as_str())), "{v}");
    let zip = srv
        .http
        .get(v["packages"][0]["url"].as_str().unwrap())
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    let d = &unzip(&zip).0["drafts"];
    assert_eq!(
        (d[0]["price"].as_str(), d[1]["price"].as_str(), d[0]["maxOrders"].as_u64()),
        (Some("22.5"), Some("29"), Some(4)),
        "{v}"
    );
    let words = |d: &Value| d["description"].as_str().unwrap().to_string();
    assert_eq!(words(&d[0]), words(&doc["drafts"][0]), "the text is byte for byte the one that passed");
    assert_eq!(d[0]["deliveryNote"], doc["drafts"][0]["deliveryNote"]);
    let v = ai.call("change_listing", json!({"item": code, "description": "手作，容量 220 毫升。"})).await;
    assert_eq!(v["review"], "needed");
    let v = ai.call("change_listing", json!({"item": id, "copy": true, "name": "青瓷杯"})).await;
    assert!(v["code"] != code.as_str() && v["review"] == "needed", "{v}");
    assert!(ai
        .fails("change_listing", json!({"item": format!("{}-nosuchitem", &id[..8])}))
        .await
        .contains("no such item"));

    // A buyer writes; the AI answers and names a price for them alone.
    let (_, conv) = srv.post_json("/api/conversations", &buyer_token, json!({"item": id})).await;
    srv.post_json(
        &format!("/api/conversations/{}/messages", conv["id"]),
        &buyer_token,
        json!({"text": "三只多少？"}),
    )
    .await;
    let v = ai.call("my_shop", json!({})).await;
    assert!(v["todo"].to_string().contains("Unread messages"), "{v}");
    ai.call("send_message", json!({"id": conv["id"], "text": "三只 60，寄浙江包邮。"})).await;
    let v = ai.call("offer_price", json!({"conversation": conv["id"], "qty": 3, "price": 60})).await;
    assert_eq!(v["problems"][0]["field"], "offer.place", "{v}");
    let v = ai
        .call(
            "offer_price",
            json!({"conversation": conv["id"], "qty": 3, "price": 60, "place": "CN-ZJ", "note": "一起寄"}),
        )
        .await;
    assert_eq!(
        (v["listings"][0]["name"].as_str(), v["listings"][0]["price"].as_str()),
        (Some("白瓷杯 × 3"), Some("60")),
        "{v}"
    );
    let number = v["ref"].as_str().unwrap().to_string();
    let (_, read) = srv.get_as(&format!("/api/conversations/{}", conv["id"]), &buyer_token).await;
    assert_eq!(read["messages"].as_array().unwrap().last().unwrap()["request"]["ref"], number.as_str());
    let zip = srv
        .http
        .get(v["packages"][0]["url"].as_str().unwrap())
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    post_listing(&a, &as_published(&seller, &unzip(&zip).0["drafts"][0], 9, ALPHA), 108);
    set_latest(&a, 111);
    wait("the offer", || async {
        srv.get(&format!("/api/quotes?ref={number}")).await.1["quotes"][0]["price"] == "60"
    })
    .await;
    let v = ai.call("export_conversation", json!({"id": conv["id"]})).await;
    assert!(
        v["file"]["signature"].is_string() && v["file"]["timeline"].as_array().unwrap().len() == 3,
        "{v}"
    );

    // What orders wait for.
    let hash = srv.item(&id).unwrap()["parts"][0]["listings"][0]["termsHash"].as_str().unwrap().to_string();
    let at = order_at("d6");
    open_order(&a, &at, &seller, &hash, 25_000_000, 112, true);
    set_latest(&a, 115);
    wait("the order", || async {
        ai.call("my_orders", json!({})).await["orders"].as_array().unwrap().len() == 1
    })
    .await;
    let v = ai.call("my_orders", json!({})).await;
    let o = &v["orders"][0];
    assert!(
        o["status"] == "opened" && ["judge", "seller"].contains(&o["turn"].as_str().unwrap()) && o["next"].is_string(),
        "{v}"
    );
    for topic in ["start", "pay", "after", "back"] {
        let v = ai.call("buying_guide", json!({"topic": topic})).await;
        assert!(v["guide"].as_str().unwrap().contains("buyer-"), "{v}");
    }
    let v = ai.call("selling_guide", json!({"topic": "eravon"})).await;
    assert!(v["guide"].as_str().unwrap().contains(&srv.base), "{v}");
    // The guide sends the AI to market_info for what Eravon asks of it: there it is.
    let v = ai.call("market_info", json!({})).await;
    assert!(
        v["chains"][0]["id"].is_u64() && v["chains"][0]["usdc"].as_str().is_some_and(|a| a.starts_with("0x")),
        "{v}"
    );

    // Stopped by its account: a buyer's AI that asks for the item or for the shop's key is told so.
    let item = ai.call("my_items", json!({})).await["items"][0]["id"].as_str().unwrap().to_string();
    assert!(srv.cli(&["stop", "add", &shop, "--note", "演练停用"]).0);
    let mut other = Ai::register(&srv, "http://localhost/callback").await;
    other.connect(&srv, &buyer_token, true).await;
    for (tool, args) in [("get_shop", json!({"seller": seller})), ("get_item", json!({"id": item}))] {
        poll("the buyer's AI to be told", || async {
            let v = other.rpc("tools/call", json!({"name": tool, "arguments": args})).await;
            let text = v["result"]["content"][0]["text"].as_str().unwrap_or_default().to_string();
            (v["result"]["isError"] == true && text.contains("has stopped this shop") && text.contains("演练停用")).then_some(())
        })
        .await;
    }
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        c.execute(
            "INSERT OR REPLACE INTO proven_addresses (address, account, at) VALUES (?, ?, 1)",
            [BUYER, &buyer],
        )
        .unwrap();
    }
    let v = other.call("list_buying", json!({})).await;
    let theirs: Vec<&Value> = v["orders"].as_array().unwrap().iter().collect();
    assert!(!theirs.is_empty(), "the buyer has an order of that shop");
    assert!(
        theirs
            .iter()
            .all(|o| o["shopStopped"].as_str().is_some_and(|s| s.contains("Orders already open go on"))),
        "{v}"
    );
    assert!(srv.cli(&["stop", "remove", &shop]).0);

    // A stopped shop: its AI says so, with the reason, and does not send it to publish again.
    assert!(srv.cli(&["stop", "add", &seller, "--note", "演练停用"]).0);
    let v = poll("the stop", || async {
        let v = ai.call("my_items", json!({"all": true})).await;
        (v["items"][0]["state"] == "stopped by the market").then_some(v)
    })
    .await;
    assert_eq!(
        (v["stopped"][0]["note"].as_str(), v["items"][0]["onSale"].clone()),
        (Some("演练停用"), json!([])),
        "{v}"
    );
    let v = ai.call("my_shop", json!({})).await;
    assert!(v["onSale"] == 0 && v["todo"][0].as_str().unwrap().contains("stopped showing this shop"), "{v}");
    assert!(srv.cli(&["stop", "remove", &seller]).0);

    // The list of connections, and the end of one.
    let (_, l) = srv.get_as("/api/me/connections", &session).await;
    assert_eq!(
        (l["connections"][0]["name"].as_str(), l["connections"][0]["acts"].as_bool()),
        (Some("Claude Code"), Some(true)),
        "{l}"
    );
    assert_eq!(srv.get_as("/api/me/connections", &ai.access).await.0, 401, "an app does not see or change them");
    assert_eq!(
        srv.get_as("/api/me/tokens", &session).await.1["tokens"],
        json!([]),
        "nor do its tokens stand among those made by hand"
    );
    let gone = srv
        .http
        .delete(format!("{}/api/me/connections/{}", srv.base, l["connections"][0]["id"].as_str().unwrap()))
        .bearer_auth(&session)
        .send()
        .await
        .unwrap();
    assert_eq!(gone.status(), 200);
    let r = ai
        .http
        .post(format!("{}/mcp", srv.base))
        .bearer_auth(&ai.access)
        .json(&json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 401);
    assert!(r.headers()["www-authenticate"].to_str().unwrap().contains("invalid_token"));
    let _ = (shop, buyer);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn connecting_holds_its_doors() {
    let (_a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (_, session) = srv.sign_in(43).await;
    let (_, other) = srv.sign_in(44).await;
    let register = |uris: Value| {
        let (http, base) = (srv.http.clone(), srv.base.clone());
        async move {
            http.post(format!("{base}/oauth/register"))
                .json(&json!({"client_name": "Claude", "redirect_uris": uris}))
                .send()
                .await
                .unwrap()
                .status()
                .as_u16()
        }
    };
    assert_eq!(register(json!(["https://evil.example/cb"])).await, 400);
    assert_eq!(register(json!(["https://claude.ai/api/mcp/auth_callback"])).await, 201);

    // An app that names more than is known keeps the known; what else it named is refused later.
    let mixed: Value = srv
        .http
        .post(format!("{}/oauth/register", srv.base))
        .json(&json!({"client_name": "Cursor", "redirect_uris": ["cursor://anysphere.cursor-mcp/oauth/callback", "https://www.cursor.com/agents/mcp/oauth/callback", "https://evil.example/cb", "http://localhost:8787/callback"]}))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        mixed["redirect_uris"],
        json!(["https://www.cursor.com/agents/mcp/oauth/callback", "http://localhost:8787/callback"])
    );

    let mut ai = Ai::register(&srv, "http://localhost/callback").await;
    let verifier = "w".repeat(50);
    // Sent back anywhere else, nobody is asked.
    for to in ["https://evil.example/cb", "http://localhost/other", "https://claude.ai/api/mcp/auth_callback"] {
        assert_eq!(ai.ask(&verifier, to, "s").await, "/connect-ai.html?e=app", "{to}");
    }
    let page = ai.ask(&verifier, "http://localhost:7/callback", "s").await;
    let id = page.split("r=").nth(1).unwrap().to_string();
    // Nobody signed in, nothing given.
    assert_eq!(
        srv.http
            .post(format!("{}/api/connect/{id}", srv.base))
            .json(&json!({"acts": true}))
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    let (_, v) = srv.post_json(&format!("/api/connect/{id}"), &session, json!({"acts": true})).await;
    let code = params_of(v["to"].as_str().unwrap())["code"].clone();
    assert_eq!(
        srv.post_json(&format!("/api/connect/{id}"), &other, json!({"acts": true})).await.0,
        404,
        "said once"
    );
    // The code without its verifier, and then it is spent.
    let form = |v: &'static str| {
        [
            ("grant_type", "authorization_code"),
            ("client_id", ""),
            ("redirect_uri", "http://localhost:7/callback"),
            ("code_verifier", v),
            ("code", ""),
        ]
    };
    let mut f = form("xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx");
    (f[1].1, f[4].1) = (&ai.client, &code);
    assert_eq!(ai.token(&f).await.1["error"], "invalid_grant");
    let w = verifier.clone();
    f[3].1 = &w;
    assert_eq!(ai.token(&f).await.1["error"], "invalid_grant", "one try");
    // Turned down.
    let page = ai.ask(&verifier, "http://localhost:7/callback", "s").await;
    let id = page.split("r=").nth(1).unwrap().to_string();
    let v: Value = srv
        .http
        .delete(format!("{}/api/connect/{id}", srv.base))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(params_of(v["to"].as_str().unwrap())["error"], "access_denied");

    // One that only reads: no tool that acts is offered, and none is taken.
    ai.connect(&srv, &session, false).await;
    let v = ai.rpc("tools/list", json!({})).await;
    let names: Vec<&str> = v["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert!(
        names.contains(&"my_orders") && !names.contains(&"send_message") && !names.contains(&"make_listing"),
        "{names:?}"
    );
    assert!(v["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .all(|t| t["annotations"]["readOnlyHint"] == true));
    assert!(ai.fails("send_message", json!({"id": 1, "text": "x"})).await.contains("only reads"));
    assert_eq!(
        srv.post_json("/api/me/picture-link", &ai.access, Value::Null).await.0,
        403,
        "nor past the tools"
    );
    ai.call("my_shop", json!({})).await;

    // Renewing: twice at once is taken, long after is a copy and ends it.
    let app = ai.client.clone();
    let renew = |r: String| {
        let (http, base, client) = (srv.http.clone(), srv.base.clone(), app.clone());
        async move {
            let r = http
                .post(format!("{base}/oauth/token"))
                .form(&[("grant_type", "refresh_token"), ("refresh_token", &r), ("client_id", &client)])
                .send()
                .await
                .unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap())
        }
    };
    let first = ai.renew.clone();
    let (st, one) = renew(first.clone()).await;
    let (st2, two) = renew(first.clone()).await;
    assert_eq!((st, st2), (200, 200));
    for v in [&one, &two] {
        assert_eq!(srv.get_as("/api/me", v["access_token"].as_str().unwrap()).await.0, 200);
    }
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(5)).unwrap();
        c.execute("UPDATE connection_renewals SET taken_at = taken_at - 1000 WHERE taken_at IS NOT NULL", [])
            .unwrap();
    }
    assert_eq!(renew(first).await.1["error"], "invalid_grant");
    assert_eq!(
        renew(two["refresh_token"].as_str().unwrap().into()).await.1["error"],
        "invalid_grant",
        "ended for whoever holds the rest"
    );
    assert_eq!(srv.get_as("/api/me", two["access_token"].as_str().unwrap()).await.0, 401);

    // Gemini keeps the token it renews with, as Google asks; Grok is called by its own name.
    let google = "https://oauth-redirect.googleusercontent.com/r/user_bound_custom-mcp-77-site_example";
    let mut gemini = Ai::register(&srv, google).await;
    let page = gemini.ask(&verifier, google, "g").await;
    let id = page.split("r=").nth(1).unwrap().to_string();
    assert_eq!(srv.get(&format!("/api/connect/{id}")).await.1, json!({"name": "Gemini", "maker": "gemini"}));
    let (_, v) = srv.post_json(&format!("/api/connect/{id}"), &session, json!({"acts": true})).await;
    let back = params_of(v["to"].as_str().unwrap());
    let form = [
        ("grant_type", "authorization_code"),
        ("code", back["code"].as_str()),
        ("client_id", gemini.client.as_str()),
        ("redirect_uri", google),
        ("code_verifier", verifier.as_str()),
    ];
    let (_, v) = gemini.token(&form).await;
    gemini.renew = v["refresh_token"].as_str().unwrap().into();
    for _ in 0..2 {
        let (st, v) = gemini
            .token(&[("grant_type", "refresh_token"), ("refresh_token", &gemini.renew), ("client_id", &gemini.client)])
            .await;
        assert_eq!((st, v["refresh_token"].as_str()), (200, Some(gemini.renew.as_str())), "{v}");
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(5)).unwrap();
        c.execute("UPDATE connection_renewals SET taken_at = taken_at - 1000 WHERE taken_at IS NOT NULL", [])
            .unwrap();
    }
    let grok = "https://www.cursor.com/agents/mcp/oauth/callback";
    let bot = Ai {
        client: "https://cursor.com/oauth/mcp-client.json".into(),
        ..Ai::register(&srv, grok).await
    };
    let page = bot.ask(&verifier, grok, "k").await;
    assert_eq!(
        srv.get(&format!("/api/connect/{}", page.split("r=").nth(1).unwrap())).await.1["name"],
        "Grok Bot"
    );

    // Antigravity: by the address of its own description, and its agents at Google by registering.
    let app_back = "https://antigravity.google/oauth-callback";
    let anti = Ai {
        client: "https://antigravity.google/oauth/client-metadata.json".into(),
        ..Ai::register(&srv, app_back).await
    };
    let page = anti.ask(&verifier, app_back, "a").await;
    let id = page.split("r=").nth(1).unwrap().to_string();
    assert_eq!(
        srv.get(&format!("/api/connect/{id}")).await.1,
        json!({"name": "Antigravity", "maker": "antigravity"})
    );
    let (_, v) = srv.post_json(&format!("/api/connect/{id}"), &session, json!({"acts": true})).await;
    let to = v["to"].as_str().unwrap().to_string();
    assert!(to.starts_with(&format!("{app_back}?")), "{to}");
    let form = [
        ("grant_type", "authorization_code"),
        ("code", &params_of(&to)["code"]),
        ("client_id", &anti.client),
        ("redirect_uri", app_back),
        ("code_verifier", &verifier),
    ];
    assert_eq!(anti.token(&form).await.0, 200);
    let far = "https://antigravity.google.com/oauth/callback";
    let agents = Ai::register(&srv, far).await;
    let page = agents.ask(&verifier, far, "b").await;
    assert_eq!(
        srv.get(&format!("/api/connect/{}", page.split("r=").nth(1).unwrap())).await.1["maker"],
        "antigravity"
    );
    // Its description does not stand for another maker's way back.
    assert!(anti.ask(&verifier, "https://claude.ai/api/mcp/auth_callback", "c").await.ends_with("e=app"));

    // A token made by hand works at the same address, and keeps to what it could do.
    let (_, v) = srv.post_json("/api/me/tokens", &session, json!({"label": "x"})).await;
    ai.access = v["token"].as_str().unwrap().into();
    ai.call("my_account", json!({})).await;
    assert!(ai.fails("set_shop_profile", json!({"name": "x"})).await.contains("signed-in account alone"));
    // Not for a page of another site, and only by POST.
    let send = |m: reqwest::Method, origin: &'static str| {
        ai.http
            .request(m, format!("{}/mcp", srv.base))
            .bearer_auth(&ai.access)
            .header("origin", origin)
            .json(&json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}))
            .send()
    };
    assert_eq!(send(reqwest::Method::POST, "https://evil.example").await.unwrap().status(), 403);
    assert_eq!(send(reqwest::Method::POST, "https://claude.ai").await.unwrap().status(), 200);
    assert_eq!(send(reqwest::Method::GET, "https://claude.ai").await.unwrap().status(), 405);
    let note = ai
        .http
        .post(format!("{}/mcp", srv.base))
        .bearer_auth(&ai.access)
        .json(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
        .send()
        .await
        .unwrap();
    assert_eq!(note.status(), 202);
    // Giving it back ends it.
    ai.connect(&srv, &session, true).await;
    ai.http
        .post(format!("{}/oauth/revoke", srv.base))
        .form(&[("token", &ai.access)])
        .send()
        .await
        .unwrap();
    assert_eq!(srv.get_as("/api/me", &ai.access).await.0, 401);
    assert_eq!(renew(ai.renew.clone()).await.0, 400);
}

/// A shop whose key was changed in Eravon goes on under the new key once that key has signed:
/// the old one signs nobody in and adds nothing, and stays in the shop's record.
#[tokio::test]
async fn a_changed_key_hands_the_shop_over() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (old, token) = srv.sign_in(7).await;
    let (_, elsewhere) = srv.sign_in(7).await;
    let next_key = SigningKey::from_slice(&[8; 32]).unwrap();
    let next = address_of(&next_key);
    let pic = srv.upload(&token, 5).await["sha256"].as_str().unwrap().to_string();
    let sell = |key: &str, item: &str| {
        let block = format!("item {item}\ncategory home/tableware\naccount {old}");
        spec(ALPHA, key, &goods("茶杯", "白瓷。", &block, &[(&pic, "杯.jpg")]))
    };
    let mut first = sell(&old, "cup00001");
    first.expiry = 1_900_000_000;
    let first = post_listing(&a, &first, 101);
    set_latest(&a, 104);
    srv.indexed(104, 100).await;
    let pass = |id: String| {
        let srv = &srv;
        async move {
            let key = srv.pending_key(&id).await;
            assert!(srv.cli(&["review", "pass", &key]).0);
        }
    };
    pass(id_of(&old, "cup00001")).await;
    poll("the shop in the catalog", || async {
        srv.catalog()["sellers"].as_array().filter(|l| l.len() == 1).cloned()
    })
    .await;
    let order = order_at("d1");
    open_order(&a, &order, &old, &first.terms_hash, 25_000_000, 105, true);
    set_latest(&a, 108);
    srv.indexed(108, 100).await;

    let says = |m: &Mock, of: &str, to: &str| {
        let data = format!("{}{}", &topic("current(address)")[..10], pad(of));
        m.lock()
            .unwrap()
            .calls
            .insert((akhuzan_market::keys::BOOK.into(), data), format!("0x{}", pad(to)));
    };
    let replace = |t: &str| {
        let (srv, path, t) = (&srv, format!("/api/me/sellers/{old}/replace"), t.to_string());
        async move { srv.post_json(&path, &t, json!({"lang": "en"})).await }
    };
    // The chains cannot be read; then neither shows a change; then only one of them does.
    let (st, v) = replace(&token).await;
    assert!(st >= 500 && v.to_string().contains("could not be read"), "{st} {v}");
    says(&a, &old, &old);
    says(&b, &old, &old);
    let (st, v) = replace(&token).await;
    assert!(st == 403 && v.to_string().contains("change it in Eravon first"), "{v}");
    says(&b, &old, &next);
    let (st, v) = replace(&token).await;
    assert!(st == 403 && v.to_string().contains("still sells on alpha"), "{v}");
    let v = srv.get_as("/api/me/keys", &token).await.1;
    assert_eq!(v["keys"], json!([{"address": old, "changedTo": next, "waiting": [ALPHA], "unclear": false}]));
    says(&a, &old, &next);
    let (_, stranger) = srv.sign_in(9).await;
    assert_eq!(replace(&stranger).await.0, 404, "not a shop of that account");

    let (st, v) = replace(&token).await;
    assert_eq!((st, v["address"].as_str()), (200, Some(next.as_str())), "{v}");
    let l = read_proof_link(v["link"].as_str().unwrap());
    let text = format!(
        "eravon.address/1\nsite:127.0.0.1\naccount:{}\naddress:{}\nnonce:{}\nexpires:{}\nback:{}",
        l["u"],
        l["a"],
        l["n"],
        l["x"],
        hex(&Sha256::digest(&l["back"]))
    );
    let answer = |k: &SigningKey| srv_answer(&srv, &token, &l["n"], personal_sign(k, &text));
    let (st, _) = answer(&SigningKey::from_slice(&[7; 32]).unwrap()).await;
    assert_eq!(st, 403, "the old key cannot sign for the new one");
    assert_eq!(srv.get_as("/api/me", &token).await.1["sellers"], json!([old]), "nothing changed yet");
    let (st, v) = answer(&next_key).await;
    assert_eq!((st, v["replaced"].as_str()), (200, Some(old.as_str())), "{v}");
    assert_eq!(answer(&next_key).await.0, 200, "the page can be loaded again");

    let me = srv.get_as("/api/me", &token).await.1;
    assert_eq!((&me["sellers"], &me["proven"]), (&json!([next]), &json!([next])), "{me}");
    assert_eq!(srv.get_as("/api/me", &elsewhere).await.0, 401, "a session of the old key has ended");
    assert_eq!(srv.sign_in(8).await.0, next);
    let (_, by_next) = srv.sign_in(8).await;
    assert_eq!(srv.get_as("/api/me", &by_next).await.1["address"], old.as_str(), "the same account");
    // The old key opens nothing and cannot come back.
    let ch = srv.post_json("/api/auth/challenge", "", json!({"address": old})).await.1;
    let sig = personal_sign(&SigningKey::from_slice(&[7; 32]).unwrap(), ch["message"].as_str().unwrap());
    let (st, v) = srv
        .post_json("/api/auth/login", "", json!({"address": old, "nonce": ch["nonce"], "signature": sig}))
        .await;
    assert!(st == 403 && v["error"]["code"] == "E_REPLACED" && v.to_string().contains(&next), "{v}");
    let r = srv
        .http
        .put(format!("{}/api/me/sellers/{old}", srv.base))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 403);
    assert_eq!(replace(&token).await.0, 403);

    // Eravon takes the old listings down as it changes the key. The open order is still the shop's
    // to deliver, and the record goes on under the new key.
    revoke(&a, &old, &first.terms_hash, 109);
    let left = srv.get_as("/api/me/former", &token).await.1;
    assert_eq!(left["former"][0]["address"], old.as_str(), "{left}");
    post_listing(&a, &sell(&next, "cup00002"), 109);
    set_latest(&a, 112);
    srv.indexed(112, 100).await;
    pass(id_of(&next, "cup00002")).await;
    let p = poll("the change in the shop's profile", || async {
        let p: Value = serde_json::from_slice(&std::fs::read(srv.data().join("public/profiles.json")).ok()?).ok()?;
        Some(p["accounts"][&old].clone()).filter(|p| p["sellers"] == json!([next]))
    })
    .await;
    assert_eq!((&p["lineage"][0]["from"], &p["lineage"][0]["to"]), (&json!(old), &json!(next)), "{p}");
    assert_eq!(
        srv.get_as("/api/me", &token).await.1["sellers"],
        json!([next]),
        "the old key is not linked again by its postings"
    );
    let mut ai = Ai::register(&srv, "http://localhost/callback").await;
    ai.connect(&srv, &token, true).await;
    let v = ai.call("get_shop", json!({"seller": old})).await;
    assert_eq!(
        (&v["shop"]["address"], &v["profile"]["changedAddresses"][0]["from"]),
        (&json!(next), &json!(old)),
        "{v}"
    );
}

async fn srv_answer(srv: &Srv, token: &str, nonce: &str, signature: String) -> (u16, Value) {
    srv.post_json("/api/proofs", token, json!({"nonce": nonce, "signature": signature})).await
}

/// A buyer who only ever speaks to an AI: it saves, follows, sets the reminders up, and the
/// orders of the address the account signs in with are told without asking.
#[tokio::test]
async fn an_ai_keeps_a_buyer_informed() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (seller, shop) = srv.sign_in(51).await;
    let (buyer, session) = srv.sign_in(52).await;
    let pic = srv.upload(&shop, 5).await["sha256"].as_str().unwrap().to_string();
    let block = format!("item cup00001\ncategory home/tableware\naccount {seller}");
    let l = post_listing(&a, &spec(ALPHA, &seller, &goods("茶杯", "白瓷。", &block, &[(&pic, "杯.jpg")])), 101);
    set_latest(&a, 104);
    srv.indexed(104, 100).await;
    let item = id_of(&seller, "cup00001");
    let key = srv.pending_key(&item).await;
    assert!(srv.cli(&["review", "pass", &key]).0);
    poll("the item", || async { srv.item(&item) }).await;

    let mut ai = Ai::register(&srv, "http://localhost/callback").await;
    ai.connect(&srv, &session, true).await;
    ai.call("save_item", json!({"item": item})).await;
    ai.call("follow_shop", json!({"shop": seller})).await;
    let v = ai.call("my_saved", json!({})).await;
    assert_eq!(
        (&v["items"][0]["title"], &v["items"][0]["soldOut"], &v["shops"][0]["shop"]),
        (&json!("茶杯"), &json!(false), &json!(seller)),
        "{v}"
    );
    assert_eq!(
        srv.get_as("/api/me/records", &session).await.1["fav"],
        json!([item]),
        "the same list the pages show"
    );
    ai.call("save_item", json!({"item": item, "on": false})).await;
    ai.call("follow_shop", json!({"shop": seller, "on": false})).await;
    let v = ai.call("my_saved", json!({})).await;
    assert_eq!((&v["items"], &v["shops"]), (&json!([]), &json!([])), "{v}");

    let v = ai.call("my_notices", json!({})).await;
    assert!(
        v["ownAddresses"] == json!([buyer]) && v["kinds"]["orders"] == true && v["next"].is_string(),
        "{v}"
    );
    // This site has neither mail nor a bot: an AI that reads this does not offer them.
    assert!(
        v["channels"] == json!({"browser": 0, "app": 0}) && v["next"].as_str().unwrap().contains("no e-mail or Telegram"),
        "{v}"
    );
    let v = ai.call("set_notices", json!({"kind": "watch", "on": false})).await;
    assert!(v["kinds"]["watch"] == false && v["kinds"]["orders"] == true, "{v}");
    let v = ai.call("set_notices", json!({"kind": "watch", "on": true})).await;
    assert_eq!(v["kinds"]["watch"], true, "{v}");
    let v = ai.call("notice_address", json!({"address": BUYER})).await;
    assert_eq!(v["addedAddresses"], json!([BUYER]), "{v}");
    let v = ai.call("notice_address", json!({"address": BUYER, "on": false})).await;
    assert_eq!(v["addedAddresses"], json!([]), "{v}");

    // A connection that only reads is shown the lists and none of the switches.
    let mut reader = Ai::register(&srv, "http://localhost/callback").await;
    reader.connect(&srv, &session, false).await;
    let v = reader.rpc("tools/list", json!({})).await.to_string();
    assert!(
        v.contains("my_saved") && v.contains("my_notices") && !v.contains("notice_channel") && !v.contains("save_item\""),
        "{v}"
    );

    // With a channel, an order of the sign-in address is told though nobody named the address.
    let db = || rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
    db().execute(
        "INSERT INTO telegram_links (account, chat, lang, created_at) VALUES (?, 951, 'en', 1)",
        [&buyer],
    )
    .unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let block = ((now - T0) / 12) as u64 + 5;
    let order = order_at("e1");
    let case = open_order(&a, &order, &seller, &l.terms_hash, 25_000_000, block, true);
    // A judge is drawn, and has not said yes yet.
    let seat = |accepted: i64| {
        let answer = |w: Vec<u128>| format!("0x{}", w.iter().map(|x| word(*x)).collect::<String>());
        let (mut status, mut s) = (vec![0u128; 16], vec![0u128; 17]);
        (status[0], status[1], s[0], s[7]) = (1, 1, 32, accepted as u128);
        let mut st = a.lock().unwrap();
        st.calls.insert((order.clone(), consts::selector("status()")), answer(status));
        let ask = format!("{}{}{}", consts::selector("seatOf(bytes32,uint64)"), case.trim_start_matches("0x"), word(0));
        st.calls.insert((order.clone(), ask), answer(s));
    };
    seat(0);
    bought_by(&a, &buyer);
    set_latest(&a, block + 3);
    poll("the reminder", || async {
        let c = db();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        let n: i64 = c
            .query_row("SELECT COUNT(*) FROM notes WHERE account = ? AND kind = 'buy-opened'", [&buyer], |r| r.get(0))
            .unwrap();
        (n == 1).then_some(())
    })
    .await;

    // Once the judge has the case the buyer can send the address, and is told so, once. Not while
    // the judge is only asked.
    let told = || {
        let c = db();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        c.query_row("SELECT COUNT(*) FROM notes WHERE account = ? AND kind = 'buy-seated'", [&buyer], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
    };
    let again = || {
        let c = db();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        c.execute("UPDATE order_views SET read_at = 0", []).unwrap()
    };
    poll("the seat read", || async { (again() > 0).then_some(()) }).await;
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert_eq!(told(), 0, "asked, not accepted");
    seat(time_of(block + 1));
    again();
    poll("the buyer told", || async { (told() == 1).then_some(()) }).await;
    again();
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert_eq!(told(), 1);
    assert_eq!(notify_words("buy-seated", "zh"), ("圣山市场", "判官已接单 · 可以把收货地址发给卖家了"));
}

/// Sets of listing terms, kept like addresses: the default one, or the one named, fills what a
/// listing leaves out; and an AI does with them everything the page does.
#[tokio::test]
async fn terms_templates_fill_listings() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (seller, session) = srv.sign_in(61).await;
    let (_, stranger) = srv.sign_in(62).await;
    let call = |t: &str, m: reqwest::Method, path: String, body: Value| {
        let (t, srv) = (t.to_string(), &srv);
        async move {
            let r = srv
                .http
                .request(m, format!("{}/api/me/templates{path}", srv.base))
                .bearer_auth(t)
                .json(&body)
                .send()
                .await
                .unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap_or(Value::Null)["templates"].clone())
        }
    };
    use reqwest::Method;
    let add = |name: &str, terms: Value| call(&session, Method::POST, String::new(), json!({"name": name, "terms": terms}));
    assert_eq!(srv.get_as("/api/me", &session).await.1["templates"], json!([]));
    for bad in [
        json!({"confirm": {"home": 0}}),
        json!({"confirm": {"home": 366}}),
        json!({"open": 73}),
        json!({"refunds": [{"percent": 0, "when": "x"}]}),
        json!({"shipFrom": "China"}),
        json!({"chains": [5]}),
        json!({"price": "3"}),
    ] {
        assert_eq!(add("甲", bad.clone()).await.0, 400, "{bad}");
    }
    assert_eq!(add(" ", json!({})).await.0, 400, "a name is due");
    let (st, l) = add(
        "国内小件",
        json!({"deliver": {"home": 5}, "confirm": {"home": 14}, "note": "用气泡膜包装。", "shipFrom": "CN-ZJ"}),
    )
    .await;
    assert_eq!(
        (st, &l[0]["default"], &l[0]["confirm"]["home"]),
        (200, &json!(true), &json!(14)),
        "the first is the default: {l}"
    );
    assert_eq!(add("国内小件", json!({})).await.0, 400, "a name once");
    let one = l[0]["id"].as_str().unwrap().to_string();
    for (m, p) in [
        (Method::PUT, format!("/{one}")),
        (Method::DELETE, format!("/{one}")),
        (Method::PUT, format!("/{one}/default")),
    ] {
        assert_eq!(call(&stranger, m, p.clone(), json!({"name": "x"})).await.0, 404, "another account's: {p}");
    }

    // A read-only connection sees them and changes nothing.
    let mut reader = Ai::register(&srv, "http://localhost/callback").await;
    reader.connect(&srv, &session, false).await;
    let v = reader.rpc("tools/list", json!({})).await.to_string();
    assert!(!v.contains("\"terms_template\"") && v.contains("\"my_shop\""), "{v}");

    let mut ai = Ai::register(&srv, "http://localhost/callback").await;
    ai.connect(&srv, &session, true).await;
    ai.call("set_return_terms", json!({"give": 3, "send": 7, "check": 3})).await;
    // Added, seen, changed, made the default and deleted by the AI.
    let v = ai
        .call(
            "terms_template",
            json!({"do": "add", "name": "寄往国外", "deliver_home": 6, "deliver_abroad": 40, "confirm_abroad": 80, "open_hours": 48, "chains": [BETA],
                   "refunds": [{"percent": 100, "when": "没有送到"}, {"percent": 0, "when": "照说明交付"}]}),
        )
        .await;
    assert_eq!(v["termTemplates"].as_array().unwrap().len(), 2, "{v}");
    assert!(v["termTemplates"][0]["default"] == true && v["termTemplates"][1]["default"] == false, "{v}");
    let v = ai
        .call(
            "terms_template",
            json!({"do": "change", "template": "寄往国外", "note": "附海关申报单。", "open_hours": 36}),
        )
        .await;
    let t = &v["termTemplates"][1];
    assert!(
        t["note"] == "附海关申报单。" && t["open"] == 36 && t["deliver"]["abroad"] == 40 && t["refunds"][0]["percent"] == 0.0,
        "what is left out stays: {v}"
    );
    assert_eq!(ai.call("my_shop", json!({})).await["termTemplates"], v["termTemplates"]);
    let no = ai
        .rpc(
            "tools/call",
            json!({"name": "terms_template", "arguments": {"do": "change", "template": "没有这套", "note": "x"}}),
        )
        .await;
    assert!(no["result"]["isError"] == true && no.to_string().contains("my_shop lists them"), "{no}");

    let pic = srv.upload(&session, 5).await["sha256"].as_str().unwrap().to_string();
    let item = |more: Value| {
        let mut g = json!({"name": "茶杯", "description": "白瓷。", "category": "home/tableware", "pictures": [pic], "price": "25",
                           "shipping": [{"to": ["CN"], "freight": "0"}], "language": "zh", "check_only": true});
        g.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        g
    };
    let times = |v: &Value| {
        let l = &v["listings"][0];
        ["deliver_within", "confirm_within", "open_within"].map(|k| l[k].as_str().unwrap_or_else(|| panic!("{v}")).to_string())
    };
    // The default one fills what is left out, says so, and what the listing says itself comes first.
    let v = ai.call("make_listing", item(json!({}))).await;
    assert_eq!(times(&v), ["5d", "14d", "1d"], "{v}");
    let terms = v["listings"][0]["terms"].as_str().unwrap().to_string();
    assert!(
        v["template"] == "国内小件" && terms.contains("从浙江寄往") && terms.contains("用气泡膜包装。"),
        "{v}"
    );
    assert!(v["filled"].to_string().contains("terms template 国内小件"), "{v}");
    let v = ai
        .call(
            "make_listing",
            item(json!({"confirm_within": "20d", "deliver_within": "3d", "note": "另行说明。"})),
        )
        .await;
    assert_eq!(times(&v)[..2], ["3d", "20d"], "{v}");
    let terms = v["listings"][0]["terms"].as_str().unwrap().to_string();
    assert!(terms.contains("另行说明。") && !terms.contains("气泡膜"), "{terms}");
    // Another by its name or its id; none of them; one that is not there.
    let id = t["id"].as_str().unwrap().to_string();
    for which in ["寄往国外", id.as_str()] {
        let v = ai
            .call("make_listing", item(json!({"template": which, "shipping": [{"to": ["DE"], "freight": "0"}]})))
            .await;
        assert_eq!(times(&v), ["40d", "80d", "36h"], "{v}");
        assert!(v["chains"] == json!([BETA]) && v["listings"][0].to_string().contains("没有送到"), "{v}");
    }
    let v = ai.call("make_listing", item(json!({"template": "none", "deliver_within": "3d"}))).await;
    assert!(times(&v) == ["3d", "30d", "1d"] && v["template"].is_null(), "{v}");
    let v = ai.call("make_listing", item(json!({"template": "没有这套"}))).await;
    assert_eq!(v["problems"][0]["field"], "template", "{v}");

    // Where it ships, what stays the same from item to item, and what a listing says over it.
    for bad in [
        json!({"shipping": [{"to": [], "freight": "0"}]}),
        json!({"shipping": [{"to": ["CN"], "freight": "0"}, {"to": ["CN"], "freight": "1"}]}),
        json!({"shipping": [{"to": ["CN"], "freight": "x"}]}),
        json!({"elsewhere": "maybe"}),
        json!({"proofs": ["promise"]}),
        json!({"licence": "长".repeat(201)}),
        json!({"referrer": format!("0x{}", "5".repeat(40))}),
    ] {
        assert_eq!(add("乙", bad.clone()).await.0, 400, "{bad}");
    }
    let v = ai
        .call(
            "terms_template",
            json!({"do": "add", "name": "亚洲小件", "deliver_abroad": 20, "elsewhere": "ask", "duty": "paid", "private_ruling": false,
                   "shipping": [{"to": ["CN"], "freight": "0"}, {"to": ["JP", "KR"], "freight": "6"}],
                   "proofs": ["record", "waybill"], "digital_format": "PDF", "digital_licence": "可商用，不得转售", "bought": true}),
        )
        .await;
    let t = v["termTemplates"].as_array().unwrap().last().unwrap().clone();
    assert!(
        t["proofs"] == json!(["waybill", "record"]) && t["privateRuling"] == false && t["bought"] == true && t["shipping"][1]["to"] == json!(["JP", "KR"]),
        "{t}"
    );
    let asia = |more: Value| {
        let mut g = item(json!({"template": "亚洲小件"}));
        g.as_object_mut().unwrap().remove("shipping");
        g.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        g
    };
    // The set says the taxes are in the price; what they come to is said anew for each listing.
    let v = ai.call("make_listing", asia(json!({}))).await;
    assert_eq!(v["problems"][0]["field"], "duty_note", "{v}");
    assert_eq!(v["problems"].as_array().unwrap().len(), 1, "{v}");
    let taxed = json!({"duty_note": "寄往日本与韩国，按成交价申报，含关税与消费税"});
    let v = ai.call("make_listing", asia(taxed)).await;
    let all = v["listings"].to_string();
    assert!(
        all.contains("由卖家查询并支付") && all.contains("卖家的税费说明：寄往日本与韩国，按成交价申报"),
        "{v}"
    );
    assert!(
        v["listings"].as_array().unwrap().len() == 2 && all.contains("日本") && all.contains("已含在价格内") && !all.contains("哈希摘要"),
        "two tiers from the set, duties paid, no private ruling: {v}"
    );
    assert!(v["filled"].to_string().contains("give source with its url"), "said, not passed over: {v}");
    let v = ai
        .call(
            "make_listing",
            asia(json!({"deliver_within": "7d", "source": {"url": "https://item.jd.com/100012043978.html"}, "shipping": [{"to": ["CN"], "freight": "2"}]})),
        )
        .await;
    let one = v["listings"].to_string();
    assert!(
        v["listings"].as_array().unwrap_or_else(|| panic!("{v}")).len() == 1 && !one.contains("日本") && v["filled"].to_string().contains("proofs"),
        "what the listing says comes first, the proofs from the set: {v}"
    );
    let v = ai
        .call(
            "make_listing",
            asia(json!({"deliver_within": "24h", "category": "digital/templates", "digital": {"contents": "3 组笔刷", "format": "ABR"}})),
        )
        .await;
    let digital = v["listings"][0]["terms"].as_str().unwrap_or_else(|| panic!("{v}")).to_string();
    assert!(
        digital.contains("格式：ABR") && digital.contains("授权范围：可商用，不得转售"),
        "its own format, the set's licence: {digital}"
    );
    // A freight left open has to be said; back to the site's defaults with nothing in it.
    let v = ai
        .call(
            "terms_template",
            json!({"do": "change", "template": "亚洲小件", "shipping": [{"to": ["US"], "freight": ""}], "private_ruling": true}),
        )
        .await;
    assert!(v["termTemplates"].as_array().unwrap().last().unwrap()["privateRuling"].is_null(), "{v}");
    let v = ai.call("make_listing", asia(json!({}))).await;
    assert!(
        v["problems"][0]["field"] == "shipping" && v["problems"][0]["say"].to_string().contains("tier 1"),
        "{v}"
    );
    let v = ai
        .call(
            "terms_template",
            json!({"do": "change", "template": "亚洲小件", "shipping": [], "bought": false, "elsewhere": "", "duty": ""}),
        )
        .await;
    assert!(v["termTemplates"].as_array().unwrap().last().unwrap()["shipping"] == json!([]), "{v}");
    let v = ai.call("make_listing", asia(json!({}))).await;
    assert_eq!(v["problems"][0]["field"], "shipping", "an AI has to say where it goes: {v}");
    ai.call("terms_template", json!({"do": "delete", "template": "亚洲小件"})).await;

    // An item on chain keeps its own terms when it is changed, unless a set is named for it.
    let block = format!("item cup00001\ncategory home/tableware\nship-from CN-GD\naccount {seller}\nserves CN\npostage 0");
    post_listing(&a, &spec(ALPHA, &seller, &goods("茶杯", "白瓷。", &block, &[(&pic, "杯.jpg")])), 101);
    set_latest(&a, 104);
    srv.indexed(104, 100).await;
    let old = id_of(&seller, "cup00001");
    let v = poll("the item to change", || async {
        let v = ai
            .call("change_listing", json!({"item": old, "price": "26", "refunds": [{"percent": 0, "when": "照说明"}, {"percent": 100, "when": "未送到"}], "check_only": true, "language": "zh"}))
            .await;
        v["listings"].is_array().then_some(v)
    })
    .await;
    let own = times(&v);
    assert!(own != ["5d", "14d", "1d"] && v["template"].is_null(), "{v}");
    let v = ai
        .call(
            "change_listing",
            json!({"item": old, "template": "寄往国外", "check_only": true, "language": "zh"}),
        )
        .await;
    let now = times(&v);
    assert_eq!(
        (now[0].as_str(), &now[1], now[2].as_str()),
        ("6d", &own[1], "36h"),
        "the set where it speaks, the item's own where not: {v}"
    );
    assert!(v["listings"][0]["terms"].as_str().unwrap().contains("附海关申报单。"), "{v}");

    let v = ai.call("terms_template", json!({"do": "default", "template": id})).await;
    assert!(v["termTemplates"][0]["default"] == false && v["termTemplates"][1]["default"] == true, "{v}");
    assert_eq!(ai.call("make_listing", item(json!({}))).await["template"], "寄往国外");
    let v = ai.call("terms_template", json!({"do": "delete", "template": "寄往国外"})).await;
    assert!(
        v["termTemplates"].as_array().unwrap().len() == 1 && v["termTemplates"][0]["default"] == true,
        "the oldest left takes over: {v}"
    );
    let v = ai.call("terms_template", json!({"do": "delete", "template": "国内小件"})).await;
    assert_eq!(v["termTemplates"], json!([]));
    let v = ai.call("make_listing", item(json!({"deliver_within": "3d"}))).await;
    assert!(times(&v) == ["3d", "30d", "1d"] && v["template"].is_null(), "{v}");
}

/// A buying agent's AI answers requests with the shop's templates: the times and words of the
/// default one or of the one it names, never the refund tiers, which quotes have of their own.
#[tokio::test]
async fn an_ai_quotes_with_a_template() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (agent, session) = srv.sign_in(71).await;
    let (_, buyer) = srv.sign_in(72).await;
    set_latest(&a, 103);
    srv.indexed(103, 100).await;
    let mut ai = Ai::register(&srv, "http://localhost/callback").await;
    ai.connect(&srv, &session, true).await;
    ai.call("set_return_terms", json!({"give": 3, "send": 7, "check": 3})).await;
    ai.call(
        "declare_agent",
        json!({"platforms": ["jd", "taobao"], "rule": "标价的 9%", "proofs": ["waybill"], "home": true, "ship": {"to": ["JP"], "channels": ["express"], "storage": 30}}),
    )
    .await;
    let me = srv.get_as("/api/me", &session).await.1;
    assert!(srv.cli(&["agent", "pass", me["agent"]["key"].as_str().unwrap()]).0);
    let l = json!([{"percent": 0, "when": "只给上架用甲"}, {"percent": 100, "when": "只给上架用乙"}]);
    ai.call("terms_template", json!({"do": "add", "name": "代购", "deliver_home": 9, "confirm_home": 21, "deliver_abroad": 33, "confirm_abroad": 75, "open_hours": 36, "note": "附开箱照片。", "refunds": l})).await;
    ai.call("terms_template", json!({"do": "add", "name": "急件", "deliver_home": 2, "confirm_home": 12}))
        .await;
    let ask = |body: Value| {
        let (srv, buyer) = (&srv, buyer.clone());
        async move {
            let (st, v) = srv.post_json("/api/requests", &buyer, body).await;
            assert_eq!(st, 200, "{v}");
            v["requests"].as_array().or(v.as_array()).unwrap()[0]["ref"].as_str().unwrap().to_string()
        }
    };
    let link = |u: &str| json!([{"url": u, "spec": "黑色", "qty": 1}]);
    let home = ask(json!({"agents": [agent], "links": link("https://item.jd.com/100012043978.html")})).await;
    let away = ask(json!({"agents": [agent], "links": link("https://item.jd.com/100012043979.html"), "country": "JP"})).await;
    let quote = |r: &str, more: Value| {
        let mut g = json!({"request": r, "name": "耳机", "price": "100", "category": "electronics/audio", "source": {"url": "https://item.jd.com/100012043978.html", "price": "650"},
                           "proofs": ["waybill"], "language": "zh", "check_only": true});
        g.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        g
    };
    let read = |v: &Value| {
        let l = &v["listings"][0];
        assert!(l.is_object(), "{v}");
        assert!(!l.to_string().contains("只给上架用"), "a quote has refund tiers of its own: {l}");
        ["deliver_within", "confirm_within", "open_within"].map(|k| l[k].as_str().unwrap().to_string())
    };
    let v = ai.call("quote_request", quote(&home, json!({}))).await;
    assert_eq!(read(&v), ["9d", "21d", "36h"], "{v}");
    assert!(
        v["template"] == "代购" && v["listings"][0]["terms"].as_str().unwrap().contains("附开箱照片。"),
        "{v}"
    );
    let v = ai.call("quote_request", quote(&home, json!({"template": "急件"}))).await;
    assert_eq!(read(&v), ["2d", "12d", "1d"], "{v}");
    let v = ai
        .call("quote_request", quote(&home, json!({"template": "none", "deliver_within": "5d"})))
        .await;
    assert!(read(&v) == ["5d", "30d", "1d"] && v["template"].is_null(), "{v}");
    let abroad = json!({"source": {"url": "https://item.jd.com/100012043979.html", "price": "650"}, "stage": "all", "freight_yuan": "120", "weight": 500});
    let v = ai.call("quote_request", quote(&away, abroad)).await;
    assert_eq!(read(&v), ["33d", "75d", "36h"], "one price abroad: {v}");
}

/// A want from asking to paying (spec §5.15): public without a name, reviewed in the listings'
/// queue, priced in private, picked, put on chain by the shop picked and by nobody before that.
#[tokio::test]
async fn a_want_from_asking_to_paying() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (shop, shop_t) = srv.sign_in(151).await;
    let (second, second_t) = srv.sign_in(152).await;
    let (buyer, buyer_t) = srv.sign_in(153).await;
    let keys = [format!("0x{}", "8a".repeat(20)), format!("0x{}", "8b".repeat(20))];
    let send = |m: reqwest::Method, path: String, token: String, body: Value| {
        let (http, url) = (srv.http.clone(), format!("{}{path}", srv.base));
        async move {
            let r = http.request(m, url).bearer_auth(token).json(&body).send().await.unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap_or(Value::Null))
        }
    };
    let put = |p: &str, t: &str, b: Value| send(reqwest::Method::PUT, p.to_string(), t.to_string(), b);
    let post = |p: &str, t: &str, b: Value| send(reqwest::Method::POST, p.to_string(), t.to_string(), b);
    {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(5)).unwrap();
        for (i, who) in [&buyer, &shop].iter().enumerate() {
            c.execute(
                "INSERT INTO telegram_links (account, chat, lang, created_at) VALUES (?, ?, 'zh', 1)",
                rusqlite::params![who, 980 + i as i64],
            )
            .unwrap();
        }
    }
    let notes = |who: String| {
        let c = rusqlite::Connection::open(srv.data().join("akhuzan-market.db")).unwrap();
        c.busy_timeout(Duration::from_secs(5)).unwrap();
        let mut st = c.prepare("SELECT kind FROM notes WHERE account = ?").unwrap();
        let l: Vec<String> = st.query_map([who], |r| r.get(0)).unwrap().map(|x| x.unwrap()).collect();
        l
    };
    let pic = srv.upload(&buyer_t, 71).await["sha256"].as_str().unwrap().to_string();
    let shot = srv.upload(&shop_t, 72).await["sha256"].as_str().unwrap().to_string();

    // Written, waiting, passed in the same queue as listings.
    let want = json!({"title": "富士微单 X-T10", "country": "JP", "budget": "480", "qty": 2, "within": 15, "condition": "used",
        "proofs": ["serial"], "links": ["https://www.goofish.com/item?id=1"], "note": "快门三万次以内。", "pictures": [pic]});
    assert_eq!(post("/api/wants", &buyer_t, json!({"title": "x", "country": "CN-ZJ"})).await.0, 400);
    let (st, v) = post("/api/wants", &buyer_t, want.clone()).await;
    assert_eq!(st, 200, "{v}");
    let id = v["id"].as_str().unwrap().to_string();
    assert_eq!(srv.get("/api/wants").await.1["wants"], json!([]), "not before it passed");
    assert_eq!(srv.get(&format!("/api/wants/{id}")).await.0, 404);
    assert_eq!(srv.get_as(&format!("/api/wants/{id}"), &buyer_t).await.1["want"]["state"], "pending");
    let (ok, out, _) = srv.cli(&["review", "export"]);
    let line: Value = serde_json::from_str(out.lines().find(|l| l.contains(&id)).unwrap()).unwrap();
    assert!(ok && line["kind"] == "want" && !out.contains(&buyer), "{out}");
    let key = line["key"].as_str().unwrap().to_string();
    assert!(srv.cli(&["review", "show", &key]).1.contains("富士微单"));
    assert!(srv.cli(&["review", "reject", &key, "--code", "R5", "--note", "看错了"]).0);
    let m = srv.get_as("/api/me/wants", &buyer_t).await.1["wants"][0].clone();
    assert_eq!((m["state"].as_str(), &m["codes"]), (Some("rejected"), &json!(["R5"])), "{m}");
    assert!(srv.cli(&["review", "pass", &key]).0);

    // Read by anyone; whose it is, by nobody.
    let (_, l) = srv.get("/api/wants").await;
    let w = &l["wants"][0];
    assert_eq!(
        (
            w["title"].as_str(),
            w["country"].as_str(),
            w["budget"].as_str(),
            w["bids"].as_i64(),
            w["dealt"].as_bool()
        ),
        (Some("富士微单 X-T10"), Some("JP"), Some("480"), Some(0), Some(false)),
        "{l}"
    );
    assert_eq!(
        (w["links"][0]["platform"].as_str(), w["images"][0]["sha256"].as_str()),
        (Some("xianyu"), Some(pic.as_str())),
        "{l}"
    );
    assert!(!l.to_string().contains(&buyer), "{l}");
    // Another number or budget keeps the decision; other words wait again.
    let mut other = want.clone();
    other["budget"] = json!("500");
    assert_eq!(put(&format!("/api/wants/{id}"), &buyer_t, other.clone()).await.1["state"], "live");
    other["note"] = json!("快门两万次以内。");
    assert_eq!(put(&format!("/api/wants/{id}"), &buyer_t, other).await.1["state"], "pending");
    assert_eq!(put(&format!("/api/wants/{id}"), &buyer_t, want.clone()).await.1["state"], "live");
    assert_eq!(put(&format!("/api/wants/{id}"), &shop_t, want).await.0, 404, "only its own");

    // A price: a shop with an address and a return policy, one card, for the buyer alone.
    let bid = json!({"price": "430", "freight": "25", "days": 9, "note": "9 成新", "pictures": [shot]});
    let path = format!("/api/wants/{id}/bid");
    assert_eq!(put(&path, &shop_t, bid.clone()).await.0, 400, "no address linked");
    for (k, t) in keys.iter().zip([&shop_t, &second_t]) {
        assert_eq!(put(&format!("/api/me/sellers/{k}"), t, json!({})).await.0, 200);
    }
    assert_eq!(put(&path, &shop_t, bid.clone()).await.0, 400, "no return policy");
    for t in [&shop_t, &second_t] {
        let terms = json!({"terms": {"give": 3, "send": 7, "check": 3, "days": 0, "freight": "buyer", "fault": "seller"}});
        assert_eq!(put("/api/me/terms", t, terms).await.0, 200);
    }
    assert_eq!(put(&path, &buyer_t, bid.clone()).await.0, 403, "one's own");
    assert_eq!(put(&path, &shop_t, json!({"price": "430", "freight": "25"})).await.0, 400, "no days");
    let (st, v) = put(&path, &shop_t, bid.clone()).await;
    assert_eq!(st, 200, "{v}");
    let (first, conv) = (v["ref"].as_str().unwrap().to_string(), v["conversation"].clone());
    let (_, v) = put(&path, &second_t, json!({"price": "410", "freight": "28", "days": 14})).await;
    let rival = v["ref"].as_str().unwrap().to_string();
    assert_eq!(srv.get("/api/wants").await.1["wants"][0]["bids"], 2);
    assert!(notes(buyer.clone()).contains(&"bid".to_string()));
    let seen = srv.get_as(&format!("/api/wants/{id}"), &second_t).await.1;
    assert!(seen["bid"]["price"] == "438" && !seen.to_string().contains("455"), "{seen}");
    // The shop does not learn who asks, says one thing, and may not sign a record of it yet.
    let c = srv.get_as("/api/conversations", &shop_t).await.1[0].clone();
    assert_eq!(
        (&c["peer"]["address"], c["want"]["title"].as_str()),
        (&Value::Null, Some("富士微单 X-T10")),
        "{c}"
    );
    assert!(!srv.get_as(&format!("/api/conversations/{conv}"), &shop_t).await.1.to_string().contains(&buyer));
    let say = format!("/api/conversations/{conv}/messages");
    assert_eq!(post(&say, &shop_t, json!({"text": "还要别的镜头吗？"})).await.0, 200);
    let (st, v) = post(&say, &shop_t, json!({"text": "在吗？"})).await;
    assert_eq!((st, v["error"]["code"].as_str()), (403, Some("E_WAIT")), "{v}");
    assert_eq!(srv.get_as(&format!("/api/conversations/{conv}/transcript"), &shop_t).await.0, 403);
    assert_eq!(post(&say, &buyer_t, json!({"text": "不用"})).await.0, 200);
    assert_eq!(post(&say, &shop_t, json!({"text": "好"})).await.0, 200);
    // Answering gives nothing away: no address in the list, in the talk or on a message.
    assert_eq!(srv.get_as("/api/conversations", &shop_t).await.1[0]["peer"]["address"], Value::Null);
    let talk = srv.get_as(&format!("/api/conversations/{conv}"), &shop_t).await.1;
    assert!(!talk.to_string().contains(&buyer) && talk.to_string().contains("不用"), "{talk}");
    assert!(talk["messages"].as_array().unwrap().iter().any(|m| m["from"] == shop.as_str()), "{talk}");
    assert_eq!(srv.get_as(&format!("/api/conversations/{conv}/transcript"), &shop_t).await.0, 403);

    // Changed: the new number stands, the old one is no price any more.
    let mut again = bid.clone();
    again["price"] = json!("425");
    // Three days, then a change that says nothing of it: three days still. The unread answer shows.
    let mut short = again.clone();
    short["valid"] = json!(3);
    let v = put(&path, &shop_t, short).await.1;
    assert_eq!(v["unread"], 0, "{v}");
    assert_eq!(post(&say, &buyer_t, json!({"text": "要银色"})).await.0, 200);
    let v = put(&path, &shop_t, again).await.1;
    assert_eq!(v["unread"], 1, "{v}");
    let number = v["ref"].as_str().unwrap().to_string();
    let left = srv.get_as("/api/me/bids", &shop_t).await.1["bids"][0].clone();
    assert_eq!(left["unread"], 1, "{left}");
    // Days since the year 0 of March, so that months do not matter.
    let day = |k: &str| {
        let t: Vec<i64> = left["bid"][k].as_str().unwrap()[..10].split('-').map(|x| x.parse().unwrap()).collect();
        let (y, m) = (t[0] - i64::from(t[1] < 3), (t[1] + 9) % 12);
        365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + t[2]
    };
    assert_eq!(day("until") - day("at"), 3, "{left}");
    let m = srv.get_as("/api/me/wants", &buyer_t).await.1["wants"][0].clone();
    let offers = m["offers"].as_array().unwrap();
    let ours = offers.iter().find(|o| o["ref"] == number.as_str()).unwrap();
    assert_eq!(
        (
            offers.len(),
            ours["price"].as_str(),
            ours["goods"].as_str(),
            ours["freight"].as_str(),
            ours["days"].as_u64(),
            ours["changed"].as_bool()
        ),
        (2, Some("450"), Some("425"), Some("25"), Some(9), Some(true)),
        "{m}"
    );
    assert_eq!(ours["shop"]["address"], shop.as_str());
    let pick = format!("/api/wants/{id}/pick");
    assert_eq!(post(&pick, &buyer_t, json!({"ref": first})).await.0, 404);
    // Nothing goes on chain before it is picked.
    let made = |n: &str, more: Value| post("/api/me/package", &shop_t, json!({"bid": n, "goods": more}));
    assert_eq!(made(&number, json!({})).await.0, 400);
    assert_eq!(post(&pick, &shop_t, json!({"ref": number})).await.0, 404, "the buyer picks");
    assert_eq!(post(&pick, &buyer_t, json!({"ref": number})).await.0, 200);
    // Picked is not ordered: still nothing of the buyer, no end of the address either.
    let p = srv.get_as("/api/conversations", &shop_t).await.1[0]["peer"].clone();
    assert_eq!(p, json!({"address": null, "nickname": "", "avatar": null}));
    assert!(notes(shop.clone()).contains(&"picked".to_string()));
    assert_eq!(srv.get("/api/wants").await.1["wants"], json!([]));
    // Down: for its buyer and the shops that dealt with it, no longer for whoever has the address.
    let page = format!("/api/wants/{id}");
    assert_eq!(srv.get(&page).await.0, 404);
    assert_eq!(srv.get_as(&page, &shop_t).await.0, 200);
    assert_eq!(srv.get_as(&page, &buyer_t).await.0, 200);
    for (t, state) in [(&shop_t, "picked"), (&second_t, "over")] {
        assert_eq!(srv.get_as("/api/me/bids", t).await.1["bids"][0]["state"], state);
    }
    assert_eq!(put(&path, &second_t, bid.clone()).await.0, 400, "it is down");
    assert_eq!(post("/api/me/package", &second_t, json!({"bid": rival, "goods": {}})).await.0, 400);

    // The listing is the card's: its price, place and time, one order, this buyer's number.
    let v = made(&number, json!({"ship_from": "CN-ZJ"})).await.1;
    assert_eq!(v["problems"][0]["field"], "category", "{v}");
    let v = made(&number, json!({"price": "999"})).await.1;
    assert_eq!(v["problems"][0]["field"], "price", "{v}");
    let v = made(
        &number,
        json!({"category": "electronics/camera", "ship_from": "CN-ZJ", "note": "随机附两块电池"}),
    )
    .await
    .1;
    let d = &v["drafts"][0];
    assert_eq!(
        (
            v["review"].as_str(),
            d["name"].as_str(),
            d["price"].as_str(),
            d["t1"].as_str(),
            d["maxOrders"].as_u64()
        ),
        (Some("none"), Some("富士微单 X-T10 × 2"), Some("450"), Some("9"), Some(1)),
        "{v}"
    );
    let text = d["description"].as_str().unwrap();
    for line in [
        "category electronics/camera",
        "ship-from CN-ZJ",
        "serves JP",
        "postage 25",
        &format!("quote {number}"),
        &shot,
    ] {
        assert!(text.contains(line), "{line}: {text}");
    }
    let on_chain = post_listing(&a, &as_published(&keys[0], d, 1, ALPHA), 101);
    set_latest(&a, 104);
    let asked = || async { srv.get_as(&format!("/api/quotes?ref={number}"), &buyer_t).await.1["quotes"][0].clone() };
    wait("the price on chain", || async { asked().await["price"] == "450" }).await;
    let q = asked().await;
    assert!(q["payLink"].is_string() && q["agreed"]["price"] == "450", "{q}");
    assert!(
        srv.get(&format!("/api/quotes?ref={number}")).await.1["quotes"][0]["agreed"].is_null(),
        "for the two of them"
    );
    assert!(notes(buyer.clone()).contains(&"bid-ready".to_string()), "{:?}", notes(buyer.clone()));
    assert_eq!(srv.get("/data/catalog.json").await.1["items"], json!([]), "in no list");
    assert_eq!(srv.get_as("/api/requests", &shop_t).await.1, json!([]));

    // Ordered: now the shop knows who it deals with, and may sign a record of the talk.
    let head = || async { srv.get_as("/api/conversations", &shop_t).await.1[0]["peer"]["address"].clone() };
    assert_eq!(head().await, Value::Null);
    open_order(&a, &order_at("e7"), &keys[0], &on_chain.terms_hash, 450_000_000, 105, true);
    set_latest(&a, 110);
    wait("the buyer's address after the order", || async { head().await == buyer.as_str() }).await;
    assert!(srv.get_as(&format!("/api/conversations/{conv}"), &shop_t).await.1.to_string().contains(&buyer));
    assert_eq!(srv.get_as(&format!("/api/conversations/{conv}/transcript"), &shop_t).await.0, 200);
    // And the price says so to both, and is not taken twice.
    let mine = srv.get_as("/api/me/wants", &buyer_t).await.1["wants"][0].clone();
    let ours = mine["offers"].as_array().unwrap().iter().find(|o| o["ref"] == number.as_str()).unwrap().clone();
    assert_eq!(ours["order"], "open", "{ours}");
    assert_eq!(srv.get_as("/api/me/bids", &shop_t).await.1["bids"][0]["state"], "ordered");
    assert_eq!(post(&format!("/api/wants/{id}/state"), &buyer_t, json!({"do": "reopen"})).await.0, 200);
    let (st, v) = post(&pick, &buyer_t, json!({"ref": number})).await;
    assert!(st == 400 && v.to_string().contains("ordered already"), "{v}");
    assert_eq!(post(&format!("/api/wants/{id}/state"), &buyer_t, json!({"do": "withdraw"})).await.0, 200);

    // Up again, five at a time, and all of it gone with the account.
    let act = |d: &str| post(&format!("/api/wants/{id}/state"), &buyer_t, json!({"do": d}));
    assert_eq!(act("reopen").await.1["state"], "live");
    assert_eq!(act("withdraw").await.1["state"], "withdrawn");
    assert_eq!(act("reopen").await.1["state"], "live");
    for i in 0..4 {
        let w = json!({"title": format!("书 {i}"), "country": "CN"});
        let (st, v) = post("/api/wants", &buyer_t, w).await;
        assert_eq!(st, 200, "{v}");
    }
    assert_eq!(post("/api/wants", &buyer_t, json!({"title": "第六条", "country": "CN"})).await.0, 429);
    // A question before a price: one, too.
    let ask = format!("/api/wants/{id}/ask");
    assert_eq!(post(&ask, &second_t, json!({"text": "要原装盒吗？"})).await.0, 200);
    assert_eq!(post(&ask, &second_t, json!({"text": "在吗？"})).await.0, 403);
    assert_eq!(send(reqwest::Method::DELETE, path.clone(), second_t.clone(), json!({})).await.0, 200);
    assert_eq!(srv.get("/api/wants").await.1["wants"][0]["bids"], 1);
    assert_eq!(put(&format!("/api/me/want/{id}"), &second_t, json!({})).await.1["wants"], json!([id]));
    assert_eq!(srv.get_as("/api/me/records", &second_t).await.1["wants"], json!([id]));
    assert_eq!(send(reqwest::Method::DELETE, "/api/me".into(), buyer_t.clone(), json!({})).await.0, 200);
    assert_eq!(srv.get("/api/wants").await.1["wants"], json!([]));
    assert_eq!(srv.get_as("/api/me/bids", &shop_t).await.1["bids"], json!([]));
    let _ = second;
}

/// Goods on sale that answer a want: the price is for as many as are asked for, with their freight.
#[tokio::test]
async fn a_want_answered_with_goods_on_sale() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (shop, shop_t) = srv.sign_in(171).await;
    let (_, buyer_t) = srv.sign_in(172).await;
    let seller = format!("0x{}", "8e".repeat(20));
    let send = |m: reqwest::Method, path: String, token: &str, body: Value| {
        let r = srv.http.request(m, format!("{}{path}", srv.base)).bearer_auth(token).json(&body);
        async move {
            let r = r.send().await.unwrap();
            (r.status().as_u16(), r.json::<Value>().await.unwrap_or(Value::Null))
        }
    };
    use reqwest::Method as M;
    assert_eq!(send(M::PUT, format!("/api/me/sellers/{seller}"), &shop_t, json!({})).await.0, 200);
    let terms = json!({"terms": {"give": 3, "send": 7, "check": 3, "days": 0, "freight": "buyer", "fault": "seller"}});
    assert_eq!(send(M::PUT, "/api/me/terms".into(), &shop_t, terms).await.0, 200);
    let pic = srv.upload(&shop_t, 71).await["sha256"].as_str().unwrap().to_string();
    let block = format!("item cup00009\ncategory home/tableware\nship-from CN-GD\naccount {shop}\nserves CN\npostage 2.5");
    let cup = Spec {
        amount: 12_500_000,
        ..spec(ALPHA, &seller, &goods("茶杯", "白瓷。", &block, &[(&pic, "图.jpg")]))
    };
    post_listing(&a, &cup, 101);
    set_latest(&a, 103);
    srv.indexed(103, 100).await;
    let id = id_of(&seller, "cup00009");
    assert!(srv.cli(&["review", "pass", &srv.pending_key(&id).await]).0);
    wait("the cup", || async { srv.item(&id).is_some() }).await;

    let want = send(M::POST, "/api/wants".into(), &buyer_t, json!({"title": "白瓷杯", "country": "CN", "qty": 3}))
        .await
        .1;
    let out = srv.cli(&["review", "export"]).1;
    let key = out
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .find(|v| v["kind"] == "want")
        .unwrap();
    assert!(srv.cli(&["review", "pass", key["key"].as_str().unwrap()]).0);
    let path = format!("/api/wants/{}/bid", want["id"].as_str().unwrap());
    let (st, v) = send(M::PUT, path.clone(), &shop_t, json!({"item": id, "price": "1", "days": 5})).await;
    assert!(st == 400 && v.to_string().contains("item alone"), "{v}");
    let (st, v) = send(M::PUT, path, &shop_t, json!({"item": id})).await;
    assert_eq!(st, 200, "{v}");
    let o = srv.get_as("/api/me/wants", &buyer_t).await.1["wants"][0]["offers"][0].clone();
    assert_eq!(
        (o["price"].as_str(), o["goods"].as_str(), o["freight"].as_str(), o["qty"].as_u64()),
        (Some("37.5"), Some("30"), Some("7.5"), Some(3)),
        "{o}"
    );
}

/// The same by two AI apps, the buyer's and the shop's (spec §5.7).
#[tokio::test]
async fn a_want_by_ai() {
    let (a, a_url) = start_mock(ALPHA, true).await;
    let (_b, b_url) = start_mock(BETA, true).await;
    let srv = start(&a_url, &b_url).await;
    let (_, shop_t) = srv.sign_in(161).await;
    let (_, buyer_t) = srv.sign_in(162).await;
    let seller = format!("0x{}", "8c".repeat(20));
    let mut ai = Vec::new();
    for t in [&buyer_t, &shop_t] {
        let mut x = Ai::register(&srv, "http://localhost/callback").await;
        x.connect(&srv, t, true).await;
        ai.push(x);
    }
    let (buyer, shop) = (&ai[0], &ai[1]);
    srv.http
        .put(format!("{}/api/me/sellers/{seller}", srv.base))
        .bearer_auth(&shop_t)
        .send()
        .await
        .unwrap();
    let v = buyer
        .call(
            "post_want",
            json!({"title": "新生儿纱布浴巾", "country": "MY", "budget": 40, "qty": 2, "lang": "zh"}),
        )
        .await;
    let id = v["id"].as_str().unwrap().to_string();
    let v = buyer.call("my_wants", json!({})).await;
    assert_eq!((v["wants"][0]["state"].as_str(), v["upAtATime"].as_i64()), (Some("pending"), Some(5)), "{v}");
    let (_, out, _) = srv.cli(&["review", "list", "--status", "pending", "--json"]);
    let line: Value = serde_json::from_str(out.lines().find(|l| l.contains(&id)).unwrap()).unwrap();
    assert!(srv.cli(&["review", "pass", line["key"].as_str().unwrap()]).0);
    let v = shop.call("search_wants", json!({"country": "MY", "query": "浴巾"})).await;
    assert_eq!((v["total"].as_u64(), v["wants"][0]["id"].as_str()), (Some(1), Some(id.as_str())), "{v}");
    assert_eq!(shop.call("search_wants", json!({"country": "US"})).await["total"], 0);
    let v = shop.call("set_return_terms", json!({"give": 3, "send": 7, "check": 3})).await;
    assert!(!v.to_string().contains("problems"), "{v}");
    shop.call("ask_buyer", json!({"id": id, "text": "要多大的？"})).await;
    let v = shop
        .call(
            "price_want",
            json!({"id": id, "price": 26, "freight": "9.5", "days": 12, "note": "110 厘米见方"}),
        )
        .await;
    assert!(v["ref"].is_string() && v["next"].is_string(), "{v}");
    let v = shop.call("search_wants", json!({"id": id})).await;
    assert_eq!((v["bid"]["price"].as_str(), v["mine"].as_bool()), (Some("35.5"), Some(false)), "{v}");
    let v = buyer.call("my_wants", json!({})).await;
    let r = v["wants"][0]["offers"][0]["ref"].clone();
    let v = buyer.call("pick_price", json!({"id": id, "ref": r})).await;
    assert!(v["next"].as_str().unwrap().contains("get_quotes"), "{v}");
    assert!(shop.call("my_shop", json!({})).await["todo"].to_string().contains("publish_price"));
    assert_eq!(shop.call("my_prices", json!({})).await["prices"][0]["state"], "picked");
    let v = shop
        .call("publish_price", json!({"ref": r, "category": "home/tableware", "ship_from": "CN-ZJ"}))
        .await;
    assert_eq!(
        (v["listings"][0]["name"].as_str(), v["listings"][0]["price"].as_str()),
        (Some("新生儿纱布浴巾 × 2"), Some("35.5")),
        "{v}"
    );
    let zip = srv
        .http
        .get(v["packages"][0]["url"].as_str().unwrap())
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    post_listing(&a, &as_published(&seller, &unzip(&zip).0["drafts"][0], 3, ALPHA), 101);
    set_latest(&a, 104);
    wait("the price", || async {
        buyer.call("get_quotes", json!({"ref": r})).await["quotes"][0]["price"] == "35.5"
    })
    .await;
    assert!(!shop.call("my_shop", json!({})).await["todo"].to_string().contains("publish_price"));
    assert_eq!(buyer.call("post_want", json!({"id": id, "do": "reopen"})).await["state"], "live");
    for (x, t, n) in [(shop, "selling_guide", "wants"), (buyer, "buying_guide", "start")] {
        assert!(x.call(t, json!({"topic": n})).await["guide"].as_str().unwrap().contains("want"));
    }
}
