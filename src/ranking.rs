//! Where ranking meets the site (spec §5.12, spec/rank.md): the published catalog as `rank`
//! reads it, the endpoints that answer with an order, and the command that works one out
//! again from the public files.
//!
//! The server ranks from the files it publishes (`catalog.json`, `profiles.json`,
//! `agents.json`), not from anything private: with those files, the account's own records and
//! the `now` an answer carries, anyone can run `akhuzan-market rank` and get the same order.

use anyhow::{bail, Context, Result};
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use crate::app::App;
use crate::auth::Visitor;
use crate::error::{ApiError, ApiResult, WideJson};
use crate::rank::{self, Agent, AgentCtx, Ctx, Event, Item, Mode};

/// The text of the ranking code compiled into this program.
pub const SOURCE: &str = include_str!("rank.rs");

/// Most ids one request may name.
const IDS_MAX: usize = 20_000;
const QUERY_MAX: usize = 200;

/// The published catalog and agent list, as ranking reads them.
#[derive(Default)]
pub struct Index {
    zh: Vec<Item>,
    en: Vec<Item>,
    pos: HashMap<String, usize>,
    pub agents: Vec<Agent>,
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// The English form of a field when the entry carries one.
fn localized<'a>(v: &'a Value, k: &str, en: bool) -> &'a str {
    if en {
        if let Some(s) = v.pointer(&format!("/l10n/en/{k}")).and_then(Value::as_str) {
            return s;
        }
    }
    text(v, k)
}

fn short(h: &str) -> String {
    let c: Vec<char> = h.chars().collect();
    if c.len() > 16 {
        format!("{}…{}", c[..8].iter().collect::<String>(), c[c.len() - 6..].iter().collect::<String>())
    } else {
        h.to_string()
    }
}

fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

impl Index {
    /// From the three published files' contents.
    pub fn build(catalog: &Value, profiles: &Value, agents: &Value) -> Index {
        let none = Vec::new();
        let list = |v: &'_ Value, k: &str| -> Vec<Value> { v.get(k).and_then(Value::as_array).unwrap_or(&none).clone() };
        let (cats, sellers, items) = (list(catalog, "categories"), list(catalog, "sellers"), list(catalog, "items"));
        let seller_of: HashMap<&str, &Value> = sellers.iter().map(|s| (text(s, "address"), s)).collect();
        let slim = |lang: &str| -> Vec<Item> {
            let en = lang == "en";
            let cat = |id: &str| cats.iter().find(|c| text(c, "id") == id);
            let cat_name = |id: &str| cat(id).map_or(id.to_string(), |c| text(c, lang).to_string());
            let sub_name = |c: &str, s: &str| {
                let found = cat(c)
                    .and_then(|k| k.get("subs"))
                    .and_then(Value::as_array)
                    .and_then(|subs| subs.iter().find(|x| text(x, "id") == s));
                found.map_or(s.to_string(), |x| text(x, lang).to_string())
            };
            // A shop's name is its account's, when the seller key names the account and the
            // account names the key; else the key's short form.
            let nick = |seller: &str| -> String {
                let Some(s) = seller_of.get(seller) else { return String::new() };
                let q = s
                    .get("account")
                    .and_then(Value::as_str)
                    .and_then(|a| profiles.pointer("/accounts").and_then(|m| m.get(a)));
                let bound = q.is_some_and(|q| strings(q.get("sellers")).iter().any(|k| k == seller));
                let name = if bound { q.map_or("", |q| localized(q, "nickname", en)) } else { "" };
                if name.is_empty() {
                    short(seller)
                } else {
                    name.to_string()
                }
            };
            items
                .iter()
                .map(|it| {
                    let (category, sub, seller) = (text(it, "category"), text(it, "sub"), text(it, "seller"));
                    let price = match it.get("price") {
                        Some(Value::String(s)) if s.trim().is_empty() => 0.0,
                        Some(Value::String(s)) => s.trim().parse().unwrap_or(f64::NAN),
                        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
                        _ => f64::NAN,
                    };
                    Item {
                        id: text(it, "id").to_string(),
                        seller: seller.to_string(),
                        category: category.to_string(),
                        sub: sub.to_string(),
                        price,
                        posted_at: text(it, "postedAt").to_string(),
                        title: localized(it, "title", en).to_string(),
                        words: [cat_name(category), sub_name(category, sub), nick(seller), text(it, "title").to_string()].join(" "),
                    }
                })
                .collect()
        };
        let zh = slim("zh");
        let pos = zh.iter().enumerate().map(|(i, it)| (it.id.clone(), i)).collect();
        let agents = list(agents, "agents")
            .iter()
            .map(|a| Agent {
                account: text(a, "account").to_string(),
                platforms: strings(a.get("platforms")),
                sellers: strings(a.get("sellers")),
                home: a.get("home").and_then(Value::as_bool) != Some(false),
                ship_to: strings(a.pointer("/ship/to")),
            })
            .collect();
        Index {
            en: slim("en"),
            zh,
            pos,
            agents,
        }
    }

    pub fn items(&self, lang: &str) -> &[Item] {
        if lang == "en" {
            &self.en
        } else {
            &self.zh
        }
    }

    pub fn item(&self, id: &str) -> Option<&Item> {
        self.pos.get(id).map(|&i| &self.zh[i])
    }

    /// The items a request names, in catalog order; all of them when it names none. Ids the
    /// catalog does not hold are left out.
    fn pick<'a>(&'a self, lang: &str, ids: Option<&[String]>) -> Vec<&'a Item> {
        let all = self.items(lang);
        match ids {
            None => all.iter().collect(),
            Some(ids) => {
                let mut at: Vec<usize> = ids.iter().filter_map(|id| self.pos.get(id).copied()).collect();
                at.sort_unstable();
                at.dedup();
                at.into_iter().map(|i| &all[i]).collect()
            }
        }
    }
}

type Stamp = [Option<(SystemTime, u64)>; 3];

/// The index of the files now on disk; rebuilt when one of them changes.
#[derive(Default)]
pub struct Cache(Mutex<Option<(Stamp, Arc<Index>)>>);

const FILES: [&str; 3] = ["catalog.json", "profiles.json", "agents.json"];

fn read_json(p: &Path) -> Value {
    std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null)
}

pub fn index(app: &App) -> Arc<Index> {
    let dir = app.cfg.public_dir();
    let stamp: Stamp = FILES.map(|f| std::fs::metadata(dir.join(f)).ok().and_then(|m| Some((m.modified().ok()?, m.len()))));
    let mut held = app.rank.0.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((s, i)) = held.as_ref() {
        if *s == stamp {
            return i.clone();
        }
    }
    let [c, p, a] = FILES.map(|f| read_json(&dir.join(f)));
    let i = Arc::new(Index::build(&c, &p, &a));
    *held = Some((stamp, i.clone()));
    i
}

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/rank", post(items))
        .route("/rank/similar", post(similar))
        .route("/rank/agents", post(agents))
        .route("/rank/source", get(source))
}

/// `YYYY-MM-DD` (UTC) of a time in milliseconds.
pub fn day_of(now_ms: i64) -> String {
    crate::db::iso(now_ms.div_euclid(1000))[..10].to_string()
}

/// Whose records an answer is made from: the signed-in account's, unless it ranks on its own
/// devices (then only what it follows is here); a visitor's are empty.
async fn records_of(app: &Arc<App>, who: &Visitor) -> ApiResult<crate::records::Records> {
    match &who.0 {
        Some(auth) => crate::records::load(app, &auth.address).await,
        None => Ok(Default::default()),
    }
}

fn lang_of(l: Option<&str>) -> ApiResult<&str> {
    match l.unwrap_or("zh") {
        "zh" => Ok("zh"),
        // Titles are kept in Chinese and English; the other languages are read in English.
        l if crate::consts::lang_of(l).is_some() => Ok("en"),
        _ => Err(ApiError::form(crate::notify::LANG_FORM)),
    }
}

fn ids_ok(ids: &Option<Vec<String>>) -> ApiResult<()> {
    if ids.as_ref().is_some_and(|i| i.len() > IDS_MAX) {
        return Err(ApiError::form(format!("at most {IDS_MAX} ids")));
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemsReq {
    ids: Option<Vec<String>>,
    mode: Option<String>,
    query: Option<String>,
    lang: Option<String>,
}

/// `{ids?, mode?, query?, lang?}` → `{now, day, ids}`: the named items (all of them when
/// none are named) in order.
async fn items(State(app): State<Arc<App>>, who: Visitor, WideJson(req): WideJson<ItemsReq>) -> ApiResult<Json<Value>> {
    let mode = Mode::parse(req.mode.as_deref().unwrap_or("local")).ok_or_else(|| ApiError::form("mode is local, latest, priceUp or priceDn"))?;
    let lang = lang_of(req.lang.as_deref())?;
    ids_ok(&req.ids)?;
    let query = req.query.unwrap_or_default();
    if query.chars().count() > QUERY_MAX {
        return Err(ApiError::form(format!("query is at most {QUERY_MAX} characters")));
    }
    let rec = records_of(&app, &who).await?;
    let index = index(&app);
    let now = crate::db::now() * 1000;
    let day = day_of(now);
    let picked = index.pick(lang, req.ids.as_deref());
    let out = rank::rank(
        &picked,
        &Ctx {
            mode,
            hist: &rec.hist,
            now,
            day: &day,
            query: &query,
        },
    );
    Ok(Json(json!({ "now": now, "day": day, "ids": out.iter().map(|x| &x.id).collect::<Vec<_>>() })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SimilarReq {
    id: String,
    ids: Option<Vec<String>>,
    n: Option<usize>,
    lang: Option<String>,
}

/// `{id, ids?, n?, lang?}` → `{now, day, ids}`: items like `id` among the named ones.
async fn similar(State(app): State<Arc<App>>, who: Visitor, WideJson(req): WideJson<SimilarReq>) -> ApiResult<Json<Value>> {
    let lang = lang_of(req.lang.as_deref())?;
    ids_ok(&req.ids)?;
    let rec = records_of(&app, &who).await?;
    let index = index(&app);
    let item = index.item(&req.id).ok_or_else(|| ApiError::not_found("no such item in the catalog"))?;
    let now = crate::db::now() * 1000;
    let day = day_of(now);
    let picked = index.pick(lang, req.ids.as_deref());
    let ctx = Ctx {
        mode: Mode::Local,
        hist: &rec.hist,
        now,
        day: &day,
        query: "",
    };
    let out = rank::similar(item, &picked, &ctx, req.n.unwrap_or(10).min(50));
    Ok(Json(json!({ "now": now, "day": day, "ids": out.iter().map(|x| &x.id).collect::<Vec<_>>() })))
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, default)]
struct AgentsReq {
    platforms: Vec<String>,
    country: Option<String>,
    scope: Option<String>,
}

/// `{platforms?, country?, scope?}` → `{now, day, accounts}`: the buying agents that fit, in order.
async fn agents(State(app): State<Arc<App>>, who: Visitor, WideJson(req): WideJson<AgentsReq>) -> ApiResult<Json<Value>> {
    if req.platforms.len() > 32 || req.scope.as_deref().is_some_and(|s| !matches!(s, "" | "home" | "abroad")) {
        return Err(ApiError::form("scope is home or abroad; at most 32 platforms"));
    }
    let rec = records_of(&app, &who).await?;
    let index = index(&app);
    let now = crate::db::now() * 1000;
    let day = day_of(now);
    let ctx = AgentCtx {
        day: &day,
        now,
        platforms: &req.platforms,
        country: req.country.as_deref(),
        scope: req.scope.as_deref(),
        follow: &rec.follow,
        hist: &rec.hist,
    };
    let out = rank::rank_agents(&index.agents, &ctx);
    Ok(Json(
        json!({ "now": now, "day": day, "accounts": out.iter().map(|a| &a.account).collect::<Vec<_>>() }),
    ))
}

/// The ranking code this program was built from, as text.
async fn source(headers: HeaderMap) -> Response {
    let tag = crate::crypto::sha256(SOURCE.as_bytes())[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let etag = HeaderValue::from_str(&format!("\"{tag}\"")).unwrap_or(HeaderValue::from_static("\"0\""));
    let mut res = if headers.get(header::IF_NONE_MATCH).is_some_and(|v| v.as_bytes() == etag.as_bytes()) {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], SOURCE).into_response()
    };
    res.headers_mut().insert(header::ETAG, etag);
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    res
}

pub const CLI_HELP: &str = "akhuzan-market rank --catalog <catalog.json> [--profiles <profiles.json>] [--records <records.json>]
                    [--mode local|latest|priceUp|priceDn] [--query <words>] [--lang zh|en] [--now <milliseconds>] [--ids <id,id,…>]
akhuzan-market rank --agents <agents.json> [--records <records.json>] [--platform <id>]... [--country <CC>] [--scope home|abroad] [--now <milliseconds>]

Works the site's order out again from its public files, one id (or one agent account) a line.
The files are the site's /data/catalog.json, /data/profiles.json and /data/agents.json; the
records are what GET /api/me/records answers for your account (leave them out for a visitor);
--now is the `now` the site's answer carried (the present when left out). Needs no config.";

/// `akhuzan-market rank …`: the order, printed.
pub fn run_cli(args: &[String]) -> Result<()> {
    let mut opt: HashMap<&str, String> = HashMap::new();
    let mut platforms: Vec<String> = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "help" | "-h" | "--help" => {
                println!("{CLI_HELP}");
                return Ok(());
            }
            "--platform" => platforms.push(it.next().context("--platform needs a platform id")?.clone()),
            k @ ("--catalog" | "--profiles" | "--agents" | "--records" | "--mode" | "--query" | "--lang" | "--now" | "--ids" | "--country" | "--scope") => {
                opt.insert(k, it.next().with_context(|| format!("{k} needs a value"))?.clone());
            }
            other => bail!("unknown argument {other}\n\n{CLI_HELP}"),
        }
    }
    let file = |k: &str| -> Result<Value> {
        match opt.get(k) {
            None => Ok(Value::Null),
            Some(p) => serde_json::from_slice(&std::fs::read(p).with_context(|| format!("reading {p}"))?).with_context(|| format!("{p} is not JSON")),
        }
    };
    let rec: crate::records::Records = match opt.get("--records") {
        None => Default::default(),
        Some(p) => serde_json::from_value(file("--records")?).with_context(|| format!("{p} is not a records file"))?,
    };
    let hist: &[Event] = &rec.hist;
    let now: i64 = match opt.get("--now") {
        Some(n) => n.parse().context("--now is a time in milliseconds")?,
        None => crate::db::now() * 1000,
    };
    let day = day_of(now);
    if opt.contains_key("--agents") {
        let index = Index::build(&Value::Null, &Value::Null, &file("--agents")?);
        let ctx = AgentCtx {
            day: &day,
            now,
            platforms: &platforms,
            country: opt.get("--country").map(String::as_str),
            scope: opt.get("--scope").map(String::as_str),
            follow: &rec.follow,
            hist,
        };
        for a in rank::rank_agents(&index.agents, &ctx) {
            println!("{}", a.account);
        }
        return Ok(());
    }
    if !opt.contains_key("--catalog") {
        bail!("give --catalog or --agents\n\n{CLI_HELP}");
    }
    let index = Index::build(&file("--catalog")?, &file("--profiles")?, &Value::Null);
    let mode = Mode::parse(opt.get("--mode").map_or("local", String::as_str)).context("--mode is local, latest, priceUp or priceDn")?;
    let lang = match opt.get("--lang").map_or("zh", String::as_str) {
        l @ ("zh" | "en") => l,
        _ => bail!("--lang is zh or en"),
    };
    let ids: Option<Vec<String>> = opt
        .get("--ids")
        .map(|s| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect());
    let picked = index.pick(lang, ids.as_deref());
    let query = opt.get("--query").cloned().unwrap_or_default();
    for x in rank::rank(
        &picked,
        &Ctx {
            mode,
            hist,
            now,
            day: &day,
            query: &query,
        },
    ) {
        println!("{}", x.id);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The behaviour of akhuzan.rank/1, frozen from the browser code this port replaced:
    /// the catalog as ranking reads it, and every order.
    #[test]
    fn vectors() {
        let v: Value = serde_json::from_str(include_str!("../tests/fixtures/rank-vectors.json")).unwrap();
        let index = Index::build(&v["catalog"], &v["profiles"], &json!({ "agents": v["agents"] }));
        for lang in ["zh", "en"] {
            let want: Vec<Item> = serde_json::from_value(v["slim"][lang].clone()).unwrap();
            assert_eq!(index.items(lang), &want[..], "the {lang} catalog as ranking reads it");
        }
        let hists: HashMap<String, Vec<Event>> = serde_json::from_value(v["hists"].clone()).unwrap();
        let strs = |x: &Value| -> Vec<String> { serde_json::from_value(x.clone()).unwrap_or_default() };
        let mut n = 0;
        for c in v["cases"].as_array().unwrap() {
            let (name, hist) = (c["name"].as_str().unwrap(), &hists[c["hist"].as_str().unwrap()]);
            let (now, day) = (c["now"].as_i64().unwrap(), c["day"].as_str().unwrap());
            let lang = c["lang"].as_str().unwrap_or("zh");
            let ids: Option<Vec<String>> = (!c["ids"].is_null()).then(|| strs(&c["ids"]));
            let got: Vec<String> = match c["kind"].as_str().unwrap() {
                "rank" => {
                    let ctx = Ctx {
                        mode: Mode::parse(c["mode"].as_str().unwrap()).unwrap(),
                        hist,
                        now,
                        day,
                        query: c["query"].as_str().unwrap(),
                    };
                    rank::rank(&index.pick(lang, ids.as_deref()), &ctx).iter().map(|x| x.id.clone()).collect()
                }
                "similar" => {
                    let ctx = Ctx {
                        mode: Mode::Local,
                        hist,
                        now,
                        day,
                        query: "",
                    };
                    let item = index.item(c["id"].as_str().unwrap()).unwrap();
                    rank::similar(item, &index.pick(lang, ids.as_deref()), &ctx, c["n"].as_u64().unwrap() as usize)
                        .iter()
                        .map(|x| x.id.clone())
                        .collect()
                }
                "agents" => {
                    let (platforms, follow) = (strs(&c["platforms"]), strs(&c["follow"]));
                    let ctx = AgentCtx {
                        day,
                        now,
                        platforms: &platforms,
                        country: c["country"].as_str(),
                        scope: c["scope"].as_str(),
                        follow: &follow,
                        hist,
                    };
                    rank::rank_agents(&index.agents, &ctx).iter().map(|a| a.account.clone()).collect()
                }
                k => panic!("unknown kind {k}"),
            };
            assert_eq!(got, strs(&c["want"]), "{name}");
            n += 1;
        }
        assert!(n >= 60, "only {n} cases ran");
    }

    #[test]
    fn days_and_short_names() {
        assert_eq!(day_of(1_797_768_000_000), "2026-12-20");
        assert_eq!(short("0x57d92e920699030b3084379239ba8add5c3eef5a"), "0x57d92e…3eef5a");
        assert_eq!(short("abc"), "abc");
    }
}
