//! The market's Android app (spec §5.6.1): reminders it fetches for itself, and the file that
//! tells Android which app the site's links open in.
//!
//! The app takes no push from anybody: every quarter of an hour or so it asks for the reminders
//! left for this device. It asks with a key of the device's own, which reads reminders and
//! nothing else; signing in stays in the pages.
use std::sync::Arc;

use axum::extract::State;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::app::App;
use crate::auth::Auth;
use crate::crypto::{hex_encode, random, sha256};
use crate::db;
use crate::error::{ApiError, ApiResult, JsonBody};

/// The Android package of the app.
pub const PACKAGE: &str = "xyz.akhuzanmarket.app";
/// Devices an account may have; one more pushes out the one unheard of longest.
const DEVICES_MAX: i64 = 5;
/// A reminder nobody fetched is dropped after this long, and a device that never asks after `GONE`.
const KEEP: i64 = 3 * 86_400;
const GONE: i64 = 90 * 86_400;
/// Reminders handed over at once.
const BATCH: i64 = 20;

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/me/app", post(join).delete(leave)).route("/app/notes", post(notes))
}

fn key(device: &str) -> Option<[u8; 32]> {
    (device.len() == 64 && device.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())).then(|| Sha256::digest(device.as_bytes()).into())
}

pub fn count(c: &Connection, account: &str) -> rusqlite::Result<i64> {
    c.query_row("SELECT COUNT(*) FROM app_devices WHERE account = ?", [account], |r| r.get(0))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JoinReq {
    #[serde(default)]
    lang: String,
    /// The key this device had before, given up for the new one.
    #[serde(default)]
    was: Option<String>,
}

async fn join(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<JoinReq>) -> ApiResult<Json<Value>> {
    let lang = crate::consts::lang_of(&req.lang).ok_or_else(|| ApiError::form(crate::notify::LANG_FORM))?;
    let device = hex_encode(&random::<32>()?);
    let (account, now, hash) = (auth.address, db::now(), key(&device).expect("64 digits"));
    let was = req.was.as_deref().and_then(key);
    app.store
        .write(move |c| {
            let tx = c.transaction()?;
            if let Some(w) = was {
                drop_device(&tx, &w)?;
            }
            tx.execute(
                "INSERT INTO app_devices (device, account, lang, created_at, seen_at) VALUES (?,?,?,?,?)",
                params![hash, account, lang, now, now],
            )?;
            // The one just added always stays, also when others were seen within the same second.
            let over: Vec<Vec<u8>> = tx
                .prepare("SELECT device FROM app_devices WHERE account = ? ORDER BY device = ? DESC, seen_at DESC, created_at DESC, device LIMIT -1 OFFSET ?")?
                .query_map(params![account, hash, DEVICES_MAX], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            for d in over {
                drop_device(&tx, &d)?;
            }
            tx.commit()?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(json!({"device": device})))
}

fn drop_device(c: &Connection, device: &[u8]) -> rusqlite::Result<()> {
    c.execute("DELETE FROM app_notes WHERE device = ?", [device])?;
    c.execute("DELETE FROM app_devices WHERE device = ?", [device])?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LeaveReq {
    device: String,
}

async fn leave(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<LeaveReq>) -> ApiResult<Json<Value>> {
    let account = auth.address;
    let hash = key(&req.device);
    let left = app
        .store
        .write(move |c| {
            if let Some(h) = hash {
                let mine: Option<bool> = c
                    .query_row("SELECT 1 FROM app_devices WHERE device = ? AND account = ?", params![h, account], |_| Ok(true))
                    .optional()?;
                if mine.is_some() {
                    drop_device(c, &h)?;
                }
            }
            Ok::<_, ApiError>(count(c, &account)?)
        })
        .await?;
    Ok(Json(json!({"devices": left})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NotesReq {
    device: String,
    /// The last reminder this device has: it and those before it are done with.
    #[serde(default)]
    seen: i64,
}

/// The reminders waiting for a device, oldest first. 404: this device is no longer kept.
async fn notes(State(app): State<Arc<App>>, JsonBody(req): JsonBody<NotesReq>) -> ApiResult<Json<Value>> {
    let gone = || ApiError::not_found("no such device");
    let hash = key(&req.device).ok_or_else(gone)?;
    let now = db::now();
    let found = app
        .store
        .write(move |c| {
            let lang: Option<String> = c.query_row("SELECT lang FROM app_devices WHERE device = ?", [&hash], |r| r.get(0)).optional()?;
            let Some(lang) = lang else { return Ok(None) };
            c.execute("UPDATE app_devices SET seen_at = ? WHERE device = ?", params![now, hash])?;
            c.execute("DELETE FROM app_notes WHERE device = ? AND id <= ?", params![hash, req.seen])?;
            let rows: Vec<(i64, String, String)> = c
                .prepare("SELECT id, kind, link FROM app_notes WHERE device = ? ORDER BY id LIMIT ?")?
                .query_map(params![hash, BATCH], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<_>>()?;
            Ok::<_, ApiError>(Some((lang, rows)))
        })
        .await?
        .ok_or_else(gone)?;
    let lang = crate::consts::lang_of(&found.0).unwrap_or("zh");
    let notes: Vec<Value> = found
        .1
        .iter()
        .map(|(id, kind, link)| {
            let (title, body) = crate::notify::words(kind, lang);
            json!({"id": id, "kind": kind, "title": title, "body": body, "url": crate::consts::page_in(lang, link)})
        })
        .collect();
    Ok(Json(json!({"notes": notes})))
}

/// A reminder is being sent: leave it for each of the account's devices.
pub fn leave_note(c: &Connection, account: &str, kind: &str, link: &str, now: i64) -> rusqlite::Result<()> {
    c.execute(
        "INSERT INTO app_notes (device, kind, link, at) SELECT device, ?, ?, ? FROM app_devices WHERE account = ?",
        params![kind, link, now, account],
    )?;
    Ok(())
}

/// Drop what nobody came for.
pub fn sweep(c: &Connection, now: i64) -> rusqlite::Result<()> {
    c.execute("DELETE FROM app_notes WHERE at <= ?", [now - KEEP])?;
    c.execute("DELETE FROM app_devices WHERE seen_at <= ?", [now - GONE])?;
    Ok(())
}

pub fn forget(c: &Connection, account: &str) -> rusqlite::Result<()> {
    c.execute(
        "DELETE FROM app_notes WHERE device IN (SELECT device FROM app_devices WHERE account = ?)",
        [account],
    )?;
    c.execute("DELETE FROM app_devices WHERE account = ?", [account])?;
    Ok(())
}

/// The files `/app/` serves: `latest.json`, and packages by version.
pub fn package_name(s: &str) -> bool {
    let v = s.strip_prefix("akhuzan-market-").and_then(|v| v.strip_suffix(".apk"));
    s == "latest.json" || v.is_some_and(version_ok)
}

fn version_ok(v: &str) -> bool {
    (1..=20).contains(&v.len()) && v.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

/// `akhuzan-market app publish <file.apk> --code <n> --name <x.y.z>`: from now on the site offers
/// this package, and the apps out there offer it as an update. `app show` prints what is offered.
pub fn run_cli(cfg: &crate::config::Config, args: &[String]) -> anyhow::Result<()> {
    use anyhow::{bail, Context};
    const USAGE: &str = "usage: akhuzan-market app publish <file.apk> --code <n> --name <x.y.z> | app show";
    let dir = cfg.app_dir();
    let latest = dir.join("latest.json");
    let now: Value = std::fs::read(&latest).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (file, code, name) = match args.as_slice() {
        ["show"] => {
            println!("{now}");
            return Ok(());
        }
        ["publish", file, "--code", code, "--name", name] => (*file, code.parse::<u64>().context("--code is a number")?, *name),
        _ => bail!(USAGE),
    };
    if !version_ok(name) {
        bail!("--name is a version such as 0.1.0");
    }
    let had = now["code"].as_u64().unwrap_or(0);
    if code <= had {
        bail!("code {code} is not above {had}, the one on offer: phones would not take it for new");
    }
    let bytes = std::fs::read(file).with_context(|| format!("reading {file}"))?;
    // Android installs no unsigned package; one signed for Android 11 has this block.
    if !bytes.starts_with(b"PK") || !bytes.windows(16).any(|w| w == b"APK Sig Block 42") {
        bail!("{file} is not a signed Android package");
    }
    std::fs::create_dir_all(&dir)?;
    let own = format!("akhuzan-market-{name}.apk");
    let put = |to: &str, b: &[u8]| -> anyhow::Result<()> {
        let part = dir.join(format!(".{to}.part"));
        std::fs::write(&part, b)?;
        Ok(std::fs::rename(&part, dir.join(to))?)
    };
    put(&own, &bytes)?;
    // Packages are cached for good by their address, which therefore carries the digest: another
    // build under the same version name is another address, never the old bytes.
    let sum = hex_encode(&sha256(&bytes));
    let v = json!({
        "code": code, "name": name, "url": format!("{}/app/{own}?v={}", cfg.site_origin, &sum[..12]),
        "sha256": sum, "size": bytes.len(),
    });
    put("latest.json", v.to_string().as_bytes())?;
    // The one before stays, for a download under way; older ones go.
    let before = now["url"]
        .as_str()
        .and_then(|u| u.split('?').next()?.rsplit('/').next())
        .unwrap_or_default()
        .to_string();
    for e in std::fs::read_dir(&dir)?.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.ends_with(".apk") && package_name(&n) && n != own && n != before {
            std::fs::remove_file(e.path())?;
        }
    }
    println!("{v}");
    Ok(())
}

/// `/.well-known/assetlinks.json`: Android reads it to open the site's links in the app signed
/// with one of the configured certificates (`app_certs`). None configured: there is no such file.
pub async fn links(State(app): State<Arc<App>>) -> Response {
    if app.cfg.app_certs.is_empty() {
        return ApiError::not_found("no such file").into_response();
    }
    let body = json!([{
        "relation": ["delegate_permission/common.handle_all_urls"],
        "target": {"namespace": "android_app", "package_name": PACKAGE, "sha256_cert_fingerprints": app.cfg.app_certs},
    }]);
    ([(header::CACHE_CONTROL, "max-age=3600")], Json(body)).into_response()
}

pub fn links_route() -> axum::routing::MethodRouter<Arc<App>> {
    get(links)
}
