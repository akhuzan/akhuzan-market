//! A seller's own goods as the seller works on them (spec §5.8): the terms a shop writes once
//! and its page puts into every item it publishes, and an item's full content to start a new
//! version or a copy from.
//!
//! The terms bind nobody from here: what binds is the delivery text of each posting, which the
//! page copies them into. A change therefore reaches only what is published afterwards.

use axum::extract::{Path, State};
use axum::routing::{get, put};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::app::App;
use crate::auth::{account_of, Actor, Keeper};
use crate::db::{self, iso};
use crate::derive::{Rec, Snapshot};
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::listing::money_ok;
use crate::{consts, num};

/// Days a shop may give for returns, and characters of its own words.
const RETURN_DAYS_MAX: u32 = 90;
pub const WORDS_MAX: usize = 800;

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/me/terms", put(save)).route("/me/items/{id}", get(item))
}

/// What a shop says about returns, and anything else in its own words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terms {
    /// Days the seller takes to give a return address, the buyer to send the goods, and the seller
    /// to check them and refund. Every shop that sells goods names all three; 0: not named yet.
    #[serde(default)]
    pub give: u32,
    #[serde(default)]
    pub send: u32,
    #[serde(default)]
    pub check: u32,
    /// Days from delivery in which a buyer may return goods without a reason; 0 promises none,
    /// and the terms then say nothing of it.
    pub days: u32,
    /// Who pays to send back goods the buyer no longer wants: `buyer` or `seller`.
    pub freight: String,
    /// Who pays to send back goods that are not as described.
    pub fault: String,
    /// Below this many USDC the goods need not be sent back.
    #[serde(default)]
    pub keep: Option<String>,
    /// A buying agent's: the buyer may send goods straight back to the platform's shop.
    #[serde(default)]
    pub platform: bool,
    /// A buying agent's: a return without a reason gives back the whole price, not only what the
    /// platform gave back.
    #[serde(default)]
    pub full: bool,
    #[serde(default)]
    pub words: String,
}

impl Terms {
    pub fn checked(mut self) -> ApiResult<Terms> {
        if [self.give, self.send, self.check].iter().any(|d| !(1..=RETURN_DAYS_MAX).contains(d)) {
            return Err(ApiError::form(format!(
                "give, send and check are each 1 to {RETURN_DAYS_MAX} days: for the return address, for sending the goods back, for checking them and refunding"
            )));
        }
        if self.days > RETURN_DAYS_MAX {
            return Err(ApiError::form(format!("days is 0 to {RETURN_DAYS_MAX}")));
        }
        if [&self.freight, &self.fault].iter().any(|w| !matches!(w.as_str(), "buyer" | "seller")) {
            return Err(ApiError::form("freight and fault are buyer or seller"));
        }
        if self.keep.as_deref().is_some_and(|m| m == "0" || !money_ok(m)) {
            return Err(ApiError::form("keep is an amount in USDC with at most two decimals, or null"));
        }
        self.words = crate::messages::clean_text(&self.words);
        if self.words.chars().count() > WORDS_MAX || self.words.contains("```") {
            return Err(ApiError::form(format!("words are at most {WORDS_MAX} characters, without ```")));
        }
        Ok(self)
    }

    /// Whether the times of a return are named, which goods are not sold without.
    pub fn timed(&self) -> bool {
        self.give > 0 && self.send > 0 && self.check > 0
    }
}

/// The account's terms as its owner sees them, or null.
/// The terms an account's shop has written, if any.
pub fn terms_of(c: &Connection, account: &str) -> rusqlite::Result<Option<Terms>> {
    Ok(
        c.query_row("SELECT body FROM shop_terms WHERE account = ?", [account], |r| r.get::<_, String>(0))
            .optional()?
            .and_then(|b| serde_json::from_str(&b).ok()),
    )
}

/// The returns part of the terms as anyone sees it on the shop's or the agent's page; what a
/// shop that has written nothing says is what its postings say (`pledge`).
pub fn returns_json(c: &Connection, account: &str) -> rusqlite::Result<Value> {
    let t = terms_of(c, account)?.unwrap_or_default();
    Ok(
        json!({"give": t.give, "send": t.send, "check": t.check, "days": t.days, "freight": t.freight, "fault": t.fault, "keep": t.keep, "platform": t.platform, "full": t.full, "words": t.words}),
    )
}

impl Default for Terms {
    fn default() -> Terms {
        Terms {
            give: 0,
            send: 0,
            check: 0,
            days: 0,
            freight: "buyer".into(),
            fault: "seller".into(),
            keep: None,
            platform: false,
            full: false,
            words: String::new(),
        }
    }
}

pub fn terms_json(c: &Connection, account: &str) -> rusqlite::Result<Value> {
    Ok(c.query_row("SELECT body, updated_at FROM shop_terms WHERE account = ?", [account], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
    })
    .optional()?
    .and_then(|(b, at)| {
        let mut v = serde_json::to_value(serde_json::from_str::<Terms>(&b).ok()?).ok()?;
        v["at"] = json!(iso(at));
        Some(v)
    })
    .unwrap_or(Value::Null))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveReq {
    /// The whole of the terms; null takes them away. A body without the field is refused.
    #[serde(deserialize_with = "Option::deserialize")]
    terms: Option<Terms>,
}

/// For the signed-in account, and an AI app it let act: the terms go on chain with everything
/// published after.
async fn save(State(app): State<Arc<App>>, Keeper(auth): Keeper, JsonBody(req): JsonBody<SaveReq>) -> ApiResult<Json<Value>> {
    let terms = req.terms.map(Terms::checked).transpose()?;
    let me = auth.address.clone();
    app.store
        .write(move |c| {
            match &terms {
                Some(t) => c.execute(
                    "INSERT INTO shop_terms (account, body, updated_at) VALUES (?1, ?2, ?3)
                     ON CONFLICT(account) DO UPDATE SET body = excluded.body, updated_at = excluded.updated_at",
                    params![me, serde_json::to_string(t).map_err(anyhow::Error::from)?, db::now()],
                )?,
                None => c.execute("DELETE FROM shop_terms WHERE account = ?", [&me])?,
            };
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(account_of(&app, &auth).await?.private_json()))
}

async fn item(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    let live = app.market.live();
    let settled = app.market.snapshot();
    let snap: &Snapshot = match (&live, &settled) {
        (Some(l), _) => &l.snap,
        (None, Some(s)) => s,
        (None, None) => return Err(ApiError::unavailable("the market is still reading the chains; try again shortly")),
    };
    let none = || ApiError::not_found("no such item of yours");
    let seller = snap.records.iter().find(|r| r.id == id).map(|r| r.l.seller.clone()).ok_or_else(none)?;
    let (me, named) = (auth.address.clone(), snap.named_by(&seller).map(str::to_string));
    if !app
        .store
        .read(move |c| Ok::<_, ApiError>(crate::accounts::speaks_for(c, named.as_deref(), &me, &seller)?))
        .await?
    {
        return Err(none());
    }
    content(snap, &id).map(Json).ok_or_else(none)
}

/// Everything a seller wrote into an item, from its newest posting and, for an item in several
/// combinations or phases, the newest posting of each: on sale or not, passed or not.
pub fn content(snap: &Snapshot, id: &str) -> Option<Value> {
    let key = |r: &Rec| (r.l.time, std::cmp::Reverse(r.l.chain), r.l.block, r.l.log_index);
    let mine: Vec<&Rec> = snap.records.iter().filter(|r| r.id == id).collect();
    let newest = mine.iter().filter(|r| r.l.stage() == 1).max_by_key(|r| key(r))?;
    let b = newest.block.as_ref()?;
    let opened = |same: &dyn Fn(&Rec) -> bool| -> u64 {
        let terms: std::collections::HashSet<(u64, &str)> = mine.iter().filter(|r| same(r)).map(|r| (r.l.chain, r.l.terms_hash.as_str())).collect();
        snap.orders.iter().filter(|o| terms.contains(&(o.chain, o.terms_hash.as_str()))).count() as u64
    };
    let part_of = |r: &Rec| r.block.as_ref().and_then(|b| b.part.clone());
    let shape = part_of(newest);
    // The newest posting of each phase, and of each combination.
    let mut phases: BTreeMap<u64, &Rec> = BTreeMap::new();
    let mut parts: BTreeMap<String, &Rec> = BTreeMap::new();
    for r in &mine {
        match (&shape, part_of(r)) {
            (Some(s), Some(p)) if s.same_item(&p) && s.all.contains(&p.id) => {
                let slot = parts.entry(p.id).or_insert(r);
                if key(r) > key(slot) {
                    *slot = r;
                }
            }
            (None, None) if r.l.stages() == newest.l.stages() => {
                let slot = phases.entry(r.l.stage()).or_insert(r);
                if key(r) > key(slot) {
                    *slot = r;
                }
            }
            _ => {}
        }
    }
    let price = |r: &Rec| num::price(&r.l.amount, consts::DECIMALS);
    let freight = |r: &Rec| r.block.as_ref().and_then(|b| b.freight.as_ref()).map(|f| f.json());
    let limit = |r: &Rec| r.block.as_ref().and_then(|b| b.limit);
    // When each was last posted: a stock the seller set here after that counts instead (spec §5.8).
    let posted = |r: &Rec| iso(r.l.time);
    let l = &newest.l;
    // Counted over the item's life, in whatever form it was sold.
    let total = opened(&|_| true);
    Some(json!({
        "id": id, "seller": l.seller, "item": newest.item, "category": b.category, "sub": b.sub,
        "title": b.item_title(&l.title), "description": l.description,
        "how": if b.physical() { "physical" } else { "digital" }, "shipFrom": b.ship_from, "quote": b.quote,
        "source": b.source_json(), "proofs": b.proofs, "referrer": b.referrer, "ruling": b.ruling,
        "images": l.refs.images.iter().map(|i| json!({"sha256": i.sha256, "name": i.name})).collect::<Vec<_>>(),
        "price": price(newest), "limit": limit(newest), "opened": total, "postedAt": posted(newest),
        "freight": if shape.is_none() { freight(newest) } else { None },
        "elsewhere": b.freight.as_ref().map(|f| if f.ask { "ask" } else { "no" }),
        "duty": b.freight.as_ref().and_then(|f| f.duty.as_deref()),
        "dutyNote": b.freight.as_ref().and_then(|f| f.duty_note.as_deref()),
        "options": shape.as_ref().map(|p| p.options.iter().map(|(n, v)| json!({"name": n, "values": v})).collect::<Vec<_>>()).unwrap_or_default(),
        "parts": parts.values().map(|r| {
            let p = part_of(r).unwrap_or_else(|| unreachable!("only records with a part are kept"));
            json!({
                "id": p.id, "option": p.option(), "picks": p.picks, "tier": p.tier, "price": price(r), "freight": freight(r), "pic": p.pic,
                "limit": limit(r), "postedAt": posted(r), "opened": opened(&|x| part_of(x).is_some_and(|q| q.id == p.id && q.same_item(&p))),
                "optionOpened": opened(&|x| part_of(x).is_some_and(|q| q.same_variant(&p))),
            })
        }).collect::<Vec<_>>(),
        "phases": if l.stages() > 1 {
            phases.values().map(|r| json!({
                "stage": r.l.stage(), "title": r.block.as_ref().map(|b| b.phase_title(&r.l.title)).unwrap_or(&r.l.title), "price": price(r), "deliveryWindow": r.l.delivery_window, "delivery": r.l.delivery,
            })).collect::<Vec<_>>()
        } else { Vec::new() },
        "delivery": l.delivery, "deliveryWindow": l.delivery_window, "confirmWindow": l.confirm_window, "openWindow": l.open_window,
        "tiers": l.tiers.iter().map(|t| json!({"bps": t.buyer_bps, "note": t.note})).collect::<Vec<_>>(),
        "chains": mine.iter().filter(|r| r.on_sale).map(|r| r.l.chain).collect::<std::collections::BTreeSet<_>>(),
        "expiry": iso(l.expiry as i64),
    }))
}
