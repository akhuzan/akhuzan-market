//! Reminders for someone who is not looking at the site (spec §5.6): a new message, a buying
//! request, a quote on chain, a new order, a review decided.
//!
//! Channels, each the account's own choice: Web Push to a browser it subscribed, a Telegram
//! chat it linked to the market's bot, an e-mail address it proved (`mail`), and the Android
//! app (`phone`). A reminder says that something happened and
//! where to look; it never carries what a message says, a price or an address.
//!
//! Whoever notices an event (a handler, the market's pass over the chains, the operator's
//! command line) writes a row into `notes`; one loop in the server sends them. A row's key
//! names the event, so an event is told once however often it is noticed.

use anyhow::{anyhow, Context, Result};
use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

use crate::app::App;
use crate::auth::Auth;
use crate::crypto::{hex_encode, random};
use crate::db;
use crate::derive::Snapshot;
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::webpush::{self, Keys, Vapid};

/// Browsers one account may subscribe; the oldest gives way.
pub const DEVICES_MAX: i64 = 5;
/// Seconds a Telegram link code is good for.
const CODE_LIFE: i64 = 600;
/// A note older than this is not worth sending any more.
const STALE: i64 = 3600;
/// Notes of messages are kept this long. Notes of what the chains show are kept for good:
/// the market reads those events again on every pass, and the key is what tells it once.
const KEEP: i64 = 14 * 86_400;
/// A buyer who named its key hears once when this little of the confirmation window is left.
pub const CONFIRM_DUE: i64 = 86_400;
/// One reminder per conversation in this many seconds.
const MESSAGE_GAP: i64 = 60;

/// The kinds an account can turn off one by one; the rest are about its own orders and
/// messages. A shop it follows has something new; something it saved is cheaper or back in
/// stock; its own item is about to expire.
pub const KINDS: [&str; 4] = ["shop-new", "price-drop", "restock", "expiring"];
/// A shop hears of an item running out this many seconds before, and once more a day before.
pub const EXPIRY_DUE: [i64; 2] = [86_400, 7 * 86_400];

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/me/notify", get(status).put(choose))
        .route("/me/notify/test", post(test))
        .route("/me/push", post(subscribe).delete(unsubscribe))
        .route("/me/telegram", post(link).delete(unlink))
}

/// The server's push key, from the server secret.
pub fn vapid(app: &App) -> Vapid {
    Vapid::from_seed(&crate::crypto::derive(&app.cfg.secret, "akhuzan.market webpush vapid"))
}

fn has_channel(c: &Connection, account: &str) -> rusqlite::Result<bool> {
    c.query_row(
        "SELECT EXISTS (SELECT 1 FROM push_subs WHERE account = ?1) OR EXISTS (SELECT 1 FROM telegram_links WHERE account = ?1)
           OR EXISTS (SELECT 1 FROM app_devices WHERE account = ?1) OR EXISTS (SELECT 1 FROM emails WHERE account = ?1)",
        [account],
        |r| r.get(0),
    )
}

/// Leave a reminder for `account`, once per `key`. An account with no channel gets none.
/// `link` is a page of the site, from its root and without a language (`messages.html#c=3`).
pub fn queue(c: &Connection, key: &str, account: &str, kind: &str, link: &str, now: i64) -> rusqlite::Result<bool> {
    if !has_channel(c, account)? {
        return Ok(false);
    }
    if KINDS.contains(&kind) {
        let off: bool = c.query_row("SELECT EXISTS (SELECT 1 FROM notes_off WHERE account = ? AND kind = ?)", [account, kind], |r| {
            r.get(0)
        })?;
        if off {
            return Ok(false);
        }
    }
    Ok(c.execute(
        "INSERT OR IGNORE INTO notes (key, account, kind, link, at) VALUES (?,?,?,?,?)",
        params![key, account, kind, link, now],
    )? > 0)
}

/// A message arrived for `to`: at most one reminder a conversation a minute.
pub fn message(c: &Connection, conversation: i64, to: &str, to_is_seller: bool, now: i64) -> rusqlite::Result<bool> {
    let page = if to_is_seller { "seller-messages.html" } else { "messages.html" };
    queue(
        c,
        &format!("m:{conversation}:{to}:{}", now / MESSAGE_GAP),
        to,
        "message",
        &format!("{page}#c={conversation}"),
        now,
    )
}

/// When the account got the oldest of the channels it has now; None without any. What
/// happened before that is its history, not news for it.
fn since(c: &Connection, account: &str) -> rusqlite::Result<Option<i64>> {
    c.query_row(
        "SELECT MIN(t) FROM (SELECT created_at AS t FROM push_subs WHERE account = ?1 UNION ALL SELECT created_at FROM telegram_links WHERE account = ?1
           UNION ALL SELECT created_at FROM app_devices WHERE account = ?1 UNION ALL SELECT created_at FROM emails WHERE account = ?1)",
        [account],
        |r| r.get(0),
    )
}

/// What the market's pass over the chains has to tell: quotes that reached the chain, orders
/// that opened, reviews decided. Each once, and only what happened after the account turned
/// reminders on.
pub fn from_snapshot(app: &App, c: &Connection, snap: &Snapshot, now: i64) -> Result<usize> {
    let mut n = of_items(app, c, snap, now)?;
    let confirm_due = app.cfg.rehearsal.as_ref().map(|r| r.confirm_due).unwrap_or(CONFIRM_DUE);
    let mut cache: std::collections::HashMap<String, Option<i64>> = std::collections::HashMap::new();
    let mut news = |account: &str, at: i64| -> rusqlite::Result<bool> {
        if !cache.contains_key(account) {
            cache.insert(account.to_string(), since(c, account)?);
        }
        Ok(cache[account].is_some_and(|t| at > t))
    };
    for v in snap.postings.iter().filter(|v| !v.stopped && v.result != "invalid") {
        let Some(account) = v.account.as_deref() else { continue };
        match &v.quote {
            // A quote: tell the buyer who asked, when it comes from the agent they asked.
            Some(number) => {
                let conv: Option<(i64, String, String)> = c
                    .query_row("SELECT conversation, buyer, agent FROM requests WHERE number = ?", [number], |r| {
                        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                    })
                    .optional()?;
                if let Some((id, buyer, _)) = conv
                    .filter(|(_, _, agent)| agent == account)
                    .filter(|(_, b, _)| news(b, v.time).unwrap_or(false))
                {
                    n += queue(
                        c,
                        &format!("q:{}:{}", v.chain, v.terms_hash),
                        &buyer,
                        "quote",
                        &format!("messages.html#c={id}"),
                        now,
                    )? as usize;
                }
            }
            // A posting for the catalog: tell its shop what the review decided.
            None => {
                let decided = matches!(v.result.as_str(), "pass" | "reject") && v.at.is_some_and(|t| news(account, t).unwrap_or(false));
                if decided && crate::accounts::bound(c, account, &v.seller)? {
                    let key = format!("r:{}:{}:{}:{}:{account}", v.seller, v.chain, v.terms_hash, v.result);
                    n += queue(c, &key, account, if v.result == "pass" { "listed" } else { "rejected" }, "seller.html", now)? as usize;
                }
            }
        }
    }
    // The seller's side of an order: it opened; the buyer asked for a refund; it closed, and how.
    // A ruling or a confirmation closes the order in the same transaction, so the closing says it.
    for o in &snap.orders {
        let Some(opened) = o.events.iter().find(|e| e.k == "opened") else { continue };
        // Only the shop itself is told: whoever else claims the key has no part in its orders.
        let mut accounts: Vec<String> = Vec::new();
        let named = snap.named_by(&o.seller);
        for a in [named, Some(o.seller.as_str())].into_iter().flatten() {
            if !accounts.iter().any(|x| x == a) && crate::accounts::speaks_for(c, named, a, &o.seller)? {
                accounts.push(a.to_string());
            }
        }
        let disputed = o.events.iter().find(|e| e.k == "disputed");
        // A judge who left the seat is told as such, not as a ruling that never came.
        let how = if o.lapse_cause == Some("resigned") { Some("resigned") } else { o.outcome };
        let closed = o.events.iter().find(|e| e.k == "closed").zip(how);
        for a in &accounts {
            if news(a, opened.time)? {
                n += queue(c, &format!("o:{}:{}:{a}", o.chain, o.instance), a, "order", "seller-orders.html", now)? as usize;
            }
            if disputed.is_some_and(|e| news(a, e.time).unwrap_or(false)) {
                n += queue(
                    c,
                    &format!("o:{}:{}:disputed:{a}", o.chain, o.instance),
                    a,
                    "order-disputed",
                    "seller-orders.html",
                    now,
                )? as usize;
            }
            if let Some((_, outcome)) = closed.filter(|(e, _)| news(a, e.time).unwrap_or(false)) {
                let kind = format!("order-{outcome}");
                n += queue(c, &format!("o:{}:{}:closed:{a}", o.chain, o.instance), a, &kind, "seller-orders.html", now)? as usize;
            }
        }
    }
    // The buyer's side, for accounts that named the buyer key (spec §5.6): the case opened, the
    // seller delivered, the confirmation window is about to run out, the order closed. Only
    // what happened after the key was named.
    for o in &snap.orders {
        let named: Vec<(String, i64)> = c
            .prepare("SELECT account, created_at FROM account_buyers WHERE buyer = ?")?
            .query_map([&o.buyer], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        if named.is_empty() {
            continue;
        }
        let at = |k: &str| o.events.iter().find(|e| e.k == k).map(|e| e.time);
        let delivered = at("delivered");
        let closing = at("closed").zip(o.outcome);
        let due = delivered
            .map(|t| t + o.confirm_window as i64)
            .filter(|end| o.status == "delivered" && now < *end && *end - now <= confirm_due);
        for (a, since_named) in &named {
            let mut fresh = |t: i64| -> rusqlite::Result<bool> { Ok(t > *since_named && news(a, t)?) };
            let key = |what: &str| format!("b:{}:{}:{what}:{a}", o.chain, o.instance);
            if let Some(t) = at("opened") {
                if fresh(t)? {
                    n += queue(c, &key("opened"), a, "buy-opened", "orders.html", now)? as usize;
                }
            }
            if let Some(t) = delivered {
                if fresh(t)? {
                    n += queue(c, &key("delivered"), a, "buy-delivered", "orders.html", now)? as usize;
                }
            }
            if due.is_some() {
                // The window running out is news now, to whoever has named the key by now.
                if fresh(now)? {
                    n += queue(c, &key("due"), a, "buy-due", "orders.html", now)? as usize;
                }
            }
            if let Some((t, outcome)) = closing {
                if fresh(t)? {
                    n += queue(c, &key("closed"), a, &format!("buy-{outcome}"), "orders.html", now)? as usize;
                }
            }
        }
    }
    n += of_places(c, now)?;
    let decided: Vec<(String, String, String, i64)> = c
        .prepare("SELECT a.account, r.key, r.status, r.at FROM agents a JOIN agent_reviews r ON r.key = a.key WHERE r.status IN ('pass', 'reject')")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (account, key, status, at) in decided {
        if !news(&account, at)? {
            continue;
        }
        let kind = if status == "pass" { "agent-pass" } else { "agent-reject" };
        n += queue(c, &format!("a:{key}:{status}"), &account, kind, "seller-agent.html", now)? as usize;
    }
    Ok(n)
}

/// Buyers waiting for an agent that sends to their country (spec §5.4), once there is one. The
/// wish goes when its account has been told; one without a channel keeps waiting, and the
/// agents page shows it the agents all the same.
fn of_places(c: &Connection, now: i64) -> Result<usize> {
    let wants: Vec<(String, String, i64)> = c
        .prepare("SELECT account, country, at FROM place_wants")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if wants.is_empty() {
        return Ok(0);
    }
    let served = crate::agents::places(c)?;
    let mut n = 0;
    for (account, country, at) in wants.into_iter().filter(|w| served.contains(&w.1)) {
        if queue(
            c,
            &format!("pl:{account}:{country}:{at}"),
            &account,
            "place",
            &format!("agents.html?to={country}"),
            now,
        )? {
            c.execute("DELETE FROM place_wants WHERE account = ? AND country = ?", params![account, country])?;
            n += 1;
        }
    }
    Ok(n)
}

/// What the catalog has to tell: to buyers, a followed shop's new item and a saved one that got
/// cheaper or came back in stock, each kind at most once a day from one shop; to shops, their
/// items about to expire.
fn of_items(app: &App, c: &Connection, snap: &Snapshot, now: i64) -> Result<usize> {
    let mut n = 0;
    let stock = crate::stock::stock_json(c)?;
    let known: std::collections::HashMap<String, (String, bool)> = c
        .prepare("SELECT item, price, out FROM item_watch")?
        .query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?
        .collect::<rusqlite::Result<_>>()?;
    // (kind, item, seller)
    let mut events: Vec<(&str, String, String)> = Vec::new();
    for it in snap.catalog["items"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        let (Some(id), Some(seller), Some(price)) = (it["id"].as_str(), it["seller"].as_str(), it["price"].as_str()) else {
            continue;
        };
        let out = crate::stock::sold_out(it, &stock);
        match known.get(id) {
            None => events.push(("shop-new", id.into(), seller.into())),
            Some((was, was_out)) => {
                if price.parse::<f64>().unwrap_or(0.0) < was.parse::<f64>().unwrap_or(0.0) {
                    events.push(("price-drop", id.into(), seller.into()));
                }
                if *was_out && !out {
                    events.push(("restock", id.into(), seller.into()));
                }
                if was == price && *was_out == out {
                    continue;
                }
            }
        }
        c.execute(
            "INSERT INTO item_watch (item, price, out) VALUES (?1, ?2, ?3) ON CONFLICT(item) DO UPDATE SET price = excluded.price, out = excluded.out",
            params![id, price, out],
        )?;
    }
    // The first look at a catalog has nothing to compare with: none of it is news.
    if known.is_empty() {
        events.clear();
    }
    if !events.is_empty() {
        let accounts: Vec<String> = c
            .prepare(
                "SELECT account FROM push_subs UNION SELECT account FROM telegram_links UNION SELECT account FROM app_devices UNION SELECT account FROM emails",
            )?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for a in accounts {
            let Ok((fav, follow)) = crate::records::wanted(app, c, &a) else { continue };
            for (kind, id, seller) in &events {
                let wants = match *kind {
                    "shop-new" => follow.contains(seller),
                    _ => fav.contains(id),
                };
                if wants && !crate::accounts::bound(c, &a, seller)? {
                    let key = format!("w:{kind}:{a}:{seller}:{}", now / 86_400);
                    n += queue(c, &key, &a, kind, &format!("item.html?id={id}"), now)? as usize;
                }
            }
        }
    }
    // Postings on sale that stop taking orders soon; an item is told once at each mark, by the
    // first of its postings to run out.
    let mut ends: std::collections::BTreeMap<(&str, &str), i64> = std::collections::BTreeMap::new();
    for v in snap
        .postings
        .iter()
        .filter(|v| v.on_sale && !v.stopped && v.quote.is_none() && v.result == "pass")
    {
        if let (Some(a), Some(id)) = (v.account.as_deref(), v.item.as_deref()) {
            let e = ends.entry((a, id)).or_insert(v.expiry);
            *e = (*e).min(v.expiry);
        }
    }
    for ((a, id), end) in ends {
        let left = end - now;
        let marks = app.cfg.rehearsal.as_ref().map(|r| r.expiry_due).unwrap_or(EXPIRY_DUE);
        let Some(mark) = marks.iter().find(|d| (1..=**d).contains(&left)) else {
            continue;
        };
        let seller = snap.records.iter().find(|r| r.id == id).map(|r| r.l.seller.as_str()).unwrap_or_default();
        if crate::accounts::bound(c, a, seller)? {
            n += queue(c, &format!("x:{id}:{end}:{mark}"), a, "expiring", "seller.html", now)? as usize;
        }
    }
    Ok(n)
}

/// The words of a reminder: (title, body).
pub fn words(kind: &str, lang: &str) -> (&'static str, &'static str) {
    let en = lang != "zh";
    let title = match lang {
        "zh" => "圣山市场",
        "ar" => "سوق أخوزان",
        _ => "Akhuzan Market",
    };
    if let Some(body) = crate::words::reminder(kind, lang) {
        return (title, body);
    }
    let body = match (kind, en) {
        ("place", false) => "有代购可以寄往你所在的地方了",
        ("place", true) => "An agent now sends to your country",
        ("message", false) => "有新消息",
        ("message", true) => "You have a new message",
        ("mail-in", false) => "客服邮箱有新邮件",
        ("mail-in", true) => "New mail to support",
        ("request", false) => "收到代购请求",
        ("request", true) => "You have a new buying request",
        ("quote", false) => "代购已报价",
        ("quote", true) => "An agent has quoted your request",
        ("declined", false) => "代购未接这次请求",
        ("declined", true) => "The agent turned your request down",
        ("parcel", false) => "买家申请合箱寄出",
        ("parcel", true) => "A buyer asks you to pack and send",
        ("step-ordered", false) => "代购已下单",
        ("step-ordered", true) => "The agent has placed the order",
        ("step-shipped", false) => "商品已发货",
        ("step-shipped", true) => "Your goods are on the way",
        ("step-stored", false) => "商品已到代购仓库",
        ("step-stored", true) => "Your goods reached the agent's warehouse",
        ("step-checked", false) => "代购已验货",
        ("step-checked", true) => "The agent has checked your goods",
        ("step-sent", false) => "包裹已寄出",
        ("step-sent", true) => "Your parcel has been sent",
        ("step-customs", false) => "包裹清关中",
        ("step-customs", true) => "Your parcel is at customs",
        ("step-received", false) => "包裹已签收",
        ("step-received", true) => "Your parcel has been delivered",
        ("step-lost", false) => "包裹丢失 · 请查看订单",
        ("step-lost", true) => "Your parcel is reported lost · see the order",
        ("order-paid", false) => "买家已付款 · 请开案",
        ("order-paid", true) => "A buyer has paid · open the case",
        ("order", false) => "有新订单",
        ("order", true) => "You have a new order",
        ("order-disputed", false) => "买家申请退款",
        ("order-disputed", true) => "The buyer has asked for a refund",
        ("order-released", false) => "买家已确认收货 · 货款已到账",
        ("order-released", true) => "The buyer confirmed receipt · the money is paid out",
        ("order-settled", false) => "和解已成交 · 订单结案",
        ("order-settled", true) => "The settlement went through · the order is closed",
        ("order-ruled", false) => "判官已裁决 · 订单结案",
        ("order-ruled", true) => "The judge has ruled · the order is closed",
        ("order-refunded", false) => "订单已退款结案",
        ("order-refunded", true) => "The order was refunded and closed",
        ("order-resigned", false) => "判官已辞任 · 订单结案",
        ("order-resigned", true) => "The judge resigned · the order is closed",
        ("buy-opened", false) => "订单已开案 · 等待卖家交付",
        ("buy-opened", true) => "Your order's case is open · waiting for delivery",
        ("buy-delivered", false) => "卖家已交付 · 请核对后确认收货或申请退款",
        ("buy-delivered", true) => "The seller has delivered · check it, then confirm receipt or ask for a refund",
        ("buy-due", false) => "确认期限剩余不足 1 天",
        ("buy-due", true) => "Less than a day is left to confirm receipt",
        ("buy-released", false) => "订单结案 · 货款已付给卖家",
        ("buy-released", true) => "The order is closed · the money went to the seller",
        ("buy-settled", false) => "和解已成交 · 订单结案",
        ("buy-settled", true) => "The settlement went through · the order is closed",
        ("buy-ruled", false) => "判官已裁决 · 订单结案",
        ("buy-ruled", true) => "The judge has ruled · the order is closed",
        ("buy-refunded", false) => "订单已退款结案",
        ("buy-refunded", true) => "The order was refunded and closed",
        ("buy-resigned", false) => "判官已辞任 · 订单结案",
        ("buy-resigned", true) => "The judge resigned · the order is closed",
        ("buy-lapsed", false) => "判官逾期未裁决 · 订单结案",
        ("buy-lapsed", true) => "The judge did not rule in time · the order is closed",
        ("order-lapsed", false) => "判官逾期未裁决 · 订单结案",
        ("order-lapsed", true) => "The judge did not rule in time · the order is closed",
        ("shop-new", false) => "关注的店铺上新",
        ("shop-new", true) => "A shop you follow has a new item",
        ("price-drop", false) => "收藏的商品降价了",
        ("price-drop", true) => "An item you saved costs less now",
        ("restock", false) => "收藏的商品已补货",
        ("restock", true) => "An item you saved is back in stock",
        ("expiring", false) => "有商品即将到期，请续期",
        ("expiring", true) => "An item of yours is about to expire: renew it",
        ("listed", false) => "商品已通过审核",
        ("listed", true) => "Your item passed review",
        ("rejected", false) => "商品未通过审核",
        ("rejected", true) => "Your item did not pass review",
        ("agent-pass", false) => "代购声明已通过审核",
        ("agent-pass", true) => "Your agent declaration passed review",
        ("agent-reject", false) => "代购声明未通过审核",
        ("agent-reject", true) => "Your agent declaration did not pass review",
        (_, false) => "通知已开启",
        (_, true) => "Notifications are on",
    };
    (title, body)
}

// ---------------------------------------------------------------- the account's settings

async fn status(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    let (account, a) = (auth.address.clone(), app.clone());
    let (devices, phones, linked, email, off) = app
        .store
        .read(move |c| {
            let devices: i64 = c.query_row("SELECT COUNT(*) FROM push_subs WHERE account = ?", [&account], |r| r.get(0))?;
            let phones = crate::phone::count(c, &account)?;
            let linked: bool = c
                .query_row("SELECT 1 FROM telegram_links WHERE account = ?", [&account], |_| Ok(()))
                .optional()?
                .is_some();
            let email = crate::mail::shown(&a, c, &account)?;
            let off: Vec<String> = c
                .prepare("SELECT kind FROM notes_off WHERE account = ? ORDER BY kind")?
                .query_map([&account], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            Ok::<_, ApiError>((devices, phones, linked, email, off))
        })
        .await?;
    Ok(Json(json!({
        "kinds": KINDS, "off": off,
        "push": {"key": vapid(&app).public, "devices": devices},
        "app": {"devices": phones},
        "telegram": app.cfg.notify.telegram.as_ref().map(|t| json!({"bot": t.bot, "linked": linked})),
        "email": app.cfg.mail.as_ref().map(|_| json!({"address": email})),
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChooseReq {
    /// The kinds the account does not want, all of them.
    off: Vec<String>,
}

async fn choose(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<ChooseReq>) -> ApiResult<Json<Value>> {
    if req.off.iter().any(|k| !KINDS.contains(&k.as_str())) {
        return Err(ApiError::form(format!("off lists kinds of {}", KINDS.join(", "))));
    }
    let account = auth.address.clone();
    app.store
        .write(move |c| {
            let tx = c.transaction()?;
            tx.execute("DELETE FROM notes_off WHERE account = ?", [&account])?;
            for k in &req.off {
                tx.execute("INSERT OR IGNORE INTO notes_off (account, kind) VALUES (?,?)", params![account, k])?;
            }
            tx.commit()?;
            Ok::<_, ApiError>(())
        })
        .await?;
    status(State(app), auth).await
}

pub const LANG_FORM: &str = "lang is zh, en, es, ar, fr or id";

fn lang_of(s: &str) -> ApiResult<&'static str> {
    crate::consts::lang_of(s).ok_or_else(|| ApiError::form(LANG_FORM))
}

/// The language a row was kept in.
fn kept_lang(s: &str) -> &'static str {
    crate::consts::lang_of(s).unwrap_or("en")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SubscribeReq {
    endpoint: String,
    p256dh: String,
    auth: String,
    #[serde(default)]
    lang: String,
}

async fn subscribe(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<SubscribeReq>) -> ApiResult<Json<Value>> {
    let lang = lang_of(&req.lang)?;
    if webpush::endpoint_origin(&req.endpoint, &app.cfg.notify.push_hosts).is_none() {
        return Err(ApiError::form("endpoint is not an address at a browser push service"));
    }
    let keys = Keys::parse(&req.p256dh, &req.auth).ok_or_else(|| ApiError::form("p256dh and auth are the subscription's two keys, base64url"))?;
    let (account, now) = (auth.address.clone(), db::now());
    let devices = app
        .store
        .write(move |c| {
            let tx = c.transaction()?;
            // An endpoint belongs to whoever subscribed it last.
            tx.execute(
                "INSERT INTO push_subs (endpoint, account, p256dh, auth, lang, created_at) VALUES (?,?,?,?,?,?)
                 ON CONFLICT(endpoint) DO UPDATE SET account = excluded.account, p256dh = excluded.p256dh, auth = excluded.auth,
                   lang = excluded.lang, created_at = excluded.created_at",
                params![req.endpoint, account, keys.p256dh, keys.auth, lang, now],
            )?;
            tx.execute(
                "DELETE FROM push_subs WHERE account = ?1 AND endpoint NOT IN
                   (SELECT endpoint FROM push_subs WHERE account = ?1 ORDER BY created_at DESC, endpoint LIMIT ?2)",
                params![account, DEVICES_MAX],
            )?;
            let n: i64 = tx.query_row("SELECT COUNT(*) FROM push_subs WHERE account = ?", [&account], |r| r.get(0))?;
            tx.commit()?;
            Ok::<_, ApiError>(n)
        })
        .await?;
    Ok(Json(json!({"devices": devices})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UnsubscribeReq {
    endpoint: String,
}

async fn unsubscribe(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<UnsubscribeReq>) -> ApiResult<Json<Value>> {
    let account = auth.address.clone();
    let devices = app
        .store
        .write(move |c| {
            c.execute("DELETE FROM push_subs WHERE endpoint = ? AND account = ?", params![req.endpoint, account])?;
            let n: i64 = c.query_row("SELECT COUNT(*) FROM push_subs WHERE account = ?", [&account], |r| r.get(0))?;
            Ok::<_, ApiError>(n)
        })
        .await?;
    Ok(Json(json!({"devices": devices})))
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct LinkReq {
    #[serde(default)]
    lang: String,
}

/// A one-time address at the bot: opening it and pressing Start links the chat.
async fn link(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<LinkReq>) -> ApiResult<Json<Value>> {
    let Some(t) = app.cfg.notify.telegram.as_ref() else {
        return Err(ApiError::not_found("this site has no Telegram bot"));
    };
    let lang = lang_of(&req.lang)?;
    let code = hex_encode(&random::<16>()?);
    let (account, now, k) = (auth.address.clone(), db::now(), code.clone());
    app.store
        .write(move |c| {
            c.execute("DELETE FROM telegram_codes WHERE account = ? OR expires_at <= ?", params![account, now])?;
            c.execute(
                "INSERT INTO telegram_codes (code, account, lang, expires_at) VALUES (?,?,?,?)",
                params![k, account, lang, now + CODE_LIFE],
            )?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(
        json!({"link": format!("https://t.me/{}?start={code}", t.bot), "expiresAt": db::iso(now + CODE_LIFE)}),
    ))
}

async fn unlink(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    let account = auth.address.clone();
    app.store
        .write(move |c| {
            c.execute("DELETE FROM telegram_links WHERE account = ?", [&account])?;
            c.execute("DELETE FROM telegram_codes WHERE account = ?", [&account])?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(json!({"linked": false})))
}

/// A reminder to oneself, to see that a channel works. One in thirty seconds.
async fn test(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    let (account, now) = (auth.address.clone(), db::now());
    let queued = app
        .store
        .write(move |c| Ok::<_, ApiError>(queue(c, &format!("t:{account}:{}", now / 30), &account, "test", "me.html#notify", now)?))
        .await?;
    Ok(Json(json!({"queued": queued})))
}

/// Everything an account left here goes with the account.
pub fn forget(c: &Connection, account: &str) -> rusqlite::Result<()> {
    for t in ["push_subs", "telegram_links", "telegram_codes", "notes", "notes_off", "place_wants"] {
        c.execute(&format!("DELETE FROM {t} WHERE account = ?"), [account])?;
    }
    crate::mail::forget(c, account)?;
    crate::phone::forget(c, account)
}

// ---------------------------------------------------------------- sending

struct Due {
    kind: String,
    link: String,
    push: Vec<(String, Keys, &'static str)>,
    telegram: Option<(i64, &'static str)>,
    email: Option<crate::mail::Letterbox>,
    account: String,
}

/// Take the notes not yet sent, marking them sent: a note is tried once.
fn take(app: Option<&App>, c: &mut Connection, now: i64) -> Result<Vec<Due>> {
    let tx = c.transaction()?;
    let rows: Vec<(String, String, String, String, i64)> = tx
        .prepare("SELECT key, account, kind, link, at FROM notes WHERE sent_at IS NULL ORDER BY at, key LIMIT 50")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::new();
    for (key, account, kind, link, at) in rows {
        tx.execute("UPDATE notes SET sent_at = ? WHERE key = ?", params![now, key])?;
        if at <= now - STALE {
            continue;
        }
        crate::phone::leave_note(&tx, &account, &kind, &link, now)?;
        let push: Vec<(String, Keys, &'static str)> = tx
            .prepare("SELECT endpoint, p256dh, auth, lang FROM push_subs WHERE account = ?")?
            .query_map([&account], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    Keys {
                        p256dh: r.get(1)?,
                        auth: r.get(2)?,
                    },
                    kept_lang(&r.get::<_, String>(3)?),
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let telegram: Option<(i64, &'static str)> = tx
            .query_row("SELECT chat, lang FROM telegram_links WHERE account = ?", [&account], |r| {
                Ok((r.get(0)?, kept_lang(&r.get::<_, String>(1)?)))
            })
            .optional()?;
        let email = match app {
            Some(a) => crate::mail::due(a, &tx, &account, &kind, &link, now)?,
            None => None,
        };
        out.push(Due {
            kind,
            link,
            push,
            telegram,
            email,
            account,
        });
    }
    tx.execute("DELETE FROM notes WHERE at <= ? AND (key LIKE 'm:%' OR key LIKE 't:%')", [now - KEEP])?;
    crate::phone::sweep(&tx, now)?;
    crate::mail::sweep(&tx, now)?;
    crate::inbox::sweep(&tx, now)?;
    crate::asked::sweep(&tx, now)?;
    tx.commit()?;
    Ok(out)
}

fn client(timeout: u64) -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout))
        .connect_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(concat!("akhuzan-market/", env!("CARGO_PKG_VERSION")))
        .build()?)
}

/// Send one push message. Ok(false): the push service says the subscription is gone.
async fn push_one(app: &App, http: &reqwest::Client, vapid: &Vapid, endpoint: &str, keys: &Keys, payload: &Value) -> Result<bool> {
    let origin = webpush::endpoint_origin(endpoint, &app.cfg.notify.push_hosts).ok_or_else(|| anyhow!("not a push service"))?;
    let body = webpush::encrypt(keys, payload.to_string().as_bytes())?;
    let res = http
        .post(endpoint)
        .header("authorization", vapid.authorization(&origin, &app.cfg.notify.contact, db::now()))
        .header("content-encoding", "aes128gcm")
        .header("content-type", "application/octet-stream")
        .header("ttl", "86400")
        .header("urgency", "normal")
        .body(body)
        .send()
        .await
        .map_err(|e| anyhow!("{}", e.without_url()))?;
    match res.status().as_u16() {
        200..=299 => Ok(true),
        404 | 410 => Ok(false),
        s => Err(anyhow!("the push service answered HTTP {s}")),
    }
}

async fn flush(app: &Arc<App>, http: &reqwest::Client, vapid: &Vapid) -> Result<()> {
    let now = db::now();
    let a = app.clone();
    let due = app.store.write(move |c| take(Some(&a), c, now)).await?;
    let letters: Vec<_> = due
        .iter()
        .filter_map(|d| Some(crate::mail::reminder(app, d.email.as_ref()?, &d.kind, &d.link)))
        .collect();
    // Beside the other channels: a slow mail service holds up nothing but the mail.
    if !letters.is_empty() {
        let app = app.clone();
        tokio::spawn(async move {
            let Some(m) = app.cfg.mail.as_ref() else { return };
            let failed: Vec<String> = crate::mail::deliver(m, &letters)
                .await
                .into_iter()
                .filter_map(|r| r.err().map(|e| e.to_string()))
                .collect();
            for e in &failed {
                tracing::warn!("mail: {e}");
            }
            app.market.said(0, "mail", failed.into_iter().next());
        });
    }
    for d in due {
        for (endpoint, keys, lang) in &d.push {
            let (title, body) = words(&d.kind, lang);
            let payload = json!({"title": title, "body": body, "url": crate::consts::page_in(lang, &d.link), "tag": d.kind});
            match push_one(app, http, vapid, endpoint, keys, &payload).await {
                Ok(true) => {}
                Ok(false) => {
                    let e = endpoint.clone();
                    app.store
                        .write(move |c| Ok::<_, anyhow::Error>(c.execute("DELETE FROM push_subs WHERE endpoint = ?", [e])?))
                        .await?;
                }
                Err(e) => tracing::warn!("push: {e:#}"),
            }
        }
        if let (Some((chat, lang)), Some(t)) = (d.telegram, app.cfg.notify.telegram.as_ref()) {
            let (_, body) = words(&d.kind, lang);
            let text = format!("{body}\n{}{}", app.cfg.site_origin, crate::consts::page_in(lang, &d.link));
            match telegram_call(
                http,
                t,
                "sendMessage",
                &json!({"chat_id": chat, "text": text, "disable_web_page_preview": true}),
            )
            .await
            {
                Ok(_) => {}
                // The user blocked the bot or deleted the chat: the link is no more.
                Err(TelegramError::Refused(403)) => {
                    let a = d.account.clone();
                    app.store
                        .write(move |c| Ok::<_, anyhow::Error>(c.execute("DELETE FROM telegram_links WHERE account = ?", [a])?))
                        .await?;
                }
                Err(e) => tracing::warn!("telegram: {e}"),
            }
        }
    }
    Ok(())
}

/// The sending loop.
pub async fn run(app: Arc<App>) {
    let (Ok(http), vapid) = (client(15), vapid(&app)) else {
        tracing::error!("reminders: no HTTP client");
        return;
    };
    let mut tick = tokio::time::interval(Duration::from_secs(2));
    loop {
        tick.tick().await;
        let done = flush(&app, &http, &vapid).await;
        app.market.said(0, "reminders", done.as_ref().err().map(|e| format!("{e:#}")));
        if let Err(e) = done {
            tracing::warn!("reminders: {e:#}");
        }
    }
}

// ---------------------------------------------------------------- the Telegram bot

#[derive(Debug)]
enum TelegramError {
    /// Telegram answered with this HTTP status.
    Refused(u16),
    Other(String),
}

impl std::fmt::Display for TelegramError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TelegramError::Refused(s) => write!(f, "HTTP {s}"),
            TelegramError::Other(m) => f.write_str(m),
        }
    }
}

/// One call of the Bot API. The token is part of the address, so no error carries the address.
async fn telegram_call(http: &reqwest::Client, t: &crate::config::Telegram, method: &str, body: &Value) -> Result<Value, TelegramError> {
    let res = http
        .post(format!("{}/bot{}/{method}", t.api, t.token))
        .json(body)
        .send()
        .await
        .map_err(|e| TelegramError::Other(e.without_url().to_string()))?;
    let status = res.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(TelegramError::Refused(status));
    }
    let v: Value = res.json().await.map_err(|e| TelegramError::Other(e.without_url().to_string()))?;
    if v["ok"] != true {
        return Err(TelegramError::Other("the Bot API answered ok: false".into()));
    }
    Ok(v["result"].clone())
}

/// What the bot answers.
fn reply(kind: &str, lang: &str) -> &'static str {
    if let Some(t) = crate::words::bot(kind, lang) {
        return t;
    }
    match (kind, lang != "zh") {
        ("linked", false) => "已绑定。圣山市场的通知会发到这里。发送 /language 更改语言，发送 /stop 解除绑定。",
        ("linked", true) => "Linked. Akhuzan Market notifications will arrive here. Send /language to change the language, /stop to unlink.",
        ("stopped", false) => "已解除绑定。",
        ("stopped", true) => "Unlinked.",
        ("pick", false) => "选择语言：",
        ("pick", true) => "Choose a language:",
        ("picked", false) => "语言：中文",
        ("picked", true) => "Language: English",
        ("menu-lang", false) => "更改语言",
        ("menu-lang", true) => "Change the language",
        ("menu-stop", false) => "解除绑定",
        ("menu-stop", true) => "Unlink",
        (_, false) => "请从圣山市场「我的 › 通知」里的绑定链接打开本机器人。",
        (_, true) => "Please open this bot from the link under Me › Notifications on Akhuzan Market.",
    }
}

/// The language keys under the bot's messages, each in its own language, two to a row.
const LANG_KEYS: [(&str, &str); 6] = [
    ("zh", "中文"),
    ("en", "English"),
    ("es", "Español"),
    ("ar", "العربية"),
    ("fr", "Français"),
    ("id", "Bahasa Indonesia"),
];

fn lang_keys() -> Value {
    let rows: Vec<Value> = LANG_KEYS
        .chunks(2)
        .map(|r| r.iter().map(|(l, name)| json!({"text": name, "callback_data": format!("lang:{l}")})).collect())
        .collect();
    json!({"inline_keyboard": rows})
}

/// The bot's answer to one update.
#[derive(Debug, PartialEq)]
struct Said {
    chat: i64,
    text: String,
    /// With the language keys under it.
    keys: bool,
    /// A language key was pressed: the press to acknowledge, the message it was under, the notice.
    press: Option<(String, i64, &'static str)>,
}

/// Where a chat stands (`linked` or `how`), and the way to another language.
fn standing(kind: &str, lang: &str) -> String {
    format!("{}\n\n{}", reply(kind, lang), reply("pick", lang))
}

/// Act on one update: `/start <code>` links the chat to the account the code was made for,
/// `/stop` unlinks it, a language key sets the language of a linked chat. Whatever else is
/// written is answered with where the chat stands, and the language keys.
fn act(c: &mut Connection, update: &Value, now: i64) -> Result<Option<Said>> {
    let press = &update["callback_query"];
    let m = if press.is_object() { &press["message"] } else { &update["message"] };
    let Some(chat) = m["chat"]["id"].as_i64() else { return Ok(None) };
    // Only a private chat with one person can be linked.
    if m["chat"]["type"] != "private" {
        return Ok(None);
    }
    let linked: Option<String> = c.query_row("SELECT lang FROM telegram_links WHERE chat = ?", [chat], |r| r.get(0)).optional()?;
    let stand = if linked.is_some() { "linked" } else { "how" };
    if let (Some(id), Some(data), Some(under)) = (press["id"].as_str(), press["data"].as_str(), m["message_id"].as_i64()) {
        let Some(lang) = data.strip_prefix("lang:").and_then(|l| LANG_KEYS.iter().find(|k| k.0 == l)).map(|k| k.0) else {
            return Ok(None);
        };
        c.execute("UPDATE telegram_links SET lang = ? WHERE chat = ?", params![lang, chat])?;
        return Ok(Some(Said {
            chat,
            text: standing(stand, lang),
            keys: true,
            press: Some((id.to_string(), under, reply("picked", lang))),
        }));
    }
    let Some(text) = m["text"].as_str() else { return Ok(None) };
    // The language chosen for a linked chat; else Telegram's own of the sender (`es-419`,
    // `zh-hans`), when the site has it; else English.
    let said = m["from"]["language_code"].as_str().unwrap_or("zh");
    let lang = match &linked {
        Some(l) => kept_lang(l),
        None => crate::consts::lang_of(said.split(['-', '_']).next().unwrap_or("en")).unwrap_or("en"),
    };
    let say = |text: String, keys: bool| Ok(Some(Said { chat, text, keys, press: None }));
    let mut words = text.split_whitespace();
    match words.next() {
        Some("/start") => {
            let code = words.next().unwrap_or_default();
            let tx = c.transaction()?;
            let found: Option<(String, String)> = tx
                .query_row(
                    "SELECT account, lang FROM telegram_codes WHERE code = ? AND expires_at > ?",
                    params![code, now],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let Some((account, page_lang)) = found else {
                return say(standing(stand, lang), true);
            };
            tx.execute("DELETE FROM telegram_codes WHERE code = ?", [code])?;
            // One chat for an account, one account for a chat.
            tx.execute("DELETE FROM telegram_links WHERE chat = ? OR account = ?", params![chat, account])?;
            tx.execute(
                "INSERT INTO telegram_links (account, chat, lang, created_at) VALUES (?,?,?,?)",
                params![account, chat, page_lang, now],
            )?;
            tx.commit()?;
            say(standing("linked", kept_lang(&page_lang)), true)
        }
        Some("/stop") => {
            c.execute("DELETE FROM telegram_links WHERE chat = ?", [chat])?;
            say(reply("stopped", lang).to_string(), false)
        }
        _ => say(standing(stand, lang), true),
    }
}

/// The bot's menu of commands, for each language Telegram may be set to; English for the rest.
async fn menu(http: &reqwest::Client, t: &crate::config::Telegram) {
    for l in std::iter::once("").chain(crate::consts::LANGS) {
        let say = if l.is_empty() { "en" } else { l };
        let mut body = json!({
            "scope": {"type": "all_private_chats"},
            "commands": [
                {"command": "language", "description": reply("menu-lang", say)},
                {"command": "stop", "description": reply("menu-stop", say)},
            ],
        });
        if !l.is_empty() {
            body["language_code"] = json!(l);
        }
        if let Err(e) = telegram_call(http, t, "setMyCommands", &body).await {
            tracing::warn!("telegram setMyCommands: {e}");
            return;
        }
    }
}

/// Send the bot's answer: a new message, or, for a language key, the message it is under again in
/// that language.
async fn say(http: &reqwest::Client, t: &crate::config::Telegram, s: Said) {
    let mut body = json!({"chat_id": s.chat, "text": s.text});
    if s.keys {
        body["reply_markup"] = lang_keys();
    }
    let mut method = "sendMessage";
    if let Some((id, under, notice)) = s.press {
        body["message_id"] = json!(under);
        method = "editMessageText";
        let seen = json!({"callback_query_id": id, "text": notice});
        if let Err(e) = telegram_call(http, t, "answerCallbackQuery", &seen).await {
            tracing::warn!("telegram answerCallbackQuery: {e}");
        }
    }
    match telegram_call(http, t, method, &body).await {
        // The language it is in already was pressed: Telegram refuses an edit that changes nothing.
        Ok(_) | Err(TelegramError::Refused(400)) if method == "editMessageText" => {}
        Ok(_) => {}
        Err(e) => tracing::warn!("telegram {method}: {e}"),
    }
}

/// Read the bot's updates by long polling, for as long as the server runs.
pub async fn telegram_run(app: Arc<App>) {
    let Some(t) = app.cfg.notify.telegram.clone() else { return };
    let Ok(http) = client(40) else { return };
    menu(&http, &t).await;
    let mut offset: i64 = 0;
    loop {
        let got = telegram_call(
            &http,
            &t,
            "getUpdates",
            &json!({"timeout": 25, "offset": offset, "allowed_updates": ["message", "callback_query"]}),
        )
        .await;
        let updates = match got {
            Ok(v) => v.as_array().cloned().unwrap_or_default(),
            Err(e) => {
                tracing::warn!("telegram getUpdates: {e}");
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            }
        };
        for u in updates {
            if let Some(id) = u["update_id"].as_i64() {
                offset = offset.max(id + 1);
            }
            let now = db::now();
            let done = app.store.write(move |c| act(c, &u, now)).await;
            match done {
                Ok(Some(s)) => say(&http, &t, s).await,
                Ok(None) => {}
                Err(e) => tracing::warn!("telegram: {e:#}"),
            }
        }
    }
}

/// `akhuzan-market notify key`: the public key browsers subscribe with.
pub fn run_cli(cfg: &crate::config::Config, args: &[String]) -> Result<()> {
    match args.first().map(String::as_str) {
        Some("key") => {
            println!(
                "{}",
                Vapid::from_seed(&crate::crypto::derive(&cfg.secret, "akhuzan.market webpush vapid")).public
            );
            Ok(())
        }
        _ => Err(anyhow!("usage: akhuzan-market notify key")).context("notify"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        crate::db::migrate(&mut c).unwrap();
        c
    }

    #[test]
    fn a_note_is_left_once_and_only_for_an_account_with_a_channel() {
        let c = db();
        assert!(!queue(&c, "k1", "0xa", "message", "messages.html#c=1", 100).unwrap(), "no channel, no note");
        c.execute("INSERT INTO telegram_links (account, chat, lang, created_at) VALUES ('0xa', 7, 'zh', 1)", [])
            .unwrap();
        assert!(queue(&c, "k1", "0xa", "message", "messages.html#c=1", 100).unwrap());
        assert!(!queue(&c, "k1", "0xa", "message", "messages.html#c=1", 101).unwrap(), "the same event again");
        // One reminder a conversation a minute, however many messages.
        assert!(message(&c, 3, "0xa", true, 600).unwrap());
        assert!(!message(&c, 3, "0xa", true, 630).unwrap());
        assert!(message(&c, 3, "0xa", true, 661).unwrap());
        assert!(message(&c, 4, "0xa", false, 661).unwrap());
        let rows: Vec<(String, String)> = c
            .prepare("SELECT kind, link FROM notes ORDER BY key")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert!(rows.contains(&("message".into(), "messages.html#c=4".into())));
        assert!(rows.contains(&("message".into(), "seller-messages.html#c=3".into())));
    }

    #[test]
    fn taking_marks_sent_and_skips_the_stale() {
        let mut c = db();
        c.execute("INSERT INTO telegram_links (account, chat, lang, created_at) VALUES ('0xa', 7, 'en', 1)", [])
            .unwrap();
        queue(&c, "old", "0xa", "order", "seller-orders.html", 10).unwrap();
        queue(&c, "new", "0xa", "order", "seller-orders.html", 10_000).unwrap();
        let due = take(None, &mut c, 10_100).unwrap();
        assert_eq!(due.len(), 1);
        assert_eq!((due[0].telegram, due[0].kind.as_str()), (Some((7, "en")), "order"));
        assert!(take(None, &mut c, 10_101).unwrap().is_empty(), "tried once");
        assert_eq!(words("order", "en"), ("Akhuzan Market", "You have a new order"));
        assert_eq!(crate::consts::page_in("en", "messages.html#c=1"), "/en/messages.html#c=1");
        assert_eq!(crate::consts::page_in("ar", "messages.html#c=1"), "/ar/messages.html#c=1");
        assert_eq!(crate::consts::page_in("ar", "seller-orders.html"), "/ar/seller-orders.html");
        assert_eq!(crate::consts::page_in("zh", "messages.html#c=1"), "/messages.html#c=1");
    }

    #[test]
    fn the_bot_links_a_chat_by_a_one_time_code() {
        let mut c = db();
        c.execute(
            "INSERT INTO telegram_codes (code, account, lang, expires_at) VALUES ('abc', '0xa', 'zh', 1000)",
            [],
        )
        .unwrap();
        let msg =
            |text: &str, kind: &str| json!({"update_id": 1, "message": {"chat": {"id": 42, "type": kind}, "from": {"language_code": "es-419"}, "text": text}});
        let mut told = |u: &Value, now: i64| act(&mut c, u, now).unwrap().map(|s| (s.text, s.keys));
        let how = |l: &str| Some((standing("how", l), true));
        assert_eq!(told(&msg("/start abc", "group"), 500), None, "not in a group");
        assert_eq!(told(&msg("/start nope", "private"), 500), how("es"));
        assert_eq!(told(&msg("/start abc", "private"), 1001), how("es"), "expired");
        assert_eq!(told(&msg("/start abc", "private"), 500), Some((standing("linked", "zh"), true)));
        // Linked: any other word, a used code too, is answered with that, in the chat's language.
        for t in ["/start abc", "hello", "/language"] {
            assert_eq!(told(&msg(t, "private"), 501), Some((standing("linked", "zh"), true)), "{t}");
        }
        assert_eq!(told(&msg("/stop", "private"), 503), Some((reply("stopped", "zh").to_string(), false)));
        let n: i64 = c.query_row("SELECT COUNT(*) FROM telegram_links", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0);
        forget(&c, "0xa").unwrap();
    }

    #[test]
    fn a_language_key_sets_the_language_of_the_chat() {
        let mut c = db();
        let press = |data: &str, chat: i64| json!({"update_id": 1, "callback_query": {"id": "q", "data": data, "from": {"language_code": "en"}, "message": {"message_id": 9, "chat": {"id": chat, "type": "private"}}}});
        // Every key the bot shows is a language of the site.
        assert_eq!(LANG_KEYS.map(|k| k.0), crate::consts::LANGS);
        // Not linked: the same message in that language, nothing kept.
        let s = act(&mut c, &press("lang:fr", 42), 1).unwrap().unwrap();
        assert_eq!((s.text, s.press), (standing("how", "fr"), Some(("q".to_string(), 9, reply("picked", "fr")))));
        c.execute_batch("INSERT INTO telegram_links (account, chat, lang, created_at) VALUES ('0xa', 42, 'zh', 1), ('0xb', 43, 'zh', 1)")
            .unwrap();
        assert_eq!(act(&mut c, &press("lang:ar", 42), 2).unwrap().unwrap().text, standing("linked", "ar"));
        assert_eq!(act(&mut c, &press("lang:xx", 42), 3).unwrap(), None);
        let l: Vec<String> = c
            .prepare("SELECT lang FROM telegram_links ORDER BY chat")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(l, ["ar", "zh"], "that chat alone");
    }
}
