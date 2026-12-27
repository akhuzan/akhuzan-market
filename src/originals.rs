//! Private quotes (spec §5.5.1): the goods text stays off the chain, which holds its SHA-256
//! only. The agent's page hands the text here when it makes the product bundle; it is sealed in
//! the database and given to the two parties of the request, and to nobody else.
//!
//! Which postings are private quotes is told from the chain alone, by the fixed clause their
//! delivery note carries, so that anyone deriving the market again counts the same orders. What
//! such a posting sells is filled in from here, inside the server, once a text with the very
//! hash is held.

use anyhow::Result;
use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use crate::app::App;
use crate::auth::Actor;
use crate::crypto::{hex_encode, sha256, RecordCipher};
use crate::db::{self, iso};
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::listing;

/// The clause a private quote's delivery note ends with, whole: Chinese, English. It is public,
/// so that both sides and the judge read the same duties without the original. A clause once
/// used stays in this list: postings on chain carry it.
pub const CLAUSES: [&str; 2] = [
    "【隐私条款】
商品说明只公布 SHA-256，原件由买卖双方各自保存。
买家申请退款的，须在申请后 20 天内，用 Eravon 的「上交证据」把商品说明原件交给判官；卖家也可以提交。SHA-256 与条款所载一致的，即为原件。
原件逾期未交到判官的，判官驳回买家的请求，不因此辞任。
双方同意判决书以摘要模式公布：链上只公布判决书原件的 SHA-256。",
    "[Privacy terms]
Only the SHA-256 of the goods description is published; buyer and seller each keep the original.
A buyer who asks for a refund must hand the original goods description to the judge within 20 days of asking, with Submit evidence in Eravon; the seller may also submit it. A text whose SHA-256 is the one in these terms is the original.
If the original has not reached the judge in that time, the judge dismisses the buyer's claim and does not resign over it.
Both sides agree that the judgment is published in digest form: only the SHA-256 of the original judgment goes on chain.",
];

/// Texts one call may hand in: one bundle's drafts.
const TEXTS_MAX: usize = 64;
const TEXT_BYTES_MAX: usize = 48 * 1024;

/// Whether a delivery note is a private quote's: it ends with the clause.
pub fn private_note(delivery: &str) -> bool {
    CLAUSES
        .iter()
        .any(|c| delivery.strip_suffix(c).is_some_and(|rest| rest.is_empty() || rest.ends_with('\n')))
}

/// One goods text held, and the two accounts it is for.
#[derive(Debug)]
pub struct Original {
    pub text: String,
    /// The request it answers.
    pub number: String,
    pub buyer: String,
    pub agent: String,
    pub at: i64,
}

/// Every goods text held, by `0x` + SHA-256. Shared: a text handed in is there for the next
/// derivation.
#[derive(Clone, Default)]
pub struct Originals(Arc<RwLock<HashMap<String, Arc<Original>>>>);

impl std::fmt::Debug for Originals {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Originals({})", self.0.read().map(|m| m.len()).unwrap_or_default())
    }
}

impl Originals {
    pub fn load(c: &Connection, cipher: &RecordCipher) -> Result<Originals> {
        type Row = (String, String, String, String, Vec<u8>, Vec<u8>, i64);
        let rows: Vec<Row> = c
            .prepare("SELECT sha, number, buyer, agent, nonce, body, at FROM originals")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut m = HashMap::new();
        for (sha, number, buyer, agent, nonce, body, at) in rows {
            let text = String::from_utf8(cipher.open(&format!("original:{sha}"), &nonce, &body)?)?;
            m.insert(
                sha,
                Arc::new(Original {
                    text,
                    number,
                    buyer,
                    agent,
                    at,
                }),
            );
        }
        Ok(Originals(Arc::new(RwLock::new(m))))
    }

    pub fn get(&self, sha: &str) -> Option<Arc<Original>> {
        self.0.read().unwrap_or_else(|e| e.into_inner()).get(sha).cloned()
    }

    fn put(&self, sha: String, o: Original) {
        self.0.write().unwrap_or_else(|e| e.into_inner()).insert(sha, Arc::new(o));
    }

    fn of(&self, account: &str) -> Vec<(String, Arc<Original>)> {
        let m = self.0.read().unwrap_or_else(|e| e.into_inner());
        m.iter()
            .filter(|(_, o)| o.buyer == account || o.agent == account)
            .map(|(k, o)| (k.clone(), o.clone()))
            .collect()
    }

    /// Whether the account is a side of the text with this hash.
    pub fn party(&self, sha: &str, account: Option<&str>) -> bool {
        account.is_some_and(|a| self.get(sha).is_some_and(|o| o.buyer == a || o.agent == a))
    }

    #[cfg(test)]
    pub fn with(texts: &[(&str, &str, &str)]) -> Originals {
        let o = Originals::default();
        for (text, buyer, agent) in texts {
            let sha = format!("0x{}", hex_encode(&sha256(text.as_bytes())));
            o.put(
                sha,
                Original {
                    text: text.to_string(),
                    number: String::new(),
                    buyer: buyer.to_string(),
                    agent: agent.to_string(),
                    at: 0,
                },
            );
        }
        o
    }
}

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/me/originals", get(list).post(keep))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeepReq {
    goods: Vec<String>,
}

/// The agent hands in the goods texts of a private quote's bundle, byte for byte as Eravon will
/// hash them. Answered with their hashes, in order.
async fn keep(State(app): State<Arc<App>>, Actor(auth): Actor, JsonBody(req): JsonBody<KeepReq>) -> ApiResult<Json<Value>> {
    if req.goods.is_empty() || req.goods.len() > TEXTS_MAX || req.goods.iter().any(|g| g.len() > TEXT_BYTES_MAX) {
        return Err(ApiError::form(format!("goods is 1 to {TEXTS_MAX} goods texts")));
    }
    let me = auth.address.clone();
    let mut told = Vec::new();
    for g in &req.goods {
        let b = listing::market_block(g).map_err(|_| ApiError::form("a goods text carries no valid market block"))?;
        if g.chars().any(listing::unsafe_char) {
            return Err(ApiError::form("a goods text holds a control or direction-changing character"));
        }
        if b.account.as_deref() != Some(me.as_str()) {
            return Err(ApiError::forbidden("the market block names another account"));
        }
        told.push(b.quote.ok_or_else(|| ApiError::form("only a quote for a request can be private"))?);
    }
    let shas: Vec<String> = req.goods.iter().map(|g| format!("0x{}", hex_encode(&sha256(g.as_bytes())))).collect();
    let (a, now, out) = (app.clone(), db::now(), shas.clone());
    let kept = app
        .store
        .write(move |c| {
            let tx = c.transaction()?;
            let mut kept = Vec::new();
            for ((text, number), sha) in req.goods.into_iter().zip(told).zip(shas) {
                let (buyer, agent) = crate::messages::request_sides(&tx, &number)?
                    .filter(|(_, agent)| *agent == me)
                    .ok_or_else(|| ApiError::forbidden("that request did not go to this account"))?;
                let asked = crate::messages::request_by(&a, &tx, &number)?.unwrap_or(Value::Null);
                if asked["private"]["goods"] != true {
                    return Err(ApiError::form("the buyer did not ask for a private quote"));
                }
                let sealed = a.records.seal(&format!("original:{sha}"), text.as_bytes())?;
                tx.execute(
                    "INSERT OR REPLACE INTO originals (sha, number, buyer, agent, nonce, body, at) VALUES (?,?,?,?,?,?,?)",
                    params![sha, number, buyer, agent, sealed.nonce, sealed.body, now],
                )?;
                kept.push((
                    sha,
                    Original {
                        text,
                        number,
                        buyer,
                        agent,
                        at: now,
                    },
                ));
            }
            tx.commit()?;
            Ok::<_, ApiError>(kept)
        })
        .await?;
    for (sha, o) in kept {
        app.originals.put(sha, o);
    }
    Ok(Json(json!({"sha256": out})))
}

/// The originals of the account's private quotes, as buyer or as agent, newest first: what each
/// sells, for its orders to be shown by, and the text itself.
async fn list(State(app): State<Arc<App>>, Actor(auth): Actor) -> ApiResult<Json<Value>> {
    let mut all = app.originals.of(&auth.address);
    all.sort_by(|a, b| (b.1.at, &b.0).cmp(&(a.1.at, &a.0)));
    let out: Vec<Value> = all
        .iter()
        .map(|(sha, o)| {
            let mut v = shown(&o.text);
            v["sha256"] = json!(sha);
            v["ref"] = json!(o.number);
            v["role"] = json!(if o.buyer == auth.address { "buyer" } else { "seller" });
            v["at"] = json!(iso(o.at));
            v["text"] = json!(o.text);
            v
        })
        .collect();
    Ok(Json(json!({"originals": out})))
}

/// What a goods text sells, in the fields an order or a posting shows.
fn shown(text: &str) -> Value {
    let (title, description, refs) = listing::split_goods(text);
    let b = listing::market_block(text).ok();
    let b = b.as_ref();
    json!({
        "title": title, "description": description, "image": refs.images.first().map(|i| &i.sha256),
        "source": b.map(|b| b.source_json()), "proofs": b.map(|b| b.proofs.clone()).unwrap_or_default(),
        "assurance": b.map(|b| b.assurance()), "ship": b.map(|b| b.ship_json()), "digital": b.is_some_and(|b| b.digital),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_private_quote_is_told_by_its_clause_alone() {
        for c in CLAUSES {
            assert!(private_note(&format!("7 天内交付 · 交付后 3 天内确认\n\n{c}")));
            assert!(private_note(c));
            assert!(!private_note(&format!("{c}\n另有约定")), "words after it could take it back");
            assert!(!private_note(&c.chars().take(c.chars().count() - 1).collect::<String>()));
            assert!(!private_note(&format!("并不适用：{c}")));
        }
        assert!(!private_note("7 天内交付"));
    }
}
