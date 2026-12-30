//! Item pictures and avatars (spec §9).
//!
//! An item picture is stored byte for byte as `<sha256>.jpg` (anyone can download it and
//! check the hash the listing names) with two WebP renditions beside it. Avatars are
//! re-encoded and named by the hash of the WebP produced.

use anyhow::{anyhow, Context};
use axum::extract::State;
use axum::routing::post;
use axum::{Extension, Json, Router};
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, ImageReader, Limits};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use crate::app::App;
use crate::auth::Actor;
use crate::crypto::{hex_encode, random, sha256};
use crate::db;
use crate::error::{ApiError, ApiResult, ImageBody};
use crate::ratelimit::ClientIp;

/// Longest edge of an item picture.
pub const MAX_EDGE: u32 = 1600;
/// Widths of the WebP renditions.
pub const VARIANT_WIDTHS: [u32; 2] = [480, 960];
pub const VARIANT_QUALITY: f32 = 78.0;
/// Item pictures one account may upload in 24 hours.
pub const DAILY_UPLOADS: i64 = 200;
/// Bytes of item pictures one account may upload in 24 hours.
pub const DAILY_BYTES: i64 = 256 * 1024 * 1024;
/// Bytes of item pictures the whole site takes in 24 hours: accounts cost nothing, so this is
/// what bounds how fast uploads can fill the disk.
pub const SITE_DAILY_BYTES: i64 = 2 * 1024 * 1024 * 1024;
/// An item picture no listing record names is removed this long after its upload (spec §9).
pub const UNREFERENCED_DAYS: i64 = 14;
/// Bytes of item pictures one visitor address may upload in 24 hours, whatever accounts it uses.
pub const IP_DAILY_BYTES: u64 = 256 * 1024 * 1024;
/// A JPEG may be this many bytes plus one byte a pixel: far above any photograph, and it keeps
/// a small picture from carrying megabytes of something else behind it.
pub const BYTES_BASE: u64 = 128 * 1024;
pub const AVATAR_SIZE: u32 = 256;
pub const AVATAR_QUALITY: f32 = 80.0;
/// Largest side of an avatar source picture.
const AVATAR_SOURCE_EDGE: u32 = 8192;
/// Most pixels an avatar source may have: the decoded picture is at most 4 bytes a pixel, so
/// this bounds what one upload can make the server allocate (64 MiB), whatever its file size.
pub const AVATAR_SOURCE_PIXELS: u64 = 16 * 1024 * 1024;
/// Allocation ceiling handed to the decoder, above any picture the checks let through.
const DECODE_ALLOC: u64 = 96 * 1024 * 1024;

/// The decoder's limits for an upload.
fn limits(edge: u32) -> Limits {
    let mut l = Limits::default();
    l.max_image_width = Some(edge);
    l.max_image_height = Some(edge);
    l.max_alloc = Some(DECODE_ALLOC);
    l
}

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/images", post(upload))
}

fn variant_name(sha: &str, width: u32) -> String {
    format!("{sha}-{width}.webp")
}

fn image_json(sha: &str, w: i64, h: i64, bytes: i64) -> Value {
    let variants: serde_json::Map<String, Value> = VARIANT_WIDTHS
        .iter()
        .map(|vw| (vw.to_string(), Value::String(App::img_url(&variant_name(sha, *vw)))))
        .collect();
    json!({"sha256": sha, "w": w, "h": h, "bytes": bytes, "url": App::img_url(&format!("{sha}.jpg")), "variants": variants})
}

/// Write through a temporary file and rename, so readers never see half a file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    let tmp = path.with_extension(format!("tmp-{}", hex_encode(&random::<6>()?)));
    std::fs::write(&tmp, bytes).with_context(|| format!("writing {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("renaming into {}", path.display()))
}

fn encode_webp(img: &DynamicImage, quality: f32) -> anyhow::Result<Vec<u8>> {
    let (w, h) = (img.width(), img.height());
    let out = if img.color().has_alpha() {
        let px = img.to_rgba8();
        webp::Encoder::from_rgba(&px, w, h).encode_simple(false, quality)
    } else {
        let px = img.to_rgb8();
        webp::Encoder::from_rgb(&px, w, h).encode_simple(false, quality)
    };
    Ok(out.map_err(|e| anyhow!("webp encoding failed: {e:?}"))?.to_vec())
}

/// A rendition `width` wide, never wider than the original.
fn variant(img: &DynamicImage, width: u32) -> DynamicImage {
    if img.width() <= width {
        return img.clone();
    }
    let h = ((img.height() as u64 * width as u64 + img.width() as u64 / 2) / img.width() as u64).max(1) as u32;
    img.resize_exact(width, h, FilterType::Lanczos3)
}

async fn upload(State(app): State<Arc<App>>, Actor(auth): Actor, ip: Option<Extension<ClientIp>>, body: ImageBody) -> ApiResult<Json<Value>> {
    if body.content_type != "image/jpeg" || image::guess_format(&body.bytes).ok() != Some(ImageFormat::Jpeg) {
        return Err(ApiError::form("item pictures must be JPEG (Content-Type: image/jpeg)"));
    }
    Ok(Json(store(&app, &auth.address, ip.map(|Extension(ClientIp(ip))| ip), body.bytes).await?))
}

/// Keep a JPEG for the account, byte for byte, and make its renditions.
pub async fn store(app: &Arc<App>, address: &str, ip: Option<std::net::IpAddr>, bytes: axum::body::Bytes) -> ApiResult<Value> {
    let sha = hex_encode(&sha256(&bytes));
    let account = address.to_string();
    let s = sha.clone();
    let (existing, today, mine, site) = app
        .store
        .read(move |c| {
            let existing = c
                .query_row("SELECT w, h, bytes FROM images WHERE sha = ?", [&s], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .optional()?;
            let since = db::now() - 86_400;
            let (today, mine): (i64, i64) = c.query_row(
                "SELECT COUNT(*), COALESCE(SUM(bytes), 0) FROM images WHERE account = ? AND created_at > ?",
                params![account, since],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let site: i64 = c.query_row("SELECT COALESCE(SUM(bytes), 0) FROM images WHERE created_at > ?", [since], |r| r.get(0))?;
            Ok::<_, ApiError>((existing, today, mine, site))
        })
        .await?;
    if let Some((w, h, bytes)) = existing {
        return Ok(image_json(&sha, w, h, bytes));
    }
    let size = bytes.len() as i64;
    let (pw, ph) = ImageReader::with_format(Cursor::new(&bytes), ImageFormat::Jpeg)
        .into_dimensions()
        .map_err(|_| ApiError::form("the picture does not decode as JPEG"))?;
    if size as u64 > BYTES_BASE + pw as u64 * ph as u64 {
        return Err(ApiError::form(format!(
            "the file is {size} bytes for {pw} × {ph} pixels; save it as an ordinary JPEG"
        )));
    }
    if today >= DAILY_UPLOADS || mine + size > DAILY_BYTES {
        return Err(ApiError::rate(format!(
            "at most {DAILY_UPLOADS} pictures and {} MB a day",
            DAILY_BYTES / (1024 * 1024)
        )));
    }
    if site + size > SITE_DAILY_BYTES {
        tracing::warn!("the site's daily picture allowance is used up; uploads are refused until it frees");
        return Err(ApiError::rate("the market takes no more pictures today; try again tomorrow"));
    }
    if let Some(ip) = ip {
        if !app.limiter.charge(ip, size as u64, IP_DAILY_BYTES, std::time::Instant::now()) {
            return Err(ApiError::rate(format!(
                "at most {} MB of pictures a day from one address",
                IP_DAILY_BYTES / (1024 * 1024)
            )));
        }
    }

    let _permit = app.image_jobs.acquire().await.map_err(|e| ApiError::from(anyhow!("image jobs: {e}")))?;
    let dir = app.cfg.img_dir();
    let s = sha.clone();
    let (w, h) = tokio::task::spawn_blocking(move || -> ApiResult<(u32, u32)> {
        let (w, h) = ImageReader::with_format(Cursor::new(&bytes), ImageFormat::Jpeg)
            .into_dimensions()
            .map_err(|_| ApiError::form("the picture does not decode as JPEG"))?;
        if w.max(h) > MAX_EDGE {
            return Err(ApiError::form(format!("the longest edge is {} pixels; at most {MAX_EDGE}", w.max(h))));
        }
        let mut reader = ImageReader::with_format(Cursor::new(&bytes), ImageFormat::Jpeg);
        reader.limits(limits(MAX_EDGE));
        let img = reader.decode().map_err(|_| ApiError::form("the picture does not decode as JPEG"))?;
        for vw in VARIANT_WIDTHS {
            write_atomic(&dir.join(variant_name(&s, vw)), &encode_webp(&variant(&img, vw), VARIANT_QUALITY)?)?;
        }
        // The original goes last, so a <sha>.jpg on disk always has its renditions beside it.
        write_atomic(&dir.join(format!("{s}.jpg")), &bytes)?;
        Ok((w, h))
    })
    .await
    .map_err(|e| ApiError::from(anyhow!("image task: {e}")))??;

    let (account, s) = (address.to_string(), sha.clone());
    app.store
        .write(move |c| {
            c.execute(
                "INSERT OR IGNORE INTO images (sha, account, w, h, bytes, created_at) VALUES (?,?,?,?,?,?)",
                params![s, account, w, h, size, db::now()],
            )?;
            Ok::<_, ApiError>(())
        })
        .await?;
    // A picture a listing names may make its item public.
    app.market.changed();
    Ok(image_json(&sha, w as i64, h as i64, size))
}

/// Remove item pictures uploaded more than `UNREFERENCED_DAYS` ago that no listing record
/// names. Returns how many went.
pub async fn prune_unreferenced(app: &Arc<App>) -> anyhow::Result<usize> {
    let Some(snap) = app.market.snapshot().filter(|s| s.ready) else {
        return Ok(0);
    };
    let named: std::collections::HashSet<String> = snap.records.iter().flat_map(|r| r.l.refs.images.iter().map(|i| i.sha256.clone())).collect();
    let dir = app.cfg.img_dir();
    let cutoff = db::now() - UNREFERENCED_DAYS * 86_400;
    app.store
        .write(move |c| {
            let mut kept = crate::derive::review_images(c)?;
            kept.extend(crate::wants::pictures(c)?);
            let old: Vec<String> = c
                .prepare("SELECT sha FROM images WHERE created_at < ?")?
                .query_map([cutoff], |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<String>>>()?;
            let mut n = 0;
            for sha in old.into_iter().filter(|s| !named.contains(s) && !kept.contains(s)) {
                c.execute("DELETE FROM images WHERE sha = ?", [&sha])?;
                let files = std::iter::once(format!("{sha}.jpg")).chain(VARIANT_WIDTHS.iter().map(|w| variant_name(&sha, *w)));
                for f in files {
                    match std::fs::remove_file(dir.join(&f)) {
                        Err(e) if e.kind() != std::io::ErrorKind::NotFound => tracing::warn!("removing {f}: {e}"),
                        _ => {}
                    }
                }
                n += 1;
            }
            Ok::<_, anyhow::Error>(n)
        })
        .await
}

/// A re-encoded avatar, not yet on disk.
/// A private picture (`shots`): any of the three formats decoded, brought within `edge`, and
/// written anew as WebP, so nothing of the file it came in is kept.
pub fn private_webp(bytes: &[u8], edge: u32, quality: f32) -> ApiResult<(u32, u32, Vec<u8>)> {
    let bad = || ApiError::form("the picture does not decode as JPEG, PNG or WebP");
    let format = image::guess_format(bytes)
        .ok()
        .filter(|f| matches!(f, ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP))
        .ok_or_else(bad)?;
    let (w, h) = ImageReader::with_format(Cursor::new(bytes), format).into_dimensions().map_err(|_| bad())?;
    if w == 0 || h == 0 || w > AVATAR_SOURCE_EDGE || h > AVATAR_SOURCE_EDGE || w as u64 * h as u64 > AVATAR_SOURCE_PIXELS {
        return Err(ApiError::form("the picture is too large"));
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits(AVATAR_SOURCE_EDGE));
    let mut img = reader.decode().map_err(|_| bad())?;
    if w.max(h) > edge {
        img = img.resize(edge, edge, FilterType::Lanczos3);
    }
    Ok((img.width(), img.height(), encode_webp(&img, quality)?))
}

pub struct Avatar {
    /// `a-<sha256 of the webp>.webp`
    pub name: String,
    pub webp: Vec<u8>,
}

/// Decode a JPEG, PNG or WebP, crop the centre square and encode a 256×256 WebP.
pub async fn encode_avatar(app: &Arc<App>, body: ImageBody) -> ApiResult<Avatar> {
    let format = match body.content_type.as_str() {
        "image/jpeg" => ImageFormat::Jpeg,
        "image/png" => ImageFormat::Png,
        "image/webp" => ImageFormat::WebP,
        _ => return Err(ApiError::form("avatars must be JPEG, PNG or WebP with a matching Content-Type")),
    };
    let _permit = app.image_jobs.acquire().await.map_err(|e| ApiError::from(anyhow!("image jobs: {e}")))?;
    tokio::task::spawn_blocking(move || -> ApiResult<Avatar> {
        // The header first: a small file can declare a huge picture.
        let (w, h) = ImageReader::with_format(Cursor::new(&body.bytes), format)
            .into_dimensions()
            .map_err(|_| ApiError::form("the picture does not decode in the declared format"))?;
        if w > AVATAR_SOURCE_EDGE || h > AVATAR_SOURCE_EDGE || w as u64 * h as u64 > AVATAR_SOURCE_PIXELS {
            return Err(ApiError::form(format!(
                "avatar pictures may be at most {AVATAR_SOURCE_EDGE} pixels a side and {} megapixels",
                AVATAR_SOURCE_PIXELS / (1024 * 1024)
            )));
        }
        let mut reader = ImageReader::with_format(Cursor::new(&body.bytes), format);
        reader.limits(limits(AVATAR_SOURCE_EDGE));
        let img = reader.decode().map_err(|e| match e {
            image::ImageError::Limits(_) => ApiError::form("the picture is too large to decode"),
            _ => ApiError::form("the picture does not decode in the declared format"),
        })?;
        let side = img.width().min(img.height());
        let square = img.crop_imm((img.width() - side) / 2, (img.height() - side) / 2, side, side);
        let webp = encode_webp(&square.resize_exact(AVATAR_SIZE, AVATAR_SIZE, FilterType::Lanczos3), AVATAR_QUALITY)?;
        Ok(Avatar {
            name: format!("a-{}.webp", hex_encode(&sha256(&webp))),
            webp,
        })
    })
    .await
    .map_err(|e| ApiError::from(anyhow!("image task: {e}")))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variants_never_upscale() {
        let img = DynamicImage::new_rgb8(1200, 1600);
        let v = variant(&img, 480);
        assert_eq!((v.width(), v.height()), (480, 640));
        let v = variant(&img, 960);
        assert_eq!((v.width(), v.height()), (960, 1280));
        let small = DynamicImage::new_rgb8(300, 200);
        let v = variant(&small, 480);
        assert_eq!((v.width(), v.height()), (300, 200));
        let wide = DynamicImage::new_rgb8(1600, 3);
        assert_eq!(variant(&wide, 480).height(), 1);
    }
}
