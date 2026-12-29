//! Buyer reviews (spec §七): `POST /api/reviews`, and `akhuzan-market buyer-review …` for
//! the operator.
//!
//! The author is one of the order's two buyer addresses, which the account signs in with or has
//! proven its own in Eravon (`proofs`). The buyer's key is in the `Opened` log. The refund
//! address is in the parties of the order's first seat, `seatOf`'s [buyerKey, sellerKey,
//! sellerFund, buyerPayout, sellerPayout], frozen when the order opened, so it is read once and
//! kept; an order that ended before a judge was drawn has no seat, and its key alone speaks for
//! the buyer. Anyone can read the same log and make the same `eth_call`, and check an author.

use anyhow::{anyhow, bail, Context, Result};
use axum::extract::{Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::Write;
use std::sync::Arc;

use crate::app::App;
use crate::auth::Actor;
use crate::config::Config;
use crate::consts;
use crate::db::{self, iso};
use crate::derive::Order;
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::messages::clean_text;
use crate::{eth, num};

/// Longest review, in characters.
pub const TEXT_MAX: usize = 500;
/// Reviews one account may write in any 24 hours.
pub const DAILY_REVIEWS: i64 = 10;
/// Most pictures a review carries.
pub const IMAGES_MAX: usize = 6;

pub const USAGE: &str = "akhuzan-market buyer-review list [--json]
akhuzan-market buyer-review remove <chain id> <order address>   take a review out of the catalog (the order stays reviewed)";

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/reviews", post(write)).route("/reviews/right", get(right))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReviewReq {
    chain: u64,
    order: String,
    #[serde(default)]
    text: String,
    /// sha256 of pictures this account uploaded (`POST /api/images`).
    #[serde(default)]
    images: Vec<String>,
}

/// The refund address of an order: cached, else read from its first seat. None when no judge was
/// ever seated, as when the order ended before the draw: it names no address then.
async fn payout_of(app: &Arc<App>, o: &Order) -> ApiResult<Option<String>> {
    let (i, ch) = (o.instance.clone(), o.chain as i64);
    let cached: Option<String> = app
        .store
        .read(move |c| {
            Ok::<_, ApiError>(
                c.query_row("SELECT buyer_payout FROM order_parties WHERE chain = ? AND instance = ?", params![ch, i], |r| {
                    r.get(0)
                })
                .optional()?,
            )
        })
        .await?;
    if cached.is_some() {
        return Ok(cached);
    }
    let net = app
        .market
        .nets
        .get(&o.chain)
        .ok_or_else(|| ApiError::forbidden("this chain is not read by the market"))?;
    let data = format!("{}{}{:064x}", consts::selector("seatOf(bytes32,uint64)"), o.case_id.trim_start_matches("0x"), 0);
    let payout = match net.rpc.eth_call(&o.instance, &data).await {
        Ok(answer) => num::seat_parties(&answer).and_then(|p| p.get(3).cloned()),
        // The contract refuses a seat it does not have.
        Err(e) if format!("{e:#}").contains("revert") => return Ok(None),
        Err(e) => {
            tracing::warn!(chain = o.chain, order = %o.instance, "reading the order's parties: {e:#}");
            None
        }
    };
    let Some(payout) = payout else {
        return Err(ApiError::unavailable("the order's parties could not be read from the chain; try again later"));
    };
    let (i, k, po) = (o.instance.clone(), o.buyer.clone(), payout.clone());
    app.store
        .write(move |c| {
            c.execute(
                "INSERT OR IGNORE INTO order_parties (chain, instance, buyer_key, buyer_payout) VALUES (?,?,?,?)",
                params![ch, i, k, po],
            )?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Some(payout))
}

/// Which of the buyer's two addresses the account speaks for: the one it signs in with, else
/// one it proved its own. That address is the review's author, so the account stays private.
/// The buyer's key is in the log that opened the case, so every opened order has it; the refund
/// address is read only for an account that does not hold the key.
pub(crate) async fn author_of(app: &Arc<App>, account: &str, o: &Order) -> ApiResult<Option<String>> {
    let me = account.to_string();
    let mut held = app.store.read(move |c| Ok::<_, ApiError>(crate::proofs::proven_of(c, &me)?)).await?;
    held.push(account.to_string());
    if account == o.buyer || held.contains(&o.buyer) {
        return Ok(Some(o.buyer.clone()));
    }
    Ok(payout_of(app, o).await?.filter(|p| held.contains(p)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RightReq {
    chain: u64,
    order: String,
}

/// Whether the account can review the order as things stand, and the buyer address to prove
/// when it cannot. The page asks before anything is written.
async fn right(State(app): State<Arc<App>>, Actor(auth): Actor, Query(req): Query<RightReq>) -> ApiResult<Json<Value>> {
    let order = eth::parse_address(&req.order).ok_or_else(|| ApiError::form("order must be 0x and 40 hexadecimal digits"))?;
    let snap = app
        .market
        .snapshot()
        .ok_or_else(|| ApiError::unavailable("the market is still reading the chains; try again shortly"))?;
    let o = snap
        .orders
        .iter()
        .find(|o| o.chain == req.chain && o.instance == order)
        .ok_or_else(|| ApiError::not_found("this is not an order of the market"))?;
    let author = author_of(&app, &auth.address, o).await?;
    Ok(Json(json!({"can": author.is_some(), "buyer": o.buyer})))
}

async fn write(State(app): State<Arc<App>>, Actor(auth): Actor, JsonBody(req): JsonBody<ReviewReq>) -> ApiResult<Json<Value>> {
    if app.cfg.sample {
        return Err(ApiError::forbidden("the sample site takes no reviews"));
    }
    let order = eth::parse_address(&req.order).ok_or_else(|| ApiError::form("order must be 0x and 40 hexadecimal digits"))?;
    let text = clean_text(&req.text);
    let images = req.images.clone();
    let distinct: std::collections::BTreeSet<&str> = images.iter().map(String::as_str).collect();
    let hex64 = |s: &str| s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if images.len() > IMAGES_MAX || distinct.len() != images.len() || images.iter().any(|s| !hex64(s)) {
        return Err(ApiError::form(format!(
            "images are at most {IMAGES_MAX} sha256 of pictures you uploaded, each once"
        )));
    }
    if text.is_empty() && images.is_empty() {
        return Err(ApiError::form("the review is empty"));
    }
    if text.chars().count() > TEXT_MAX {
        return Err(ApiError::form(format!("a review is at most {TEXT_MAX} characters")));
    }
    let snap = app
        .market
        .snapshot()
        .ok_or_else(|| ApiError::unavailable("the market is still reading the chains; try again shortly"))?;
    // A review is kept for good, so it rests on settled blocks only: an order whose newest
    // event is still above them waits the minute it takes.
    if app.market.live().is_some_and(|l| l.settling.contains(&(req.chain, order.clone()))) {
        return Err(ApiError::settling());
    }
    let o = snap
        .orders
        .iter()
        .find(|o| o.chain == req.chain && o.instance == order)
        .ok_or_else(|| ApiError::forbidden("this is not an order of the market"))?;
    // Any order whose case opened and has ended, whatever came of it.
    if o.status != "closed" || !o.events.iter().any(|e| e.k == "opened") {
        return Err(ApiError::forbidden(
            "an order can be reviewed once it has ended: confirmed, refunded, settled or ruled",
        ));
    }
    let me = auth.address.clone();
    let (ch, inst, m, pics) = (req.chain as i64, order.clone(), me.clone(), images.clone());
    let (done, today) = app
        .store
        .read(move |c| {
            // Pictures are the author's own uploads.
            for sha in &pics {
                let mine: bool = c
                    .query_row("SELECT 1 FROM images WHERE sha = ? AND account = ?", params![sha, m], |_| Ok(()))
                    .optional()?
                    .is_some();
                if !mine {
                    return Err(ApiError::form("images names a picture this account has not uploaded"));
                }
            }
            let done: bool = c
                .query_row("SELECT 1 FROM buyer_reviews WHERE chain = ? AND instance = ?", params![ch, inst], |_| Ok(()))
                .optional()?
                .is_some();
            let today: i64 = c.query_row(
                "SELECT COUNT(*) FROM buyer_reviews WHERE author = ? AND at > ?",
                params![m, db::now() - 86_400],
                |r| r.get(0),
            )?;
            Ok::<_, ApiError>((done, today))
        })
        .await?;
    if done {
        return Err(ApiError::forbidden("this order has a review already"));
    }
    if today >= DAILY_REVIEWS {
        return Err(ApiError::rate(format!("at most {DAILY_REVIEWS} reviews a day")));
    }
    let Some(me) = author_of(&app, &me, o).await? else {
        return Err(ApiError::forbidden(
            "only the buyer can review this order: sign in with its refund address, or prove its buyer address your own",
        ));
    };
    let now = db::now();
    let (ch, inst, item, amount, t, m) = (o.chain as i64, o.instance.clone(), o.item.clone(), o.amount.clone(), text.clone(), me.clone());
    let pics = images.join(" ");
    app.store
        .write(move |c| {
            let today: i64 = c.query_row(
                "SELECT COUNT(*) FROM buyer_reviews WHERE author = ? AND at > ?",
                params![m, now - 86_400],
                |r| r.get(0),
            )?;
            if today >= DAILY_REVIEWS {
                return Err(ApiError::rate(format!("at most {DAILY_REVIEWS} reviews a day")));
            }
            let n = c.execute(
                "INSERT OR IGNORE INTO buyer_reviews (chain, instance, item, author, text, amount, at, images) VALUES (?,?,?,?,?,?,?,?)",
                params![ch, inst, item, m, t, amount, now, pics],
            )?;
            if n == 0 {
                return Err(ApiError::forbidden("this order has a review already"));
            }
            Ok(())
        })
        .await?;
    // The catalog carries it and /api/orders marks the order reviewed.
    app.market.changed();
    Ok(Json(json!({
        "order": o.instance, "chain": o.chain, "item": o.item, "author": me, "text": text, "at": iso(now), "amount": o.amount, "images": images,
    })))
}

/// `akhuzan-market buyer-review …`: reads and writes the database beside the running server,
/// whose publisher takes a removal into the catalog on its next pass.
pub fn run(cfg: &Config, args: &[String]) -> Result<()> {
    match args.first().map(String::as_str) {
        Some("list") => list(cfg, &args[1..]),
        Some("remove") => remove(cfg, &args[1..]),
        Some("-h" | "--help" | "help") => {
            println!("{USAGE}");
            Ok(())
        }
        Some(other) => bail!("unknown buyer-review command {other}\n\n{USAGE}"),
        None => bail!("{USAGE}"),
    }
}

fn list(cfg: &Config, args: &[String]) -> Result<()> {
    let as_json = match args {
        [] => false,
        [f] if f == "--json" => true,
        _ => bail!("buyer-review list takes only --json"),
    };
    let c = db::open_one(&cfg.db_path())?;
    let mut st = c.prepare("SELECT chain, instance, item, author, text, amount, at, removed_at FROM buyer_reviews ORDER BY at, chain, instance")?;
    let rows = st
        .query_map([], |r| {
            Ok(json!({
                "chain": r.get::<_, i64>(0)?, "order": r.get::<_, String>(1)?, "item": r.get::<_, String>(2)?,
                "author": r.get::<_, String>(3)?, "text": r.get::<_, String>(4)?, "amount": r.get::<_, String>(5)?,
                "at": iso(r.get::<_, i64>(6)?), "removed": r.get::<_, Option<i64>>(7)?.map(iso),
            }))
        })?
        .collect::<rusqlite::Result<Vec<Value>>>()?;
    let out = std::io::stdout();
    let mut out = out.lock();
    for v in rows {
        if as_json {
            writeln!(out, "{v}")?;
        } else {
            let text: String = v["text"].as_str().unwrap_or("").replace('\n', " ").chars().take(60).collect();
            writeln!(
                out,
                "{} chain {} order {}  {}  by {}{}  {}",
                v["at"].as_str().unwrap_or(""),
                v["chain"],
                v["order"].as_str().unwrap_or(""),
                v["item"].as_str().unwrap_or(""),
                v["author"].as_str().unwrap_or(""),
                if v["removed"].is_null() { "" } else { "  (removed)" },
                text
            )?;
        }
    }
    Ok(())
}

fn remove(cfg: &Config, args: &[String]) -> Result<()> {
    let [chain, order] = args else {
        bail!("buyer-review remove takes a chain id and an order address");
    };
    let chain: u64 = chain.parse().with_context(|| format!("{chain} is not a chain id"))?;
    let order = eth::parse_address(order).ok_or_else(|| anyhow!("{order} is not an address"))?;
    let c = db::open_one(&cfg.db_path())?;
    let n = c.execute(
        "UPDATE buyer_reviews SET removed_at = ? WHERE chain = ? AND instance = ? AND removed_at IS NULL",
        params![db::now(), chain as i64, order],
    )?;
    if n == 0 {
        let exists: bool = c
            .query_row(
                "SELECT 1 FROM buyer_reviews WHERE chain = ? AND instance = ?",
                params![chain as i64, order],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if exists {
            bail!("the review of order {order} on chain {chain} is removed already");
        }
        bail!("no review of order {order} on chain {chain}");
    }
    println!("removed the review of order {order} on chain {chain}; the catalog drops it on the server's next pass");
    Ok(())
}
