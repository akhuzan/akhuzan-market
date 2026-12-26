//! `akhuzan-market verify --catalog <file|url> [--images]` (spec §十 核对): read the chains
//! again up to the heads the catalog names, into a scratch database, derive the catalog
//! with the moderation results of the reviews.json published beside it and the buyer
//! reviews and pictures the catalog itself lists, and compare the bytes.

use anyhow::{anyhow, bail, Context, Result};
use image::{ImageFormat, ImageReader};
use rusqlite::params;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;

use crate::config::Config;
use crate::crypto::{hex_encode, random, sha256};
use crate::db::{self, Store};
use crate::derive;
use crate::index::{Follower, Net};
use crate::publish::to_bytes;
use crate::rpc::http_client;

pub const USAGE: &str = "akhuzan-market verify --catalog <file or URL> [--images]";

/// Where the catalog came from: the published files beside it are found the same way.
enum Source {
    File(PathBuf),
    Url(String),
}

impl Source {
    fn parse(s: &str) -> Source {
        if s.starts_with("https://") || s.starts_with("http://") {
            Source::Url(s.to_string())
        } else {
            Source::File(PathBuf::from(s))
        }
    }

    /// A file beside the catalog.
    fn sibling(&self, name: &str) -> Source {
        match self {
            Source::File(p) => Source::File(p.with_file_name(name)),
            Source::Url(u) => Source::Url(match u.rsplit_once('/') {
                Some((base, _)) => format!("{base}/{name}"),
                None => name.to_string(),
            }),
        }
    }

    /// An item picture: /img/<sha>.jpg of the site, or ../img/ beside a catalog file
    /// (the server's data directory keeps public/ and img/ side by side).
    fn picture(&self, sha: &str) -> Source {
        match self {
            Source::File(p) => {
                let dir = p.parent().and_then(|d| d.parent()).map(PathBuf::from).unwrap_or_default();
                Source::File(dir.join("img").join(format!("{sha}.jpg")))
            }
            Source::Url(u) => {
                let origin = u
                    .split_once("://")
                    .map(|(s, r)| format!("{s}://{}", r.split('/').next().unwrap_or("")))
                    .unwrap_or_default();
                Source::Url(format!("{origin}/img/{sha}.jpg"))
            }
        }
    }

    async fn fetch(&self, http: &reqwest::Client) -> Result<Vec<u8>> {
        match self {
            Source::File(p) => std::fs::read(p).with_context(|| format!("reading {}", p.display())),
            Source::Url(u) => {
                let res = http.get(u).send().await.with_context(|| format!("fetching {u}"))?;
                if !res.status().is_success() {
                    bail!("fetching {u}: HTTP {}", res.status());
                }
                Ok(res.bytes().await.with_context(|| format!("reading {u}"))?.to_vec())
            }
        }
    }
}

/// A scratch directory removed when dropped.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_dir_all(&self.0) {
            tracing::warn!("removing {}: {e}", self.0.display());
        }
    }
}

/// The path of the first difference between two JSON values, with both sides.
pub fn first_difference(a: &Value, b: &Value, path: &str) -> Option<(String, String, String)> {
    let show = |v: &Value| {
        let s = v.to_string();
        if s.chars().count() > 120 {
            format!("{}…", s.chars().take(120).collect::<String>())
        } else {
            s
        }
    };
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let keys: std::collections::BTreeSet<&String> = x.keys().chain(y.keys()).collect();
            for k in keys {
                let p = if path.is_empty() { k.clone() } else { format!("{path}.{k}") };
                match (x.get(k), y.get(k)) {
                    (Some(u), Some(v)) => {
                        if let Some(d) = first_difference(u, v, &p) {
                            return Some(d);
                        }
                    }
                    (u, v) => return Some((p, u.map(show).unwrap_or("(absent)".into()), v.map(show).unwrap_or("(absent)".into()))),
                }
            }
            None
        }
        (Value::Array(x), Value::Array(y)) => {
            for i in 0..x.len().max(y.len()) {
                let p = format!("{path}[{i}]");
                match (x.get(i), y.get(i)) {
                    (Some(u), Some(v)) => {
                        if let Some(d) = first_difference(u, v, &p) {
                            return Some(d);
                        }
                    }
                    (u, v) => return Some((p, u.map(show).unwrap_or("(absent)".into()), v.map(show).unwrap_or("(absent)".into()))),
                }
            }
            None
        }
        _ if a == b => None,
        _ => Some((if path.is_empty() { "(root)".into() } else { path.to_string() }, show(a), show(b))),
    }
}

pub fn parse_args(args: &[String]) -> Result<(String, bool)> {
    let mut catalog = None;
    let mut images = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--catalog" => catalog = Some(it.next().context("--catalog needs a file or URL")?.clone()),
            "--images" => images = true,
            other => bail!("unknown argument {other}\n\n{USAGE}"),
        }
    }
    Ok((catalog.ok_or_else(|| anyhow!("{USAGE}"))?, images))
}

/// Re-derive and compare. Ok(true): identical (and every picture checked, with --images).
pub async fn run(cfg: &Config, catalog_src: &str, check_images: bool) -> Result<bool> {
    let src = Source::parse(catalog_src);
    let http = http_client(std::time::Duration::from_secs(60))?;
    let given = src.fetch(&http).await?;
    let catalog: Value = serde_json::from_slice(&given).context("the catalog is not JSON")?;
    if catalog["format"] != "akhuzan.market.catalog/1" {
        bail!("not an akhuzan.market.catalog/1 document");
    }
    let reviews: Value = serde_json::from_slice(&src.sibling("reviews.json").fetch(&http).await?).context("reviews.json is not JSON")?;
    // The stop list published beside it: stopped addresses show nothing in the catalog.
    let stops: Value = serde_json::from_slice(&src.sibling("stops.json").fetch(&http).await?).context("stops.json is not JSON")?;

    let mut heads: BTreeMap<u64, u64> = BTreeMap::new();
    for (k, v) in catalog["heads"].as_object().ok_or_else(|| anyhow!("the catalog has no heads"))? {
        let id: u64 = k.parse().with_context(|| format!("heads key {k}"))?;
        let block = v["block"].as_u64().ok_or_else(|| anyhow!("heads.{k}.block is not a block number"))?;
        heads.insert(id, block);
    }
    let configured: Vec<u64> = cfg.chains.iter().map(|c| c.id).collect();
    let named: Vec<u64> = heads.keys().copied().collect();
    let mut sorted = configured.clone();
    sorted.sort_unstable();
    if sorted != named {
        bail!("the catalog has heads for chains {named:?}; this config reads {configured:?}. Verify with the config the catalog was made with");
    }

    let dir = std::env::temp_dir().join(format!("akhuzan-verify-{}", hex_encode(&random::<8>()?)));
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    let scratch = Scratch(dir);
    let store = Store::open(&scratch.0.join("verify.db"), 2)?;
    for c in &cfg.chains {
        let block = heads[&c.id];
        println!("chain {} ({}): reading up to block {block}", c.key, c.id);
        let net = Arc::new(Net::new(c)?);
        let (a, b) = crate::index::chain_ids(&net).await?;
        if a != c.id || b != c.id {
            bail!("chains.{}: the endpoints answer chain ids {a} and {b}, the config says {}", c.key, c.id);
        }
        let mut f = Follower::new(c.clone(), net);
        f.round(&store, cfg, Some(block)).await.with_context(|| format!("reading chain {}", c.key))?;
    }

    let rows = reviews["reviews"].as_array().cloned().unwrap_or_default();
    store
        .write(move |c| {
            let tx = c.transaction()?;
            for r in &rows {
                let s = |k: &str| r[k].as_str().unwrap_or("").to_string();
                let at = db::parse_iso(&s("at")).ok_or_else(|| anyhow!("reviews.json: {} has no valid time", s("key")))?;
                let codes: Vec<String> = r["codes"]
                    .as_array()
                    .map(|c| c.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                    .unwrap_or_default();
                tx.execute(
                    "INSERT OR REPLACE INTO reviews (key, seller, item, status, codes, note, at) VALUES (?,?,?,?,?,?,?)",
                    params![s("key"), s("seller"), s("item"), s("result"), codes.join(","), s("note"), at],
                )?;
            }
            for s in stops["stops"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
                let a = s["address"].as_str().ok_or_else(|| anyhow!("stops.json: an entry has no address"))?;
                tx.execute("INSERT OR REPLACE INTO stops (address, note, at) VALUES (?,'',0)", [a])?;
            }
            tx.commit()?;
            Ok::<_, anyhow::Error>(())
        })
        .await?;

    // Pictures and buyer reviews as the catalog lists them.
    let mut pictures: HashMap<String, (u32, u32)> = HashMap::new();
    let mut buyer_reviews: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for it in catalog["items"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        for im in it["images"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            if let (Some(sha), Some(w), Some(h)) = (im["sha256"].as_str(), im["w"].as_u64(), im["h"].as_u64()) {
                pictures.insert(sha.to_string(), (w as u32, h as u32));
            }
        }
        if let (Some(id), Some(rs)) = (it["id"].as_str(), it["reviews"].as_array()) {
            if !rs.is_empty() {
                buyer_reviews.insert(id.to_string(), rs.clone());
            }
        }
    }
    // The referrers the catalog lists: who is listed is the operator's word, like its reviews
    // and stops; what follows from it (each seller's referrer) is derived and compared.
    let listed: Vec<crate::config::Referrer> = catalog["referrers"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .map(|r| crate::config::Referrer {
            address: r["address"].as_str().unwrap_or("").to_string(),
            name: r["name"].as_str().unwrap_or("").to_string(),
            declarations: r["declarations"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or(&[])
                .iter()
                .map(|d| crate::config::Declaration {
                    chain: d["chain"].as_u64().unwrap_or(0),
                    id: d["id"].as_str().unwrap_or("").to_string(),
                    bps: d["bps"].as_u64().unwrap_or(0) as u32,
                    client_days: d["clientDays"].as_u64().unwrap_or(0) as u32,
                    from: d["from"].as_str().unwrap_or("").to_string(),
                    until: d["until"].as_str().unwrap_or("").to_string(),
                })
                .collect(),
        })
        .collect();
    let c2 = cfg.clone();
    let pics = pictures.clone();
    let given_sellers = catalog["sellers"].clone();
    let snap = store
        .read(move |c| {
            let mut inp = derive::load(c)?;
            inp.images = pics;
            inp.buyer_reviews = buyer_reviews;
            inp.referrers = listed;
            // Which keys are one account's is the operator's word too: the link is made on the
            // site. What each key sold, and how it ended, is derived and compared.
            for s in given_sellers.as_array().map(Vec::as_slice).unwrap_or(&[]) {
                if let Some(a) = s["account"].as_str() {
                    let keys = s["keys"].as_array().map(Vec::as_slice).unwrap_or(&[]).iter().filter_map(Value::as_str);
                    if s["keys"].as_array().is_some_and(|l| l.len() > 1) {
                        inp.keys.entry(a.to_string()).or_default().extend(keys.map(str::to_string));
                    }
                }
            }
            Ok::<_, anyhow::Error>(derive::derive(&c2, &inp))
        })
        .await?;
    let derived = to_bytes(&snap.catalog);
    let items = snap.catalog["items"].as_array().map(Vec::len).unwrap_or(0);
    let mut ok = true;
    if derived == given {
        println!("catalog: identical, byte for byte ({} bytes, {items} items)", given.len());
    } else {
        ok = false;
        println!("catalog: DIFFERS from what the chain gives");
        match first_difference(&catalog, &snap.catalog, "") {
            Some((path, published, chain)) => {
                println!("  first difference at {path}");
                println!("    published: {published}");
                println!("    derived:   {chain}");
            }
            None => println!("  the same values, serialised differently"),
        }
    }

    if check_images {
        let mut bad = 0;
        for (sha, (w, h)) in &pictures {
            let res = src.picture(sha).fetch(&http).await;
            let why = match res {
                Err(e) => Some(format!("{e:#}")),
                Ok(bytes) if hex_encode(&sha256(&bytes)) != *sha => Some("its SHA-256 differs".into()),
                Ok(bytes) => match ImageReader::with_format(Cursor::new(&bytes), ImageFormat::Jpeg).into_dimensions() {
                    Ok((iw, ih)) if (iw, ih) == (*w, *h) => None,
                    Ok((iw, ih)) => Some(format!("it is {iw}×{ih}, the catalog says {w}×{h}")),
                    Err(_) => Some("it does not decode as JPEG".into()),
                },
            };
            if let Some(why) = why {
                bad += 1;
                println!("  picture {sha}: {why}");
            }
        }
        if bad == 0 {
            println!("pictures: {} checked, every SHA-256 and size matches", pictures.len());
        } else {
            ok = false;
            println!("pictures: {bad} of {} fail", pictures.len());
        }
    }
    drop(store);
    drop(scratch);
    Ok(ok)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn differences() {
        let a = json!({"items": [{"id": "x", "title": "a"}], "z": 1});
        let b = json!({"items": [{"id": "x", "title": "b"}], "z": 1});
        assert_eq!(first_difference(&a, &b, "").unwrap().0, "items[0].title");
        assert_eq!(first_difference(&a, &a, ""), None);
        let c = json!({"items": [], "z": 1});
        assert_eq!(first_difference(&a, &c, "").unwrap().0, "items[0]");
    }

    #[test]
    fn sources() {
        let u = Source::parse("https://m.example/data/catalog.json");
        assert!(matches!(u.sibling("reviews.json"), Source::Url(ref s) if s == "https://m.example/data/reviews.json"));
        assert!(matches!(u.picture("ab"), Source::Url(ref s) if s == "https://m.example/img/ab.jpg"));
        let f = Source::parse("/srv/data/public/catalog.json");
        assert!(matches!(f.picture("ab"), Source::File(ref p) if p == &PathBuf::from("/srv/data/img/ab.jpg")));
    }
}
