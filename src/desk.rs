//! A buying agent's service figures (spec §5.4): whether it takes requests now, its markup as
//! numbers, its freight table, and what it says each destination forbids. They sit beside the
//! declaration and outside its review: figures change with the season and the forwarder, and
//! a change shows at once.
//!
//! Also how soon an agent answers, counted by the server from the requests it received.

use axum::extract::State;
use axum::routing::put;
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use crate::app::App;
use crate::auth::{account_of, Actor};
use crate::consts;
use crate::db;
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::listing::{money_ok, Rate};

/// Rows of a freight table and of what destinations forbid.
pub const RATES_MAX: usize = 60;
pub const BANS_MAX: usize = 60;
/// Characters of what one destination forbids.
pub const BAN_TEXT_MAX: usize = 1000;
/// Days in transit a table row may name.
const TRANSIT_MAX: u32 = 120;
/// Requests of this many seconds back count towards how soon an agent answers, and at least
/// this many of them have to.
const REPLY_WINDOW: i64 = 30 * 86_400;
const REPLY_LEAST: usize = 3;

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/me/agent/terms", put(save))
}

/// What an agent adds to a listed price: a share of it in basis points, and no less than so
/// many yuan an order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fee {
    pub bps: u32,
    #[serde(default)]
    pub min: Option<String>,
}

/// One row of the freight table: where to, by what, at which rate, how many days on the way.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub to: Vec<String>,
    pub rate: Rate,
    #[serde(default)]
    pub days: Option<[u32; 2]>,
}

/// What the agent says destinations forbid; an empty `to` is every destination.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ban {
    #[serde(default)]
    pub to: Vec<String>,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Terms {
    pub paused: bool,
    pub fee: Option<Fee>,
    pub rates: Vec<Row>,
    pub banned: Vec<Ban>,
}

pub fn load(c: &Connection, account: &str) -> rusqlite::Result<Terms> {
    Ok(
        c.query_row("SELECT body FROM agent_terms WHERE account = ?", [account], |r| r.get::<_, String>(0))
            .optional()?
            .and_then(|b| serde_json::from_str(&b).ok())
            .unwrap_or_default(),
    )
}

/// Countries named once each, in one order.
fn countries(list: &[String]) -> ApiResult<Vec<String>> {
    let set: BTreeSet<&str> = list.iter().map(String::as_str).collect();
    if set.len() != list.len() || set.iter().any(|c| !consts::country_ok(c)) {
        return Err(ApiError::form("destinations are ISO 3166-1 codes abroad, each once"));
    }
    Ok(set.into_iter().map(str::to_string).collect())
}

impl Terms {
    fn checked(mut self) -> ApiResult<Terms> {
        if let Some(f) = &self.fee {
            if f.bps > 10_000 || f.min.as_deref().is_some_and(|m| !money_ok(m)) {
                return Err(ApiError::form("fee is {bps: 0 to 10000, min: yuan with at most two decimals, or null}"));
            }
        }
        if self.rates.len() > RATES_MAX || self.banned.len() > BANS_MAX {
            return Err(ApiError::form(format!("at most {RATES_MAX} freight rows and {BANS_MAX} notes on destinations")));
        }
        let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
        for r in &mut self.rates {
            r.to = countries(&r.to)?;
            if r.to.is_empty() || !r.rate.ok() || r.rate.until.is_some() {
                return Err(ApiError::form(
                    "a freight row names destinations and a rate: {channel, first, firstPrice, step, stepPrice, volume}, grams and USDC",
                ));
            }
            if r.days.is_some_and(|[a, b]| a < 1 || b < a || b > TRANSIT_MAX) {
                return Err(ApiError::form(format!("days is [least, most], 1 to {TRANSIT_MAX}")));
            }
            for c in &r.to {
                if !seen.insert((c.clone(), r.rate.channel.clone())) {
                    return Err(ApiError::form(format!("{c} has two rows for {}", r.rate.channel)));
                }
            }
        }
        let mut noted: BTreeSet<String> = BTreeSet::new();
        for b in &mut self.banned {
            b.to = countries(&b.to)?;
            b.text = crate::messages::clean_text(&b.text);
            if b.text.is_empty() || b.text.chars().count() > BAN_TEXT_MAX {
                return Err(ApiError::form(format!("what a destination forbids is between 1 and {BAN_TEXT_MAX} characters")));
            }
            let keys = if b.to.is_empty() { vec![String::new()] } else { b.to.clone() };
            for k in keys {
                if !noted.insert(k) {
                    return Err(ApiError::form("one note for each destination"));
                }
            }
        }
        Ok(self)
    }
}

/// Every part is optional: what is left out stays as it was.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveReq {
    paused: Option<bool>,
    #[serde(default, deserialize_with = "given")]
    fee: Option<Option<Fee>>,
    rates: Option<Vec<Row>>,
    banned: Option<Vec<Ban>>,
}

/// Write a declaration's markup into the figures, in the declaration's own transaction.
pub fn set_fee(c: &Connection, account: &str, fee: Option<Fee>) -> ApiResult<()> {
    let mut t = load(c, account)?;
    t.fee = fee;
    store(c, account, t)
}

fn store(c: &Connection, account: &str, t: Terms) -> ApiResult<()> {
    c.execute(
        "INSERT OR REPLACE INTO agent_terms (account, body, updated_at) VALUES (?,?,?)",
        params![account, serde_json::to_string(&t.checked()?).unwrap_or_default(), db::now()],
    )?;
    Ok(())
}

/// Tells a `null` given from a field left out.
pub fn given<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<Fee>>, D::Error> {
    Option::<Fee>::deserialize(d).map(Some)
}

async fn save(State(app): State<Arc<App>>, Actor(auth): Actor, JsonBody(req): JsonBody<SaveReq>) -> ApiResult<Json<Value>> {
    let account = auth.address.clone();
    app.store
        .write(move |c| {
            if crate::agents::load(c, &account)?.is_none() {
                return Err(ApiError::form("submit the declaration first"));
            }
            let mut t = load(c, &account)?;
            if let Some(p) = req.paused {
                t.paused = p;
            }
            if let Some(f) = req.fee {
                t.fee = f;
            }
            if let Some(r) = req.rates {
                t.rates = r;
            }
            if let Some(b) = req.banned {
                t.banned = b;
            }
            store(c, &account, t)
        })
        .await?;
    app.market.changed();
    Ok(Json(account_of(&app, &auth).await?.private_json()))
}

/// How soon an agent usually answers a request: the middle one of the last 30 days, as
/// `1h`, `6h`, `1d` or `slow`. An answer is the agent's next message in the conversation, a
/// request turned down included, or a quote on chain, whichever came first; a request left alone for a day counts as slow.
/// None below three requests.
pub fn reply(c: &Connection, account: &str, quoted: &HashMap<&str, i64>, now: i64) -> rusqlite::Result<Option<&'static str>> {
    let mut st = c.prepare_cached(
        "SELECT r.number, r.created_at, (SELECT MIN(m.created_at) FROM messages m
                                          WHERE m.conversation = r.conversation AND m.id > r.message AND m.sender = r.agent)
         FROM requests r WHERE r.agent = ? AND r.created_at > ?
           AND NOT EXISTS (SELECT 1 FROM messages o WHERE o.id = r.message AND o.sender = r.agent)",
    )?;
    let rows: Vec<(String, i64, Option<i64>)> = st
        .query_map(params![account, now - REPLY_WINDOW], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut took: Vec<i64> = rows
        .iter()
        .filter_map(|(number, at, said)| {
            let quote = quoted.get(number.as_str()).copied();
            match said.iter().chain(quote.as_ref()).min() {
                Some(t) => Some((t - at).max(0)),
                None => (now - at >= 86_400).then_some(i64::MAX),
            }
        })
        .collect();
    if took.len() < REPLY_LEAST {
        return Ok(None);
    }
    took.sort_unstable();
    Ok(Some(match took[took.len() / 2] {
        t if t <= 3600 => "1h",
        t if t <= 6 * 3600 => "6h",
        t if t <= 86_400 => "1d",
        _ => "slow",
    }))
}

/// The public part of an agent's entry in `agents.json`.
pub fn public_json(t: &Terms) -> Value {
    json!({"paused": t.paused, "fee": t.fee, "rates": t.rates, "banned": t.banned})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terms(v: Value) -> ApiResult<Terms> {
        serde_json::from_value::<Terms>(v).map_err(|e| ApiError::form(e.to_string()))?.checked()
    }

    #[test]
    fn figures_are_checked() {
        let row =
            |to: Value, ch: &str| json!({"to": to, "rate": {"channel": ch, "first": 500, "firstPrice": "17", "step": 500, "stepPrice": "6.5"}, "days": [5, 9]});
        let t = terms(
            json!({"paused": true, "fee": {"bps": 800, "min": "20"}, "rates": [row(json!(["US", "JP"]), "express"), row(json!(["JP"]), "post")],
                             "banned": [{"text": " 液体与电池 "}, {"to": ["JP"], "text": "肉制品\n植物种子"}]}),
        )
        .unwrap();
        assert_eq!(t.rates[0].to, ["JP", "US"]);
        assert_eq!(t.banned[0].text, "液体与电池");
        for bad in [
            json!({"fee": {"bps": 10_001}}),
            json!({"fee": {"bps": 1, "min": "1.234"}}),
            json!({"rates": [row(json!([]), "express")]}),
            json!({"rates": [row(json!(["CN"]), "express")]}),
            json!({"rates": [row(json!(["JP"]), "air")]}),
            json!({"rates": [row(json!(["JP"]), "post"), row(json!(["JP", "US"]), "post")]}),
            json!({"banned": [{"text": "  "}]}),
            json!({"banned": [{"to": ["JP"], "text": "a"}, {"to": ["JP"], "text": "b"}]}),
            json!({"banned": [{"text": "a"}, {"text": "b"}]}),
        ] {
            assert!(terms(bad.clone()).is_err(), "{bad}");
        }
    }

    #[test]
    fn how_soon_an_agent_answers() {
        let mut c = Connection::open_in_memory().unwrap();
        db::migrate(&mut c).unwrap();
        c.pragma_update(None, "foreign_keys", false).unwrap();
        let now = 1_000_000_000;
        let ask = |n: i64, ago: i64, said: Option<i64>| {
            c.execute(
                "INSERT INTO messages (conversation, sender, created_at, nonce, body) VALUES (?, 'b', ?, x'', x'')",
                params![n, now - ago],
            )
            .unwrap();
            c.execute(
                "INSERT INTO requests (number, conversation, message, buyer, agent, created_at) VALUES ('r' || ?1, ?1, last_insert_rowid(), 'b' || ?1, 'a', ?2)",
                params![n, now - ago],
            )
            .unwrap();
            if let Some(d) = said {
                c.execute(
                    "INSERT INTO messages (conversation, sender, created_at, nonce, body) VALUES (?, 'a', ?, x'', x'')",
                    params![n, now - ago + d],
                )
                .unwrap();
            }
        };
        let none = HashMap::new();
        ask(1, 5000, Some(600));
        ask(2, 5000, None);
        assert_eq!(reply(&c, "a", &none, now).unwrap(), None, "too few to say");
        ask(3, 90_000, Some(7200));
        ask(4, 90_000, Some(1200));
        assert_eq!(reply(&c, "a", &none, now).unwrap(), Some("1h"), "one still open and young is not counted");
        ask(5, 200_000, None);
        ask(6, 200_000, None);
        assert_eq!(reply(&c, "a", &none, now).unwrap(), Some("6h"));
        ask(7, 200_000, None);
        ask(8, 200_000, None);
        assert_eq!(reply(&c, "a", &none, now).unwrap(), Some("slow"), "leaving requests alone counts");
        let quoted = HashMap::from([("r7", now - 200_000 + 60), ("r8", now - 200_000 + 60)]);
        assert_eq!(reply(&c, "a", &quoted, now).unwrap(), Some("1h"), "a quote is an answer");
    }
}
