//! The public data files under <data_dir>/public (spec §十): serialised one way only
//! (object keys in byte order, two-space indent, UTF-8 as is, a final newline), written
//! through a temporary file and a rename, and only when their bytes change.

use anyhow::{Context, Result};
use rusqlite::Connection;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use crate::app::App;
use crate::db::iso;
use crate::derive::{ReviewRow, Snapshot};
use crate::images::write_atomic;

/// The one serialisation of every published file. serde_json's map keeps keys in byte
/// order (no `preserve_order` feature anywhere in the build) and writes non-ASCII as is.
pub fn to_bytes(v: &Value) -> Vec<u8> {
    let mut out = serde_json::to_vec_pretty(v).unwrap_or_default();
    out.push(b'\n');
    out
}

/// The catalog with its heads blanked: what decides whether the catalog changed. Heads
/// move every round; a catalog that is otherwise the same stays on disk with the heads it
/// was derived at, which re-derive to the same bytes.
pub fn catalog_core(catalog: &Value) -> Vec<u8> {
    let mut c = catalog.clone();
    c["heads"] = json!({});
    to_bytes(&c)
}

pub fn reviews_json(rows: &[ReviewRow]) -> Value {
    let mut rows: Vec<&ReviewRow> = rows.iter().filter(|r| r.status == "pass" || r.status == "reject").collect();
    rows.sort_by(|a, b| a.key.cmp(&b.key));
    let list: Vec<Value> = rows
        .iter()
        .map(|r| json!({"key": r.key, "seller": r.seller, "item": r.item, "result": r.status, "codes": r.codes, "note": r.note, "at": iso(r.at)}))
        .collect();
    json!({"format": "akhuzan.market.reviews/1", "reviews": list})
}

/// Every ruling on a market order, newest first (spec §十): what was decided and where it is
/// anchored on chain. The judgment's text is the guild's to publish, at `guild`.
pub fn rulings_json(cfg: &crate::config::Config, snap: &Snapshot) -> Value {
    let mut rows: Vec<(&crate::derive::Order, &crate::derive::Ruling)> = snap.orders.iter().filter_map(|o| Some((o, o.ruling.as_ref()?))).collect();
    rows.sort_by(|a, b| (b.1.time, b.0.chain, &b.0.instance).cmp(&(a.1.time, a.0.chain, &a.0.instance)));
    let list: Vec<Value> = rows
        .iter()
        .map(|(o, r)| {
            json!({
                "chain": o.chain, "order": o.instance, "caseId": o.case_id, "item": o.item, "title": if o.hidden { "" } else { o.title.as_str() }, "hidden": o.hidden, "seller": o.seller,
                "price": crate::num::price(&o.amount, crate::consts::DECIMALS), "rung": r.rung, "refundBps": o.refund_bps,
                "entryId": r.entry_id, "tx": r.tx, "block": r.block, "at": iso(r.time),
            })
        })
        .collect();
    json!({"format": "akhuzan.market.rulings/1", "guild": cfg.guild.rulings_url, "rulings": list})
}

/// The public profile of each shop account: an account a catalog seller names on chain and
/// that names that seller key back. `sellers` lists the keys the two-way naming holds for;
/// a seller key that names an account without being named back gets nothing of its profile.
pub fn profiles_json(c: &Connection, catalog: &Value) -> Result<Value> {
    let mut named: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for s in catalog["sellers"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        if let (Some(a), Some(k)) = (s["account"].as_str(), s["address"].as_str()) {
            if crate::accounts::bound(c, a, k)? {
                named.entry(a.to_string()).or_default().insert(k.to_string());
            }
        }
    }
    let mut out = Map::new();
    for (a, sellers) in named {
        if let Some(acc) = crate::accounts::load(c, &a)? {
            // Keys changed before, each with the one that followed it, where the shop sold with them.
            let sold = |k: &str| {
                let l = catalog["sellers"].as_array().map(Vec::as_slice).unwrap_or(&[]);
                l.iter()
                    .any(|s| s["account"] == a.as_str() && s["keys"].as_array().is_some_and(|l| l.iter().any(|x| x == k)))
            };
            let changed: Vec<_> = crate::keys::lineage(c, &a)?.into_iter().filter(|(old, ..)| sold(old)).collect();
            out.insert(
                a,
                json!({"lineage": crate::keys::lineage_json(&changed), "nickname": acc.nickname, "bio": acc.bio, "city": acc.city, "avatar": acc.avatar_url(), "sellers": sellers, "returns": crate::shop::returns_json(c, &acc.address)?}),
            );
        }
    }
    Ok(json!({"format": "akhuzan.market.profiles/1", "accounts": out}))
}

/// One line per item for search; `shop` is the shop account's nickname.
pub fn search_json(catalog: &Value, profiles: &Value) -> Value {
    let accounts: HashMap<&str, &str> = catalog["sellers"]
        .as_array()
        .map(|s| s.iter().filter_map(|x| Some((x["address"].as_str()?, x["account"].as_str()?))).collect())
        .unwrap_or_default();
    let items: Vec<Value> = catalog["items"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|it| {
                    let seller = it["seller"].as_str().unwrap_or("");
                    let shop = accounts
                        .get(seller)
                        .and_then(|a| profiles["accounts"][*a]["nickname"].as_str())
                        .unwrap_or("");
                    json!({"id": it["id"], "title": it["title"], "category": it["category"], "sub": it["sub"], "price": it["price"], "seller": seller, "shop": shop})
                })
                .collect()
        })
        .unwrap_or_default();
    json!({"format": "akhuzan.market.search/1", "items": items})
}

/// `items/<id>.json` bodies: the catalog's item and its seller.
pub fn item_files(catalog: &Value) -> BTreeMap<String, Value> {
    let sellers: HashMap<&str, &Value> = catalog["sellers"]
        .as_array()
        .map(|s| s.iter().filter_map(|x| Some((x["address"].as_str()?, x))).collect())
        .unwrap_or_default();
    let mut out = BTreeMap::new();
    for it in catalog["items"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        let (Some(id), Some(seller)) = (it["id"].as_str(), it["seller"].as_str()) else {
            continue;
        };
        // The id names a file: only the characters item ids are made of.
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
            tracing::warn!("an item id that cannot name a file is left out of items/");
            continue;
        }
        let s = sellers.get(seller).map(|v| (*v).clone()).unwrap_or(Value::Null);
        out.insert(id.to_string(), json!({"format": "akhuzan.market.item/1", "item": it, "seller": s}));
    }
    out
}

/// The writer's memory of what is on disk, so unchanged files are not rewritten.
#[derive(Default)]
pub struct Disk {
    core: Option<Vec<u8>>,
    files: HashMap<PathBuf, Vec<u8>>,
}

impl Disk {
    /// Write `bytes` to `path` unless it already holds them. Returns whether it wrote.
    pub fn put(&mut self, path: &Path, bytes: Vec<u8>) -> Result<bool> {
        let same = match self.files.get(path) {
            Some(b) => *b == bytes,
            None => std::fs::read(path).ok().as_deref() == Some(bytes.as_slice()),
        };
        if !same {
            write_atomic(path, &bytes)?;
        }
        self.files.insert(path.to_path_buf(), bytes);
        Ok(!same)
    }

    /// The catalog, written when anything but its heads changed.
    pub fn put_catalog(&mut self, dir: &Path, catalog: &Value) -> Result<bool> {
        let core = catalog_core(catalog);
        let path = dir.join("catalog.json");
        if self.core.as_ref() == Some(&core) && path.exists() {
            return Ok(false);
        }
        let on_disk = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        if self.core.is_none() && on_disk.as_ref().map(catalog_core) == Some(core.clone()) {
            // Same catalog as left by the last run: keep it with its heads.
            self.core = Some(core);
            return Ok(false);
        }
        write_atomic(&path, &to_bytes(catalog))?;
        self.core = Some(core);
        Ok(true)
    }

    /// Make `items/` hold exactly these files.
    pub fn put_items(&mut self, dir: &Path, files: &BTreeMap<String, Value>) -> Result<usize> {
        let items = dir.join("items");
        std::fs::create_dir_all(&items).with_context(|| format!("creating {}", items.display()))?;
        let mut wrote = 0;
        for (id, v) in files {
            if self.put(&items.join(format!("{id}.json")), to_bytes(v))? {
                wrote += 1;
            }
        }
        for e in std::fs::read_dir(&items).with_context(|| format!("listing {}", items.display()))? {
            let p = e?.path();
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
            if p.extension().and_then(|x| x.to_str()) == Some("json") && !files.contains_key(&stem) {
                std::fs::remove_file(&p).with_context(|| format!("removing {}", p.display()))?;
                self.files.remove(&p);
                wrote += 1;
            }
        }
        Ok(wrote)
    }
}

/// Write every derived file of a ready snapshot. Returns how many files changed.
pub fn publish(app: &App, c: &Connection, disk: &mut Disk, snap: &Snapshot, reviews: &[ReviewRow]) -> Result<usize> {
    let dir = app.cfg.public_dir();
    let mut n = 0;
    if disk.put_catalog(&dir, &snap.catalog)? {
        n += 1;
    }
    let profiles = profiles_json(c, &snap.catalog)?;
    let search = search_json(&snap.catalog, &profiles);
    // profiles.json before search.json, which shows its names: a reader never finds a shop
    // name in the index that the profiles do not have yet.
    for (name, v) in [
        ("reviews.json", reviews_json(reviews)),
        ("rulings.json", rulings_json(&app.cfg, snap)),
        ("profiles.json", profiles),
        ("search.json", search),
        ("agents.json", crate::agents::agents_json(c, snap)?),
        ("stops.json", crate::agents::stops_json(c, Some(snap))?),
        ("stock.json", crate::stock::stock_json(c)?),
    ] {
        if disk.put(&dir.join(name), to_bytes(&v))? {
            n += 1;
        }
    }
    n += disk.put_items(&dir, &item_files(&snap.catalog))?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialisation_is_fixed() {
        let v = json!({"b": 1, "a": {"z": "圣山", "y": [1, {"d": null, "c": true}]}, "B": "\u{1}"});
        let s = String::from_utf8(to_bytes(&v)).unwrap();
        assert_eq!(
            s,
            "{\n  \"B\": \"\\u0001\",\n  \"a\": {\n    \"y\": [\n      1,\n      {\n        \"c\": true,\n        \"d\": null\n      }\n    ],\n    \"z\": \"圣山\"\n  },\n  \"b\": 1\n}\n"
        );
    }
}
