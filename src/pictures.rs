//! Pictures handed in by something other than the sell page (spec §5.7): a program sends a file as
//! it is, an AI app names a link, and a person whose AI cannot pass a photograph on opens a page
//! made for choosing them. Whatever comes in goes out as the sell page would have made it: turned
//! the right way up, at most 1600 pixels, JPEG, with nothing of the camera's notes left.

use anyhow::anyhow;
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::Cursor;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use crate::app::App;
use crate::auth::Actor;
use crate::crypto::{hex_encode, random, sha256};
use crate::db::{self, iso};
use crate::error::{ApiError, ApiResult, JsonBody, PhotoBody};
use crate::goods::PICTURES_MAX;

/// Seconds a link for choosing pictures lives.
pub const LINK_TTL: i64 = 3600;
/// Pictures one link takes.
const LINK_PICTURES: usize = 40;
/// Pixels of a photograph taken in: today's telephones make 50 million.
const SOURCE_PIXELS: u64 = 64 * 1024 * 1024;
const SOURCE_EDGE: u32 = 16_384;
const DECODE_ALLOC: u64 = 320 * 1024 * 1024;
const QUALITY: u8 = 82;
const FETCH_TIME: Duration = Duration::from_secs(15);

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/me/pictures", post(hand_in))
        .route("/me/pictures/fetch", post(fetch))
        .route("/me/picture-link", post(link))
        .route("/pictures/{key}", get(through).post(through_put))
}

/// Any JPEG, PNG or WebP as the site keeps it.
fn jpeg_of(bytes: &[u8]) -> ApiResult<Vec<u8>> {
    let bad = || ApiError::form("the picture does not read as JPEG, PNG or WebP; save a HEIC photograph as JPEG first");
    let format = image::guess_format(bytes)
        .ok()
        .filter(|f| matches!(f, ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP))
        .ok_or_else(bad)?;
    let (w, h) = ImageReader::with_format(Cursor::new(bytes), format).into_dimensions().map_err(|_| bad())?;
    if w == 0 || h == 0 || w.max(h) > SOURCE_EDGE || u64::from(w) * u64::from(h) > SOURCE_PIXELS {
        return Err(ApiError::form("the picture is too large: at most 64 million pixels"));
    }
    let mut l = Limits::default();
    l.max_image_width = Some(SOURCE_EDGE);
    l.max_image_height = Some(SOURCE_EDGE);
    l.max_alloc = Some(DECODE_ALLOC);
    let mut r = ImageReader::with_format(Cursor::new(bytes), format);
    r.limits(l);
    let mut d = r.into_decoder().map_err(|_| bad())?;
    let turned = d.orientation().map_err(|_| bad())?;
    let mut img = DynamicImage::from_decoder(d).map_err(|_| bad())?;
    let edge = crate::images::MAX_EDGE;
    if w.max(h) > edge {
        img = img.resize(edge, edge, FilterType::Lanczos3);
    }
    img.apply_orientation(turned);
    // On white where it is clear, as the sell page draws it.
    let flat = if img.color().has_alpha() {
        let src = img.to_rgba8();
        let mut out = image::RgbImage::new(src.width(), src.height());
        for (p, q) in src.pixels().zip(out.pixels_mut()) {
            let a = u32::from(p.0[3]);
            q.0 = std::array::from_fn(|i| ((u32::from(p.0[i]) * a + 255 * (255 - a)) / 255) as u8);
        }
        out
    } else {
        img.to_rgb8()
    };
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, QUALITY)
        .encode_image(&flat)
        .map_err(|e| ApiError::from(anyhow!("encoding a picture: {e}")))?;
    Ok(out)
}

/// Take one picture in for the account.
async fn take(app: &Arc<App>, account: &str, bytes: Vec<u8>) -> ApiResult<Value> {
    let permit = app.image_jobs.acquire().await.map_err(|e| ApiError::from(anyhow!("image jobs: {e}")))?;
    let jpeg = tokio::task::spawn_blocking(move || jpeg_of(&bytes))
        .await
        .map_err(|e| ApiError::from(anyhow!("image task: {e}")))??;
    drop(permit);
    crate::images::store(app, account, None, jpeg.into()).await
}

async fn hand_in(State(app): State<Arc<App>>, Actor(auth): Actor, PhotoBody(bytes): PhotoBody) -> ApiResult<Json<Value>> {
    Ok(Json(take(&app, &auth.address, bytes.to_vec()).await?))
}

// ---------------------------------------------------------------- from an address

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FetchReq {
    urls: Vec<String>,
}

/// Pictures at public addresses, one after the other; each is answered for on its own.
async fn fetch(State(app): State<Arc<App>>, Actor(auth): Actor, JsonBody(req): JsonBody<FetchReq>) -> ApiResult<Json<Value>> {
    if req.urls.is_empty() || req.urls.len() > PICTURES_MAX {
        return Err(ApiError::form(format!("urls is 1 to {PICTURES_MAX} addresses of pictures")));
    }
    let mut out = Vec::new();
    for u in &req.urls {
        let got = match read_public(u).await {
            Ok(b) => take(&app, &auth.address, b).await,
            Err(e) => Err(e),
        };
        out.push(match got {
            Ok(v) => v,
            // Out of room for the day, or a failure of ours: the rest would fare no better.
            Err(e) if e.status.as_u16() != 400 => return Err(e),
            Err(e) => json!({"from": u, "error": e.message}),
        });
    }
    Ok(Json(json!({"pictures": out})))
}

/// An address anyone on the internet could reach: not this machine, not a network behind it.
fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let [x, y, ..] = a.octets();
            !(a.is_private()
                || a.is_loopback()
                || a.is_link_local()
                || a.is_unspecified()
                || a.is_broadcast()
                || a.is_multicast()
                || a.is_documentation()
                || x == 0
                || x >= 240
                || (x == 100 && (64..128).contains(&y))
                || (x == 192 && y == 0)
                || (x == 198 && (18..20).contains(&y)))
        }
        IpAddr::V6(a) => {
            if let Some(v4) = a.to_ipv4_mapped() {
                return public(IpAddr::V4(v4));
            }
            // Global unicast alone, without the ranges that wrap an IPv4 address.
            let s = a.segments();
            (s[0] & 0xe000) == 0x2000 && s[0] != 0x2002 && !(s[0] == 0x2001 && (s[1] == 0 || s[1] == 0xdb8))
        }
    }
}

struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let l: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0)).await?.filter(|a| public(a.ip())).collect();
            if l.is_empty() {
                return Err("no public address".into());
            }
            Ok(Box::new(l.into_iter()) as Addrs)
        })
    }
}

fn client() -> ApiResult<&'static reqwest::Client> {
    static CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .https_only(true)
                // The address is checked where it is looked up, so there is nothing between the two.
                .dns_resolver(Arc::new(PublicOnly))
                .redirect(reqwest::redirect::Policy::none())
                .no_proxy()
                .timeout(FETCH_TIME)
                .connect_timeout(Duration::from_secs(5))
                .pool_max_idle_per_host(0)
                .user_agent("picture-fetch/1")
                .build()
                .ok()
        })
        .as_ref()
        .ok_or_else(|| ApiError::from(anyhow!("no client to fetch pictures with")))
}

/// Whether a link may be fetched at all: https, a name and not a number, the usual port.
fn fetchable(u: &str) -> Option<reqwest::Url> {
    let u = reqwest::Url::parse(u.trim()).ok()?;
    let named = u.domain().is_some_and(|d| d.contains('.'));
    (u.scheme() == "https" && named && u.port().is_none() && u.username().is_empty() && u.password().is_none()).then_some(u)
}

async fn read_public(u: &str) -> ApiResult<Vec<u8>> {
    let bad = |m: &str| ApiError::form(m.to_string());
    let url = fetchable(u).ok_or_else(|| bad("a picture's address is https:// with a name"))?;
    let mut res = client()?.get(url).send().await.map_err(|_| bad("the address did not answer"))?;
    if !res.status().is_success() {
        return Err(bad("the address did not give the picture itself: use the one that opens the picture alone"));
    }
    let mut out = Vec::new();
    while let Some(c) = res.chunk().await.map_err(|_| bad("the picture broke off"))? {
        if out.len() + c.len() > crate::error::PHOTO_LIMIT {
            return Err(bad("the picture is too large"));
        }
        out.extend_from_slice(&c);
    }
    Ok(out)
}

// ---------------------------------------------------------------- a page for choosing them

/// A link that takes pictures for this account and does nothing else: for the person to open on
/// the device the photographs are on, or for a program to send files to.
async fn link(State(app): State<Arc<App>>, Actor(auth): Actor) -> ApiResult<Json<Value>> {
    let key = hex_encode(&random::<16>()?);
    let (id, until) = (sha256(key.as_bytes()), db::now() + LINK_TTL);
    app.store
        .write(move |c| {
            let live: i64 = c.query_row(
                "SELECT COUNT(*) FROM picture_links WHERE account = ? AND expires_at > ?",
                params![auth.address, db::now()],
                |r| r.get(0),
            )?;
            if live >= 50 {
                return Err(ApiError::rate("too many open picture links; use the ones there are"));
            }
            c.execute(
                "INSERT INTO picture_links (id, account, shas, expires_at) VALUES (?,?,'[]',?)",
                params![&id[..], auth.address, until],
            )?;
            Ok::<_, ApiError>(())
        })
        .await?;
    let o = &app.cfg.site_origin;
    Ok(Json(json!({
        "key": key, "page": format!("{o}/en/photos.html?k={key}"), "pageZh": format!("{o}/photos.html?k={key}"),
        "upload": format!("{o}/api/pictures/{key}"), "until": iso(until),
    })))
}

async fn link_of(app: &Arc<App>, key: &str) -> ApiResult<(String, Vec<String>)> {
    let id = sha256(key.as_bytes());
    let row: Option<(String, String)> = app
        .store
        .read(move |c| {
            Ok::<_, ApiError>(
                c.query_row(
                    "SELECT account, shas FROM picture_links WHERE id = ? AND expires_at > ?",
                    params![&id[..], db::now()],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?,
            )
        })
        .await?;
    let (account, shas) = row.ok_or_else(|| ApiError::not_found("this link has ended; ask the AI for a new one"))?;
    Ok((account, serde_json::from_str(&shas).map_err(anyhow::Error::from)?))
}

/// The pictures a link has taken so far.
async fn through(State(app): State<Arc<App>>, Path(key): Path<String>) -> ApiResult<Json<Value>> {
    let (_, shas) = link_of(&app, &key).await?;
    Ok(Json(json!({
        "pictures": shas.iter().map(|s| json!({"sha256": s, "url": App::img_url(&format!("{s}.jpg"))})).collect::<Vec<_>>(), "most": LINK_PICTURES,
    })))
}

async fn through_put(State(app): State<Arc<App>>, Path(key): Path<String>, PhotoBody(bytes): PhotoBody) -> ApiResult<Json<Value>> {
    let (account, shas) = link_of(&app, &key).await?;
    if shas.len() >= LINK_PICTURES {
        return Err(ApiError::rate(format!("a link takes {LINK_PICTURES} pictures; ask the AI for a new one")));
    }
    let made = take(&app, &account, bytes.to_vec()).await?;
    let (id, sha) = (sha256(key.as_bytes()), made["sha256"].as_str().unwrap_or_default().to_string());
    app.store
        .write(move |c| {
            let tx = c.transaction()?;
            let l: Option<String> = tx
                .query_row("SELECT shas FROM picture_links WHERE id = ?", [&id[..]], |r| r.get(0))
                .optional()?;
            let mut l: Vec<String> = l.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
            if !l.contains(&sha) {
                l.push(sha);
            }
            tx.execute("UPDATE picture_links SET shas = ? WHERE id = ?", params![json!(l).to_string(), &id[..]])?;
            tx.commit()?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(made))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_public_internet() {
        for a in ["8.8.8.8", "104.21.39.98", "2606:4700::1111"] {
            assert!(public(a.parse().unwrap()), "{a}");
        }
        for a in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.100.1.1",
            "0.0.0.0",
            "224.0.0.1",
            "255.255.255.255",
            "198.18.0.1",
            "::1",
            "::",
            "fe80::1",
            "fd00::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "64:ff9b::7f00:1",
            "2002:7f00:1::",
            "2001:db8::1",
            "ff02::1",
        ] {
            assert!(!public(a.parse().unwrap()), "{a}");
        }
        for u in [
            "http://a.example/x.jpg",
            "https://127.0.0.1/x",
            "https://[::1]/x",
            "https://localhost/x",
            "https://a.example:8443/x",
            "https://u@a.example/x",
            "file:///etc/passwd",
            "https://2130706433/x",
        ] {
            assert!(fetchable(u).is_none(), "{u}");
        }
        assert!(fetchable("https://img.example.com/a.jpg?x=1").is_some());
    }

    #[test]
    fn a_picture_comes_out_as_a_plain_jpeg() {
        let mut png = Vec::new();
        let mut img = image::RgbaImage::from_pixel(2000, 1000, image::Rgba([0, 0, 0, 0]));
        img.put_pixel(0, 0, image::Rgba([255, 0, 0, 255]));
        DynamicImage::ImageRgba8(img).write_to(&mut Cursor::new(&mut png), ImageFormat::Png).unwrap();
        let out = jpeg_of(&png).unwrap();
        let back = image::load_from_memory_with_format(&out, ImageFormat::Jpeg).unwrap().to_rgb8();
        assert_eq!(back.dimensions(), (1600, 800));
        assert!(back.get_pixel(800, 400).0.iter().all(|v| *v > 250), "clear is white");
        assert!(jpeg_of(b"GIF89a....").is_err());
    }
}
