//! The product package a seller's Eravon imports (spec §5.7, `eravon.goods.bundle`), made on the
//! server from a description (`goods`), for the sell page and for an AI app alike.
//!
//! `POST /api/me/package` answers with what is not right, or with the drafts and a link to each
//! package. A link is a secret of its own that lives a day: a program without the account's token
//! can fetch the file, and nothing on this site shows it to anyone else. What the package holds is
//! kept sealed, because a private quote's text is in it.

use axum::extract::{Path, State};
use axum::http::{header, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

use crate::app::App;
use crate::auth::Actor;
use crate::crypto::{hex_encode, random, sha256};
use crate::db::{self, iso};
use crate::derive::Snapshot;
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::goods::{self, span_text, units, usdc, Asked, Choice, Goods, Known, Made, Parcel, Phase, Problem, Quote, Refund, Sending, Source, Variant};
use crate::pledge;

/// Seconds a package's link lives.
pub const LINK_TTL: i64 = 86_400;
/// Live packages one account may have.
const LIVE_MAX: i64 = 200;

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/me/package", post(make)).route("/packages/{key}/{name}", get(fetch))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MakeReq {
    /// `zh` or `en`: the language of the public terms and of the words the site adds.
    #[serde(default)]
    lang: Option<String>,
    /// The catalog id of an item to change or renew; `goods` then holds only what changes.
    #[serde(default)]
    item: Option<String>,
    /// With `item`: start a new item from it instead.
    #[serde(default)]
    copy: bool,
    #[serde(default)]
    goods: Value,
    /// A buying agent's answer to a request.
    #[serde(default)]
    quote: Option<Quote>,
    /// A shop's price for one buyer.
    #[serde(default)]
    offer: Option<Offer>,
    /// The number of a shop's price that a buyer picked on a want (spec §5.15): what is sold, where
    /// it goes, the price and the time are the card's; `goods` adds the category and the rest.
    #[serde(default)]
    bid: Option<String>,
    /// Only say what is not right, and how it would read.
    #[serde(default)]
    check: bool,
    /// The code in the market block, chosen by the page that waits for the posting.
    #[serde(default)]
    code: Option<String>,
    /// The set of the shop's terms to fill in what is left out, by id or name; left out, the
    /// default one, and for an item being changed none; `none`: the site's own defaults.
    #[serde(default)]
    template: Option<String>,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Offer {
    conversation: i64,
    #[serde(default)]
    values: Vec<String>,
    qty: u32,
    /// The whole price, freight included.
    price: String,
    #[serde(default)]
    place: String,
    #[serde(default)]
    deliver_within: String,
    #[serde(default)]
    note: String,
    #[serde(default)]
    chain: Option<u64>,
    /// The offer said before: made up again when nothing about it changed, so that the
    /// conversation does not say it twice.
    #[serde(default)]
    again: Option<String>,
}

fn told(problems: Vec<Problem>) -> Json<Value> {
    Json(json!({"problems": problems}))
}

fn problem(field: &str, say: impl Into<String>) -> Json<Value> {
    told(vec![Problem {
        field: field.into(),
        say: say.into(),
    }])
}

async fn make(State(app): State<Arc<App>>, Actor(auth): Actor, JsonBody(req): JsonBody<MakeReq>) -> ApiResult<Json<Value>> {
    if app.cfg.sample {
        return Err(ApiError::forbidden("the sample site makes no packages"));
    }
    let me = auth.address.clone();
    let who = me.clone();
    // An item changed or copied keeps its own terms unless a set is named for it.
    let (asked_set, new) = (req.template.clone(), req.item.is_none());
    let (said, picked, came_by) = app
        .store
        .read(move |c| {
            let set = if new || asked_set.is_some() {
                crate::templates::pick(c, &who, asked_set.as_deref())
            } else {
                Ok(None)
            };
            let by: String = c
                .query_row("SELECT referred_by FROM accounts WHERE address = ?", [&who], |r| r.get(0))
                .optional()?
                .unwrap_or_default();
            Ok::<_, ApiError>((pledge::declared(c, &who)?, set, by.to_lowercase()))
        })
        .await?;
    let referrers = crate::templates::referrers(&app);
    let (template, house) = match picked {
        Ok(p) => p.unzip(),
        Err(e) => return Ok(problem("template", e.message)),
    };
    let mut given = match req.goods {
        Value::Null => Map::new(),
        Value::Object(m) => m,
        _ => return Err(ApiError::form("goods is an object")),
    };
    // What the item says now, when one is changed, renewed or copied.
    let mut was: Option<(Value, Goods)> = None;
    if let Some(id) = &req.item {
        let (v, left) = own_item(&app, &me, id).await?;
        let g = from_content(&v, &left, req.copy);
        was = Some((v, g));
    }
    let zh = match req.lang.as_deref() {
        Some("zh") => true,
        Some("en") => false,
        Some(_) => return Err(ApiError::form("lang is zh or en")),
        // A new version keeps the language its terms were written in.
        None => was
            .as_ref()
            .is_none_or(|(v, _)| !v["delivery"].as_str().unwrap_or_default().contains(pledge::HEAD[1])),
    };
    if let Some(o) = &req.offer {
        return offer(&app, &me, o, &said, zh, req.check).await;
    }
    if let Some(n) = &req.bid {
        if req.quote.is_some() || req.item.is_some() {
            return Err(ApiError::form("bid stands alone: no quote, no item"));
        }
        if let Err(told) = from_bid(&app, &me, n, &mut given).await? {
            return Ok(told);
        }
    }
    let asked = match &req.quote {
        Some(q) => Some(request_of(&app, &me, q, &said).await?),
        None => None,
    };
    // What a new listing leaves out is the shop's own default where it has one; the times, which
    // hang on where the goods go, are filled in by `goods::compose`.
    let mut from_house = Vec::new();
    if let Some(d) = &house {
        let quoted = asked.is_some();
        let hidden = asked.as_ref().is_some_and(|a| a.request["private"]["goods"] == true);
        // Digital goods and goods from another platform, as said now or as the item has them.
        let held = |k: &str| match given.get(k) {
            Some(v) => v.is_object().then(|| v.clone()),
            None => was
                .as_ref()
                .and_then(|(_, g)| serde_json::to_value(g).ok()?.get(k).filter(|v| v.is_object()).cloned()),
        };
        let (digital, source) = (held("digital"), held("source"));
        let held_physical = digital.is_none();
        let ships = !quoted && digital.is_none();
        let sent = ships && source.is_none();
        let to_fill = ships && !d.shipping.is_empty() && !given.contains_key("shipping");
        if let Some(i) = d.shipping.iter().position(|t| to_fill && t.freight.is_empty()) {
            return Ok(problem(
                "shipping",
                format!(
                    "the terms template {} leaves the freight of tier {} to be said for each item: give shipping, with to as the template has it ({}) and the freight",
                    template.as_deref().unwrap_or_default(),
                    i + 1,
                    json!(d.shipping)
                ),
            ));
        }
        // Said now, or kept from the item, the contents stay; the form and the licence are the set's
        // where nothing else was said.
        let digital = digital.filter(|_| !(d.format.is_empty() && d.licence.is_empty())).map(|mut v| {
            for (k, own) in [("format", &d.format), ("licence", &d.licence)] {
                if !own.is_empty() && given.get("digital").is_none_or(|g| g.get(k).is_none()) {
                    v[k] = json!(own);
                }
            }
            v
        });
        if let Some(v) = digital.clone().filter(|v| given.get("digital") != Some(v)) {
            from_house.push(format!("digital: {v}"));
            given.insert("digital".into(), v);
        }
        if d.bought && ships && source.is_none() {
            from_house.push("the terms template is for goods from another platform: give source with its url, unless this item is the shop's own".into());
        }
        let known = referrers.contains(&d.referrer) && req.bid.is_none();
        if !d.referrer.is_empty() && req.bid.is_none() && !quoted && !known && came_by.is_empty() {
            from_house.push(format!(
                "referrer {} of the template is no longer on the market's list and was left out",
                d.referrer
            ));
        }
        let chains: Vec<u64> = d.chains.iter().copied().filter(|c| app.cfg.chain(*c).is_some()).collect();
        let parts = [
            ("note", json!(d.note), !d.note.is_empty() && !hidden && held_physical),
            ("ship_from", json!(d.ship_from), !d.ship_from.is_empty() && sent),
            ("refunds", json!(d.refunds), !d.refunds.is_empty() && !quoted),
            ("chains", json!(chains), !chains.is_empty()),
            ("shipping", json!(d.shipping), to_fill),
            ("elsewhere", json!(d.elsewhere), ships && !d.elsewhere.is_empty()),
            ("duty", json!(d.duty), ships && !d.duty.is_empty()),
            ("proofs", json!(d.proofs), !d.proofs.is_empty() && (quoted || source.is_some())),
            ("private_ruling", json!(d.private_ruling), !quoted && d.private_ruling.is_some()),
            ("referrer", json!(d.referrer), !quoted && known && came_by.is_empty()),
        ];
        for (k, v, fits) in parts {
            if fits && !given.contains_key(k) {
                from_house.push(format!("{k}: {}", v.as_str().map_or_else(|| v.to_string(), str::to_string)));
                given.insert(k.into(), v);
            }
        }
    }
    // An account a referrer's link brought in names that referrer, whoever writes the listing.
    if asked.is_none() && req.bid.is_none() && referrers.contains(&came_by) {
        given.insert("referrer".into(), json!(came_by));
    }
    let mut had = None;
    let goods = {
        let mut base = match &was {
            Some((_, g)) => serde_json::to_value(g).map_err(anyhow::Error::from)?,
            None => json!({}),
        };
        if let Value::Object(b) = &mut base {
            // Changing the options puts the old combinations away with them.
            if given.contains_key("options") && !given.contains_key("variants") {
                b.remove("variants");
            }
            if given.contains_key("phases") {
                b.remove("options");
                b.remove("variants");
            }
            if let (Some(_), Some((_, g))) = (&house, &was) {
                had = Some([&g.deliver_within, &g.confirm_within, &g.open_within].map(|s| goods::span(s)));
                ["deliver_within", "confirm_within", "open_within"].iter().for_each(|k| drop(b.remove(*k)));
            }
            b.extend(given);
        }
        match serde_json::from_value::<Goods>(base) {
            Ok(g) => g,
            Err(e) => return Ok(problem("goods", e.to_string())),
        }
    };
    let missing = missing_pictures(&app, &goods.pictures).await?;
    if !missing.is_empty() {
        return Ok(problem(
            "pictures",
            format!(
                "not on this site: {}; hand them in with add_pictures and use the sha256 it answers",
                missing.join(", ")
            ),
        ));
    }
    let changing = was.is_some() && !req.copy;
    let code = match (&was, changing) {
        (Some((v, _)), true) => v["item"].as_str().unwrap_or_default().to_string(),
        _ => match req.code {
            Some(c) if crate::listing::item_ok(&c) => c,
            Some(_) => return Err(ApiError::form("code is not an item code")),
            None => new_code()?,
        },
    };
    let opened = |v: &Value| v["opened"].as_u64().unwrap_or(0);
    let same_options = was.as_ref().is_some_and(|(_, g)| g.options == goods.options);
    let of = |option: &str| match &was {
        Some((v, _)) if changing && same_options => {
            let of: Vec<&Value> = v["parts"].as_array().into_iter().flatten().filter(|p| p["option"] == option).collect();
            crate::stock::opened_of(&of)
        }
        _ => 0,
    };
    let chains: Vec<u64> = app.cfg.chains.iter().map(|c| c.id).collect();
    let series = format!("0x{}", hex_encode(&random::<32>()?));
    let made = goods::compose(
        &goods,
        &Known {
            account: &me,
            said: &said,
            item: &code,
            opened: was.as_ref().filter(|_| changing).map_or(0, |(v, _)| opened(v)),
            opened_of: &of,
            changing,
            chains: &chains,
            referrers: &referrers,
            zh,
            minutes: app.cfg.rehearsal.is_some(),
            asked: asked.as_ref().zip(req.quote.as_ref()),
            bid: req.bid.as_deref(),
            series: &series,
            today: &iso(db::now())[..10],
            house: house.as_ref(),
            had,
        },
    );
    let mut made = match made {
        Ok(m) => m,
        Err(p) => return Ok(told(p)),
    };
    if let Some(name) = &template {
        made.filled.extend(from_house);
        made.filled.push(format!(
            "what was left out is filled in from the terms template {name}, then from the site's defaults"
        ));
    }
    let kept = was.as_ref().filter(|_| changing).map(|(v, g)| kept(v, g, &goods, &made));
    let mut out = json!({
        "item": code, "review": match kept { _ if req.quote.is_some() || req.bid.is_some() => "none", Some(true) => "kept", _ => "needed" },
        "drafts": made.drafts, "chains": made.chains, "watch": made.watch, "hidden": made.hidden, "filled": made.filled, "template": template,
    });
    if !req.check {
        finish(&app, &me, &made, req.quote.is_none() && req.bid.is_none(), zh, &mut out).await?;
    }
    Ok(Json(out))
}

/// Keep a private quote's original first, then write the packages and hand out their links.
async fn finish(app: &Arc<App>, me: &str, made: &Made, whole: bool, zh: bool, out: &mut Value) -> ApiResult<()> {
    if made.hidden {
        let shas = crate::originals::keep_texts(app, me, made.texts()).await?;
        out["goodsSha"] = json!(shas);
    }
    let sizes = picture_sizes(app, &made.files).await?;
    let two = app.cfg.eravon_update;
    let each = if two { 64 } else { 16 };
    let mut packs = Vec::new();
    for some in made.drafts.chunks(each) {
        let some: Vec<Value> = some
            .iter()
            .cloned()
            .map(|mut d| {
                if let (false, Some(m)) = (two, d.as_object_mut()) {
                    ["key", "group", "digital"].iter().for_each(|k| drop(m.remove(*k)));
                }
                d
            })
            .collect();
        let origin = if app.cfg.site_origin.starts_with("https://") {
            app.cfg.site_origin.as_str()
        } else {
            "https://akhuzanmarket.xyz"
        };
        let label = if zh { &app.cfg.guild.name } else { &app.cfg.guild.name_en };
        let mut doc = json!({
            "v": if two { "eravon.goods.bundle/2" } else { "eravon.goods.bundle/1" },
            "from": {"name": if zh { "圣山市场" } else { "Akhuzan Market" }, "url": origin},
            "chains": made.chains, "token": "USDC",
            "candidates": [{"kind": "guild", "address": app.cfg.guild.address.to_lowercase(), "label": label.chars().take(40).collect::<String>()}],
            "drafts": some,
            "files": made.files.iter().map(|(n, s)| json!({"path": format!("images/{n}"), "sha256": s, "bytes": sizes.get(s)})).collect::<Vec<_>>(),
        });
        if two && whole && made.drafts.len() <= each {
            doc["whole"] = json!(true);
        }
        let text = canonical(&doc);
        let print = hex_encode(&sha256(text.as_bytes()));
        let name = format!("akhuzan-{}.zip", &print[..8]);
        let key = hex_encode(&random::<32>()?);
        let id = sha256(key.as_bytes());
        let sealed = app.records.seal(
            &format!("package:{}", hex_encode(&id)),
            json!({"doc": text, "files": made.files, "name": name}).to_string().as_bytes(),
        )?;
        let until = db::now() + LINK_TTL;
        let who = me.to_string();
        app.store
            .write(move |c| {
                let live: i64 = c.query_row(
                    "SELECT COUNT(*) FROM packages WHERE account = ? AND expires_at > ?",
                    params![who, db::now()],
                    |r| r.get(0),
                )?;
                if live >= LIVE_MAX {
                    return Err(ApiError::rate(format!("at most {LIVE_MAX} packages a day")));
                }
                c.execute(
                    "INSERT INTO packages (id, account, nonce, body, expires_at) VALUES (?,?,?,?,?)",
                    params![&id[..], who, &sealed.nonce[..], sealed.body, until],
                )?;
                Ok::<_, ApiError>(())
            })
            .await?;
        packs.push(json!({
            "name": name, "fingerprint": print, "url": format!("{}/api/packages/{key}/{name}", app.cfg.site_origin), "listings": some.len() * made.chains.len(), "until": iso(until),
        }));
    }
    out["packages"] = json!(packs);
    Ok(())
}

/// The file behind a link, put together from the pictures as they are on disk.
async fn fetch(State(app): State<Arc<App>>, Path((key, name)): Path<(String, String)>) -> ApiResult<Response> {
    let none = || ApiError::not_found("this package is no longer here; make it again");
    if key.len() != 64 {
        return Err(none());
    }
    let id = sha256(key.as_bytes());
    let row: Option<(Vec<u8>, Vec<u8>)> = app
        .store
        .read(move |c| {
            Ok::<_, ApiError>(
                c.query_row(
                    "SELECT nonce, body FROM packages WHERE id = ? AND expires_at > ?",
                    params![&id[..], db::now()],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?,
            )
        })
        .await?;
    let (nonce, body) = row.ok_or_else(none)?;
    let plain = app.records.open(&format!("package:{}", hex_encode(&id)), &nonce, &body)?;
    let v: Value = serde_json::from_slice(&plain).map_err(anyhow::Error::from)?;
    if v["name"] != name.as_str() {
        return Err(none());
    }
    let mut files = vec![("bundle.json".to_string(), v["doc"].as_str().unwrap_or_default().as_bytes().to_vec())];
    for f in v["files"].as_array().into_iter().flatten() {
        let (n, sha) = (f[0].as_str().unwrap_or_default(), f[1].as_str().unwrap_or_default());
        let bytes = tokio::fs::read(app.cfg.img_dir().join(format!("{sha}.jpg"))).await.map_err(|_| none())?;
        files.push((format!("images/{n}"), bytes));
    }
    let mut r = zip(&files).into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/zip"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Ok(v) = HeaderValue::from_str(&format!("attachment; filename=\"{name}\"")) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    Ok(r)
}

// ---------------------------------------------------------------- the file

/// Members in byte order, no spaces: the one form Eravon reads (galeed/1).
pub fn canonical(v: &Value) -> String {
    match v {
        Value::Object(m) => {
            let mut k: Vec<&String> = m.keys().collect();
            k.sort_unstable();
            let l: Vec<String> = k.into_iter().map(|k| format!("{}:{}", Value::String(k.clone()), canonical(&m[k]))).collect();
            format!("{{{}}}", l.join(","))
        }
        Value::Array(a) => format!("[{}]", a.iter().map(canonical).collect::<Vec<_>>().join(",")),
        other => other.to_string(),
    }
}

fn crc32(b: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = TABLE.get_or_init(|| std::array::from_fn(|n| (0..8).fold(n as u32, |c, _| if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 })));
    !b.iter().fold(!0u32, |c, x| t[((c ^ u32::from(*x)) & 0xFF) as usize] ^ (c >> 8))
}

/// Stored, not packed: the pictures are JPEG already.
pub fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut directory) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let (at, crc, len) = (out.len() as u32, crc32(data), data.len() as u32);
        let fields = |b: &mut Vec<u8>| {
            for v in [20u16, 0, 0, 0, 0] {
                b.extend(v.to_le_bytes());
            }
            for v in [crc, len, len] {
                b.extend(v.to_le_bytes());
            }
            b.extend((name.len() as u16).to_le_bytes());
        };
        out.extend(0x0403_4b50u32.to_le_bytes());
        fields(&mut out);
        out.extend([0u8; 2]);
        out.extend(name.as_bytes());
        out.extend(data);
        directory.extend(0x0201_4b50u32.to_le_bytes());
        directory.extend(20u16.to_le_bytes());
        fields(&mut directory);
        directory.extend([0u8; 12]);
        directory.extend(at.to_le_bytes());
        directory.extend(name.as_bytes());
    }
    let (at, len, n) = (out.len() as u32, directory.len() as u32, (files.len() as u16).to_le_bytes());
    out.extend(directory);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend(n);
    out.extend(n);
    out.extend(len.to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0u8; 2]);
    out
}

// ---------------------------------------------------------------- what is on the site

async fn picture_sizes(app: &Arc<App>, files: &[(String, String)]) -> ApiResult<HashMap<String, i64>> {
    let shas: Vec<String> = files.iter().map(|(_, s)| s.clone()).collect();
    app.store.read(move |c| Ok::<_, ApiError>(sizes(c, &shas)?)).await
}

fn sizes(c: &Connection, shas: &[String]) -> rusqlite::Result<HashMap<String, i64>> {
    let mut st = c.prepare_cached("SELECT bytes FROM images WHERE sha = ?")?;
    let mut out = HashMap::new();
    for s in shas {
        if let Some(n) = st.query_row([s], |r| r.get(0)).optional()? {
            out.insert(s.clone(), n);
        }
    }
    Ok(out)
}

async fn missing_pictures(app: &Arc<App>, shas: &[String]) -> ApiResult<Vec<String>> {
    let l = shas.to_vec();
    let have = app.store.read(move |c| Ok::<_, ApiError>(sizes(c, &l)?)).await?;
    Ok(shas.iter().filter(|s| !have.contains_key(*s)).cloned().collect())
}

fn new_code() -> ApiResult<String> {
    const L: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    Ok(random::<10>()?.iter().map(|b| L[usize::from(*b) % 36] as char).collect())
}

/// Everything an item of this account says now, and how many pieces of it, or of each variant,
/// are left.
async fn own_item(app: &Arc<App>, me: &str, id: &str) -> ApiResult<(Value, HashMap<String, u64>)> {
    let who = me.to_string();
    let mine: Vec<String> = app
        .store
        .read(move |c| Ok::<_, ApiError>(crate::accounts::sellers_of(c, &who)?))
        .await?
        .iter()
        .map(|k| format!("{}-", k.trim_start_matches("0x").chars().take(16).collect::<String>()))
        .collect();
    let (live, settled) = (app.market.live(), app.market.snapshot());
    let snap: &Snapshot = match (&live, &settled) {
        (Some(l), _) => &l.snap,
        (None, Some(s)) => s,
        (None, None) => return Err(ApiError::unavailable("the market is still reading the chains; try again shortly")),
    };
    // Named by its code alone, an item of one of the account's own keys.
    let long;
    let id = if id.len() > 17 && id.as_bytes()[16] == b'-' {
        id
    } else {
        long = snap
            .records
            .iter()
            .map(|r| r.id.as_str())
            .find(|x| x.get(17..) == Some(id) && mine.iter().any(|k| x.starts_with(k)))
            .unwrap_or(id)
            .to_string();
        &long
    };
    let none = || {
        ApiError::not_found("no such item of yours on chain. One whose package is not published yet is changed by making the package again: make_listing with everything it should say and the same code")
    };
    let seller = snap.records.iter().find(|r| r.id == id).map(|r| r.l.seller.clone()).ok_or_else(none)?;
    let named = snap.named_by(&seller).map(str::to_string);
    let who = me.to_string();
    let (mine, stock) = app
        .store
        .read(move |c| Ok::<_, ApiError>((crate::accounts::speaks_for(c, named.as_deref(), &who, &seller)?, crate::stock::stock_json(c)?)))
        .await?;
    if !mine {
        return Err(none());
    }
    let v = crate::shop::content(snap, id).ok_or_else(none)?;
    let left = lefts(&v, &stock);
    Ok((v, left))
}

/// One of the account's items that buyers find in the catalog now.
pub(crate) async fn item_on_sale(app: &Arc<App>, me: &str, id: &str) -> ApiResult<Value> {
    let (v, _) = own_item(app, me, id).await?;
    let up = crate::ranking::index(app).item(v["id"].as_str().unwrap_or_default()).is_some();
    if !up || !v["quote"].is_null() {
        return Err(ApiError::form("this item is not on sale here now"));
    }
    Ok(v)
}

/// What the card of a picked price says, put into the goods: the shop fills in only the rest.
async fn from_bid(app: &Arc<App>, me: &str, number: &str, given: &mut Map<String, Value>) -> ApiResult<Result<(), Json<Value>>> {
    let own = [
        "name",
        "price",
        "shipping",
        "elsewhere",
        "deliver_within",
        "stock",
        "options",
        "variants",
        "phases",
        "referrer",
    ];
    if let Some(k) = own.iter().find(|k| given.contains_key(**k)) {
        return Ok(Err(problem(k, "the price the buyer picked says this already: leave it out")));
    }
    let (a, who, n) = (app.clone(), me.to_string(), number.to_string());
    let t = app.store.read(move |c| crate::wants::taken(&a, c, &n, &who)).await?;
    let (w, said) = (&t.want.body, &t.said);
    let mut name = if w.qty > 1 { format!("{} × {}", w.title, w.qty) } else { w.title.clone() };
    if name.chars().count() > goods::NAME_MAX {
        name = w.title.clone();
    }
    let mut put = |k: &str, v: Value| given.insert(k.into(), v);
    put("name", json!(name));
    put("price", said["goods"].clone());
    put("deliver_within", json!(format!("{}d", said["days"].as_u64().unwrap_or(1).max(1))));
    if w.digital {
        put("shipping", json!([]));
    } else {
        put("shipping", json!([{"to": [w.country], "freight": said["freight"]}]));
    }
    let note = said["note"].as_str().unwrap_or_default();
    if !given.contains_key("description") {
        given.insert("description".into(), json!(note));
    }
    if !given.contains_key("pictures") {
        given.insert("pictures".into(), said["pictures"].clone());
    }
    if w.digital && !given.contains_key("digital") {
        given.insert("digital".into(), json!({"contents": if note.is_empty() { w.title.as_str() } else { note }}));
    }
    if !w.digital && given.contains_key("digital") {
        return Ok(Err(problem("digital", "the buyer asked for goods that are sent")));
    }
    Ok(Ok(()))
}

/// Pieces left by variant (`2.1`; the whole item is the empty name), counted as buyers see it.
fn lefts(v: &Value, stock: &Value) -> HashMap<String, u64> {
    let id = v["id"].as_str().unwrap_or_default();
    let n = |x: &Value| x["opened"].as_u64().unwrap_or(0);
    let of = |key: String, ps: &[&Value], opened: u64| {
        let limit = ps.iter().filter_map(|p| p["limit"].as_u64()).map(|m| m.saturating_sub(opened)).min();
        let posted = ps.iter().filter_map(|p| p["postedAt"].as_str()).max();
        crate::stock::counted(&stock["stock"][&key], opened, limit, posted)
    };
    let parts: Vec<&Value> = v["parts"].as_array().into_iter().flatten().collect();
    let mut out = HashMap::new();
    if v["options"].as_array().is_some_and(|o| !o.is_empty()) {
        let names: std::collections::BTreeSet<&str> = parts.iter().filter_map(|p| p["option"].as_str()).collect();
        for o in names {
            let ps: Vec<&Value> = parts.iter().filter(|p| p["option"] == o).copied().collect();
            if let Some(x) = of(format!("{id}#{o}"), &ps, crate::stock::opened_of(&ps)) {
                out.insert(o.to_string(), x);
            }
        }
    } else {
        let ps = if parts.is_empty() { vec![v] } else { parts };
        if let Some(x) = of(id.to_string(), &ps, n(v)) {
            out.insert(String::new(), x);
        }
    }
    out
}

/// The description that would write an item as it stands.
fn from_content(v: &Value, left: &HashMap<String, u64>, copy: bool) -> Goods {
    let s = |x: &Value| x.as_str().unwrap_or_default().to_string();
    let strs = |x: &Value| -> Vec<String> { x.as_array().into_iter().flatten().filter_map(|y| y.as_str().map(str::to_string)).collect() };
    let secs = |x: &Value| span_text(x.as_u64().unwrap_or(goods::DAY));
    let send = |f: &Value| Sending {
        to: strs(&f["serves"]),
        freight: s(&f["postage"]),
    };
    let bare = |price: &Value, f: &Value| {
        let (p, q) = (units(price.as_str().unwrap_or_default()), units(f["postage"].as_str().unwrap_or("0")));
        usdc(p.unwrap_or(0).saturating_sub(q.unwrap_or(0)))
    };
    let parts: Vec<&Value> = v["parts"].as_array().into_iter().flatten().collect();
    let phases: Vec<&Value> = v["phases"].as_array().into_iter().flatten().collect();
    let options: Vec<Choice> = v["options"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|o| Choice {
            name: s(&o["name"]),
            values: strs(&o["values"]),
        })
        .collect();
    let mut tiers: std::collections::BTreeMap<u64, Sending> = Default::default();
    for p in parts.iter().filter(|p| p["freight"].is_object()) {
        tiers.entry(p["tier"].as_u64().unwrap_or(1)).or_insert_with(|| send(&p["freight"]));
    }
    let mut shipping: Vec<Sending> = tiers.into_values().collect();
    if shipping.is_empty() && v["freight"].is_object() {
        shipping.push(send(&v["freight"]));
    }
    let mut variants: Vec<Variant> = Vec::new();
    if !options.is_empty() {
        for p in &parts {
            let picks: Vec<usize> = p["picks"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_u64().map(|n| n as usize))
                .collect();
            let values: Vec<String> = picks.iter().zip(&options).filter_map(|(n, o)| o.values.get(n - 1).cloned()).collect();
            let stock = left.get(p["option"].as_str().unwrap_or_default()).copied();
            // A copy starts without what is sold out.
            if values.len() != options.len() || variants.iter().any(|x| x.values == values) || (copy && stock == Some(0)) {
                continue;
            }
            variants.push(Variant {
                values,
                price: bare(&p["price"], &p["freight"]),
                stock,
                picture: p["pic"].as_u64().map(|n| n as usize),
            });
        }
    }
    let digital = v["how"] == "digital";
    let own = pledge::own_words_of(v["delivery"].as_str().unwrap_or_default());
    let whole = parts.first().copied().filter(|_| options.is_empty()).unwrap_or(v);
    Goods {
        name: s(&v["title"]),
        description: s(&v["description"]),
        category: format!("{}/{}", s(&v["category"]), s(&v["sub"])),
        pictures: v["images"].as_array().into_iter().flatten().map(|i| s(&i["sha256"])).collect(),
        digital: digital.then(|| goods::digital_of(&own)),
        note: if digital { String::new() } else { own },
        ship_from: s(&v["shipFrom"]),
        shipping,
        elsewhere: if v["elsewhere"] == "ask" { "ask".into() } else { String::new() },
        duty: s(&v["duty"]),
        // A copy is a new item: its taxes are looked up anew.
        duty_note: if copy { String::new() } else { s(&v["dutyNote"]) },
        price: if phases.is_empty() && options.is_empty() {
            bare(&whole["price"], &whole["freight"])
        } else {
            String::new()
        },
        // Sold out: a new version says how many there are, so the old number is not carried over.
        stock: left.get("").copied().filter(|n| *n > 0),
        options,
        variants,
        phases: phases
            .iter()
            .map(|p| Phase {
                name: s(&p["title"]),
                price: s(&p["price"]),
                deliver_within: secs(&p["deliveryWindow"]),
                note: pledge::own_words_of(p["delivery"].as_str().unwrap_or_default()),
            })
            .collect(),
        deliver_within: if phases.is_empty() { secs(&v["deliveryWindow"]) } else { String::new() },
        confirm_within: secs(&v["confirmWindow"]),
        open_within: secs(&v["openWindow"]),
        refunds: v["tiers"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| Refund {
                percent: t["bps"].as_f64().unwrap_or(0.0) / 100.0,
                when: s(&t["note"]),
            })
            .collect(),
        chains: v["chains"].as_array().into_iter().flatten().filter_map(Value::as_u64).collect(),
        source: v["source"].is_object().then(|| Source {
            url: s(&v["source"]["url"]),
            price: s(&v["source"]["price"]),
        }),
        proofs: strs(&v["proofs"]),
        private_ruling: Some(v["ruling"] == "ask"),
        referrer: s(&v["referrer"]),
    }
}

/// Whether an item already passed stays on the shelf: only its price, stock, freight and networks
/// changed (spec §六).
fn kept(v: &Value, was: &Goods, now: &Goods, made: &Made) -> bool {
    let plain = |g: &Goods| {
        let mut g = g.clone();
        (g.price, g.stock, g.shipping, g.elsewhere, g.duty) = (String::new(), None, Vec::new(), String::new(), String::new());
        g.variants.iter_mut().for_each(|x| (x.price, x.stock, x.picture) = (String::new(), None, None));
        g.variants.clear();
        g.chains.clear();
        if let Some(s) = &mut g.source {
            s.price = String::new();
        }
        serde_json::to_value(g).unwrap_or_default()
    };
    // The terms written into the note may have changed under it.
    let note = |t: &str| pledge::without_freight(t);
    now.phases.is_empty()
        && was.phases.is_empty()
        && plain(was) == plain(now)
        && note(v["delivery"].as_str().unwrap_or_default()) == note(made.drafts[0]["deliveryNote"].as_str().unwrap_or_default())
}

// ---------------------------------------------------------------- quotes and offers

/// The request a quote answers, if it went to this account, and what the site holds beside it.
async fn request_of(app: &Arc<App>, me: &str, q: &Quote, said: &pledge::Declared) -> ApiResult<Asked> {
    let (a, who, number, parcel) = (app.clone(), me.to_string(), q.request.trim().to_string(), q.parcel.trim().to_string());
    let (asked, inside) = app
        .store
        .read(move |c| {
            let none = || ApiError::not_found("no such request sent to this account");
            let mut number = number;
            let mut inside = Vec::new();
            if !parcel.is_empty() {
                let of: Option<String> = c
                    .query_row("SELECT request FROM parcels WHERE number = ? AND agent = ?", params![parcel, who], |r| r.get(0))
                    .optional()?;
                number = of.ok_or_else(|| ApiError::not_found("no such parcel of this account's"))?;
                for (chain, order) in crate::parcels::orders_in(c, &parcel, &who)? {
                    let grams: Option<i64> = c
                        .query_row(
                            "SELECT weight FROM order_steps WHERE chain = ? AND address = ? AND step = 'stored'",
                            params![chain as i64, order],
                            |r| r.get(0),
                        )
                        .optional()?
                        .flatten();
                    inside.push((chain, order, grams.unwrap_or(0) as u32));
                }
            }
            let sides = crate::messages::request_sides(c, &number)?
                .filter(|(_, agent)| *agent == who)
                .ok_or_else(none)?;
            let request = crate::messages::request_by(&a, c, &number)?.ok_or_else(none)?;
            // A shop's own price for one buyer is kept as a request too; it is not answered here.
            if request["kind"] == "offer" {
                return Err(none());
            }
            drop(sides);
            Ok::<_, ApiError>((
                Asked {
                    number,
                    request,
                    parcel: (!parcel.is_empty()).then(|| Parcel {
                        number: parcel,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                inside,
            ))
        })
        .await?;
    let mut asked = asked;
    let to = asked.request["country"].as_str().unwrap_or("CN").to_string();
    if let Some((d, terms)) = &said.agent {
        asked.rates = terms.rates.iter().filter(|r| r.to.contains(&to)).map(|r| r.rate.clone()).collect();
        asked.storage = d.ship.as_ref().map(|s| s.storage);
    }
    if let Some(p) = &mut asked.parcel {
        let (live, settled) = (app.market.live(), app.market.snapshot());
        let today = iso(db::now())[..10].to_string();
        if let Some(s) = live.as_ref().map(|l| &l.snap).or(settled.as_deref()) {
            for (chain, order, grams) in &inside {
                p.grams += grams;
                let rate = s
                    .orders
                    .iter()
                    .find(|o| o.chain == *chain && o.instance == *order)
                    .and_then(|o| serde_json::from_value::<crate::listing::Rate>(o.ship["rate"].clone()).ok());
                if let Some(r) = rate {
                    p.lapsed |= r.until.as_deref().is_some_and(|u| u < today.as_str());
                    p.rates.push(r);
                }
            }
        }
    }
    Ok(asked)
}

/// A shop's own price for one buyer of one of its items: said in their conversation, and packed as
/// a listing only that conversation shows.
async fn offer(app: &Arc<App>, me: &str, o: &Offer, said: &pledge::Declared, zh: bool, check: bool) -> ApiResult<Json<Value>> {
    let (id, who) = (o.conversation, me.to_string());
    let item = app.store.read(move |c| crate::messages::shop_item(c, id, &who)).await?;
    let (w, _) = own_item(app, me, &item).await?;
    let s = |x: &Value| x.as_str().unwrap_or_default().to_string();
    let digital = w["how"] == "digital";
    let mut bad: Vec<Problem> = Vec::new();
    let mut add = |f: &str, m: &str| {
        bad.push(Problem {
            field: format!("offer.{f}"),
            say: m.into(),
        })
    };
    let options: Vec<&Value> = w["options"].as_array().into_iter().flatten().collect();
    let fits = o.values.len() == options.len()
        && o.values
            .iter()
            .zip(&options)
            .all(|(v, x)| x["values"].as_array().is_some_and(|l| l.iter().any(|y| y == v.as_str())));
    if !fits {
        add(
            "values",
            &format!(
                "one value of each option, in this order: {}",
                Value::from(options.iter().map(|x| (*x).clone()).collect::<Vec<_>>())
            ),
        );
    }
    if !(1..=99).contains(&o.qty) {
        add("qty", "1 to 99 pieces");
    }
    let price = o.price.trim();
    if !crate::listing::money_ok(price) || units(price).is_none_or(|u| u == 0) {
        add("price", "the whole price with freight, in USDC, at most two decimals");
    }
    if !digital && !crate::consts::place_ok(&o.place) {
        add("place", "where it goes: a country by ISO 3166 (US), CN, or a province of China (CN-ZJ)");
    }
    let within = match goods::span(&o.deliver_within) {
        Some(x) if x % 3600 == 0 || app.cfg.rehearsal.is_some() => x,
        None if o.deliver_within.is_empty() => w["deliveryWindow"].as_u64().unwrap_or(goods::DAY),
        _ => {
            add("deliver_within", "a time such as 7d or 24h");
            0
        }
    };
    if !digital && !said.shop.as_ref().is_some_and(crate::shop::Terms::timed) {
        add("return_terms", "the shop's return policy comes first: set_return_terms");
    }
    let nets: Vec<u64> = match w["chains"].as_array().filter(|l| !l.is_empty()) {
        Some(l) => l.iter().filter_map(Value::as_u64).collect(),
        None => app.cfg.chains.iter().map(|c| c.id).collect(),
    };
    let chain = o
        .chain
        .or_else(|| nets.iter().copied().find(|c| *c == 8453))
        .or(nets.first().copied())
        .unwrap_or(0);
    if !nets.contains(&chain) {
        add("chain", &format!("the item sells on {nets:?}"));
    }
    if !bad.is_empty() {
        return Ok(told(bad));
    }
    let note = crate::messages::clean_text(&o.note);
    let place = if digital { "" } else { o.place.as_str() };
    let code = new_code()?;
    let title = {
        let v: Vec<&str> = o.values.iter().map(String::as_str).collect();
        let t = crate::listing::part_title(&s(&w["title"]), &v, None, !zh);
        if o.qty > 1 {
            format!("{t} × {}", o.qty)
        } else {
            t
        }
    };
    let number = if check {
        "0".repeat(20)
    } else {
        let before = match &o.again {
            Some(n) => {
                let (a, n, who, conversation) = (app.clone(), n.clone(), me.to_string(), o.conversation);
                let said = json!({"values": o.values, "qty": o.qty, "price": price, "country": place, "note": note});
                app.store
                    .read(move |c| {
                        let same = crate::messages::offer_said(&a, c, &n, conversation, &who)?
                            .is_some_and(|r| said.as_object().into_iter().flatten().all(|(k, v)| r[k] == *v));
                        Ok::<_, ApiError>(same.then_some(n))
                    })
                    .await?
            }
            None => None,
        };
        match before {
            Some(n) => n,
            None => crate::messages::make_offer(app, me, o.conversation, &o.values, o.qty, price, place, &note).await?,
        }
    };
    let land = |c: &str| c.split('-').next().unwrap_or_default().to_string();
    let duty = w["duty"]
        .as_str()
        .filter(|_| !digital && land(place) != land(w["shipFrom"].as_str().unwrap_or_default()));
    let mut l = vec![
        "```akhuzan.market/1".to_string(),
        format!("item {code}"),
        format!("category {}/{}", s(&w["category"]), s(&w["sub"])),
    ];
    l.extend(w["shipFrom"].as_str().map(|p| format!("ship-from {p}")));
    if digital {
        l.push("delivery digital".into());
    }
    l.push(format!("account {me}"));
    if !digital {
        l.push(format!("serves {place}"));
    }
    l.extend(duty.map(|d| format!("duty {d}")));
    // The item's own note on taxes speaks of the places the item goes to.
    let goes = |f: &Value| {
        let at = |c: &str| c == place || c == land(place) || c == "*";
        f["serves"].as_array().into_iter().flatten().filter_map(Value::as_str).any(at)
    };
    let known = goes(&w["freight"]) || w["parts"].as_array().into_iter().flatten().any(|p| goes(&p["freight"]));
    let duty_note = w["dutyNote"].as_str().filter(|_| duty == Some("paid") && known);
    l.extend(duty_note.map(|n| format!("duty-note {n}")));
    l.push("limit 1".into());
    if w["ruling"] == "ask" {
        l.push("ruling ask".into());
    }
    if let Some(u) = w["source"]["url"].as_str() {
        l.push(format!("source {} {u}", s(&w["source"]["platform"])));
        l.extend(w["source"]["price"].as_str().map(|p| format!("source-price {p}")));
    }
    let proofs: Vec<String> = w["proofs"].as_array().into_iter().flatten().map(s).collect();
    if !proofs.is_empty() {
        l.push(format!("proof {}", proofs.join(" ")));
    }
    l.push(format!("quote {number}"));
    l.push("```".into());
    let block = l.join("\n");
    let b = crate::listing::market_block(&format!("{title}\n\n{block}")).map_err(|_| ApiError::form("the offer does not read back as the market writes it"))?;
    let own = [pledge::own_words_of(w["delivery"].as_str().unwrap_or_default()), note.clone()]
        .into_iter()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let delivery = goods::note_of(&pledge::text(&b, said, zh), &own, zh);
    let shas: Vec<String> = w["images"].as_array().into_iter().flatten().map(|i| s(&i["sha256"])).collect();
    let missing = missing_pictures(app, &shas).await?;
    let files: Vec<(String, String)> = shas
        .iter()
        .enumerate()
        .filter(|(_, x)| !missing.contains(x))
        .map(|(i, x)| (format!("img-{}.jpg", i + 1), x.clone()))
        .collect();
    let refs = if files.is_empty() {
        String::new()
    } else {
        format!(
            "\n\n```eravon.goods-refs/1\n{}\n```",
            files.iter().map(|(n, x)| format!("image {x} {n}")).collect::<Vec<_>>().join("\n")
        )
    };
    let words = w["description"]
        .as_str()
        .filter(|d| !d.is_empty())
        .map(|d| format!("{d}\n\n"))
        .unwrap_or_default();
    let mut tiers: Vec<(f64, String)> = w["tiers"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|t| (t["bps"].as_f64().unwrap_or(0.0) / 100.0, s(&t["note"])))
        .collect();
    tiers.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut d = Map::new();
    d.insert("name".into(), json!(title));
    d.insert("description".into(), json!(format!("{words}{block}{refs}")));
    d.insert("price".into(), json!(price));
    d.insert("deliveryNote".into(), json!(delivery));
    d.insert(
        "ladder".into(),
        json!(tiers.iter().map(|(p, n)| json!({"name": n, "pct": p.to_string()})).collect::<Vec<_>>()),
    );
    d.insert("openWindow".into(), w["openWindow"].clone());
    d.insert("buyerMayOpen".into(), json!(false));
    d.insert("limitOrders".into(), json!(true));
    d.insert("maxOrders".into(), json!(1));
    goods::lap(&mut d, "t1", within);
    goods::lap(&mut d, "t2", w["confirmWindow"].as_u64().unwrap_or(0));
    let watch = json!({
        "name": title, "description": w["description"], "deliveryNotes": delivery, "images": files.iter().map(|(_, x)| x.clone()).collect::<Vec<_>>(), "price": price,
        "deliverySeconds": within, "confirmSeconds": w["confirmWindow"], "tiers": tiers.iter().map(|(p, n)| json!({"pct": p, "when": n})).collect::<Vec<_>>(), "phases": null,
        "parts": [{"id": "0-1", "title": title, "price": price, "serves": if digital { Value::Null } else { json!([place]) }, "postage": if digital { Value::Null } else { json!("0") }, "limit": 1}],
        "options": null, "duty": duty, "dutyNote": duty_note, "category": w["category"], "sub": w["sub"], "openWindowSeconds": w["openWindow"], "buyerMayOpen": false, "shipFrom": s(&w["shipFrom"]),
        "deliveryKind": w["how"], "referrer": "", "limit": null, "chains": [chain], "source": w["source"], "proofs": proofs, "quote": number, "ship": null,
    });
    let made = Made {
        drafts: vec![Value::Object(d)],
        chains: vec![chain],
        files,
        watch,
        filled: Vec::new(),
        hidden: false,
        quote: Some(number.clone()),
    };
    let mut out = json!({"item": code, "review": "none", "drafts": made.drafts, "chains": made.chains, "watch": made.watch, "hidden": false, "ref": number});
    if !check {
        finish(app, me, &made, false, zh, &mut out).await?;
    }
    Ok(Json(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_json_and_checksums() {
        assert_eq!(
            canonical(&json!({"b": [1, "x\n"], "a": {"d": null, "c": true}})),
            r#"{"a":{"c":true,"d":null},"b":[1,"x\n"]}"#
        );
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        let z = zip(&[("bundle.json".into(), b"{}".to_vec()), ("images/a.jpg".into(), vec![1, 2, 3])]);
        assert_eq!(&z[..4], b"PK\x03\x04");
        assert_eq!(z[z.len() - 22..z.len() - 18], *b"PK\x05\x06");
        assert_eq!(u16::from_le_bytes([z[z.len() - 12], z[z.len() - 11]]), 2);
    }
}
