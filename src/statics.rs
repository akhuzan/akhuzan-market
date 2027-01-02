//! Static files: the front end at `/`, published data at `/data/`, pictures at `/img/`.
//!
//! No directory listings. A path is resolved segment by segment, refusing `..`, hidden
//! names and anything that would leave its root, including through a symlink.

use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use crate::app::App;

const NO_CACHE: &str = "no-cache";
const IMMUTABLE: &str = "public, max-age=31536000, immutable";
/// Avatars can be taken down by their owner: caches let go of one within a day.
const AVATAR: &str = "public, max-age=86400";

pub async fn serve(State(app): State<Arc<App>>, req: Request) -> Response {
    if req.method() != Method::GET && req.method() != Method::HEAD {
        return (StatusCode::METHOD_NOT_ALLOWED, [(header::ALLOW, "GET, HEAD")]).into_response();
    }
    let raw = req.uri().path();
    let Some(path) = percent_decode(raw) else {
        return not_found();
    };
    let (root, mount, rest, immutable) = if let Some(r) = path.strip_prefix("/img/") {
        // Only the names the server writes: pictures, their renditions and avatars.
        if !picture_name(r) {
            return not_found();
        }
        (app.cfg.img_dir(), "/img/", r, true)
    } else if let Some(r) = path.strip_prefix("/data/") {
        (app.cfg.public_dir(), "/data/", r, false)
    } else if let Some(r) = path.strip_prefix("/app/").filter(|r| crate::phone::package_name(r)) {
        // A package's name carries its version, so what it names never changes.
        (app.cfg.app_dir(), "/app/", r, r.ends_with(".apk"))
    } else {
        (app.cfg.web_dir.clone(), "/", path.trim_start_matches('/'), false)
    };
    // A page asked for by an iframe is a screen of the home-screen edition.
    let framed = mount == "/" && crate::shell::framed(req.headers());
    let screen = if framed { crate::shell::built_on(rest.trim_matches('/')) } else { None };
    let Some(mut file) = resolve(&root, screen.as_deref().unwrap_or(rest)) else {
        return not_found();
    };
    let mut rel = rest.trim_matches('/').to_string();
    if file.is_dir() {
        if !raw.ends_with('/') {
            // Relative links in an index page resolve against the directory, so send the
            // browser to the slashed form. The target is rebuilt from the checked segments:
            // a path such as `//host` must not become a redirect to another site.
            let segs: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
            let mut to = String::from(mount);
            for s in segs {
                to.push_str(&encode_segment(s));
                to.push('/');
            }
            if let Some(q) = req.uri().query() {
                to.push('?');
                to.push_str(q);
            }
            return match HeaderValue::from_str(&to) {
                Ok(v) => (StatusCode::PERMANENT_REDIRECT, [(header::LOCATION, v)]).into_response(),
                Err(_) => not_found(),
            };
        }
        file = file.join("index.html");
        if !file.is_file() {
            return not_found();
        }
        rel = if rel.is_empty() { "index.html".into() } else { format!("{rel}/index.html") };
    }
    let mut bytes = match tokio::fs::read(&file).await {
        Ok(b) => b,
        Err(_) => return not_found(),
    };
    let mime = mime_of(&file);
    // A page goes out with a head a chat app or a search engine can read without running its
    // script: the site's own, or that of the item, shop or agent the address names.
    let page = mount == "/" && mime.starts_with("text/html");
    if framed && page {
        let face = std::str::from_utf8(&bytes).ok().and_then(|html| crate::shell::face(html, &rel));
        if let Some(s) = face {
            bytes = version_assets(&s, &app.cfg.web_dir, &rel).into_bytes();
        }
    } else if page && rel == "shell.html" {
        let index = tokio::fs::read_to_string(app.cfg.web_dir.join("index.html")).await.unwrap_or_default();
        if let Ok(html) = std::str::from_utf8(&bytes) {
            let html = crate::shell::hurry(html, &index);
            bytes = version_assets(&html, &app.cfg.web_dir, &rel).into_bytes();
        }
    } else if page {
        if let Ok(html) = std::str::from_utf8(&bytes) {
            let query = req.uri().query().unwrap_or("");
            let card = match crate::preview::card(&app.cfg.public_dir(), &rel, query).await {
                None => crate::preview::want_card(&app, &rel, query).await,
                some => some,
            };
            // Chat apps keep a picture by its address, so the address carries the content tag.
            let own = crate::preview::site_image(&rel);
            let own = match file_tag(&app.cfg.web_dir.join(own)) {
                Some(tag) => format!("/{own}?v={tag}"),
                None => format!("/{own}"),
            };
            let shared = match crate::share::named(&rel, query).filter(|_| app.share.ready()) {
                Some((kind, id, lang)) => crate::share::face(&app, kind, &id, lang).await.map(|d| crate::preview::Shared {
                    title: (kind != crate::share::Kind::Page).then(|| d.say()),
                    look: crate::share::say(lang).look,
                    image: d.url(false),
                }),
                None => None,
            };
            let html = crate::preview::inject(html, &app.cfg.site_origin, &rel, raw, &own, card.as_ref(), shared.as_ref());
            bytes = version_assets(&html, &app.cfg.web_dir, &rel).into_bytes();
        }
    }
    let tag = tag_of(&bytes);
    // A script, style sheet or picture asked for by its current content tag (`?v=`, written into the
    // pages below) never changes under that address, so the browser keeps it.
    let pinned = mount == "/"
        && matches!(ext(&file).as_str(), "js" | "css" | "png")
        && req.uri().query().is_some_and(|q| q.split('&').any(|kv| kv == format!("v={tag}")));
    let cache = if immutable && rest.starts_with("a-") {
        Some(AVATAR)
    } else if immutable || pinned {
        Some(IMMUTABLE)
    } else if needs_revalidation(&file) {
        Some(NO_CACHE)
    } else {
        None
    };
    let etag = HeaderValue::from_str(&format!("\"{tag}\"")).unwrap_or(HeaderValue::from_static("\"0\""));
    let fresh = req.headers().get(header::IF_NONE_MATCH).is_some_and(|v| v.as_bytes() == etag.as_bytes());
    // A download that broke off goes on from where it stopped.
    let from = req
        .headers()
        .get(header::RANGE)
        .filter(|_| mount == "/app/")
        .and_then(|v| v.to_str().ok()?.strip_prefix("bytes=")?.strip_suffix('-')?.parse::<usize>().ok());
    let mut res = if fresh {
        StatusCode::NOT_MODIFIED.into_response()
    } else if let Some(n) = from {
        let all = bytes.len();
        if n >= all {
            (StatusCode::RANGE_NOT_SATISFIABLE, [(header::CONTENT_RANGE, format!("bytes */{all}"))]).into_response()
        } else {
            let part = format!("bytes {n}-{}/{all}", all - 1);
            let head = [(header::CONTENT_TYPE, mime.to_string()), (header::CONTENT_RANGE, part)];
            (StatusCode::PARTIAL_CONTENT, head, bytes.split_off(n)).into_response()
        }
    } else {
        (StatusCode::OK, [(header::CONTENT_TYPE, HeaderValue::from_static(mime))], bytes).into_response()
    };
    res.headers_mut().insert(header::ETAG, etag);
    if page {
        res.headers_mut().insert(header::VARY, HeaderValue::from_static("sec-fetch-dest, x-screen"));
    }
    if mount == "/app/" {
        res.headers_mut().insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    }
    // Published data is rewritten only when its content changes, so the file's time is the
    // time of its last change: the open data page shows it.
    if mount == "/data/" {
        let at = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
        if let Some(v) = at.and_then(|t| HeaderValue::from_str(&httpdate::fmt_http_date(t)).ok()) {
            res.headers_mut().insert(header::LAST_MODIFIED, v);
        }
    }
    if let Some(c) = cache {
        res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static(c));
    }
    res
}

/// Sixteen hex digits of the SHA-256 of a file's bytes.
fn tag_of(b: &[u8]) -> String {
    Sha256::digest(b)[..8].iter().map(|x| format!("{x:02x}")).collect()
}

/// The content tag of a front-end file, read again only when its size or time changes.
fn file_tag(p: &Path) -> Option<String> {
    type Tags = HashMap<PathBuf, (SystemTime, u64, String)>;
    static TAGS: Mutex<Option<Tags>> = Mutex::new(None);
    let m = std::fs::metadata(p).ok()?;
    let (t, l) = (m.modified().ok()?, m.len());
    if let Some((t0, l0, tag)) = TAGS.lock().ok()?.get_or_insert_with(HashMap::new).get(p) {
        if *t0 == t && *l0 == l {
            return Some(tag.clone());
        }
    }
    let tag = tag_of(&std::fs::read(p).ok()?);
    TAGS.lock().ok()?.get_or_insert_with(HashMap::new).insert(p.to_path_buf(), (t, l, tag.clone()));
    Some(tag)
}

/// Each `src="…js"` and `href="…css"` of a page, if it names one of the front end's own files,
/// gets `?v=<its content tag>`: the browser keeps the file until its content changes, and a
/// page switch needs no round trip for it.
fn version_assets(html: &str, web: &Path, rel: &str) -> String {
    let dir: Vec<&str> = rel.split('/').filter(|s| !s.is_empty()).collect();
    let dir = &dir[..dir.len().saturating_sub(1)];
    let mut out = String::with_capacity(html.len() + 256);
    let mut rest = html;
    loop {
        let at = [rest.find("src=\""), rest.find("href=\"")].into_iter().flatten().min();
        let Some(at) = at else { break };
        let open = at + rest[at..].find('"').unwrap_or(0) + 1;
        let Some(len) = rest[open..].find('"') else { break };
        let val = &rest[open..open + len];
        out.push_str(&rest[..open + len]);
        rest = &rest[open + len..];
        if !(val.ends_with(".js") || val.ends_with(".css")) || val.contains(':') || val.contains('?') || val.starts_with('/') {
            continue;
        }
        let mut segs: Vec<&str> = dir.to_vec();
        let mut ok = true;
        for s in val.split('/') {
            match s {
                "" | "." => {}
                ".." => ok &= segs.pop().is_some(),
                s => segs.push(s),
            }
        }
        if let Some(f) = ok.then(|| resolve(web, &segs.join("/"))).flatten() {
            if let Some(tag) = file_tag(&f) {
                out.push_str("?v=");
                out.push_str(&tag);
            }
        }
    }
    out.push_str(rest);
    out
}

/// `<sha256>.jpg`, `<sha256>-480.webp`, `<sha256>-960.webp` or `a-<sha256>.webp`.
fn picture_name(n: &str) -> bool {
    let hex64 = |h: &str| h.len() == 64 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if let Some(h) = n.strip_prefix("a-").and_then(|r| r.strip_suffix(".webp")) {
        return hex64(h);
    }
    if let Some(h) = n.strip_suffix(".jpg") {
        return hex64(h);
    }
    crate::images::VARIANT_WIDTHS
        .iter()
        .any(|w| n.strip_suffix(&format!("-{w}.webp")).is_some_and(hex64))
}

/// A path segment written back into a URL: anything but unreserved characters escaped.
fn encode_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn not_found() -> Response {
    (StatusCode::NOT_FOUND, [(header::CONTENT_TYPE, "text/plain; charset=utf-8")], "not found\n").into_response()
}

/// Decode `%XX` escapes. `None` for bad escapes, non-UTF-8 results and NUL bytes.
fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    if out.contains(&0) {
        return None;
    }
    String::from_utf8(out).ok()
}

/// The file `rest` names under `root`, if it exists and lies inside `root`.
fn resolve(root: &Path, rest: &str) -> Option<PathBuf> {
    let mut p = root.to_path_buf();
    for seg in rest.split('/') {
        if seg.is_empty() {
            continue;
        }
        if seg.starts_with('.') || seg.contains('\\') {
            return None;
        }
        p.push(seg);
    }
    let real = p.canonicalize().ok()?;
    let base = root.canonicalize().ok()?;
    real.starts_with(&base).then_some(real)
}

fn ext(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

/// Front-end code and data change between releases under the same name.
fn needs_revalidation(p: &Path) -> bool {
    matches!(ext(p).as_str(), "html" | "htm" | "js" | "mjs" | "css" | "json")
}

fn mime_of(p: &Path) -> &'static str {
    match ext(p).as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "txt" => "text/plain; charset=utf-8",
        "xml" => "application/xml",
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "pdf" => "application/pdf",
        "wasm" => "application/wasm",
        "apk" => "application/vnd.android.package-archive",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoding() {
        assert_eq!(percent_decode("/a%20b").as_deref(), Some("/a b"));
        assert_eq!(percent_decode("/%E5%9C%A3").as_deref(), Some("/圣"));
        assert_eq!(percent_decode("/%2e%2e/x").as_deref(), Some("/../x"));
        assert!(percent_decode("/%zz").is_none());
        assert!(percent_decode("/%00").is_none());
        assert!(percent_decode("/%").is_none());
    }

    #[test]
    fn picture_names() {
        let h = "ab".repeat(32);
        for ok in [format!("{h}.jpg"), format!("{h}-480.webp"), format!("{h}-960.webp"), format!("a-{h}.webp")] {
            assert!(picture_name(&ok), "{ok}");
        }
        for bad in [
            format!("{h}.html"),
            format!("{h}.jpg.tmp-0011"),
            format!("{h}-100.webp"),
            "x.jpg".to_string(),
            format!("{}.jpg", "AB".repeat(32)),
            format!("../{h}.jpg"),
        ] {
            assert!(!picture_name(&bad), "{bad}");
        }
        assert_eq!(encode_segment("en"), "en");
        assert_eq!(encode_segment("a b/?"), "a%20b%2F%3F");
    }

    #[test]
    fn resolving() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.html"), "x").unwrap();
        std::fs::write(d.path().join(".secret"), "x").unwrap();
        assert!(resolve(d.path(), "a.html").is_some());
        assert!(resolve(d.path(), "../a.html").is_none());
        assert!(resolve(d.path(), ".secret").is_none());
        assert!(resolve(d.path(), "missing").is_none());
        assert!(resolve(d.path(), "").is_some());
    }
}
