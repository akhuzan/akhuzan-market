//! A conversation as a file its two sides can hand to the judge (spec §5.3).
//!
//! The file is the whole conversation, never a part: every message in order, with the
//! orders the conversation is about set between the messages at the time each was opened.
//! The server signs its digest, so a file that was shortened, reordered or edited does not
//! verify, and whoever holds the signer's address checks one without asking the server.
//! Nothing of an export is kept.

use anyhow::{anyhow, bail, Context, Result};
use axum::extract::{Path, RawQuery, State};
use axum::Json;
use k256::ecdsa::SigningKey;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::Arc;

use crate::app::App;
use crate::auth::Actor;
use crate::config::Config;
use crate::crypto::{derive, hex_encode};
use crate::db::{self, iso};
use crate::error::{ApiError, ApiResult};
use crate::{derive as chain, eth, messages};

/// The file's `type`, and the first field of its digest.
pub const KIND: &str = "akhuzan-market/transcript/1";
/// HKDF `info` of the signing key.
const INFO_SIGNER: &str = "akhuzan-market/transcript-signer/1";
/// Orders one export may point at by address.
const GIVEN_MAX: usize = 20;

/// The key transcripts are signed with: secp256k1, derived from the server secret, used for
/// nothing else. Its address is public (`/api/config`).
pub struct Signer {
    key: SigningKey,
    pub address: String,
}

impl Signer {
    pub fn new(secret: &[u8; 32]) -> Result<Signer> {
        let key = SigningKey::from_slice(&derive(secret, INFO_SIGNER)).map_err(|_| anyhow!("the secret derives no transcript key"))?;
        let address = eth::key_address(key.verifying_key());
        Ok(Signer { key, address })
    }

    /// personal_sign over `signed_text(digest)`: r ‖ s ‖ v (27 or 28), low s.
    fn sign(&self, digest: &str) -> String {
        let (sig, rid) = self.key.sign_prehash_recoverable(&eth::personal_digest(&signed_text(digest)));
        let mut out = sig.to_bytes().to_vec();
        out.push(27 + rid.to_byte());
        format!("0x{}", hex_encode(&out))
    }
}

/// The text the signature is over: any personal_sign verifier recovers the signer from it.
pub fn signed_text(digest: &str) -> String {
    format!("{KIND} {digest}")
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct About {
    /// `item`, or `agent`: the buying requests between a buyer and an agent.
    pub kind: String,
    /// The item's id or the agent's account.
    pub id: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Entry {
    /// One message. `from` is `buyer` or `seller`.
    Message { id: i64, from: String, at: String, text: String },
    /// A buying request, as the buyer sent it (JSON text, its number in `ref`).
    Request { id: i64, from: String, at: String, request: String },
    /// An order the conversation is about, placed at the time it was opened. `link` says how
    /// it belongs here: `quote` (opened under a quote that answers one of the requests), `named`
    /// (its buyer address is one the buyer's account named as its own) or `given` (the
    /// exporting side pointed at it; it is an order of this item).
    #[serde(rename_all = "camelCase")]
    Order {
        chain: u64,
        order: String,
        terms_hash: String,
        buyer: String,
        seller: String,
        amount: String,
        at: String,
        status: String,
        link: String,
    },
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Transcript {
    pub r#type: String,
    pub site: String,
    pub conversation: i64,
    pub about: About,
    /// The two accounts of the conversation.
    pub buyer: String,
    pub seller: String,
    pub exported_at: String,
    pub timeline: Vec<Entry>,
    /// sha256 over the fields above, `0x` hex.
    pub digest: String,
    pub signer: String,
    pub signature: String,
}

impl Transcript {
    /// Every signed value in its fixed order. The digest is sha256 over each of them as a
    /// 4-byte big-endian length and its UTF-8 bytes, so no two transcripts share an encoding
    /// and nothing depends on how the JSON around them is laid out.
    fn fields(&self) -> Vec<String> {
        let mut f = vec![
            self.r#type.clone(),
            self.site.clone(),
            self.conversation.to_string(),
            self.about.kind.clone(),
            self.about.id.clone(),
            self.buyer.clone(),
            self.seller.clone(),
            self.exported_at.clone(),
            self.timeline.len().to_string(),
        ];
        for e in &self.timeline {
            match e {
                Entry::Message { id, from, at, text } => f.extend(["message".into(), id.to_string(), from.clone(), at.clone(), text.clone()]),
                Entry::Request { id, from, at, request } => f.extend(["request".into(), id.to_string(), from.clone(), at.clone(), request.clone()]),
                Entry::Order {
                    chain,
                    order,
                    terms_hash,
                    buyer,
                    seller,
                    amount,
                    at,
                    status,
                    link,
                } => f.extend([
                    "order".into(),
                    chain.to_string(),
                    order.clone(),
                    terms_hash.clone(),
                    buyer.clone(),
                    seller.clone(),
                    amount.clone(),
                    at.clone(),
                    status.clone(),
                    link.clone(),
                ]),
            }
        }
        f
    }

    pub fn compute_digest(&self) -> String {
        let mut h = Sha256::new();
        for v in self.fields() {
            h.update((v.len() as u32).to_be_bytes());
            h.update(v.as_bytes());
        }
        format!("0x{}", hex_encode(&h.finalize()))
    }

    /// The address that signed this file, once its digest is the digest of what it holds.
    pub fn signed_by(&self) -> Result<String> {
        if self.r#type != KIND {
            bail!("not a transcript of this kind: type is {:?}", self.r#type);
        }
        if self.compute_digest() != self.digest {
            bail!("the content does not match the digest: the file was changed");
        }
        let sig = eth::parse_signature(&self.signature).map_err(|_| anyhow!("the signature is malformed"))?;
        let who = eth::recover_personal(&signed_text(&self.digest), &sig).map_err(|_| anyhow!("the signature recovers no signer"))?;
        if who != self.signer.to_lowercase() {
            bail!("the signature is not by the signer the file names");
        }
        Ok(who)
    }
}

/// `order=<address>,<address>`: orders the exporting side points at.
fn parse_given(q: Option<String>) -> ApiResult<Vec<String>> {
    let Some(q) = q.filter(|q| !q.is_empty()) else {
        return Ok(Vec::new());
    };
    let list = q.strip_prefix("order=").ok_or_else(|| ApiError::form("ask with order=<order address>,…"))?;
    let out: Vec<String> = list
        .split(',')
        .map(|a| eth::parse_address(a).ok_or_else(|| ApiError::form("order takes order addresses")))
        .collect::<ApiResult<_>>()?;
    if out.len() > GIVEN_MAX {
        return Err(ApiError::form("too many orders"));
    }
    Ok(out)
}

/// `GET /api/conversations/<id>/transcript[?order=…]`: the signed file, for either side.
pub async fn export(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<String>, RawQuery(q): RawQuery) -> ApiResult<Json<Transcript>> {
    let id = messages::parse_id(&id)?;
    let given = parse_given(q)?;
    let me = auth.address;
    let listed = crate::wants::listed(&app);
    let a = app.clone();
    let (conv, mut timeline, named, numbers) = app
        .store
        .read(move |c| {
            let conv = messages::load_for(c, id, &me)?;
            // The record names both accounts: a shop gets none before the buyer ordered from it.
            if !conv.shown(c, &me, &listed)? {
                return Err(ApiError::wait("the buyer has not ordered yet: there is no conversation to sign"));
            }
            let mut st = c.prepare("SELECT id, sender, created_at, nonce, body FROM messages WHERE conversation = ? ORDER BY id")?;
            let rows = st.query_map(params![id], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, Vec<u8>>(3)?,
                    r.get::<_, Vec<u8>>(4)?,
                ))
            })?;
            let mut timeline: Vec<(i64, Entry)> = Vec::new();
            for row in rows {
                let (mid, sender, at, nonce, body) = row?;
                let text = a.cipher.open(id, &messages::sender_bytes(&sender)?, at, &nonce, &body)?;
                let from = if sender == conv.buyer { "buyer" } else { "seller" }.to_string();
                timeline.push((
                    at,
                    match messages::request_text(&text) {
                        Some(r) => Entry::Request {
                            id: mid,
                            from,
                            at: iso(at),
                            request: r.to_string(),
                        },
                        None => Entry::Message {
                            id: mid,
                            from,
                            at: iso(at),
                            // A request turned down reads as the agent's words for it.
                            text: match messages::decline_of(&text) {
                                Some(d) => format!(
                                    "[declined {}] {}",
                                    d["ref"].as_str().unwrap_or_default(),
                                    d["note"].as_str().unwrap_or_default()
                                )
                                .trim_end()
                                .to_string(),
                                None => text,
                            },
                        },
                    },
                ));
            }
            drop(st);
            let mut st = c.prepare("SELECT buyer FROM account_buyers WHERE account = ?")?;
            let named: Vec<String> = st.query_map([&conv.buyer], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            drop(st);
            let mut st = c.prepare("SELECT number FROM requests WHERE conversation = ?")?;
            let numbers: Vec<String> = st.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            drop(st);
            Ok::<_, ApiError>((conv, timeline, named, numbers))
        })
        .await?;
    if conv.support() {
        return Err(ApiError::form("a conversation with the help desk is no evidence in a case and is not exported"));
    }
    let about = match conv.agent() {
        Some(a) => About {
            kind: "agent".into(),
            id: a.to_string(),
        },
        None => About {
            kind: "item".into(),
            id: conv.item.clone(),
        },
    };
    let orders = orders_of(&app, &conv, &about, &numbers, &named, &given)?;
    // An order stands after the messages of its own second: what was said before it was
    // opened reads before it.
    let messages = timeline.len();
    timeline.extend(orders);
    let mut keyed: Vec<(i64, bool, usize, Entry)> = timeline.into_iter().enumerate().map(|(i, (at, e))| (at, i >= messages, i, e)).collect();
    keyed.sort_by_key(|(at, order, i, _)| (*at, *order, *i));
    let mut t = Transcript {
        r#type: KIND.into(),
        site: app.cfg.site_origin.clone(),
        conversation: conv.id,
        about,
        buyer: conv.buyer.clone(),
        seller: conv.seller.clone(),
        exported_at: iso(db::now()),
        timeline: keyed.into_iter().map(|(_, _, _, e)| e).collect(),
        digest: String::new(),
        signer: app.signer.address.clone(),
        signature: String::new(),
    };
    t.digest = t.compute_digest();
    t.signature = app.signer.sign(&t.digest);
    Ok(Json(t))
}

/// The orders a transcript carries, each with the time it was opened: every order under a
/// quote made in it (an answer to a request, or a shop's offer to this buyer); for an item, also its orders by a buyer address the buyer's account
/// named and the ones the exporting side gave. An order given that is not of this
/// conversation's item (or request) is refused: the file says nothing the chain does not.
fn orders_of(app: &App, conv: &messages::Conversation, about: &About, numbers: &[String], named: &[String], given: &[String]) -> ApiResult<Vec<(i64, Entry)>> {
    if app.cfg.sample {
        return if given.is_empty() {
            Ok(Vec::new())
        } else {
            Err(ApiError::form("the sample edition has no orders on chain"))
        };
    }
    let (live, snap) = (app.market.live(), app.market.snapshot());
    let Some(s) = live.as_ref().map(|l| &l.snap).or(snap.as_deref()) else {
        return if given.is_empty() {
            Ok(Vec::new())
        } else {
            Err(ApiError::from(anyhow!("no snapshot yet")))
        };
    };
    let request = about.kind == "agent";
    // The quotes that answer these requests: postings that carry one's number and name the
    // agent's account, as /api/quotes counts them.
    let quotes: std::collections::HashSet<(u64, &str)> = s
        .postings
        .iter()
        .filter(|v| v.quote.as_ref().is_some_and(|n| numbers.contains(n)) && v.account.as_deref() == Some(conv.seller.as_str()))
        .map(|v| (v.chain, v.terms_hash.as_str()))
        .collect();
    let of_this = |o: &chain::Order| quotes.contains(&(o.chain, o.terms_hash.as_str())) || (!request && !o.quote && o.item == about.id);
    for g in given {
        if !s.orders.iter().any(|o| &o.instance == g && of_this(o)) {
            return Err(ApiError::form(if request {
                "that order was not opened under a quote of these requests"
            } else {
                "that order is not an order of this item"
            }));
        }
    }
    Ok(s.orders
        .iter()
        .filter(|o| of_this(o))
        .filter_map(|o| {
            let link = if request || o.quote {
                "quote"
            } else if given.contains(&o.instance) {
                "given"
            } else if named.contains(&o.buyer) {
                "named"
            } else {
                return None;
            };
            let at = o.events[0].time;
            Some((
                at,
                Entry::Order {
                    chain: o.chain,
                    order: o.instance.clone(),
                    terms_hash: o.terms_hash.clone(),
                    buyer: o.buyer.clone(),
                    seller: o.seller.clone(),
                    amount: o.amount.clone(),
                    at: iso(at),
                    status: o.status.to_string(),
                    link: link.to_string(),
                },
            ))
        })
        .collect())
}

/// `akhuzan-market evidence verify <file> [--signer 0x…]`: checks a transcript offline and
/// prints who and what it is about, never a message.
pub fn run(cfg: &Config, args: &[String]) -> Result<bool> {
    let (cmd, rest) = args.split_first().map(|(c, r)| (c.as_str(), r)).unwrap_or(("help", &[]));
    if cmd != "verify" {
        bail!("usage: akhuzan-market evidence verify <file> [--signer 0x…]");
    }
    let mut file = None;
    let mut want = Signer::new(&cfg.secret)?.address;
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--signer" => want = it.next().and_then(|s| eth::parse_address(s)).context("--signer takes an address")?,
            _ if file.is_none() => file = Some(a.clone()),
            other => bail!("unexpected argument {other}"),
        }
    }
    let file = file.context("usage: akhuzan-market evidence verify <file> [--signer 0x…]")?;
    let bytes = std::fs::read(&file).with_context(|| format!("reading {file}"))?;
    let t: Transcript = match serde_json::from_slice(&bytes) {
        Ok(t) => t,
        Err(e) => {
            println!("NOT VERIFIED: not a transcript file ({e})");
            return Ok(false);
        }
    };
    let who = match t.signed_by() {
        Ok(w) => w,
        Err(e) => {
            println!("NOT VERIFIED: {e}");
            return Ok(false);
        }
    };
    if who != want {
        println!("NOT VERIFIED: signed by {who}, not by {want}");
        return Ok(false);
    }
    let (mut messages, mut orders) = (0, 0);
    for e in &t.timeline {
        match e {
            Entry::Order { .. } => orders += 1,
            _ => messages += 1,
        }
    }
    println!("VERIFIED: signed by {who}");
    println!("site          {}", t.site);
    println!("conversation  {} ({} {})", t.conversation, t.about.kind, t.about.id);
    println!("buyer         {}", t.buyer);
    println!("seller        {}", t.seller);
    println!("exported      {}", t.exported_at);
    println!("messages      {messages}");
    println!("orders        {orders}");
    for e in &t.timeline {
        if let Entry::Order {
            chain,
            order,
            at,
            status,
            link,
            ..
        } = e
        {
            println!("  order {order} on chain {chain}, opened {at}, {status} at export, {link}");
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(signer: &Signer) -> Transcript {
        let mut t = Transcript {
            r#type: KIND.into(),
            site: "https://market.example".into(),
            conversation: 7,
            about: About {
                kind: "item".into(),
                id: "0xabc/lamp0001".into(),
            },
            buyer: format!("0x{}", "b1".repeat(20)),
            seller: format!("0x{}", "c2".repeat(20)),
            exported_at: "2026-12-21T18:00:00Z".into(),
            timeline: vec![
                Entry::Message {
                    id: 1,
                    from: "buyer".into(),
                    at: "2026-12-10T14:00:00Z".into(),
                    text: "包邮吗？\n第二行".into(),
                },
                Entry::Order {
                    chain: 8453,
                    order: format!("0x{}", "e2".repeat(20)),
                    terms_hash: format!("0x{}", "aa".repeat(32)),
                    buyer: format!("0x{}", "d4".repeat(20)),
                    seller: format!("0x{}", "c3".repeat(20)),
                    amount: "25000000".into(),
                    at: "2026-12-10T14:02:00Z".into(),
                    status: "opened".into(),
                    link: "given".into(),
                },
                Entry::Message {
                    id: 2,
                    from: "seller".into(),
                    at: "2026-12-10T14:05:00Z".into(),
                    text: "包邮。".into(),
                },
            ],
            digest: String::new(),
            signer: signer.address.clone(),
            signature: String::new(),
        };
        t.digest = t.compute_digest();
        t.signature = signer.sign(&t.digest);
        t
    }

    #[test]
    fn signs_and_verifies() {
        let s = Signer::new(&[7u8; 32]).unwrap();
        let t = sample(&s);
        assert_eq!(t.signed_by().unwrap(), s.address);
        // Through JSON and back, however it is laid out.
        let pretty = serde_json::to_string_pretty(&t).unwrap();
        let back: Transcript = serde_json::from_str(&pretty).unwrap();
        assert_eq!(back.signed_by().unwrap(), s.address);
        // The digest of a fixed transcript is fixed: the page's own computation is held to it.
        assert_eq!(t.digest, "0x002e06cbfe78869efacddbe105fd5ea88bd23636654c1e2fd6ba612339cccae5");
    }

    /// The page checks transcripts with its own code (web/verify.js); both are held to one
    /// file, which tools/keys-test.mjs reads too.
    #[test]
    fn fixture() {
        let s = Signer::new(&[7u8; 32]).unwrap();
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/transcript.json");
        if std::env::var("WRITE_FIXTURE").is_ok() {
            std::fs::write(path, serde_json::to_string_pretty(&sample(&s)).unwrap() + "\n").unwrap();
        }
        let t: Transcript = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(t, sample(&s));
        assert_eq!(t.signed_by().unwrap(), s.address);
    }

    #[test]
    fn any_change_fails() {
        let s = Signer::new(&[7u8; 32]).unwrap();
        let t = sample(&s);
        let edit = |f: &dyn Fn(&mut Transcript)| {
            let mut x = t.clone();
            f(&mut x);
            x.signed_by().is_err()
        };
        assert!(edit(&|x| {
            if let Entry::Message { text, .. } = &mut x.timeline[2] {
                *text = "不包邮。".into()
            }
        }));
        assert!(edit(&|x| {
            x.timeline.remove(0);
        }));
        assert!(edit(&|x| x.timeline.swap(0, 2)));
        assert!(edit(&|x| x.exported_at = "2026-12-22T18:00:00Z".into()));
        assert!(edit(&|x| x.buyer = format!("0x{}", "b2".repeat(20))));
        // Moving text between two fields changes the digest: each value carries its length.
        assert!(edit(&|x| {
            x.site.push('7');
            x.conversation = 0;
        }));
        // Another key's signature over the same digest names another signer.
        let other = Signer::new(&[8u8; 32]).unwrap();
        assert!(edit(&|x| x.signature = other.sign(&x.digest)));
        // A field the digest does not cover is not accepted at all.
        let mut v = serde_json::to_value(&t).unwrap();
        v["note"] = "added".into();
        assert!(serde_json::from_value::<Transcript>(v).is_err());
    }
}
