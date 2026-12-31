//! Receipts of paid orders (spec §5.8). A buyer pays into the address an order will have, and
//! until its case opens nothing on chain says so. What lets the seller's Eravon recognise the
//! order, see the money and open the case is the receipt the buyer's Eravon writes. The site
//! carries it: the page the buyer comes back to after paying, or the buyer's agent, hands it
//! in, and the shop's account (or its agent) takes it from there.
//!
//! Nobody signs in to hand one in; the buyer's signature on it and the chain answer for it. The
//! server derives the order's address from the receipt and the posting's own terms. A receipt may
//! come before the money, so that a buyer who then closes the page has lost nothing: it is kept,
//! and the shop hears of it when the price has arrived. It names the buyer's key and refund
//! address, which the chain does not show before the case opens, so it is sealed at rest,
//! answered to the shop's account and the buyer's own key alone (`fetch`), and deleted once the
//! case opens, the money is taken back or the time to open has passed. Money still at the address
//! by then is the buyer's to take back, and the receipt is what gives that address: it stays for
//! the buyer alone until the money is gone, a year at most.

use axum::extract::{RawQuery, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Extension;
use axum::{Json, Router};
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64U;
use base64::Engine;
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::sync::Arc;
use std::time::Duration;

use crate::app::App;
use crate::auth::Actor;
use crate::consts;
use crate::crypto::{derive, hex_decode, hex_encode, sha256};
use crate::db::{self, iso};
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::eth::{self, address_bytes, keccak256, parse_address};
use crate::ratelimit::{account_key, ClientIp};
use crate::{listing, num};

const ONE: &str = "eravon-receipt:";
const MANY: &str = "eravon-receipts:";
/// Orders one payment may place, hence receipts in one batch.
const BATCH: usize = 10;
const TEXT_MAX: usize = 32 * 1024;
/// A balance read as short this soon after the receipt came may be a node that is behind.
const FRESH: i64 = 300;
/// Receipts that wait for their money: new ones a visitor may leave in a day, and all there is
/// room for. Past either a receipt is answered and not kept, and is handed in again once paid.
const WAITING_A_DAY: u64 = 200;
const WAITING: i64 = 5000;
/// Of those, the ones looked up on chain in one round.
const LOOKS: i64 = 60;
/// A receipt whose money is still there after the time to open: kept this much longer at most, and
/// looked up this often.
const LEFT: i64 = 365 * 86_400;
const LEFT_LOOK: i64 = 3600;
/// How long a buyer's question for their own receipts is good, and the most one answer holds.
const ASKING: i64 = 600;
const PAGE: usize = 200;

const OUTCOME: &str = "Outcome(uint16 buyerBps,uint16 sellerBps,uint8 feeBearer)";
const OFFER: &str = "Offer(address sellerKey,address judge,address guild,address sellerPayout,address sellerFund,address token,uint256 amount,uint32 deliveryWindow,uint32 confirmWindow,uint32 openWindow,bool buyerMayOpen,Outcome[] ladder,bytes32 termsHash,bytes32 amanahHash,bytes32 quoteHash,uint256 nonce,uint256 expiry)";
const DOMAIN: &str = "EIP712Domain(string name,string version,uint256 chainId,address verifyingContract)";
const ORDER: &str = "OrderTerms(Offer offer,address buyerKey,address buyerPayout,uint64 openBy,address prev)";

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/receipts", post(hand_in).get(told))
        .route("/receipts/challenge", post(challenge))
        .route("/receipts/fetch", post(fetch))
        .route("/me/receipts", get(mine))
        .route("/me/former", get(former))
}

/// What a receipt says, and its one canonical spelling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub terms_hash: String,
    candidate: u64,
    buyer_key: String,
    buyer_payout: String,
    pub open_by: u64,
    prev: String,
    /// The buyer's signature on the order; empty where the buyer is a contract that consents by a
    /// call.
    sig: String,
    pub text: String,
}

impl Receipt {
    /// Whether the buyer's key signed the order this receipt makes, on this chain.
    fn signed(&self, chain: u64, case: &[u8; 32]) -> bool {
        let shape = self.sig.starts_with("0x") && (self.sig.ends_with("1b") || self.sig.ends_with("1c"));
        shape
            && order_digest(chain, case)
                .zip(eth::parse_signature(&self.sig).ok())
                .and_then(|(d, s)| eth::recover_digest(&d, &s).ok())
                .is_some_and(|a| a == self.buyer_key)
    }
}

/// What the buyer signs: the EIP-712 digest of the order, under the address the order will have.
pub fn order_digest(chain: u64, case: &[u8; 32]) -> Option<[u8; 32]> {
    let mut d = [DOMAIN, "ERAVON", "1"].map(|s| keccak256(s.as_bytes())).concat();
    d.extend([0; 24]);
    d.extend(chain.to_be_bytes());
    d.extend([0; 12]);
    d.extend(address_bytes(&crate::index::order_address(consts::LOGIC, case)?)?);
    let mut b = vec![0x19, 0x01];
    b.extend(keccak256(&d));
    b.extend(case);
    Some(keccak256(&b))
}

fn hex32(v: &Value) -> Option<String> {
    let s = v.as_str()?;
    let h = s.strip_prefix("0x")?;
    (h.len() == 64 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))).then(|| s.to_string())
}

fn one(m: &Map<String, Value>) -> Option<Receipt> {
    const KEYS: [&str; 9] = ["v", "termsHash", "candidate", "buyerKey", "buyerPayout", "openBy", "prev", "sig", "seq"];
    if m.keys().any(|k| !KEYS.contains(&k.as_str())) || m.get("v")?.as_str() != Some("eravon.receipt/1") {
        return None;
    }
    let sig = m.get("sig")?.as_str()?;
    if !sig.bytes().all(|b| b.is_ascii_alphanumeric()) || m.get("seq").is_some_and(|s| !s.is_u64()) {
        return None;
    }
    let address = |k: &str| m.get(k).and_then(Value::as_str).filter(|s| s.starts_with("0x")).and_then(parse_address);
    Some(Receipt {
        terms_hash: hex32(m.get("termsHash")?)?,
        candidate: m.get("candidate")?.as_u64()?,
        buyer_key: address("buyerKey")?,
        buyer_payout: address("buyerPayout")?,
        open_by: m.get("openBy")?.as_u64().filter(|n| *n <= i64::MAX as u64)?,
        prev: address("prev")?,
        sig: sig.to_string(),
        // serde_json keeps an object's keys sorted, and every value here is ASCII without
        // escapes or a whole number: this is the canonical form Eravon reads.
        text: format!("{ONE}{}", B64U.encode(serde_json::to_vec(m).ok()?)),
    })
}

/// One receipt, or the batch Eravon writes for several orders paid together: what they share
/// in `base`, the rest in `each`.
pub fn read(text: &str) -> Option<Vec<Receipt>> {
    let text = text.trim();
    let object = |body: &str| match serde_json::from_slice::<Value>(&B64U.decode(body).ok()?) {
        Ok(Value::Object(m)) => Some(m),
        _ => None,
    };
    if let Some(body) = text.strip_prefix(MANY) {
        let m = object(body)?;
        let base = m.get("base")?.as_object()?;
        let each = m.get("each")?.as_array()?;
        if m.len() != 3 || m.get("v")?.as_str() != Some("eravon.receipts/1") || !(1..=BATCH).contains(&each.len()) {
            return None;
        }
        return each
            .iter()
            .map(|e| {
                let own = e.as_object()?;
                if own.keys().any(|k| base.contains_key(k)) {
                    return None;
                }
                one(&base.iter().chain(own).map(|(k, v)| (k.clone(), v.clone())).collect())
            })
            .collect();
    }
    Some(vec![one(&object(text.strip_prefix(ONE)?)?)?])
}

/// The address an order has before its contract is there. `t` is the posting's terms block.
pub fn address(t: &Map<String, Value>, r: &Receipt) -> Option<String> {
    crate::index::order_address(consts::LOGIC, &case_id(t, r)?)
}

/// The order's case: the EIP-712 struct hash of its terms (eravon.terms/1 §4).
pub fn case_id(t: &Map<String, Value>, r: &Receipt) -> Option<[u8; 32]> {
    fn left(b: &[u8]) -> Option<[u8; 32]> {
        let mut w = [0u8; 32];
        w[32usize.checked_sub(b.len())?..].copy_from_slice(b);
        Some(w)
    }
    let addr_word = |a: &str| left(&address_bytes(&parse_address(a)?)?);
    let addr = |k: &str| addr_word(t.get(k)?.as_str()?);
    let int = |v: &Value| left(&v.as_u64()?.to_be_bytes());
    let digest = |v: &Value| left(&hex_decode(hex32(v)?.strip_prefix("0x")?)?);
    let list = |k: &str| t.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);

    let (judges, guilds, c) = (list("judges"), list("guilds"), usize::try_from(r.candidate).ok()?);
    let (judge, guild, seat) = match judges.get(c) {
        Some(j) => (addr_word(j.get("judge")?.as_str()?)?, [0; 32], j),
        None => {
            let g = guilds.get(c.checked_sub(judges.len())?)?;
            ([0; 32], addr_word(g.get("pointer")?.as_str()?.rsplit(':').next()?)?, g)
        }
    };
    let mut rungs = Vec::new();
    for rung in list("ladder") {
        let mut b = keccak256(OUTCOME.as_bytes()).to_vec();
        for k in ["buyerBps", "sellerBps", "feeBearer"] {
            b.extend(int(rung.get(k)?)?);
        }
        rungs.extend(keccak256(&b));
    }
    let amount: u128 = t.get("amount")?.as_str()?.parse().ok()?;
    let mut offer = keccak256(format!("{OFFER}{OUTCOME}").as_bytes()).to_vec();
    for w in [
        addr("sellerKey")?,
        judge,
        guild,
        addr("sellerPayout")?,
        addr("sellerFund")?,
        addr("token")?,
        left(&amount.to_be_bytes())?,
        int(t.get("deliveryWindow")?)?,
        int(t.get("confirmWindow")?)?,
        int(t.get("openWindow")?)?,
        left(&[t.get("buyerMayOpen")?.as_bool()? as u8])?,
        keccak256(&rungs),
        left(&hex_decode(r.terms_hash.strip_prefix("0x")?)?)?,
        digest(seat.get("amanahHash")?)?,
        digest(seat.get("quoteHash")?)?,
        int(t.get("nonce")?)?,
        int(t.get("expiry")?)?,
    ] {
        offer.extend(w);
    }
    let mut order = keccak256(format!("{ORDER}{OFFER}{OUTCOME}").as_bytes()).to_vec();
    for w in [
        keccak256(&offer),
        addr_word(&r.buyer_key)?,
        addr_word(&r.buyer_payout)?,
        left(&r.open_by.to_be_bytes())?,
        addr_word(&r.prev)?,
    ] {
        order.extend(w);
    }
    Some(keccak256(&order))
}

/// An order whose terms a transaction carries.
pub struct Carried {
    pub address: String,
    pub case_id: String,
    pub terms_hash: String,
    pub buyer: String,
}

/// The orders under these terms (by hash) that a transaction's calldata carries, however it is
/// wrapped: called straight, in a batch, or by a relayer. An order's terms hash stands in its
/// calldata thirteen words into the offer, which follows the order's own five; each find is taken
/// through the whole derivation of the order's address, so what the calldata merely says is
/// nothing until an address answers to it.
pub fn carried(input: &[u8], terms: &std::collections::HashMap<[u8; 32], Map<String, Value>>) -> Vec<Carried> {
    const BEFORE: usize = 17 * 32;
    let mut out = Vec::new();
    for at in BEFORE..=input.len().saturating_sub(32) {
        let Some((hash, t)) = <[u8; 32]>::try_from(&input[at..at + 32]).ok().and_then(|h| Some((h, terms.get(&h)?))) else {
            continue;
        };
        let word = |back: usize| <[u8; 32]>::try_from(&input[at - back * 32..at - (back - 1) * 32]).ok();
        let read = || {
            Some(Receipt {
                terms_hash: num::word_hex(&hash),
                candidate: 0,
                buyer_key: num::word_address(&word(16)?)?,
                buyer_payout: num::word_address(&word(15)?)?,
                open_by: num::word_u64(&word(14)?)?,
                prev: num::word_address(&word(13)?)?,
                sig: String::new(),
                text: String::new(),
            })
        };
        let Some(mut r) = read() else { continue };
        let seats = ["judges", "guilds"].iter().filter_map(|k| t.get(*k)?.as_array().map(Vec::len)).sum::<usize>() as u64;
        for candidate in 0..seats {
            r.candidate = candidate;
            let Some(case) = case_id(t, &r) else { continue };
            let Some(address) = crate::index::order_address(consts::LOGIC, &case) else {
                continue;
            };
            out.push(Carried {
                address,
                case_id: num::word_hex(&case),
                terms_hash: r.terms_hash.clone(),
                buyer: r.buyer_key.clone(),
            });
        }
    }
    out
}

/// What the site knows of the posting a receipt is for.
struct Sold {
    title: String,
    item: Option<String>,
    chain: u64,
    seller: String,
    account: String,
    amount: String,
    image: Option<String>,
}

fn sold(app: &App, terms_hash: &str) -> ApiResult<Sold> {
    let (live, snap) = (app.market.live(), app.market.snapshot());
    let s = live
        .as_ref()
        .map(|l| &l.snap)
        .or(snap.as_deref())
        .ok_or_else(|| ApiError::unavailable("the market is still reading the chains; try again shortly"))?;
    let none = || ApiError::not_found("no shop on this market sells under these terms");
    let v = s.postings.iter().find(|v| v.terms_hash == terms_hash).ok_or_else(none)?;
    Ok(Sold {
        title: v.title.clone(),
        item: v.item.clone(),
        chain: v.chain,
        seller: v.seller.clone(),
        account: v.account.clone().ok_or_else(none)?,
        amount: v.amount.clone(),
        image: v.image.clone(),
    })
}

/// The posting's document, from the database or from the blocks above it.
async fn terms_of(app: &Arc<App>, terms_hash: &str, seller: &str) -> ApiResult<Map<String, Value>> {
    let fresh = app.market.live().and_then(|l| {
        l.tip_postings
            .iter()
            .find(|p| p.key == terms_hash && p.poster == seller)
            .map(|p| p.document.clone())
    });
    let doc = match fresh {
        Some(d) => Some(d),
        None => {
            let (key, seller) = (terms_hash.to_string(), seller.to_string());
            app.store
                .read(move |c| {
                    c.query_row("SELECT document FROM postings WHERE poster = ? AND key = ? LIMIT 1", [seller, key], |r| {
                        r.get::<_, Vec<u8>>(0)
                    })
                    .optional()
                    .map_err(ApiError::from)
                })
                .await?
        }
    };
    doc.and_then(|d| serde_json::from_slice::<Value>(&d).ok())
        .and_then(|d| listing::terms_block(d["terms"]["inline_md"].as_str()?).ok())
        .ok_or_else(|| ApiError::not_found("no shop on this market sells under these terms"))
}

#[derive(Debug, PartialEq, Eq)]
enum Held {
    /// The price is there and the case is not open.
    Paid,
    /// Less than the price is there: how much, in the token's units.
    Short(String),
    Opened,
    /// Never opened, and the money sent back: the buyer took the order back, or the time to
    /// open ran out.
    Back,
}

/// How an order at its deployed contract stands, from the first words of `status()`, the
/// sixteen the standard answers: its phase, its seats and the panel it drew from. None: the
/// contract stands and nothing was ever opened or ended in it by a call that sets the phase.
fn stands(words: &[[u8; 32]]) -> Option<Held> {
    let zero = |i: usize| words.get(i).is_some_and(|w| w.iter().all(|b| *b == 0));
    match words.first().and_then(num::word_u64) {
        Some(0) => None,
        Some(4) if zero(1) && zero(12) => Some(Held::Back),
        _ => Some(Held::Opened),
    }
}

async fn held(app: &App, chain: u64, address: &str, amount: &str) -> anyhow::Result<Held> {
    let (net, cc) = app
        .market
        .nets
        .get(&chain)
        .zip(app.cfg.chain(chain))
        .ok_or_else(|| anyhow::anyhow!("chain {chain} is not read here"))?;
    let data = format!("0x70a08231{:0>64}", address.trim_start_matches("0x"));
    let (code, bal) = tokio::join!(net.rpc.code(address), net.rpc.eth_call(&cc.usdc, &data));
    let deployed = !code?.is_empty();
    if deployed {
        let st = net.rpc.eth_call(address, &consts::selector("status()")).await?;
        let words = num::words(&st).filter(|w| w.len() >= 16).ok_or_else(|| anyhow::anyhow!("a malformed status"))?;
        if let Some(h) = stands(&words) {
            return Ok(h);
        }
    }
    let bal = num::words(&bal?)
        .and_then(|w| w.first().map(num::word_dec))
        .ok_or_else(|| anyhow::anyhow!("a malformed balance"))?;
    Ok(match num::dec_cmp(&bal, amount).is_lt() {
        false => Held::Paid,
        // Deployed, never opened, empty: refunded when the time to open ran out.
        true if deployed && bal == "0" => Held::Back,
        true => Held::Short(bal),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HandReq {
    receipt: String,
}

/// `POST /api/receipts`: each order's address and how it stands. `told`: the shop has it now;
/// `unpaid`: the price is not at the address (yet), `got` is there, and with `kept` the site has
/// the receipt and tells the shop when it is; `opened`: the case is open, the receipt is
/// not needed; `refunded`: the order was never opened and the money went back; `late`: the time
/// to open has passed and money is still there to take back; `lapsed`: it has passed and
/// nothing was paid.
async fn hand_in(State(app): State<Arc<App>>, Extension(ClientIp(ip)): Extension<ClientIp>, JsonBody(req): JsonBody<HandReq>) -> ApiResult<Json<Value>> {
    if app.cfg.sample {
        return Err(ApiError::forbidden("the sample site has no orders"));
    }
    let all = Some(req.receipt)
        .filter(|t| t.len() <= TEXT_MAX)
        .and_then(|t| read(&t))
        .ok_or_else(|| ApiError::form("receipt is Eravon's receipt text: eravon-receipt:… or eravon-receipts:…"))?;
    let mut out = Vec::new();
    for r in all {
        let s = sold(&app, &r.terms_hash)?;
        let t = terms_of(&app, &r.terms_hash, &s.seller).await?;
        let unfit = || ApiError::form("the receipt does not fit the terms it names");
        let case = case_id(&t, &r).ok_or_else(unfit)?;
        let order = crate::index::order_address(consts::LOGIC, &case).ok_or_else(unfit)?;
        if !r.sig.is_empty() && !r.signed(s.chain, &case) {
            return Err(ApiError::form("the receipt is not signed by the buyer it names"));
        }
        let now = db::now();
        let (mut got, mut kept) = (None, false);
        let state = {
            match held(&app, s.chain, &order, &s.amount).await {
                Ok(Held::Opened) => {
                    kept = true;
                    "opened"
                }
                Ok(Held::Back) => "refunded",
                Ok(Held::Paid) if r.open_by as i64 <= now => "late",
                Ok(Held::Short(b)) if r.open_by as i64 <= now => {
                    // Part of the price is the buyer's to take back like the whole.
                    if b == "0" {
                        "lapsed"
                    } else {
                        got = Some(num::price(&b, consts::DECIMALS));
                        "late"
                    }
                }
                Ok(Held::Short(b)) => {
                    got = Some(num::price(&b, consts::DECIMALS));
                    // Unsigned, the buyer's consent is on chain or nowhere: the money has to speak first.
                    kept = !r.sig.is_empty() && keep(&app, &r, &s, &order, Some(ip), now).await?;
                    "unpaid"
                }
                Ok(Held::Paid) => {
                    kept = keep(&app, &r, &s, &order, None, now).await?;
                    "told"
                }
                Err(e) => {
                    tracing::warn!(chain = s.chain, "reading a paid order: {e:#}");
                    return Err(ApiError::unavailable("the chain could not be read; try again shortly"));
                }
            }
        };
        let of = |k: &str| t.get("series").and_then(|x| x[k].as_u64()).unwrap_or(1);
        out.push(json!({"chain": s.chain, "order": order, "state": state, "kept": kept, "buyer": r.buyer_key, "seller": s.seller, "title": s.title, "item": s.item, "price": num::price(&s.amount, consts::DECIMALS),
            "got": got, "image": s.image, "stage": of("stage"), "stages": of("stages")}));
    }
    Ok(Json(json!({"orders": out})))
}

/// The buyer in the table: a keyed hash, since the chain does not show the key yet.
fn buyer_tag(app: &App, buyer: &str) -> [u8; 32] {
    let mut b = derive(&app.cfg.secret, "akhuzan-market receipts buyer v1").to_vec();
    b.extend(buyer.as_bytes());
    sha256(&b)
}

/// Keep a receipt. `waits`: its money is not there yet, and the visitor it counts against; false
/// when there is no room for it.
async fn keep(app: &Arc<App>, r: &Receipt, s: &Sold, order: &str, waits: Option<std::net::IpAddr>, now: i64) -> ApiResult<bool> {
    let tag = buyer_tag(app, &r.buyer_key);
    let a = app.clone();
    let sender = address_bytes(&s.seller).ok_or_else(ApiError::server)?;
    let sealed = app.cipher.seal(0, &sender, now, &r.text)?;
    let (chain, order, account, seller) = (s.chain, order.to_string(), s.account.clone(), s.seller.clone());
    let (terms_hash, open_by) = (r.terms_hash.clone(), r.open_by as i64);
    app.store
        .write(move |c| {
            // The seller key named the account; the account has to name the key as well.
            if !crate::accounts::bound(c, &account, &seller)? {
                return Err(ApiError::not_found("the shop has no account on this market to receive the receipt"));
            }
            let tx = c.transaction()?;
            if let Some(ip) = waits {
                let here = "SELECT EXISTS (SELECT 1 FROM receipts WHERE chain = ? AND address = ?)";
                if !tx.query_row(here, params![chain as i64, order], |r| r.get::<_, bool>(0))? {
                    let all: i64 = tx.query_row("SELECT COUNT(*) FROM receipts WHERE paid_at IS NULL AND open_by > ?", [now], |r| r.get(0))?;
                    let visitor = account_key(&format!("receipts {ip}"));
                    if all >= WAITING || !a.limiter.charge(visitor, 1, WAITING_A_DAY, std::time::Instant::now()) {
                        return Ok(false);
                    }
                }
            }
            let paid = waits.is_none().then_some(now);
            tx.execute(
                "INSERT INTO receipts (chain, address, terms_hash, seller, account, open_by, at, sealed_at, nonce, body, paid_at, looked_at, buyer) VALUES (?1,?2,?3,?4,?5,?6,?7,?7,?8,?9,?10,?7,?11)
                 ON CONFLICT(chain, address) DO UPDATE SET sealed_at = excluded.sealed_at, nonce = excluded.nonce, body = excluded.body, paid_at = COALESCE(paid_at, excluded.paid_at)",
                params![chain as i64, order, terms_hash, seller, account, open_by, now, &sealed.nonce[..], sealed.body, paid, &tag[..]],
            )?;
            if paid.is_some() {
                tell(&tx, chain, &order, &account, now)?;
            }
            tx.commit()?;
            Ok::<_, ApiError>(true)
        })
        .await
}

/// The shop hears once that an order is paid.
fn tell(c: &rusqlite::Connection, chain: u64, order: &str, account: &str, now: i64) -> ApiResult<()> {
    crate::notify::queue(c, &format!("p:{chain}:{order}"), account, "order-paid", "seller-orders.html", now)?;
    Ok(())
}

/// The terms among these a buyer has paid under whose cases are not open yet.
pub fn paid_terms(c: &rusqlite::Connection, of: &[(u64, String)]) -> ApiResult<std::collections::HashSet<(u64, String)>> {
    let mut st = c.prepare("SELECT 1 FROM receipts WHERE chain = ? AND terms_hash = ? AND open_by > ? AND paid_at IS NOT NULL")?;
    let mut out = std::collections::HashSet::new();
    for (chain, terms) in of {
        if st.exists(params![*chain as i64, terms, db::now()])? {
            out.insert((*chain, terms.clone()));
        }
    }
    Ok(out)
}

/// Orders one question may name.
const ASK: usize = 20;

/// `GET /api/receipts?order=<address,…>`: which of these paid orders the shop has the receipt
/// of. For a buyer whose receipt went in from somewhere else (an agent, another device). It
/// says yes or nothing: not whose order it is, for what, or that an address is unknown.
async fn told(State(app): State<Arc<App>>, headers: HeaderMap, RawQuery(q): RawQuery) -> ApiResult<Response> {
    let q = q.unwrap_or_default().replace("%2C", ",").replace("%2c", ",");
    let list: Vec<String> = q
        .strip_prefix("order=")
        .filter(|v| !v.contains('&'))
        .and_then(|v| v.split(',').map(parse_address).collect())
        .filter(|l: &Vec<String>| l.len() <= ASK)
        .ok_or_else(|| ApiError::form(format!("order is 1 to {ASK} order addresses")))?;
    let out = app
        .store
        .read(move |c| {
            let mut st = c.prepare("SELECT 1 FROM receipts WHERE address = ? AND open_by > ? AND paid_at IS NOT NULL")?;
            let mut out = Vec::new();
            for a in list {
                if st.exists(params![a, db::now()])? {
                    out.push(json!(a));
                }
            }
            Ok::<_, ApiError>(out)
        })
        .await?;
    Ok(crate::market::tagged(&headers, "told", out))
}

/// `GET /api/me/former`: seller keys the account has unlinked under which something is still
/// open, an order or a paid one waiting for its case, with how many.
async fn former(State(app): State<Arc<App>>, Actor(auth): Actor, headers: HeaderMap) -> ApiResult<Response> {
    let (live, snap) = (app.market.live(), app.market.snapshot());
    let out = app
        .store
        .read(move |c| {
            let Some(s) = live.as_ref().map(|l| &l.snap).or(snap.as_deref()) else {
                return Ok(Vec::new());
            };
            let mut out = Vec::new();
            for k in crate::accounts::left_keys(c, s, &auth.address)? {
                let paid: Vec<String> = c
                    .prepare("SELECT address FROM receipts WHERE account = ? AND seller = ? AND open_by > ? AND paid_at IS NOT NULL")?
                    .query_map(params![auth.address, k, db::now()], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?;
                let mine = || s.orders.iter().filter(|o| o.seller == k);
                let open = mine().filter(|o| o.status != "closed").count();
                let waits = paid.iter().filter(|p| !mine().any(|o| o.instance == **p)).count();
                if open + waits > 0 {
                    out.push(json!({"address": k, "open": open + waits}));
                }
            }
            Ok::<_, ApiError>(out)
        })
        .await?;
    Ok(crate::market::tagged(&headers, "former", out))
}

/// Paid orders whose cases the account's shop has still to open.
pub fn waiting(c: &rusqlite::Connection, account: &str, now: i64) -> rusqlite::Result<i64> {
    c.query_row(
        "SELECT COUNT(*) FROM receipts WHERE account = ? AND open_by > ? AND paid_at IS NOT NULL",
        params![account, now],
        |r| r.get(0),
    )
}

/// `GET /api/me/receipts`: the paid orders of the account's shop whose cases are not open,
/// oldest first, each with the receipt its Eravon takes.
async fn mine(State(app): State<Arc<App>>, Actor(auth): Actor, headers: HeaderMap) -> ApiResult<Response> {
    let (live, snap) = (app.market.live(), app.market.snapshot());
    let account = auth.address.clone();
    let a = app.clone();
    let rows = app
        .store
        .read(move |c| {
            let mut st = c.prepare(
                "SELECT chain, address, terms_hash, seller, open_by, paid_at, sealed_at, nonce, body FROM receipts WHERE account = ? AND open_by > ? AND paid_at IS NOT NULL ORDER BY paid_at, address",
            )?;
            let mut rows = st.query(params![account, db::now()])?;
            let mut out = Vec::new();
            while let Some(r) = rows.next()? {
                let seller: String = r.get(3)?;
                let sender = address_bytes(&seller).ok_or_else(ApiError::server)?;
                let text = a.cipher.open(0, &sender, r.get(6)?, &r.get::<_, Vec<u8>>(7)?, &r.get::<_, Vec<u8>>(8)?)?;
                out.push((r.get::<_, i64>(0)? as u64, r.get::<_, String>(1)?, r.get::<_, String>(2)?, seller, r.get::<_, i64>(4)?, r.get::<_, i64>(5)?, text));
            }
            Ok::<_, ApiError>(out)
        })
        .await?;
    let s = live.as_ref().map(|l| &l.snap).or(snap.as_deref());
    let out = rows
        .into_iter()
        .filter(|(chain, order, ..)| !s.is_some_and(|s| s.orders.iter().any(|o| o.chain == *chain && o.instance == *order)))
        .map(|(chain, order, terms_hash, seller, open_by, at, text)| {
            let v = s.and_then(|s| s.postings.iter().find(|v| v.chain == chain && v.terms_hash == terms_hash));
            json!({
                "chain": chain, "order": order, "seller": seller, "title": v.map(|v| v.title.clone()).unwrap_or_default(),
                "price": v.map(|v| num::price(&v.amount, consts::DECIMALS)), "amount": v.map(|v| &v.amount), "fund": v.map(|v| &v.fund), "item": v.and_then(|v| v.item.clone()),
                "paidAt": iso(at), "openBy": iso(open_by), "receipt": text,
            })
        })
        .collect();
    Ok(crate::market::tagged(&headers, "receipts", out))
}

// ---------------------------------------------------------------- a buyer's own receipts

/// The five lines a buyer's key signs to be given its receipts. The first keeps it apart from a
/// sign-in (`auth::eravon_text`) and an address proof.
pub fn fetch_text(site: &str, address: &str, nonce: &str, expires: i64) -> String {
    format!("eravon.receipts/1\nsite:{site}\naddress:{address}\nnonce:{nonce}\nexpires:{expires}")
}

/// The nonce is the server's own mark on the address and the time, so a question costs no room.
fn fetch_nonce(app: &App, address: &str, expires: i64) -> String {
    let mut b = derive(&app.cfg.secret, "akhuzan-market receipts nonce v1").to_vec();
    b.extend(format!("{address} {expires}").as_bytes());
    hex_encode(&sha256(&b)[..16])
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChallengeReq {
    address: String,
}

/// `POST /api/receipts/challenge`: what the key of an address signs to be given the receipts it
/// signed. Answered alike for every address: it does not say whether there are any.
async fn challenge(State(app): State<Arc<App>>, JsonBody(req): JsonBody<ChallengeReq>) -> ApiResult<Json<Value>> {
    let address = parse_address(&req.address).ok_or_else(|| ApiError::form("address must be 0x and 40 hexadecimal digits"))?;
    let expires = db::now() + ASKING;
    Ok(Json(json!({"nonce": fetch_nonce(&app, &address, expires), "expires": expires})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FetchReq {
    address: String,
    nonce: String,
    expires: i64,
    sig: String,
    after: Option<String>,
}

/// `POST /api/receipts/fetch`: the receipts the site has of orders this key signed, for a buyer
/// left with the key alone. The same signature turns the pages until it expires.
async fn fetch(State(app): State<Arc<App>>, JsonBody(req): JsonBody<FetchReq>) -> ApiResult<Json<Value>> {
    let address = parse_address(&req.address).ok_or_else(|| ApiError::form("address must be 0x and 40 hexadecimal digits"))?;
    let refused = || ApiError::form("the signature does not verify or has expired; ask for a new nonce");
    let now = db::now();
    if req.expires <= now || req.expires > now + ASKING || !crate::crypto::ct_eq(req.nonce.as_bytes(), fetch_nonce(&app, &address, req.expires).as_bytes()) {
        return Err(refused());
    }
    let text = fetch_text(&crate::proofs::host(&app), &address, &req.nonce, req.expires);
    let signer = eth::parse_signature(req.sig.trim()).and_then(|s| eth::recover_personal(&text, &s));
    if signer.ok().as_deref() != Some(address.as_str()) {
        return Err(refused());
    }
    let after = match &req.after {
        None => (0, String::new()),
        Some(a) => a
            .split_once(':')
            .and_then(|(c, o)| Some((c.parse::<i64>().ok()?, parse_address(o)?)))
            .ok_or_else(|| ApiError::form("after is what the page before gave"))?,
    };
    let tag = buyer_tag(&app, &address);
    let a = app.clone();
    let mut out = app
        .store
        .read(move |c| {
            let mut st = c.prepare(
                "SELECT chain, address, seller, sealed_at, nonce, body, CASE WHEN open_by <= ?2 THEN 'late' WHEN paid_at IS NULL THEN 'unpaid' ELSE 'told' END
                 FROM receipts WHERE buyer = ?1 AND (open_by > ?2 OR paid_at IS NOT NULL OR looked_at > open_by) AND (chain, address) > (?3, ?4) ORDER BY chain, address LIMIT ?5",
            )?;
            let mut rows = st.query(params![&tag[..], now, after.0, after.1, PAGE as i64 + 1])?;
            let mut out = Vec::new();
            while let Some(r) = rows.next()? {
                let sender = address_bytes(&r.get::<_, String>(2)?).ok_or_else(ApiError::server)?;
                let text = a.cipher.open(0, &sender, r.get(3)?, &r.get::<_, Vec<u8>>(4)?, &r.get::<_, Vec<u8>>(5)?)?;
                let state: String = r.get(6)?;
                out.push((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, text, state));
            }
            Ok::<_, ApiError>(out)
        })
        .await?;
    let more = out.len() > PAGE;
    out.truncate(PAGE);
    let next = out.last().filter(|_| more).map(|l| format!("{}:{}", l.0, l.1));
    let list: Vec<Value> = out
        .into_iter()
        .map(|(chain, order, receipt, state)| json!({"chain": chain, "order": order, "receipt": receipt, "state": state}))
        .collect();
    let mut v = json!({"receipts": list});
    if let Some(n) = next {
        v["more"] = json!(true);
        v["after"] = json!(n);
    }
    Ok(Json(v))
}

/// Every twenty seconds: tell the shops whose money has arrived, and forget the receipts nobody
/// needs any more.
pub async fn run(app: Arc<App>) {
    let mut tick = tokio::time::interval(Duration::from_secs(20));
    loop {
        tick.tick().await;
        if let Err(e) = sweep(&app).await {
            tracing::error!("clearing receipts: {e:#}");
        }
    }
}

struct Row {
    chain: u64,
    order: String,
    terms_hash: String,
    account: String,
    /// When it was found paid, or handed in.
    at: i64,
    paid: bool,
}

async fn sweep(app: &Arc<App>) -> anyhow::Result<()> {
    let now = db::now();
    // One that waits is looked up the more rarely the longer it has: after a tenth of its age,
    // and every ten minutes at the least.
    let rows: Vec<Row> = app
        .store
        .write(move |c| {
            c.execute("DELETE FROM receipts WHERE open_by <= ?", [now - LEFT])?;
            let mut st = c.prepare(
                "SELECT chain, address, terms_hash, account, paid_at, 1 FROM receipts WHERE paid_at IS NOT NULL AND open_by > ?1
                 UNION ALL SELECT * FROM (SELECT chain, address, terms_hash, account, at, 0 FROM receipts
                   WHERE paid_at IS NULL AND open_by > ?1 AND looked_at <= ?1 - MIN((?1 - at) / 10, 600) ORDER BY looked_at LIMIT ?2)",
            )?;
            let r = st
                .query_map([now, LOOKS], |r| {
                    Ok(Row {
                        chain: r.get::<_, i64>(0)? as u64,
                        order: r.get(1)?,
                        terms_hash: r.get(2)?,
                        account: r.get(3)?,
                        at: r.get(4)?,
                        paid: r.get(5)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok::<_, anyhow::Error>(r)
        })
        .await?;
    sweep_left(app, now).await?;
    let (mut done, mut paid, mut looked, mut short) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for r in rows {
        let Ok(s) = sold(app, &r.terms_hash) else { continue };
        let over = match held(app, r.chain, &r.order, &s.amount).await {
            Ok(Held::Back) => true,
            Ok(Held::Short(_)) => {
                // The money was seen and is not there: it waits again.
                if r.paid && now - r.at >= FRESH {
                    short.push((r.chain, r.order.clone()));
                }
                false
            }
            // Not before the market has the order itself: a quote is payable again when
            // neither says it is paid.
            Ok(Held::Opened) => {
                let m = &app.market;
                m.snapshot()
                    .is_some_and(|s| s.orders.iter().any(|o| o.chain == r.chain && o.instance == r.order))
            }
            Ok(Held::Paid) => {
                if !r.paid {
                    paid.push((r.chain, r.order.clone(), r.account.clone()));
                }
                false
            }
            Err(_) => false,
        };
        if over {
            done.push((r.chain, r.order));
        } else if !r.paid {
            looked.push((r.chain, r.order));
        }
    }
    if done.is_empty() && paid.is_empty() && looked.is_empty() && short.is_empty() {
        return Ok(());
    }
    app.store
        .write(move |c| {
            let tx = c.transaction()?;
            for (chain, order) in looked {
                tx.execute(
                    "UPDATE receipts SET looked_at = ? WHERE chain = ? AND address = ?",
                    params![now, chain as i64, order],
                )?;
            }
            for (chain, order, account) in paid {
                let sql = "UPDATE receipts SET paid_at = ?1 WHERE chain = ?2 AND address = ?3 AND paid_at IS NULL";
                if tx.execute(sql, params![now, chain as i64, order])? == 1 {
                    tell(&tx, chain, &order, &account, now).map_err(|e| anyhow::anyhow!("{}", e.message))?;
                }
            }
            for (chain, order) in short {
                tx.execute(
                    "UPDATE receipts SET paid_at = NULL, looked_at = ? WHERE chain = ? AND address = ?",
                    params![now, chain as i64, order],
                )?;
            }
            for (chain, order) in done {
                tx.execute("DELETE FROM receipts WHERE chain = ? AND address = ?", params![chain as i64, order])?;
            }
            tx.commit()?;
            Ok::<_, anyhow::Error>(())
        })
        .await
}

/// Past the time to open: what has money at its address stays for the buyer, the rest goes. Not in
/// the first minutes, when a node may be behind the last payment.
async fn sweep_left(app: &Arc<App>, now: i64) -> anyhow::Result<()> {
    let rows: Vec<(u64, String)> = app
        .store
        .read(move |c| {
            let mut st =
                c.prepare("SELECT chain, address FROM receipts WHERE open_by <= ?1 AND (looked_at <= open_by OR looked_at <= ?2) ORDER BY looked_at LIMIT ?3")?;
            let r = st
                .query_map([now - FRESH, now - LEFT_LOOK, LOOKS], |r| Ok((r.get::<_, i64>(0)? as u64, r.get(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok::<_, anyhow::Error>(r)
        })
        .await?;
    let mut seen = Vec::new();
    for (chain, order) in rows {
        // Any money at all: the least there can be stands in for the price.
        match held(app, chain, &order, "1").await {
            Ok(h) => seen.push((chain, order, h == Held::Paid)),
            Err(e) => tracing::warn!(chain, "reading an order past its time: {e:#}"),
        }
    }
    if seen.is_empty() {
        return Ok(());
    }
    app.store
        .write(move |c| {
            let tx = c.transaction()?;
            for (chain, order, there) in seen {
                let sql = if there {
                    "UPDATE receipts SET looked_at = ?1 WHERE chain = ?2 AND address = ?3"
                } else {
                    "DELETE FROM receipts WHERE ?1 AND chain = ?2 AND address = ?3"
                };
                tx.execute(sql, params![now, chain as i64, order])?;
            }
            tx.commit()?;
            Ok::<_, anyhow::Error>(())
        })
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terms() -> Map<String, Value> {
        let t = json!({
            "amount": "25000000", "buyerMayOpen": false, "chainId": 84532, "confirmWindow": 259_200, "deliveryWindow": 604_800, "expiry": 1_800_000_000u64,
            "guilds": [{"amanahHash": format!("0x{}", "11".repeat(32)), "pointer": format!("galeed:guild:84532:{}", consts::GUILD_ADDRESS), "quoteHash": format!("0x{}", "22".repeat(32))}],
            "judges": [],
            "ladder": [{"buyerBps": 0, "feeBearer": 0, "sellerBps": 10000}, {"buyerBps": 5000, "feeBearer": 2, "sellerBps": 5000}, {"buyerBps": 10000, "feeBearer": 1, "sellerBps": 0}],
            "nonce": 7, "openWindow": 86_400, "sellerFund": format!("0x{}", "a3".repeat(20)), "sellerKey": format!("0x{}", "a1".repeat(20)),
            "sellerPayout": format!("0x{}", "a2".repeat(20)), "token": "0x036cbd53842c5426634e7929541ec2318f3dcf7e",
        });
        t.as_object().unwrap().clone()
    }

    fn doc(open_by: u64) -> Value {
        json!({"buyerKey": format!("0x{}", "b1".repeat(20)), "buyerPayout": format!("0x{}", "b2".repeat(20)), "candidate": 0, "openBy": open_by,
               "prev": format!("0x{}", "00".repeat(20)), "sig": format!("0x{}", "33".repeat(65)),
               "termsHash": "0x31a87f64130f6bfc0384a34cf5e37a0451e80b102e59ab3fecd0dd1e47c1add0", "v": "eravon.receipt/1"})
    }

    fn text(v: &Value) -> String {
        format!("{ONE}{}", B64U.encode(v.to_string()))
    }

    /// The address is the one eravon.terms/1's own reference implementation answers for the
    /// same terms and order (`ert order`), under the logic it was asked with.
    #[test]
    fn the_address_is_eravons() {
        let r = read(&text(&doc(1_800_000_000))).unwrap().remove(0);
        let under = |logic: &str| crate::index::order_address(logic, &case_id(&terms(), &r).unwrap());
        assert_eq!(
            under("0x63c2c2a4b21ad15d68f2a42e746fedb1d8470875").as_deref(),
            Some("0x4d7e4aae650a41e3fd0b025d68f58fc984c284b6")
        );
        assert_eq!(address(&terms(), &r), under(consts::LOGIC));
        let other = read(&text(&doc(1_800_000_001))).unwrap().remove(0);
        assert_ne!(address(&terms(), &other), address(&terms(), &r));
        assert_eq!(address(&terms(), &Receipt { candidate: 1, ..r }), None, "no such seat");
    }

    /// Signed by eravon.terms/1's own reference implementation (`ert sign-order`).
    #[test]
    fn the_buyers_signature_is_eravons() {
        let mut t = terms();
        t["guilds"][0]["pointer"] = json!(format!("galeed:guild:84532:0x{}", "77".repeat(20)));
        let mut d = doc(1_800_000_000);
        d["termsHash"] = json!("0x728c5e28d137a4c0f4d9f44c266ecf297fe9a2319f8eb3840a2546b20ee29ac6");
        d["buyerKey"] = json!("0xf288ecaf15790efcac528946963a6db8c3f8211d");
        d["sig"] =
            json!("0x874b4d6e1a30501d717e4b544731f173244a41d07d0323d26b3fa00c3d3a4681486e0c6ee11aa7d65e861a2a490404beab8061a991a60d59d98bc3ee6b4aaef31b");
        let good = read(&text(&d)).unwrap().remove(0);
        let case = case_id(&t, &good).unwrap();
        assert_eq!(address(&t, &good).as_deref(), Some("0x78e31367764d9c6410602d3be7b29124e553cba8"));
        assert_eq!(
            order_digest(84532, &case).map(|b| hex_encode(&b)).as_deref(),
            Some("681385c8ec581be56bc2028a70e82d0140cefa7a9dd8abc217d8af573acda2fc")
        );
        assert!(good.signed(84532, &case));
        assert!(!good.signed(8453, &case), "another chain");
        d["buyerPayout"] = json!(format!("0x{}", "b3".repeat(20)));
        let bent = read(&text(&d)).unwrap().remove(0);
        assert!(!bent.signed(84532, &case_id(&t, &bent).unwrap()), "another refund address");
    }

    #[test]
    fn a_batch_reads_back_into_its_receipts() {
        let singles: Vec<Value> = vec![doc(1), doc(2)];
        let mut base = singles[0].as_object().unwrap().clone();
        base.remove("openBy");
        let batch = json!({"base": base, "each": [{"openBy": 1}, {"openBy": 2}], "v": "eravon.receipts/1"});
        let got = read(&format!("{MANY}{}", B64U.encode(batch.to_string()))).unwrap();
        assert_eq!(
            got.iter().map(|r| r.text.clone()).collect::<Vec<_>>(),
            singles.iter().map(text).collect::<Vec<_>>()
        );
    }

    #[test]
    fn anything_else_is_no_receipt() {
        let mut more = doc(1);
        more["note"] = json!("x");
        let mut bad = doc(1);
        bad["buyerKey"] = json!("0x12");
        for t in ["", "eravon-receipt:", "eravon-receipt:!!", &text(&more), &text(&bad), &text(&json!([]))] {
            assert_eq!(read(t), None, "{t}");
        }
    }
}
