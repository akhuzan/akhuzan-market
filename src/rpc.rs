//! JSON-RPC to chain endpoints: failover across a list, bounded retries with backoff, and
//! eth_getLogs ranges halved when an endpoint refuses them as too wide.
//!
//! Endpoint URLs may carry API keys, so logs and errors name the host only.

use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crate::num::quantity;

/// Passes over the endpoint list before a call gives up.
const PASSES: u32 = 3;
const BACKOFF_START: Duration = Duration::from_millis(500);
const BACKOFF_MAX: Duration = Duration::from_secs(8);
/// Largest answer taken from an endpoint.
pub const ANSWER_MAX: usize = 128 * 1024 * 1024;

#[derive(Debug)]
enum Fault {
    /// The endpoint refuses the block span or the result size: narrow the range.
    TooWide(String),
    /// Anything else: try the next endpoint.
    Failed(String),
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fault::TooWide(m) | Fault::Failed(m) => f.write_str(m),
        }
    }
}

pub fn http_client(timeout: Duration) -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(timeout)
        .connect_timeout(Duration::from_secs(10))
        .user_agent(concat!("akhuzan-market/", env!("CARGO_PKG_VERSION")))
        .build()
        .context("building the HTTP client")
}

/// Host of a URL, for messages.
pub fn host(url: &str) -> String {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    auth.rsplit('@').next().unwrap_or(auth).to_string()
}

fn too_wide(msg: &str) -> bool {
    let m = msg.to_ascii_lowercase();
    [
        "range",
        "block span",
        "too many",
        "more than",
        "query returned",
        "response size",
        "limit exceeded",
        "exceed",
        "too large",
        "timeout",
        "timed out",
    ]
    .iter()
    .any(|k| m.contains(k))
        && !m.contains("rate")
}

/// One list of endpoints for one chain and purpose.
pub struct Rpc {
    http: reqwest::Client,
    urls: Vec<String>,
    /// The endpoint that answered last is tried first.
    next: AtomicUsize,
}

impl Rpc {
    pub fn new(http: reqwest::Client, urls: Vec<String>) -> Rpc {
        Rpc {
            http,
            urls,
            next: AtomicUsize::new(0),
        }
    }

    async fn once(&self, url: &str, method: &str, params: &Value) -> Result<Value, Fault> {
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        let h = host(url);
        let res = self.http.post(url).json(&body).send().await.map_err(|e| {
            if e.is_timeout() {
                Fault::TooWide(format!("{h}: timed out"))
            } else {
                Fault::Failed(format!("{h}: {}", e.without_url()))
            }
        })?;
        let status = res.status().as_u16();
        // An answer past the cap is read as a range too wide, so a log read narrows.
        let mut body = Vec::new();
        let mut res = res;
        while let Some(chunk) = res.chunk().await.map_err(|e| Fault::Failed(format!("{h}: {}", e.without_url())))? {
            if body.len() + chunk.len() > ANSWER_MAX {
                return Err(Fault::TooWide(format!("{h}: an answer larger than {ANSWER_MAX} bytes")));
            }
            body.extend_from_slice(&chunk);
        }
        let text = String::from_utf8_lossy(&body);
        let v: Value = serde_json::from_str(&text).map_err(|_| {
            let m = format!("{h}: HTTP {status} without JSON");
            if status == 413 || too_wide(&text.chars().take(300).collect::<String>()) {
                Fault::TooWide(m)
            } else {
                Fault::Failed(m)
            }
        })?;
        if let Some(err) = v.get("error") {
            let msg = err.get("message").and_then(Value::as_str).unwrap_or("").chars().take(300).collect::<String>();
            let code = err.get("code").and_then(Value::as_i64).unwrap_or(0);
            let m = format!("{h}: error {code}: {msg}");
            return Err(if code == -32005 || too_wide(&msg) {
                Fault::TooWide(m)
            } else {
                Fault::Failed(m)
            });
        }
        if status >= 400 {
            return Err(Fault::Failed(format!("{h}: HTTP {status}")));
        }
        v.get("result").cloned().ok_or_else(|| Fault::Failed(format!("{h}: answer without a result")))
    }

    /// One pass over the endpoints from the last good one. A range refusal from every
    /// endpoint that answered is reported as such so the caller can narrow.
    async fn pass(&self, method: &str, params: &Value) -> Result<Value, Fault> {
        if self.urls.is_empty() {
            return Err(Fault::Failed("no endpoints configured".into()));
        }
        let start = self.next.load(Ordering::Relaxed) % self.urls.len();
        let mut wide = None;
        let mut last = None;
        for k in 0..self.urls.len() {
            let i = (start + k) % self.urls.len();
            match self.once(&self.urls[i], method, params).await {
                Ok(v) => {
                    self.next.store(i, Ordering::Relaxed);
                    return Ok(v);
                }
                Err(Fault::TooWide(m)) => wide = Some(m),
                Err(Fault::Failed(m)) => last = Some(m),
            }
        }
        match (wide, last) {
            (Some(w), None) => Err(Fault::TooWide(w)),
            (_, Some(l)) => Err(Fault::Failed(l)),
            (None, None) => Err(Fault::Failed("no answer".into())),
        }
    }

    /// Up to `PASSES` passes, backing off between them; `TooWide` is returned at once.
    async fn retried(&self, method: &str, params: &Value) -> Result<Value, Fault> {
        let mut wait = BACKOFF_START;
        let mut n = 0;
        loop {
            match self.pass(method, params).await {
                Ok(v) => return Ok(v),
                Err(Fault::TooWide(m)) => return Err(Fault::TooWide(m)),
                Err(Fault::Failed(m)) => {
                    n += 1;
                    if n >= PASSES {
                        return Err(Fault::Failed(m));
                    }
                    tracing::debug!("{method}: {m}; retrying in {wait:?}");
                    tokio::time::sleep(wait).await;
                    wait = (wait * 2).min(BACKOFF_MAX);
                }
            }
        }
    }

    pub async fn call(&self, method: &str, params: Value) -> Result<Value> {
        self.retried(method, &params).await.map_err(|f| anyhow!("{method}: {f}"))
    }

    /// One pass over the endpoints and no waiting: for a reading that is taken again soon.
    pub async fn call_once(&self, method: &str, params: Value) -> Result<Value> {
        self.pass(method, &params).await.map_err(|f| anyhow!("{method}: {f}"))
    }

    /// `eth_call` at the latest block, one pass.
    pub async fn eth_call_once(&self, to: &str, data: &str) -> Result<String> {
        let v = self.call_once("eth_call", json!([{"to": to, "data": data}, "latest"])).await?;
        v.as_str().map(str::to_string).ok_or_else(|| anyhow!("eth_call {to}: malformed answer"))
    }

    pub async fn block_number(&self) -> Result<u64> {
        let v = self.call("eth_blockNumber", json!([])).await?;
        v.as_str().and_then(quantity).ok_or_else(|| anyhow!("eth_blockNumber: malformed answer"))
    }

    pub async fn chain_id(&self) -> Result<u64> {
        let v = self.call("eth_chainId", json!([])).await?;
        v.as_str().and_then(quantity).ok_or_else(|| anyhow!("eth_chainId: malformed answer"))
    }

    /// The timestamp of a block.
    pub async fn block_time(&self, block: u64) -> Result<i64> {
        let v = self.call("eth_getBlockByNumber", json!([format!("0x{block:x}"), false])).await?;
        v.get("timestamp")
            .and_then(Value::as_str)
            .and_then(quantity)
            .map(|t| t as i64)
            .ok_or_else(|| anyhow!("eth_getBlockByNumber {block}: no block or no timestamp"))
    }

    /// Runtime code of an address at the latest block.
    pub async fn code(&self, address: &str) -> Result<Vec<u8>> {
        self.code_at(address, None).await
    }

    /// Runtime code of an address at `block`, or at the latest block. A node that has not
    /// reached `block` answers with an error and not with empty code, so a reading pinned
    /// to a block is never taken from a node that is behind it.
    pub async fn code_at(&self, address: &str, block: Option<u64>) -> Result<Vec<u8>> {
        let tag = block.map(|b| format!("0x{b:x}")).unwrap_or_else(|| "latest".into());
        let v = self.call("eth_getCode", json!([address, tag])).await?;
        v.as_str()
            .and_then(|s| crate::crypto::hex_decode(s.strip_prefix("0x").unwrap_or(s)))
            .ok_or_else(|| anyhow!("eth_getCode {address}: malformed answer"))
    }

    /// The calldata of a transaction.
    pub async fn tx_input(&self, tx: &str) -> Result<Vec<u8>> {
        let v = self.call("eth_getTransactionByHash", json!([tx])).await?;
        v["input"]
            .as_str()
            .and_then(|s| crate::crypto::hex_decode(s.strip_prefix("0x")?))
            .ok_or_else(|| anyhow!("eth_getTransactionByHash {tx}: no transaction or malformed"))
    }

    /// The logs of a transaction, as the node answers them.
    pub async fn tx_logs(&self, tx: &str) -> Result<Vec<Value>> {
        let v = self.call("eth_getTransactionReceipt", json!([tx])).await?;
        v["logs"]
            .as_array()
            .cloned()
            .ok_or_else(|| anyhow!("eth_getTransactionReceipt {tx}: no receipt or malformed"))
    }

    /// eth_call at the latest block; the answer's hex data.
    pub async fn eth_call(&self, to: &str, data: &str) -> Result<String> {
        let v = self.call("eth_call", json!([{"to": to, "data": data}, "latest"])).await?;
        v.as_str().map(str::to_string).ok_or_else(|| anyhow!("eth_call {to}: malformed answer"))
    }

    /// Every log matching `filter` (address and topics) in [from, to], halving the range
    /// while endpoints refuse it. A single block still refused (anyone can fill one block
    /// with matching logs) is read whole from `receipts` with eth_getBlockReceipts and its
    /// logs filtered here, so one crowded block cannot stop the follower.
    pub async fn logs(&self, receipts: &Rpc, filter: &Value, from: u64, to: u64) -> Result<Vec<Value>> {
        let mut out = Vec::new();
        let mut stack = vec![(from, to)];
        while let Some((a, b)) = stack.pop() {
            let mut f = filter.clone();
            f["fromBlock"] = json!(format!("0x{a:x}"));
            f["toBlock"] = json!(format!("0x{b:x}"));
            match self.retried("eth_getLogs", &json!([f])).await {
                // A log outside the range asked is not this range's: a rewind would never
                // delete it again.
                Ok(Value::Array(logs)) => out.extend(logs.into_iter().filter(|l| {
                    l.get("blockNumber")
                        .and_then(Value::as_str)
                        .and_then(quantity)
                        .is_some_and(|n| n >= a && n <= b)
                })),
                Ok(_) => bail!("eth_getLogs [{a}, {b}]: the answer is not an array"),
                Err(Fault::TooWide(m)) if b > a => {
                    tracing::debug!("eth_getLogs [{a}, {b}] refused ({m}); halving");
                    let mid = a + (b - a) / 2;
                    // Pushed in reverse so the lower half is fetched first.
                    stack.push((mid + 1, b));
                    stack.push((a, mid));
                }
                Err(Fault::TooWide(m)) => {
                    tracing::warn!("eth_getLogs refuses block {a} alone ({m}); reading the block's receipts instead");
                    let r = receipts
                        .retried("eth_getBlockReceipts", &json!([format!("0x{a:x}")]))
                        .await
                        .map_err(|f| anyhow!("block {a}: eth_getLogs refused it ({m}) and eth_getBlockReceipts failed: {f}"))?;
                    let Value::Array(rs) = r else {
                        bail!("eth_getBlockReceipts {a}: the answer is not an array");
                    };
                    for rc in rs {
                        for l in rc.get("logs").and_then(Value::as_array).cloned().unwrap_or_default() {
                            let in_block = l.get("blockNumber").and_then(Value::as_str).and_then(quantity) == Some(a);
                            if in_block && matches(filter, &l) {
                                out.push(l);
                            }
                        }
                    }
                }
                Err(f) => bail!("eth_getLogs [{a}, {b}]: {f}"),
            }
        }
        Ok(out)
    }
}

/// Whether a log matches an eth_getLogs filter's address and topics (each a value, a list of
/// values, or null for any), compared without regard to case.
pub fn matches(filter: &Value, log: &Value) -> bool {
    let one_of = |want: &Value, got: Option<&str>| -> bool {
        let Some(got) = got else { return want.is_null() };
        match want {
            Value::Null => true,
            Value::String(w) => w.eq_ignore_ascii_case(got),
            Value::Array(ws) => ws.iter().any(|w| w.as_str().is_some_and(|w| w.eq_ignore_ascii_case(got))),
            _ => false,
        }
    };
    if !one_of(filter.get("address").unwrap_or(&Value::Null), log.get("address").and_then(Value::as_str)) {
        return false;
    }
    let topics = log.get("topics").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    filter
        .get("topics")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .enumerate()
        .all(|(i, want)| want.is_null() || one_of(want, topics.get(i).and_then(Value::as_str)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_filters() {
        let l = json!({"address": "0xAB", "topics": ["0x01", "0x02"]});
        assert!(matches(&json!({"address": "0xab", "topics": ["0x01"]}), &l));
        assert!(matches(
            &json!({"address": ["0xcd", "0xab"], "topics": [["0x05", "0x01"], null, null]}),
            &json!({"address": "0xab", "topics": ["0x01", "0x02", "0x03"]})
        ));
        assert!(matches(&json!({"topics": [["0x01"]]}), &l));
        assert!(!matches(&json!({"address": "0xcd"}), &l));
        assert!(!matches(&json!({"topics": ["0x02"]}), &l));
        assert!(!matches(&json!({"topics": [null, null, "0x03"]}), &l));
    }

    /// An endpoint that refuses any eth_getLogs over block 7, and answers its receipts.
    #[tokio::test]
    async fn a_crowded_block_is_read_from_its_receipts() {
        use axum::routing::post;
        async fn node(axum::Json(req): axum::Json<Value>) -> axum::Json<Value> {
            let p = &req["params"][0];
            let result = match req["method"].as_str() {
                Some("eth_getLogs") => {
                    let from = quantity(p["fromBlock"].as_str().unwrap()).unwrap();
                    let to = quantity(p["toBlock"].as_str().unwrap()).unwrap();
                    if (from..=to).contains(&7) {
                        return axum::Json(json!({"jsonrpc": "2.0", "id": 1, "error": {"code": -32005, "message": "query returned more than 10000 results"}}));
                    }
                    json!([{"address": "0xaa", "topics": ["0x01"], "blockNumber": "0x3", "logIndex": "0x0"},
                           {"address": "0xaa", "topics": ["0x01"], "blockNumber": "0x63", "logIndex": "0x0"}])
                }
                _ => json!([
                    {"logs": [{"address": "0xaa", "topics": ["0x01"], "blockNumber": "0x7", "logIndex": "0x0"},
                              {"address": "0xbb", "topics": ["0x01"], "blockNumber": "0x7", "logIndex": "0x1"}]},
                    {"logs": [{"address": "0xAA", "topics": ["0x02"], "blockNumber": "0x7", "logIndex": "0x2"}]}
                ]),
            };
            axum::Json(json!({"jsonrpc": "2.0", "id": 1, "result": result}))
        }
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", l.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(l, axum::Router::new().route("/", post(node))).await });
        let rpc = Rpc::new(http_client(Duration::from_secs(5)).unwrap(), vec![url]);
        let got = rpc.logs(&rpc, &json!({"address": "0xaa", "topics": ["0x01"]}), 0, 10).await.unwrap();
        let blocks: Vec<&str> = got.iter().map(|l| l["blockNumber"].as_str().unwrap()).collect();
        // The mock answers blocks 3 and 99 to every range it takes: kept once, in [0, 5],
        // the only range holding 3; 99 lies outside every range and is dropped. Block 7
        // comes from its receipts, filtered by address and topic.
        assert_eq!(blocks.iter().filter(|b| **b == "0x3").count(), 1, "{blocks:?}");
        assert_eq!(blocks.iter().filter(|b| **b == "0x7").count(), 1, "{blocks:?}");
        assert!(!blocks.contains(&"0x63"));
    }

    #[test]
    fn hosts_and_classes() {
        assert_eq!(host("https://key@rpc.example:8545/v2/SECRET?x=1"), "rpc.example:8545");
        assert_eq!(host("https://logs.galeed.xyz/sepolia"), "logs.galeed.xyz");
        assert!(too_wide("query returned more than 10000 results"));
        assert!(too_wide("block range is too large"));
        assert!(!too_wide("rate limit exceeded"));
        assert!(!too_wide("execution reverted"));
    }
}
