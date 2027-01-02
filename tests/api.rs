//! End to end: the real server on an ephemeral port, driven over HTTP.

use akhuzan_market::app::{self, App};
use akhuzan_market::config::Config;
use image::{DynamicImage, ImageFormat, RgbImage};
use k256::ecdsa::SigningKey;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::Cursor;
use std::path::PathBuf;
use tiny_keccak::{Hasher, Keccak};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const SECRET: &str = "5f1e0c8a9b7d6e3f2a1b0c9d8e7f6a5b4c3d2e1f0a9b8c7d6e5f4a3b2c1d0e9f";

struct Srv {
    base: String,
    addr: std::net::SocketAddr,
    /// The admin listener, when the config has an admin token.
    admin: Option<String>,
    http: reqwest::Client,
    data: PathBuf,
    _dir: tempfile::TempDir,
}

struct User {
    address: String,
    token: String,
}

const ADMIN_TOKEN: &str = "admin-token-0123456789abcdef";

async fn start() -> Srv {
    start_with("", "http").await
}

/// A server with `extra` appended to its config, its site origin on `scheme`.
async fn start_with(extra: &str, scheme: &str) -> Srv {
    let dir = tempfile::tempdir().unwrap();
    let web = dir.path().join("web");
    std::fs::create_dir_all(web.join("en")).unwrap();
    std::fs::write(web.join("index.html"), "<!doctype html><title>home</title>").unwrap();
    std::fs::write(web.join("en/index.html"), "<!doctype html><title>en</title><link rel=\"stylesheet\" href=\"../style.css\"><script src=\"../app.js\"></script><script src=\"../gone.js\"></script><script src=\"https://x.example/a.js\"></script>").unwrap();
    std::fs::write(web.join("app.js"), "console.log(1)").unwrap();
    std::fs::write(web.join("style.css"), "body{}").unwrap();
    std::fs::write(web.join("rank-sandbox.js"), "onmessage=()=>{}").unwrap();
    std::fs::write(web.join(".hidden"), "hidden").unwrap();
    std::fs::write(dir.path().join("secret.txt"), "outside the web root").unwrap();
    let data = dir.path().join("data");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let cfg = Config::parse(&format!(
        "data_dir = {:?}\nweb_dir = {:?}\nsite_origin = \"{scheme}://{addr}\"\nsecret = \"{SECRET}\"\nconnect_src = [\"https://rpc.example\"]\n{extra}",
        data.to_str().unwrap(),
        web.to_str().unwrap(),
    ))
    .unwrap();
    let (admin_listener, admin) = if cfg.admin_token.is_empty() {
        (None, None)
    } else {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let a = format!("http://{}", l.local_addr().unwrap());
        (Some(l), Some(a))
    };
    let app = App::open(cfg).unwrap();
    tokio::spawn(app::serve(app, listener, admin_listener, std::future::pending()));
    Srv {
        base: format!("http://{addr}"),
        addr,
        admin,
        http: reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap(),
        data,
        _dir: dir,
    }
}

impl Srv {
    fn db(&self) -> Connection {
        let c = Connection::open(self.data.join("akhuzan-market.db")).unwrap();
        c.busy_timeout(std::time::Duration::from_secs(10)).unwrap();
        c
    }

    async fn call(&self, method: reqwest::Method, path: &str, token: Option<&str>, body: Option<Value>) -> (u16, Value) {
        let mut rb = self.http.request(method, format!("{}{path}", self.base));
        if let Some(t) = token {
            rb = rb.bearer_auth(t);
        }
        if let Some(b) = body {
            rb = rb.json(&b);
        }
        let res = rb.send().await.unwrap();
        let status = res.status().as_u16();
        let text = res.text().await.unwrap();
        (status, serde_json::from_str(&text).unwrap_or(Value::String(text)))
    }
    async fn get(&self, path: &str, token: Option<&str>) -> (u16, Value) {
        self.call(reqwest::Method::GET, path, token, None).await
    }
    async fn post(&self, path: &str, token: Option<&str>, body: Value) -> (u16, Value) {
        self.call(reqwest::Method::POST, path, token, Some(body)).await
    }
    async fn put(&self, path: &str, token: Option<&str>, body: Value) -> (u16, Value) {
        self.call(reqwest::Method::PUT, path, token, Some(body)).await
    }
    async fn delete(&self, path: &str, token: Option<&str>) -> (u16, Value) {
        self.call(reqwest::Method::DELETE, path, token, None).await
    }
    async fn upload(&self, method: reqwest::Method, path: &str, token: &str, ctype: &str, bytes: Vec<u8>) -> (u16, Value) {
        let res = self
            .http
            .request(method, format!("{}{path}", self.base))
            .bearer_auth(token)
            .header("content-type", ctype)
            .body(bytes)
            .send()
            .await
            .unwrap();
        let status = res.status().as_u16();
        (status, res.json().await.unwrap())
    }

    /// A request to the admin listener; `token` None sends none.
    async fn admin(&self, method: reqwest::Method, path: &str, token: Option<&str>, body: Option<Value>) -> (u16, Value) {
        let base = self.admin.as_ref().expect("an admin listener");
        let mut rb = self.http.request(method, format!("{base}{path}"));
        if let Some(t) = token {
            rb = rb.bearer_auth(t);
        }
        if let Some(b) = body {
            rb = rb.json(&b);
        }
        let res = rb.send().await.unwrap();
        let status = res.status().as_u16();
        let text = res.text().await.unwrap();
        (status, serde_json::from_str(&text).unwrap_or(Value::String(text)))
    }

    async fn challenge(&self, address: &str) -> Value {
        let (s, v) = self.post("/api/auth/challenge", None, json!({"address": address})).await;
        assert_eq!(s, 200, "{v}");
        v
    }

    async fn sign_in(&self, seed: u8) -> User {
        let key = key(seed);
        let address = address_of(&key);
        let ch = self.challenge(&address).await;
        let sig = sign(&key, ch["message"].as_str().unwrap());
        let (s, v) = self
            .post("/api/auth/login", None, json!({"address": address, "nonce": ch["nonce"], "signature": sig}))
            .await;
        assert_eq!(s, 200, "{v}");
        User {
            address,
            token: v["token"].as_str().unwrap().to_string(),
        }
    }

    fn add_item(&self, id: &str, account: Option<&str>, title: &str) {
        self.db()
            .execute(
                "INSERT INTO items (id, seller, account, title, image_sha, on_sale) VALUES (?,?,?,?,?,1)",
                params![id, SELLER, account, title, "ab".repeat(32)],
            )
            .unwrap();
        // The account names the seller key back, as a shop that set itself up has done.
        if let Some(a) = account {
            self.db()
                .execute(
                    "INSERT OR IGNORE INTO account_sellers (account, seller, created_at) VALUES (?,?,0)",
                    params![a.to_ascii_lowercase(), SELLER],
                )
                .unwrap();
        }
    }
}

const SELLER: &str = "0x9999999999999999999999999999999999999999";

fn code(v: &Value) -> &str {
    v["error"]["code"].as_str().unwrap_or("")
}

fn keccak(b: &[u8]) -> [u8; 32] {
    let mut k = Keccak::v256();
    k.update(b);
    let mut out = [0u8; 32];
    k.finalize(&mut out);
    out
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn key(seed: u8) -> SigningKey {
    SigningKey::from_slice(&[seed; 32]).unwrap()
}

fn address_of(k: &SigningKey) -> String {
    let p = k.verifying_key().to_sec1_point(false);
    format!("0x{}", hex(&keccak(&p.as_bytes()[1..])[12..]))
}

/// personal_sign, computed here independently of the server's code.
fn sign(k: &SigningKey, message: &str) -> String {
    let mut b = format!("\x19Ethereum Signed Message:\n{}", message.len()).into_bytes();
    b.extend_from_slice(message.as_bytes());
    let (sig, rid) = k.sign_prehash_recoverable(&keccak(&b));
    let mut raw = sig.to_bytes().to_vec();
    raw.push(27 + rid.to_byte());
    format!("0x{}", hex(&raw))
}

fn jpeg(w: u32, h: u32) -> Vec<u8> {
    let img = RgbImage::from_fn(w, h, |x, y| image::Rgb([(x * 7 % 256) as u8, (y * 5 % 256) as u8, ((x ^ y) % 256) as u8]));
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(img).write_to(&mut out, ImageFormat::Jpeg).unwrap();
    out.into_inner()
}

fn png(w: u32, h: u32) -> Vec<u8> {
    let img = RgbImage::from_fn(w, h, |x, _| image::Rgb([(x % 256) as u8, 40, 90]));
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(img).write_to(&mut out, ImageFormat::Png).unwrap();
    out.into_inner()
}

async fn fetch(srv: &Srv, path: &str) -> reqwest::Response {
    srv.http.get(format!("{}{path}", srv.base)).send().await.unwrap()
}

#[tokio::test]
async fn sign_in_flow() {
    let srv = start().await;
    let k = key(1);
    let address = address_of(&k);

    let ch = srv.challenge(&address.to_uppercase().replace("0X", "0x")).await;
    let message = ch["message"].as_str().unwrap();
    let nonce = ch["nonce"].as_str().unwrap();
    assert_eq!(nonce.len(), 32);
    let lines: Vec<&str> = message.lines().collect();
    assert_eq!(lines[0], format!("{} wants you to sign in with your Ethereum account:", srv.addr));
    assert_eq!(lines[1].to_lowercase(), address);
    assert_ne!(lines[1], address, "address line is EIP-55 mixed case");
    assert_eq!(
        lines[3],
        "Sign in to Akhuzan Market. This signs you in only; it sends no transaction and moves no funds."
    );
    assert_eq!(lines[5], format!("URI: {}", srv.base));
    assert_eq!(lines[6], "Version: 1");
    assert_eq!(lines[7], "Chain ID: 1");
    assert_eq!(lines[8], format!("Nonce: {nonce}"));
    assert!(lines[9].starts_with("Issued At: ") && lines[9].ends_with('Z'));
    assert!(ch["expiresAt"].as_str().unwrap().ends_with('Z'));

    // Signed by someone else: refused, and the nonce is spent.
    let (s, v) = srv
        .post(
            "/api/auth/login",
            None,
            json!({"address": address, "nonce": nonce, "signature": sign(&key(2), message)}),
        )
        .await;
    assert_eq!((s, code(&v)), (401, "E_AUTH"));
    let (s, v) = srv
        .post(
            "/api/auth/login",
            None,
            json!({"address": address, "nonce": nonce, "signature": sign(&k, message)}),
        )
        .await;
    assert_eq!((s, code(&v)), (401, "E_AUTH"), "spent nonce");

    // Malformed signatures.
    let ch = srv.challenge(&address).await;
    let good = sign(&k, ch["message"].as_str().unwrap());
    for bad in ["0x1234", "not hex", &format!("{}1d", &good[..good.len() - 2])] {
        let (s, v) = srv
            .post("/api/auth/login", None, json!({"address": address, "nonce": ch["nonce"], "signature": bad}))
            .await;
        assert_eq!((s, code(&v)), (400, "E_FORM"), "{bad}");
    }
    // A malformed attempt does not spend the nonce.
    let (s, v) = srv
        .post("/api/auth/login", None, json!({"address": address, "nonce": ch["nonce"], "signature": good}))
        .await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(srv.post("/api/auth/logout", v["token"].as_str(), json!({})).await.0, 200);

    // Expired nonce.
    let ch = srv.challenge(&address).await;
    srv.db()
        .execute("UPDATE auth_nonces SET expires_at = 1 WHERE nonce = ?", [ch["nonce"].as_str().unwrap()])
        .unwrap();
    let (s, v) = srv
        .post(
            "/api/auth/login",
            None,
            json!({"address": address, "nonce": ch["nonce"], "signature": sign(&k, ch["message"].as_str().unwrap())}),
        )
        .await;
    assert_eq!((s, code(&v)), (401, "E_AUTH"));

    // A nonce issued to another address.
    let other = srv.challenge(&address_of(&key(3))).await;
    let (s, v) = srv
        .post(
            "/api/auth/login",
            None,
            json!({"address": address, "nonce": other["nonce"], "signature": sign(&k, other["message"].as_str().unwrap())}),
        )
        .await;
    assert_eq!((s, code(&v)), (401, "E_AUTH"));

    let (s, v) = srv.post("/api/auth/challenge", None, json!({"address": "0x12"})).await;
    assert_eq!((s, code(&v)), (400, "E_FORM"));

    // Success, with v = 0/1 accepted as well as 27/28.
    let ch = srv.challenge(&address).await;
    let mut sig = sign(&k, ch["message"].as_str().unwrap());
    let v_byte = u8::from_str_radix(&sig[sig.len() - 2..], 16).unwrap() - 27;
    sig.replace_range(sig.len() - 2.., &format!("{v_byte:02x}"));
    let (s, v) = srv
        .post("/api/auth/login", None, json!({"address": address, "nonce": ch["nonce"], "signature": sig}))
        .await;
    assert_eq!(s, 200, "{v}");
    let token = v["token"].as_str().unwrap().to_string();
    assert_eq!(token.len(), 43);
    assert_eq!(v["account"]["address"], address);
    assert_eq!(v["account"]["nickname"], "");
    assert_eq!(v["account"]["avatar"], Value::Null);

    // Only the hash of the token is stored.
    let stored: Vec<u8> = srv.db().query_row("SELECT token_hash FROM sessions", [], |r| r.get(0)).unwrap();
    assert_eq!(stored, Sha256::digest(token.as_bytes()).to_vec());

    let (s, v) = srv.get("/api/me", Some(&token)).await;
    assert_eq!(s, 200);
    assert_eq!(v["address"], address);
    let (s, v) = srv.get("/api/me", None).await;
    assert_eq!((s, code(&v)), (401, "E_AUTH"));
    let (s, v) = srv.get("/api/me", Some("bogus")).await;
    assert_eq!((s, code(&v)), (401, "E_AUTH"));

    // A session has no end of its own, however long it was left alone; using it is noted.
    srv.db().execute("UPDATE sessions SET expires_at = 1", []).unwrap();
    assert_eq!(srv.get("/api/me", Some(&token)).await.0, 200);
    let used: i64 = srv.db().query_row("SELECT expires_at FROM sessions", [], |r| r.get(0)).unwrap();
    assert!(used > akhuzan_market::db::now());

    // Logout ends the session.
    let u = srv.sign_in(1).await;
    let (s, v) = srv.post("/api/auth/logout", Some(&u.token), json!({})).await;
    assert_eq!((s, &v), (200, &json!({"ok": true})));
    let (s, v) = srv.get("/api/me", Some(&u.token)).await;
    assert_eq!((s, code(&v)), (401, "E_AUTH"));
}

#[tokio::test]
async fn profile_limits() {
    let srv = start().await;
    let u = srv.sign_in(4).await;
    let t = Some(u.token.as_str());

    let (s, v) = srv.put("/api/me", t, json!({"nickname": "  圣山\u{0007}小店  ", "city": "上海"})).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["nickname"], "圣山小店");
    assert_eq!(v["city"], "上海");
    assert_eq!(v["bio"], "");
    assert!(v["createdAt"].as_str().unwrap().ends_with('Z'));

    let (s, v) = srv.put("/api/me", t, json!({"bio": "茶".repeat(120)})).await;
    assert_eq!(s, 200);
    assert_eq!(v["nickname"], "圣山小店", "fields left out are kept");
    for (field, n) in [("nickname", 25), ("bio", 121), ("city", 25)] {
        let (s, v) = srv.put("/api/me", t, json!({ field: "字".repeat(n) })).await;
        assert_eq!((s, code(&v)), (400, "E_FORM"), "{field}");
    }
    assert_eq!(srv.put("/api/me", t, json!({"nickname": "字".repeat(24)})).await.0, 200);
    let (s, v) = srv.put("/api/me", t, json!({"email": "x"})).await;
    assert_eq!((s, code(&v)), (400, "E_FORM"));
    let res = srv
        .http
        .put(format!("{}/api/me", srv.base))
        .bearer_auth(&u.token)
        .header("content-type", "text/plain")
        .body("{}")
        .send()
        .await
        .unwrap();
    assert_eq!(res.status().as_u16(), 400);

    let (s, v) = srv.get(&format!("/api/accounts/{}", u.address.to_uppercase().replace("0X", "0x")), None).await;
    assert_eq!(s, 200);
    assert_eq!(
        v,
        json!({"address": u.address, "nickname": "字".repeat(24), "bio": "茶".repeat(120), "city": "上海", "avatar": null})
    );
    let (s, v) = srv.get("/api/accounts/0x0000000000000000000000000000000000000001", None).await;
    assert_eq!((s, code(&v)), (404, "E_NOT_FOUND"));
    let (s, v) = srv.get("/api/accounts/nope", None).await;
    assert_eq!((s, code(&v)), (400, "E_FORM"));
}

#[tokio::test]
async fn avatars() {
    let srv = start().await;
    let u = srv.sign_in(5).await;
    let img = srv.data.join("img");

    let (s, v) = srv.upload(reqwest::Method::PUT, "/api/me/avatar", &u.token, "image/png", png(300, 200)).await;
    assert_eq!(s, 200, "{v}");
    let url = v["avatar"].as_str().unwrap().to_string();
    let name = url.strip_prefix("/img/").unwrap().to_string();
    let file = std::fs::read(img.join(&name)).unwrap();
    assert_eq!(name, format!("a-{}.webp", hex(&Sha256::digest(&file))));
    let decoded = image::load_from_memory_with_format(&file, ImageFormat::WebP).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (256, 256));
    let res = fetch(&srv, &url).await;
    assert_eq!(res.headers()["content-type"], "image/webp");
    assert_eq!(res.headers()["cache-control"], "public, max-age=86400");
    let (_, pubv) = srv.get(&format!("/api/accounts/{}", u.address), None).await;
    assert_eq!(pubv["avatar"], url.as_str());

    // Replacing removes the old file.
    let (s, v) = srv.upload(reqwest::Method::PUT, "/api/me/avatar", &u.token, "image/jpeg", jpeg(500, 900)).await;
    assert_eq!(s, 200);
    let second = v["avatar"].as_str().unwrap().strip_prefix("/img/").unwrap().to_string();
    assert_ne!(second, name);
    assert!(!img.join(&name).exists());
    assert!(img.join(&second).exists());

    // Declared type must match the bytes; other types refused.
    let (s, v) = srv.upload(reqwest::Method::PUT, "/api/me/avatar", &u.token, "image/jpeg", png(50, 50)).await;
    assert_eq!((s, code(&v)), (400, "E_FORM"));
    let (s, v) = srv.upload(reqwest::Method::PUT, "/api/me/avatar", &u.token, "image/gif", png(50, 50)).await;
    assert_eq!((s, code(&v)), (400, "E_FORM"));

    let (s, v) = srv.call(reqwest::Method::DELETE, "/api/me/avatar", Some(&u.token), None).await;
    assert_eq!(s, 200);
    assert_eq!(v["avatar"], Value::Null);
    assert!(!img.join(&second).exists());

    // The buyer's picture is its own: set and removed apart from the shop's, and no part of
    // the public profile.
    let (s, v) = srv
        .upload(reqwest::Method::PUT, "/api/me/buyer-avatar", &u.token, "image/png", png(80, 120))
        .await;
    assert_eq!(s, 200, "{v}");
    let mine = v["buyerAvatar"].as_str().unwrap().strip_prefix("/img/").unwrap().to_string();
    assert!(img.join(&mine).exists() && v["avatar"].is_null());
    let (_, pubv) = srv.get(&format!("/api/accounts/{}", u.address), None).await;
    assert!(pubv["avatar"].is_null() && pubv.get("buyerAvatar").is_none(), "{pubv}");
    let (s, _) = srv
        .upload(reqwest::Method::PUT, "/api/me/buyer-avatar", &u.token, "image/gif", png(50, 50))
        .await;
    assert_eq!(s, 400);
    let (s, v) = srv.call(reqwest::Method::DELETE, "/api/me/buyer-avatar", Some(&u.token), None).await;
    assert_eq!((s, v["buyerAvatar"].is_null()), (200, true));
    assert!(!img.join(&mine).exists());
    // The same picture on both faces is one file, gone when neither uses it.
    let (_, v) = srv.upload(reqwest::Method::PUT, "/api/me/avatar", &u.token, "image/png", png(64, 64)).await;
    let third = v["avatar"].as_str().unwrap().strip_prefix("/img/").unwrap().to_string();
    let (_, v) = srv
        .upload(reqwest::Method::PUT, "/api/me/buyer-avatar", &u.token, "image/png", png(64, 64))
        .await;
    assert_eq!(v["buyerAvatar"].as_str().unwrap().strip_prefix("/img/"), Some(third.as_str()));
    let (_, _) = srv.call(reqwest::Method::DELETE, "/api/me/avatar", Some(&u.token), None).await;
    assert!(img.join(&third).exists(), "the buyer's face still uses it");
    let (_, v) = srv
        .upload(reqwest::Method::PUT, "/api/me/buyer-avatar", &u.token, "image/png", png(90, 90))
        .await;
    let fourth = v["buyerAvatar"].as_str().unwrap().strip_prefix("/img/").unwrap().to_string();
    assert!(!img.join(&third).exists() && img.join(&fourth).exists());

    // Deleting the account removes both pictures and ends every session.
    let other = srv.sign_in(5).await;
    let (_, v) = srv.upload(reqwest::Method::PUT, "/api/me/avatar", &u.token, "image/png", png(64, 64)).await;
    let third = v["avatar"].as_str().unwrap().strip_prefix("/img/").unwrap().to_string();
    assert!(img.join(&third).exists());
    let (s, v) = srv.call(reqwest::Method::DELETE, "/api/me", Some(&u.token), None).await;
    assert_eq!((s, &v), (200, &json!({"ok": true})));
    assert!(!img.join(&third).exists() && !img.join(&fourth).exists());
    for t in [&u.token, &other.token] {
        let (s, v) = srv.get("/api/me", Some(t)).await;
        assert_eq!((s, code(&v)), (401, "E_AUTH"));
    }
    let (s, _) = srv.get(&format!("/api/accounts/{}", u.address), None).await;
    assert_eq!(s, 404);
    // Signing in again starts a fresh account at the same address.
    let again = srv.sign_in(5).await;
    let (_, v) = srv.get("/api/me", Some(&again.token)).await;
    assert_eq!((v["nickname"].as_str(), v["avatar"].is_null()), (Some(""), true));
}

#[tokio::test]
async fn item_images() {
    let srv = start().await;
    let u = srv.sign_in(6).await;
    let img = srv.data.join("img");
    let bytes = jpeg(1200, 900);
    let sha = hex(&Sha256::digest(&bytes));

    let (s, v) = srv.upload(reqwest::Method::POST, "/api/images", &u.token, "image/jpeg", bytes.clone()).await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(
        v,
        json!({"sha256": sha, "w": 1200, "h": 900, "bytes": bytes.len(), "url": format!("/img/{sha}.jpg"),
               "variants": {"480": format!("/img/{sha}-480.webp"), "960": format!("/img/{sha}-960.webp")}})
    );
    assert_eq!(std::fs::read(img.join(format!("{sha}.jpg"))).unwrap(), bytes, "original kept byte for byte");
    for (w, h) in [(480, 360), (960, 720)] {
        let f = std::fs::read(img.join(format!("{sha}-{w}.webp"))).unwrap();
        let d = image::load_from_memory_with_format(&f, ImageFormat::WebP).unwrap();
        assert_eq!((d.width(), d.height()), (w, h));
    }
    let res = fetch(&srv, &format!("/img/{sha}.jpg")).await;
    assert_eq!(res.headers()["content-type"], "image/jpeg");
    assert_eq!(res.headers()["cache-control"], "public, max-age=31536000, immutable");
    assert_eq!(Sha256::digest(res.bytes().await.unwrap()).to_vec(), Sha256::digest(&bytes).to_vec());

    // Same bytes again: same answer, no second row.
    let (s, again) = srv.upload(reqwest::Method::POST, "/api/images", &u.token, "image/jpeg", bytes.clone()).await;
    assert_eq!((s, &again), (200, &v));
    let rows: i64 = srv.db().query_row("SELECT COUNT(*) FROM images", [], |r| r.get(0)).unwrap();
    assert_eq!(rows, 1);

    // Narrower than a rendition: never upscaled.
    let small = jpeg(300, 200);
    let ssha = hex(&Sha256::digest(&small));
    assert_eq!(srv.upload(reqwest::Method::POST, "/api/images", &u.token, "image/jpeg", small).await.0, 200);
    for w in [480, 960] {
        let f = std::fs::read(img.join(format!("{ssha}-{w}.webp"))).unwrap();
        let d = image::load_from_memory_with_format(&f, ImageFormat::WebP).unwrap();
        assert_eq!((d.width(), d.height()), (300, 200));
    }

    let (s, v) = srv.upload(reqwest::Method::POST, "/api/images", &u.token, "image/jpeg", jpeg(1601, 400)).await;
    assert_eq!((s, code(&v)), (400, "E_FORM"), "too wide");
    let (s, v) = srv.upload(reqwest::Method::POST, "/api/images", &u.token, "image/jpeg", jpeg(400, 1601)).await;
    assert_eq!((s, code(&v)), (400, "E_FORM"), "too tall");
    let (s, v) = srv.upload(reqwest::Method::POST, "/api/images", &u.token, "image/jpeg", png(100, 100)).await;
    assert_eq!((s, code(&v)), (400, "E_FORM"), "PNG bytes");
    let (s, v) = srv.upload(reqwest::Method::POST, "/api/images", &u.token, "image/png", png(100, 100)).await;
    assert_eq!((s, code(&v)), (400, "E_FORM"), "PNG type");
    let mut broken = jpeg(200, 200);
    broken.truncate(300);
    let (s, v) = srv.upload(reqwest::Method::POST, "/api/images", &u.token, "image/jpeg", broken).await;
    assert_eq!((s, code(&v)), (400, "E_FORM"), "truncated JPEG");
    let mut huge = vec![0xffu8, 0xd8, 0xff];
    huge.resize(8 * 1024 * 1024 + 1, 0);
    let (s, v) = srv.upload(reqwest::Method::POST, "/api/images", &u.token, "image/jpeg", huge).await;
    assert_eq!((s, code(&v)), (413, "E_TOO_LARGE"));
    let res = srv
        .http
        .post(format!("{}/api/images", srv.base))
        .header("content-type", "image/jpeg")
        .body(jpeg(10, 10))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status().as_u16(), 401);

    // Daily limit: 200 in the last 24 hours.
    let db = srv.db();
    for i in 0..198 {
        db.execute(
            "INSERT INTO images (sha, account, w, h, bytes, created_at) VALUES (?,?,1,1,1,?)",
            params![format!("{i:064x}"), u.address, akhuzan_market::db::now()],
        )
        .unwrap();
    }
    let (s, v) = srv.upload(reqwest::Method::POST, "/api/images", &u.token, "image/jpeg", jpeg(64, 64)).await;
    assert_eq!((s, code(&v)), (429, "E_RATE"));
    // A picture already stored is still answered.
    assert_eq!(srv.upload(reqwest::Method::POST, "/api/images", &u.token, "image/jpeg", bytes).await.0, 200);
}

#[tokio::test]
async fn conversations() {
    let srv = start().await;
    let buyer = srv.sign_in(10).await;
    let shop = srv.sign_in(11).await;
    let third = srv.sign_in(12).await;
    let (b, s3, t) = (Some(buyer.token.as_str()), Some(shop.token.as_str()), Some(third.token.as_str()));
    srv.put("/api/me", s3, json!({"nickname": "茶铺"})).await;
    srv.add_item("e204ed08-teapot01", Some(&shop.address.to_uppercase().replace("0X", "0x")), "紫砂壶");
    srv.add_item("e204ed08-noacct01", None, "无账号");
    srv.add_item("e204ed08-mine0001", Some(&buyer.address), "自己的");
    srv.add_item("e204ed08-second01", Some(&shop.address), "第二件");

    let (st, v) = srv.post("/api/conversations", b, json!({"item": "e204ed08-teapot01"})).await;
    assert_eq!(st, 200, "{v}");
    let id = v["id"].as_i64().unwrap();
    assert_eq!(srv.post("/api/conversations", b, json!({"item": "e204ed08-teapot01"})).await.1["id"], id);
    let (st, v) = srv.post("/api/conversations", b, json!({"item": "e204ed08-noacct01"})).await;
    assert_eq!((st, code(&v)), (400, "E_FORM"));
    let (st, v) = srv.post("/api/conversations", b, json!({"item": "e204ed08-mine0001"})).await;
    assert_eq!((st, code(&v)), (403, "E_FORBIDDEN"));
    let (st, v) = srv.post("/api/conversations", b, json!({"item": "nope"})).await;
    assert_eq!((st, code(&v)), (404, "E_NOT_FOUND"));

    let canary = "PLAINTEXT-CANARY-7731 想问一下壶的容量";
    let (st, m1) = srv
        .post(&format!("/api/conversations/{id}/messages"), b, json!({"text": format!("  {canary}\n")}))
        .await;
    assert_eq!(st, 200, "{m1}");
    let m1 = m1["id"].as_i64().unwrap();
    assert_eq!(srv.get("/api/unread", s3).await.1, json!({"count": 1, "buyer": 0, "seller": 1}));
    assert_eq!(srv.get("/api/unread", b).await.1, json!({"count": 0, "buyer": 0, "seller": 0}));
    // The buyer runs a shop of its own under the same account: that shop name is not what
    // the shop it writes to sees. A buyer goes by the name chosen for buying, or by none.
    srv.put("/api/me", b, json!({"nickname": "买家自己的店"})).await;

    let (_, list) = srv.get("/api/conversations", s3).await;
    assert_eq!(list.as_array().unwrap().len(), 1);
    let c = &list[0];
    assert_eq!(c["id"], id);
    assert_eq!(c["item"], "e204ed08-teapot01");
    assert_eq!(c["itemTitle"], "紫砂壶");
    assert_eq!(c["itemImage"], format!("/img/{}-480.webp", "ab".repeat(32)));
    assert_eq!(c["role"], "seller");
    assert_eq!(c["peer"], json!({"address": buyer.address, "nickname": "", "avatar": null}));
    let (st, me) = srv.put("/api/me", b, json!({"buyerNickname": "  老茶客 "})).await;
    assert_eq!(
        (st, me["buyerNickname"].as_str(), me["nickname"].as_str()),
        (200, Some("老茶客"), Some("买家自己的店"))
    );
    let (_, c2) = srv.get(&format!("/api/conversations/{id}"), s3).await;
    assert_eq!(c2["peer"], json!({"address": buyer.address, "nickname": "老茶客", "avatar": null}));
    assert_eq!(c["lastText"], canary);
    assert_eq!(c["unread"], 1);

    let (st, conv) = srv.get(&format!("/api/conversations/{id}"), s3).await;
    assert_eq!(st, 200);
    assert_eq!(conv["role"], "seller");
    assert_eq!(conv["item"], "e204ed08-teapot01");
    assert_eq!(
        conv["messages"],
        json!([{"id": m1, "from": buyer.address, "text": canary, "at": conv["messages"][0]["at"]}])
    );
    assert_eq!(srv.get("/api/unread", s3).await.1["count"], 0, "reading marks read");

    let long = "长".repeat(80);
    let (_, m2) = srv.post(&format!("/api/conversations/{id}/messages"), s3, json!({"text": long})).await;
    let m2 = m2["id"].as_i64().unwrap();
    assert_eq!(srv.get("/api/unread", b).await.1, json!({"count": 1, "buyer": 1, "seller": 0}));
    let (_, list) = srv.get("/api/conversations", b).await;
    assert_eq!(list[0]["role"], "buyer");
    assert_eq!(list[0]["peer"]["nickname"], "茶铺");
    assert_eq!(list[0]["lastText"], "长".repeat(60));
    let (_, after) = srv.get(&format!("/api/conversations/{id}?after={m1}"), b).await;
    let msgs = after["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 1);
    assert_eq!(msgs[0]["id"], m2);
    assert_eq!(msgs[0]["from"], shop.address);
    assert_eq!(srv.get("/api/unread", b).await.1["count"], 0);
    let (st, v) = srv.get(&format!("/api/conversations/{id}?after=x"), b).await;
    assert_eq!((st, code(&v)), (400, "E_FORM"));

    // A second conversation, newer, lists first.
    let (_, v) = srv.post("/api/conversations", b, json!({"item": "e204ed08-second01"})).await;
    let id2 = v["id"].as_i64().unwrap();
    srv.db().execute("UPDATE conversations SET last_at = last_at + 5 WHERE id = ?", [id2]).unwrap();
    let (_, list) = srv.get("/api/conversations", b).await;
    assert_eq!(list[0]["id"], id2);
    assert_eq!(list[0]["lastText"], Value::Null);
    assert_eq!(list[1]["id"], id);

    // Outsiders.
    let (st, v) = srv.get(&format!("/api/conversations/{id}"), t).await;
    assert_eq!((st, code(&v)), (403, "E_FORBIDDEN"));
    let (st, v) = srv.post(&format!("/api/conversations/{id}/messages"), t, json!({"text": "hi"})).await;
    assert_eq!((st, code(&v)), (403, "E_FORBIDDEN"));
    assert_eq!(srv.get("/api/conversations", t).await.1, json!([]));
    let (st, v) = srv.get("/api/conversations/999", b).await;
    assert_eq!((st, code(&v)), (404, "E_NOT_FOUND"));

    // Text limits.
    let (st, v) = srv.post(&format!("/api/conversations/{id}/messages"), b, json!({"text": " \n\t "})).await;
    assert_eq!((st, code(&v)), (400, "E_FORM"));
    let (st, v) = srv
        .post(&format!("/api/conversations/{id}/messages"), b, json!({"text": "字".repeat(2001)}))
        .await;
    assert_eq!((st, code(&v)), (400, "E_FORM"));
    assert_eq!(
        srv.post(&format!("/api/conversations/{id}/messages"), b, json!({"text": "字".repeat(2000)}))
            .await
            .0,
        200
    );

    // The shop deletes its account: the thread stays with the buyer, under the bare address.
    assert_eq!(srv.call(reqwest::Method::DELETE, "/api/me", s3, None).await.0, 200);
    let (_, list) = srv.get("/api/conversations", b).await;
    let thread = list.as_array().unwrap().iter().find(|c| c["id"] == id).unwrap();
    assert_eq!(thread["peer"], json!({"address": shop.address, "nickname": "", "avatar": null}));
    let (st, conv) = srv.get(&format!("/api/conversations/{id}"), b).await;
    assert_eq!(st, 200);
    assert_eq!(conv["messages"].as_array().unwrap().len(), 3);

    // The database holds no plaintext, in the main file or the write-ahead log.
    for f in ["akhuzan-market.db", "akhuzan-market.db-wal"] {
        if let Ok(raw) = std::fs::read(srv.data.join(f)) {
            for needle in ["PLAINTEXT-CANARY-7731".as_bytes(), "壶的容量".as_bytes(), "长长长长".as_bytes()] {
                assert!(!raw.windows(needle.len()).any(|w| w == needle), "{f} holds plaintext");
            }
        }
    }
}

#[tokio::test]
async fn rate_limits() {
    let srv = start().await;
    let buyer = srv.sign_in(20).await;
    let shop = srv.sign_in(21).await;
    let b = Some(buyer.token.as_str());
    for i in 0..31 {
        srv.add_item(&format!("e204ed08-item{i:04}"), Some(&shop.address), "x");
    }
    let mut first = 0;
    for i in 0..30 {
        let (st, v) = srv.post("/api/conversations", b, json!({"item": format!("e204ed08-item{i:04}")})).await;
        assert_eq!(st, 200, "{v}");
        if i == 0 {
            first = v["id"].as_i64().unwrap();
        }
    }
    let (st, v) = srv.post("/api/conversations", b, json!({"item": "e204ed08-item0030"})).await;
    assert_eq!((st, code(&v)), (429, "E_RATE"));
    // Reopening an existing one is not a new conversation.
    assert_eq!(srv.post("/api/conversations", b, json!({"item": "e204ed08-item0000"})).await.0, 200);

    for i in 0..40 {
        let (st, v) = srv
            .post(&format!("/api/conversations/{first}/messages"), b, json!({"text": format!("m{i}")}))
            .await;
        assert_eq!(st, 200, "{i} {v}");
    }
    let (st, v) = srv
        .post(&format!("/api/conversations/{first}/messages"), b, json!({"text": "one too many"}))
        .await;
    assert_eq!((st, code(&v)), (429, "E_RATE"));
    // The window is counted from the database: age the messages and sending works again.
    srv.db().execute("UPDATE messages SET created_at = created_at - 601", []).unwrap();
    assert_eq!(
        srv.post(&format!("/api/conversations/{first}/messages"), b, json!({"text": "later"})).await.0,
        200
    );
}

#[tokio::test]
async fn reports() {
    let srv = start().await;
    let buyer = srv.sign_in(30).await;
    let shop = srv.sign_in(31).await;
    let third = srv.sign_in(32).await;
    srv.add_item("e204ed08-teapot01", Some(&shop.address), "壶");
    let (_, v) = srv.post("/api/conversations", Some(&buyer.token), json!({"item": "e204ed08-teapot01"})).await;
    let conv = v["id"].as_i64().unwrap();
    let (_, v) = srv
        .post(&format!("/api/conversations/{conv}/messages"), Some(&buyer.token), json!({"text": "hi"}))
        .await;
    let msg = v["id"].as_i64().unwrap();

    let ok = |kind: &str, target: String, reason: &str| json!({"kind": kind, "target": target, "reason": reason, "note": " 详情 "});
    let (st, v) = srv
        .post("/api/reports", Some(&third.token), ok("item", "e204ed08-teapot01".into(), "mismatch"))
        .await;
    assert_eq!((st, &v), (200, &json!({"ok": true})));
    assert_eq!(
        srv.post(
            "/api/reports",
            Some(&third.token),
            ok("shop", shop.address.to_uppercase().replace("0X", "0x"), "scam")
        )
        .await
        .0,
        200
    );
    assert_eq!(
        srv.post("/api/reports", Some(&shop.token), ok("message", format!("{conv}:{msg}"), "other"))
            .await
            .0,
        200
    );
    assert_eq!(
        srv.post("/api/reports", Some(&third.token), ok("review", "8453:0xabc".into(), "prohibited"))
            .await
            .0,
        200
    );

    let (st, v) = srv
        .post("/api/reports", Some(&third.token), ok("message", format!("{conv}:{msg}"), "other"))
        .await;
    assert_eq!((st, code(&v)), (403, "E_FORBIDDEN"));
    let (st, v) = srv
        .post("/api/reports", Some(&shop.token), ok("message", format!("{conv}:{}", msg + 100), "other"))
        .await;
    assert_eq!((st, code(&v)), (404, "E_NOT_FOUND"));
    for bad in [
        ok("user", "x".into(), "scam"),
        ok("item", "x".into(), "rude"),
        ok("shop", "0x12".into(), "scam"),
        ok("message", "abc".into(), "scam"),
        ok("item", " ".into(), "scam"),
        json!({"kind": "item", "target": "x", "reason": "scam", "note": "字".repeat(501)}),
    ] {
        let (st, v) = srv.post("/api/reports", Some(&third.token), bad.clone()).await;
        assert_eq!((st, code(&v)), (400, "E_FORM"), "{bad}");
    }
    let (st, _) = srv.post("/api/reports", None, ok("item", "x".into(), "scam")).await;
    assert_eq!(st, 401);

    let rows: Vec<(String, String, String, String, String)> = srv
        .db()
        .prepare("SELECT reporter, kind, target, reason, note FROM reports ORDER BY id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(rows.len(), 4);
    assert_eq!(
        rows[1],
        (third.address.clone(), "shop".into(), shop.address.clone(), "scam".into(), "详情".into())
    );
    assert_eq!(rows[2].2, format!("{conv}:{msg}"));
}

/// A request line sent as is, so no client normalises `..` away.
async fn raw_get(srv: &Srv, path: &str) -> String {
    let mut s = tokio::net::TcpStream::connect(srv.addr).await.unwrap();
    s.write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).await.unwrap();
    out
}

#[tokio::test]
async fn static_files_and_headers() {
    let srv = start().await;
    std::fs::write(srv.data.join("public/catalog.json"), "{}").unwrap();

    let res = fetch(&srv, "/").await;
    assert_eq!(res.status().as_u16(), 200);
    let h = res.headers().clone();
    assert_eq!(h["content-type"], "text/html; charset=utf-8");
    assert_eq!(h["cache-control"], "no-cache");
    assert_eq!(h["x-content-type-options"], "nosniff");
    assert_eq!(h["referrer-policy"], "same-origin");
    assert!(h.get("access-control-allow-origin").is_none());
    assert_eq!(
        h["content-security-policy"],
        "default-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; script-src 'self' 'inline-speculation-rules'; \
         connect-src 'self' https://rpc.example; worker-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'self'"
    );
    // An iframe of the home-screen edition is another answer at the same address.
    assert_eq!(h["vary"], "sec-fetch-dest, x-screen");
    assert!(res.text().await.unwrap().contains("<title>home</title>"));

    let res = fetch(&srv, "/en").await;
    assert_eq!(res.status().as_u16(), 308);
    assert_eq!(res.headers()["location"], "/en/");
    let res = fetch(&srv, "/en/").await;
    let page = res.text().await.unwrap();
    assert!(page.contains("<title>en</title>"));
    // The page's own script and style sheet go out pinned by content; others are left alone.
    let tag = |b: &[u8]| -> String {
        use sha2::Digest;
        sha2::Sha256::digest(b)[..8].iter().map(|x| format!("{x:02x}")).collect()
    };
    let (js, css) = (tag(b"console.log(1)"), tag(b"body{}"));
    assert!(page.contains(&format!("src=\"../app.js?v={js}\"")), "{page}");
    assert!(page.contains(&format!("href=\"../style.css?v={css}\"")), "{page}");
    assert!(page.contains("src=\"../gone.js\"") && page.contains("src=\"https://x.example/a.js\""), "{page}");
    let res = fetch(&srv, &format!("/app.js?v={js}")).await;
    assert_eq!(res.headers()["cache-control"], "public, max-age=31536000, immutable");
    assert_eq!(fetch(&srv, "/app.js?v=0000000000000000").await.headers()["cache-control"], "no-cache");
    // Revalidation: the same content answers 304 with no body.
    let res = srv
        .http
        .get(format!("{}/app.js", srv.base))
        .header("if-none-match", format!("\"{js}\""))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status().as_u16(), 304);
    assert!(res.text().await.unwrap().is_empty());

    let res = fetch(&srv, "/app.js").await;
    assert_eq!(res.headers()["content-type"], "text/javascript; charset=utf-8");
    assert_eq!(res.headers()["cache-control"], "no-cache");
    assert_eq!(fetch(&srv, "/style.css").await.headers()["content-type"], "text/css; charset=utf-8");

    // Published data carries the time of its last change; the front end's own files do not.
    let res = fetch(&srv, "/data/catalog.json").await;
    assert!(httpdate::parse_http_date(res.headers()["last-modified"].to_str().unwrap()).is_ok());
    assert!(fetch(&srv, "/app.js").await.headers().get("last-modified").is_none());

    let res = fetch(&srv, "/rank-sandbox.js").await;
    assert_eq!(res.status().as_u16(), 200);
    assert_eq!(
        res.headers()["content-security-policy"],
        "default-src 'none'; script-src 'unsafe-eval'; connect-src 'none'"
    );
    assert_eq!(res.headers().get_all("content-security-policy").iter().count(), 1);
    assert_eq!(res.headers()["x-content-type-options"], "nosniff");

    let res = fetch(&srv, "/data/catalog.json").await;
    assert_eq!(res.status().as_u16(), 200);
    assert_eq!(res.headers()["content-type"], "application/json");
    assert_eq!(res.headers()["cache-control"], "no-cache");

    for p in [
        "/../secret.txt",
        "/%2e%2e/secret.txt",
        "/data/../../secret.txt",
        "/img/..%2f..%2fsecret.txt",
        "/.hidden",
        "/nothing.html",
    ] {
        let out = raw_get(&srv, p).await;
        assert!(!out.contains("outside the web root") && !out.contains("\r\n\r\nhidden"), "{p} leaked");
        assert!(
            out.starts_with("HTTP/1.1 404") || out.starts_with("HTTP/1.1 400"),
            "{p}: {}",
            out.lines().next().unwrap_or("")
        );
    }
    let res = srv.http.post(format!("{}/index.html", srv.base)).send().await.unwrap();
    assert_eq!(res.status().as_u16(), 405);

    let (s, v) = srv.get("/api/health", None).await;
    assert_eq!(s, 200);
    assert_eq!(v, json!({"ok": true, "version": env!("CARGO_PKG_VERSION"), "chains": {}}));
    let res = fetch(&srv, "/api/health").await;
    assert_eq!(res.headers()["cache-control"], "no-store");
    assert!(res.headers().get("content-security-policy").is_some());
    let (s, v) = srv.get("/api/nothing", None).await;
    assert_eq!((s, code(&v)), (404, "E_NOT_FOUND"));
    let (s, v) = srv.call(reqwest::Method::DELETE, "/api/health", None, None).await;
    assert_eq!((s, code(&v)), (404, "E_NOT_FOUND"));
}

#[test]
fn binary_subcommands() {
    let bin = env!("CARGO_BIN_EXE_akhuzan-market");
    let out = std::process::Command::new(bin).arg("version").output().unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        format!("akhuzan-market {}", env!("CARGO_PKG_VERSION"))
    );

    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("web")).unwrap();
    std::fs::write(dir.path().join("web/index.html"), "x").unwrap();
    let cfg = dir.path().join("config.toml");
    std::fs::write(
        &cfg,
        format!(
            "data_dir = {:?}\nweb_dir = {:?}\nsite_origin = \"https://market.example\"\nsecret = \"env:AKHUZAN_TEST_SECRET\"\n",
            dir.path().join("data").to_str().unwrap(),
            dir.path().join("web").to_str().unwrap()
        ),
    )
    .unwrap();
    let out = std::process::Command::new(bin)
        .args(["--config", cfg.to_str().unwrap(), "check"])
        .env("AKHUZAN_TEST_SECRET", SECRET)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{stdout} {}", String::from_utf8_lossy(&out.stderr));
    assert!(stdout.contains("sign-in domain market.example"));
    assert!(stdout.contains("admin        off (no admin_token)"), "{stdout}");
    assert!(stdout.contains("backups      off"), "{stdout}");
    assert!(stdout.contains("config ok"));
    assert!(dir.path().join("data/akhuzan-market.db").exists());

    let out = std::process::Command::new(bin)
        .args(["--config", cfg.to_str().unwrap(), "check"])
        .env_remove("AKHUZAN_TEST_SECRET")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("AKHUZAN_TEST_SECRET"));
}

#[tokio::test]
async fn admin_listener() {
    let srv = start_with(&format!("admin_token = \"{ADMIN_TOKEN}\"\n"), "http").await;
    use reqwest::Method;
    // The token, and only the token, opens it.
    let (st, v) = srv.admin(Method::GET, "/admin/health", None, None).await;
    assert_eq!((st, code(&v)), (401, "E_AUTH"));
    let (st, _) = srv.admin(Method::GET, "/admin/health", Some("admin-token-0123456789abcdeX"), None).await;
    assert_eq!(st, 401);
    let (st, _) = srv.admin(Method::GET, "/admin/health", Some("admin"), None).await;
    assert_eq!(st, 401);
    let (st, v) = srv.admin(Method::GET, "/admin/health", Some(ADMIN_TOKEN), None).await;
    assert_eq!(st, 200, "{v}");
    assert_eq!(v["referrals"], json!({"queued": 0, "failed": 0}));
    assert_eq!(v["reports"], json!({"open": 0}));
    assert_eq!(v["backups"]["key"], false);
    let (st, _) = srv.admin(Method::GET, "/admin/nothing", None, None).await;
    assert_eq!(st, 401, "unknown paths are behind the token too");
    // Nothing of it on the public listener.
    for p in ["/admin/health", "/admin/referrals", "/api/admin/referrals", "/api/admin/health"] {
        let (st, _) = srv.get(p, Some(ADMIN_TOKEN)).await;
        assert_eq!(st, 404, "{p} on the public listener");
    }
    let (st, _) = srv.post("/admin/backup", Some(ADMIN_TOKEN), json!({})).await;
    assert_eq!(st, 405, "the public listener serves files only outside /api");

    // Reports are worked here: a reported message is shown with its text.
    let buyer = srv.sign_in(30).await;
    let shop = srv.sign_in(31).await;
    srv.add_item("e204ed08-lamp0001", Some(&shop.address), "台灯");
    let (_, c) = srv.post("/api/conversations", Some(&buyer.token), json!({"item": "e204ed08-lamp0001"})).await;
    let conv = c["id"].as_i64().unwrap();
    let (_, m) = srv
        .post(
            &format!("/api/conversations/{conv}/messages"),
            Some(&shop.token),
            json!({"text": "加我私下转账"}),
        )
        .await;
    let target = format!("{conv}:{}", m["id"]);
    let (st, _) = srv
        .post(
            "/api/reports",
            Some(&buyer.token),
            json!({"kind": "message", "target": target, "reason": "scam"}),
        )
        .await;
    assert_eq!(st, 200);
    let (st, _) = srv
        .post(
            "/api/reports",
            Some(&buyer.token),
            json!({"kind": "item", "target": "e204ed08-lamp0001", "reason": "mismatch"}),
        )
        .await;
    assert_eq!(st, 200);
    let (st, v) = srv.admin(Method::GET, "/admin/reports", Some(ADMIN_TOKEN), None).await;
    assert_eq!(st, 200, "{v}");
    let rows = v.as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["status"], "open");
    assert_eq!(rows[0]["message"]["text"], "加我私下转账");
    assert_eq!(rows[0]["message"]["from"], shop.address);
    assert!(rows[1].get("message").is_none());
    let id = rows[0]["id"].as_i64().unwrap();
    let (st, _) = srv
        .admin(
            Method::POST,
            &format!("/admin/reports/{id}"),
            Some(ADMIN_TOKEN),
            Some(json!({"status": "open"})),
        )
        .await;
    assert_eq!(st, 400);
    let (st, _) = srv
        .admin(
            Method::POST,
            &format!("/admin/reports/{id}"),
            Some(ADMIN_TOKEN),
            Some(json!({"status": "closed"})),
        )
        .await;
    assert_eq!(st, 200);
    let (_, v) = srv.admin(Method::GET, "/admin/reports?status=open", Some(ADMIN_TOKEN), None).await;
    assert_eq!(v.as_array().unwrap().len(), 1);
    let (_, v) = srv.admin(Method::GET, "/admin/reports?status=all", Some(ADMIN_TOKEN), None).await;
    assert_eq!(v[0]["status"], "closed");
    assert!(v[0]["closedAt"].is_string());
    let (st, _) = srv.admin(Method::GET, "/admin/reports?status=x", Some(ADMIN_TOKEN), None).await;
    assert_eq!(st, 400);
    let (st, _) = srv
        .admin(Method::POST, "/admin/reports/999", Some(ADMIN_TOKEN), Some(json!({"status": "closed"})))
        .await;
    assert_eq!(st, 404);

    // The referral queue's write-back checks what it is given.
    let (st, v) = srv.admin(Method::GET, "/admin/referrals?status=all", Some(ADMIN_TOKEN), None).await;
    assert_eq!((st, v), (200, json!([])));
    let (st, _) = srv
        .admin(Method::POST, "/admin/referrals/1", Some(ADMIN_TOKEN), Some(json!({"tx": "0x12"})))
        .await;
    assert_eq!(st, 400);
    let (st, _) = srv
        .admin(
            Method::POST,
            "/admin/referrals/1",
            Some(ADMIN_TOKEN),
            Some(json!({"tx": format!("0x{}", "ab".repeat(32)), "error": "x"})),
        )
        .await;
    assert_eq!(st, 400);
    let (st, _) = srv
        .admin(
            Method::POST,
            "/admin/referrals/1",
            Some(ADMIN_TOKEN),
            Some(json!({"tx": format!("0x{}", "ab".repeat(32))})),
        )
        .await;
    assert_eq!(st, 404);
    // No backup key: no backup.
    let (st, v) = srv.admin(Method::POST, "/admin/backup", Some(ADMIN_TOKEN), None).await;
    assert_eq!((st, code(&v)), (403, "E_FORBIDDEN"), "{v}");

    // Reports per account per day are bounded.
    for i in 2..20 {
        let (st, _) = srv
            .post(
                "/api/reports",
                Some(&buyer.token),
                json!({"kind": "item", "target": format!("item-{i}"), "reason": "other"}),
            )
            .await;
        assert_eq!(st, 200);
    }
    let (st, v) = srv
        .post(
            "/api/reports",
            Some(&buyer.token),
            json!({"kind": "item", "target": "one-more", "reason": "other"}),
        )
        .await;
    assert_eq!((st, code(&v)), (429, "E_RATE"));
}

#[tokio::test]
async fn no_admin_listener_without_a_token() {
    let srv = start().await;
    assert!(srv.admin.is_none());
    // The handler refuses anyway when the token is empty, should it ever be served.
    let cfg = Config::parse(&format!(
        "data_dir = {:?}\nweb_dir = {:?}\nsite_origin = \"http://127.0.0.1:1\"\nsecret = \"{SECRET}\"\n",
        srv.data.to_str().unwrap(),
        srv.data.parent().unwrap().join("web").to_str().unwrap()
    ))
    .unwrap();
    let app = App::open(cfg).unwrap();
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let a = l.local_addr().unwrap();
    let r = app::admin_router(app);
    tokio::spawn(async move { axum::serve(l, r).await });
    let res = srv.http.get(format!("http://{a}/admin/health")).bearer_auth("").send().await.unwrap();
    assert_eq!(res.status().as_u16(), 401);
}

#[tokio::test]
async fn visitor_limits() {
    let srv = start_with("client_ip_header = \"X-Visitor\"\n", "http").await;
    let ask = |ip: Option<&'static str>| {
        let mut rb = srv
            .http
            .post(format!("{}/api/auth/challenge", srv.base))
            .json(&json!({"address": "0x1111111111111111111111111111111111111111"}));
        if let Some(ip) = ip {
            rb = rb.header("x-visitor", ip);
        }
        rb.send()
    };
    for _ in 0..20 {
        assert_eq!(ask(Some("198.51.100.1")).await.unwrap().status().as_u16(), 200);
    }
    let res = ask(Some("198.51.100.1")).await.unwrap();
    assert_eq!(res.status().as_u16(), 429);
    let wait: u64 = res.headers()["retry-after"].to_str().unwrap().parse().unwrap();
    assert!((1..=3).contains(&wait), "{wait}");
    assert_eq!(res.headers()["x-content-type-options"], "nosniff", "headers on refusals too");
    let v: Value = res.json().await.unwrap();
    assert_eq!(code(&v), "E_RATE");
    assert!(!v.to_string().contains("198.51.100"), "the address is not echoed");
    // Another visitor behind the same tunnel has its own bucket; so has the tunnel itself.
    assert_eq!(ask(Some("198.51.100.2")).await.unwrap().status().as_u16(), 200);
    assert_eq!(ask(None).await.unwrap().status().as_u16(), 200);
    // Other kinds of request are counted apart.
    assert_eq!(srv.get("/api/health", None).await.0, 200);
    // Asking for an address's sign-in message never evicts another one for it.
    let n: i64 = srv
        .db()
        .query_row(
            "SELECT COUNT(*) FROM auth_nonces WHERE address = '0x1111111111111111111111111111111111111111'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 22);
}

#[tokio::test]
async fn hardening() {
    let srv = start_with("", "https").await;
    // Headers: HSTS for an https site, the policies, CORP on the interface only.
    let res = fetch(&srv, "/").await;
    let h = res.headers();
    assert_eq!(h["strict-transport-security"], "max-age=31536000; includeSubDomains");
    assert_eq!(h["permissions-policy"], "camera=(), microphone=(), geolocation=(), payment=(), usb=()");
    assert_eq!(h["cross-origin-opener-policy"], "same-origin");
    assert!(h.get("cross-origin-resource-policy").is_none());
    let res = fetch(&srv, "/api/health").await;
    assert_eq!(res.headers()["cross-origin-resource-policy"], "same-origin");
    let res = fetch(&srv, "/data/x.json").await;
    assert!(res.headers().get("cross-origin-resource-policy").is_none());
    let plain = start().await;
    assert!(fetch(&plain, "/").await.headers().get("strict-transport-security").is_none());

    // /img/ serves only the names the server writes.
    let img = srv.data.join("img");
    std::fs::write(img.join("evil.html"), "<script>alert(1)</script>").unwrap();
    std::fs::write(img.join(format!("{}.svg", "ab".repeat(32))), "<svg/>").unwrap();
    std::fs::write(img.join(format!("{}.jpg", "ab".repeat(32))), [0xff, 0xd8, 0xff]).unwrap();
    assert_eq!(fetch(&srv, "/img/evil.html").await.status().as_u16(), 404);
    assert_eq!(fetch(&srv, &format!("/img/{}.svg", "ab".repeat(32))).await.status().as_u16(), 404);
    let res = fetch(&srv, &format!("/img/{}.jpg", "ab".repeat(32))).await;
    assert_eq!(res.status().as_u16(), 200);
    assert_eq!(res.headers()["content-type"], "image/jpeg");

    // A directory redirect is rebuilt from the path: `//en` must not send the browser to a host.
    let out = raw_get(&srv, "//en").await;
    assert!(out.contains("location: /en/\r\n"), "{out}");
    let out = raw_get(&srv, "/en//").await;
    assert!(out.starts_with("HTTP/1.1 200"), "{}", out.lines().next().unwrap_or(""));

    // A small file that declares a huge picture is refused before it is decoded.
    let user = srv.sign_in(40).await;
    let (st, v) = srv
        .upload(reqwest::Method::PUT, "/api/me/avatar", &user.token, "image/png", png_header_only(8000, 8000))
        .await;
    assert_eq!((st, code(&v)), (400, "E_FORM"), "{v}");
    assert!(v["error"]["message"].as_str().unwrap().contains("megapixels"), "{v}");

    // Deceptive characters do not reach a profile.
    let (st, v) = srv.put("/api/me", Some(&user.token), json!({"nickname": "官方\u{202E}客服\u{200B}"})).await;
    assert_eq!(st, 200);
    assert_eq!(v["nickname"], "官方客服");

    // Sessions per account are bounded: signing in again ends the one used least lately.
    {
        let db = srv.db();
        for i in 0..25u8 {
            db.execute(
                "INSERT INTO sessions (token_hash, address, created_at, expires_at) VALUES (?, ?, ?, ?)",
                rusqlite::params![vec![i; 32], user.address, 1000 + i as i64, 4_000_000_000i64],
            )
            .unwrap();
        }
    }
    // The first sign-in of all, and in use today.
    srv.db()
        .execute(
            "UPDATE sessions SET created_at = 1 WHERE token_hash = ?",
            [&Sha256::digest(user.token.as_bytes())[..]],
        )
        .unwrap();
    let again = srv.sign_in(40).await;
    let n: i64 = srv
        .db()
        .query_row("SELECT COUNT(*) FROM sessions WHERE address = ?", [&user.address], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 20);
    assert_eq!(srv.get("/api/me", Some(&again.token)).await.0, 200, "the newest session stays");
    assert_eq!(
        srv.get("/api/me", Some(&user.token)).await.0,
        200,
        "so does one in use, however long ago it began"
    );
}

/// A PNG of a signature, an IHDR naming `w`×`h`, a token IDAT and an IEND: what a
/// decompression bomb shows before its data.
fn png_header_only(w: u32, h: u32) -> Vec<u8> {
    fn crc(bytes: &[u8]) -> u32 {
        let mut c = 0xffff_ffffu32;
        for b in bytes {
            c ^= *b as u32;
            for _ in 0..8 {
                c = if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc(&body).to_be_bytes());
    }
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &[0x78, 0x9c, 0x03, 0x00]);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// A seller key that names an account in its listing gets that account's inbox only once the
/// account names the key back.
#[tokio::test]
async fn shop_binding() {
    let srv = start().await;
    let buyer = srv.sign_in(40).await;
    let shop = srv.sign_in(41).await;
    let (b, sh) = (Some(buyer.token.as_str()), Some(shop.token.as_str()));
    let other = "0x8888888888888888888888888888888888888888";
    // A listing by `other` names the shop's account; the account has said nothing.
    srv.db()
        .execute(
            "INSERT INTO items (id, seller, account, title, image_sha, on_sale) VALUES (?,?,?,?,?,1)",
            params!["8888888888888888-fake0001", other, shop.address, "借名", "ab".repeat(32)],
        )
        .unwrap();
    let (st, v) = srv.post("/api/conversations", b, json!({"item": "8888888888888888-fake0001"})).await;
    assert_eq!((st, code(&v)), (400, "E_FORM"), "{v}");

    let (st, v) = srv.get("/api/me", sh).await;
    assert_eq!((st, v["sellers"].clone()), (200, json!([])));
    let (st, v) = srv
        .put(&format!("/api/me/sellers/{}", other.to_uppercase().replace("0X", "0x")), sh, json!({}))
        .await;
    assert_eq!((st, v["sellers"].clone()), (200, json!([other])), "{v}");
    // Twice is once; someone else naming the key changes nothing for the shop.
    assert_eq!(srv.put(&format!("/api/me/sellers/{other}"), sh, json!({})).await.1["sellers"], json!([other]));
    assert_eq!(srv.put(&format!("/api/me/sellers/{other}"), b, json!({})).await.0, 200);
    assert_eq!(srv.put("/api/me/sellers/0x12", sh, json!({})).await.0, 400);
    assert_eq!(srv.put(&format!("/api/me/sellers/{other}"), None, json!({})).await.0, 401);
    let (st, v) = srv.post("/api/conversations", b, json!({"item": "8888888888888888-fake0001"})).await;
    assert_eq!(st, 200, "{v}");

    let (st, v) = srv.call(reqwest::Method::DELETE, &format!("/api/me/sellers/{other}"), sh, None).await;
    assert_eq!((st, v["sellers"].clone()), (200, json!([])));
    srv.add_item("8888888888888888-fake0002", None, "x");
    srv.db()
        .execute(
            "UPDATE items SET seller = ?, account = ? WHERE id = '8888888888888888-fake0002'",
            params![other, shop.address],
        )
        .unwrap();
    let (st, v) = srv.post("/api/conversations", b, json!({"item": "8888888888888888-fake0002"})).await;
    assert_eq!((st, code(&v)), (400, "E_FORM"), "{v}");
}

/// A small picture cannot carry megabytes behind it, and a burst of sign-ins never ends the
/// session just made.
#[tokio::test]
async fn padded_pictures_and_session_cap() {
    let srv = start().await;
    let u = srv.sign_in(50).await;
    let mut padded = jpeg(16, 16);
    padded.extend_from_slice(b"<html><script>alert(1)</script>");
    padded.resize(2 * 1024 * 1024, b'A');
    let (st, v) = srv.upload(reqwest::Method::POST, "/api/images", &u.token, "image/jpeg", padded).await;
    assert_eq!((st, code(&v)), (400, "E_FORM"), "{v}");
    let (st, v) = srv.upload(reqwest::Method::POST, "/api/images", &u.token, "image/jpeg", jpeg(600, 800)).await;
    assert_eq!(st, 200, "{v}");

    // Twenty-five sessions made in this same second, then one more sign-in.
    let now: i64 = srv
        .db()
        .query_row("SELECT created_at FROM sessions WHERE address = ?", [&u.address], |r| r.get(0))
        .unwrap();
    for i in 0..25u8 {
        srv.db()
            .execute(
                "INSERT INTO sessions (token_hash, address, created_at, expires_at) VALUES (?,?,?,?)",
                params![vec![i; 32], u.address, now + 5, now + 5 + 30 * 86_400],
            )
            .unwrap();
    }
    let last = srv.sign_in(50).await.token;
    assert_eq!(srv.get("/api/me", Some(&last)).await.0, 200, "the session just made is live");
    let n: i64 = srv
        .db()
        .query_row("SELECT COUNT(*) FROM sessions WHERE address = ?", [&u.address], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 20);
}

/// A user name and password: the server keeps a sealed box for whoever proves the key and
/// hands it to whoever shows the asking key; five wrong tries lock the name; the key's
/// holder sets a new password, which ends the other sessions.
#[tokio::test]
async fn vaults() {
    let srv = start().await;
    let k = key(81);
    let address = address_of(&k);
    let kept = |auth: &str, fill: &str| json!({"auth": auth.repeat(32), "boxNonce": fill.repeat(12), "sealed": fill.repeat(32)});
    let signed = |k: &k256::ecdsa::SigningKey, a: &str, ch: Value, extra: Value| {
        let mut body = json!({"address": a, "nonce": ch["nonce"], "signature": sign(k, ch["message"].as_str().unwrap())});
        for (key, v) in extra.as_object().unwrap() {
            body[key] = v.clone();
        }
        body
    };
    let named = |name: &str, auth: &str, fill: &str| {
        let mut v = kept(auth, fill);
        v["username"] = json!(name);
        v
    };

    // Created: signed in, and the account says its user name (lower case).
    let ch = srv.challenge(&address).await;
    let (st, v) = srv
        .post("/api/auth/vault/create", None, signed(&k, &address, ch, named("Alice_01", "a1", "b2")))
        .await;
    assert_eq!(
        (st, v["account"]["username"].as_str(), v["account"]["address"].as_str()),
        (200, Some("alice_01"), Some(address.as_str())),
        "{v}"
    );
    let token = v["token"].as_str().unwrap().to_string();
    // Somebody else cannot take the name.
    let k2 = key(82);
    let a2 = address_of(&k2);
    let ch = srv.challenge(&a2).await;
    let (st, v) = srv
        .post("/api/auth/vault/create", None, signed(&k2, &a2, ch, named("alice_01", "c3", "d4")))
        .await;
    assert_eq!((st, v["error"]["code"].as_str()), (409, Some("E_TAKEN")), "{v}");

    // The box goes to the right asking key only; an unknown name answers the same as a wrong one.
    let open = |name: &str, auth: &str| srv.post("/api/auth/vault/open", None, json!({"username": name, "auth": auth.repeat(32)}));
    let (st, v) = open("ALICE_01", "a1").await;
    assert_eq!(
        (st, v["address"].as_str(), v["boxNonce"].as_str(), v["sealed"].as_str()),
        (200, Some(address.as_str()), Some("b2".repeat(12).as_str()), Some("b2".repeat(32).as_str())),
        "{v}"
    );
    let (st, v) = open("nobody_here", "a1").await;
    assert_eq!((st, v["error"]["code"].as_str()), (401, Some("E_AUTH")));
    for _ in 0..4 {
        let (st, v) = open("alice_01", "ee").await;
        assert_eq!((st, v["error"]["code"].as_str()), (401, Some("E_AUTH")), "{v}");
    }
    // The fifth wrong one locks it, for the right password too.
    assert_eq!(open("alice_01", "ee").await.1["error"]["code"], "E_LOCKED");
    let (st, v) = open("alice_01", "a1").await;
    assert_eq!((st, v["error"]["code"].as_str()), (423, Some("E_LOCKED")), "{v}");
    // Once the lock has run out it opens, and the count starts again.
    srv.db().execute("UPDATE vaults SET locked_until = 1 WHERE username = 'alice_01'", []).unwrap();
    assert_eq!(open("alice_01", "a1").await.0, 200);
    let left: (i64, i64) = srv
        .db()
        .query_row("SELECT fails, locked_until FROM vaults WHERE username = 'alice_01'", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(left, (0, 0));

    // A new password from the key's holder: the other sessions end, the old asking key is dead.
    let ch = srv.challenge(&address).await;
    let (st, v) = srv.post("/api/auth/vault/reset", None, signed(&k, &address, ch, kept("f5", "06"))).await;
    assert_eq!((st, v["username"].as_str()), (200, Some("alice_01")), "{v}");
    let fresh = v["token"].as_str().unwrap().to_string();
    assert_eq!(srv.get("/api/me", Some(&token)).await.0, 401, "the session from before the reset is over");
    assert_eq!(srv.get("/api/me", Some(&fresh)).await.0, 200);
    assert_eq!(open("alice_01", "a1").await.0, 401);
    assert_eq!(open("alice_01", "f5").await.1["sealed"], "06".repeat(32));

    // Deleting the account takes the box with it.
    assert_eq!(srv.call(reqwest::Method::DELETE, "/api/me", Some(&fresh), None).await.0, 200);
    let n: i64 = srv.db().query_row("SELECT COUNT(*) FROM vaults", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);
}

/// A user name and password as a second way into an account that signs in with a wallet or
/// Eravon: the same account, set anew from that sign-in with no need of the old ones, and
/// never an address of its holder's.
#[tokio::test]
async fn a_password_for_a_wallet_account() {
    let srv = start().await;
    let user = srv.sign_in(101).await;
    let token = user.token.as_str();
    let (_, me) = srv.get("/api/me", Some(token)).await;
    assert_eq!(
        (me["askPassword"].as_bool(), me["made"].as_bool(), me["username"].is_null()),
        (Some(true), Some(false), true),
        "{me}"
    );
    let body = |k: u8, name: &'static str, auth: &'static str| {
        let srv = &srv;
        async move {
            let (k, a) = (key(k), address_of(&key(k)));
            let ch = srv.challenge(&a).await;
            json!({"address": a, "nonce": ch["nonce"], "signature": sign(&k, ch["message"].as_str().unwrap()), "username": name,
                   "auth": auth.repeat(32), "boxNonce": "b2".repeat(12), "sealed": "b2".repeat(32)})
        }
    };
    let link = |t: Option<&'static str>, b: Value| srv.post("/api/auth/vault/link", t, b);
    let leak = |t: &str| -> &'static str { Box::leak(t.to_string().into_boxed_str()) };
    let open = |name: &str, auth: &str| srv.post("/api/auth/vault/open", None, json!({"username": name, "auth": auth.repeat(32)}));

    // Only the signed-in account sets one; an agent's token does not.
    assert_eq!(link(None, body(102, "carol", "a1").await).await.0, 401);
    let (_, v) = srv.post("/api/me/tokens", Some(token), json!({"label": "agent"})).await;
    let agent = leak(v["token"].as_str().unwrap());
    assert_eq!(link(Some(agent), body(102, "carol", "a1").await).await.0, 401);
    // A key that has a place here already is refused: this account's own, another account's.
    let other = srv.sign_in(103).await;
    assert_eq!(link(Some(leak(token)), body(101, "carol", "a1").await).await.0, 409);
    assert_eq!(link(Some(leak(token)), body(103, "carol", "a1").await).await.0, 409);

    let (st, v) = link(Some(leak(token)), body(102, "Carol", "a1").await).await;
    assert_eq!(st, 200, "{v}");
    assert_eq!(
        (v["address"].as_str(), v["username"].as_str()),
        (Some(user.address.as_str()), Some("carol")),
        "{v}"
    );
    assert_eq!(
        (v["words"].as_bool(), v["made"].as_bool(), v["askPassword"].as_bool()),
        (Some(false), Some(false), Some(false)),
        "{v}"
    );
    assert_eq!(v["proven"], json!([]), "the password's key is no address of the holder's");
    // The key signs in to the account it was made for, and makes none of its own.
    let key_address = address_of(&key(102));
    let (_, v) = open("carol", "a1").await;
    assert_eq!(v["address"].as_str(), Some(key_address.as_str()));
    let phone = srv.sign_in(102).await;
    assert_eq!(srv.get("/api/me", Some(&phone.token)).await.1["address"].as_str(), Some(user.address.as_str()));
    let n: i64 = srv
        .db()
        .query_row("SELECT COUNT(*) FROM accounts WHERE address = ?", [&key_address], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);
    // It is no account's proven address either, and starts no user-name account.
    let (st, _) = srv.post("/api/proofs/wallet", Some(&other.token), json!({"address": key_address})).await;
    assert_eq!(st, 409);
    assert_eq!(srv.post("/api/auth/vault/create", None, body(102, "mallory", "a1").await).await.0, 409);
    // The wallet is still the holder's own address; the password's key is not.
    let put = |a: String| srv.call(reqwest::Method::PUT, "/api/me/promoter", Some(leak(token)), Some(json!({"address": a})));
    assert_eq!(put(key_address).await.0, 403);
    assert_eq!(put(user.address.clone()).await.0, 200);
    // Passed over: not asked again.
    assert_eq!(srv.post("/api/auth/vault/skip", Some(&other.token), json!({})).await.0, 200);
    assert_eq!(srv.get("/api/me", Some(&other.token)).await.1["askPassword"], false);
}

/// The password is a shortcut: whoever is signed in by the wallet sets it anew, takes it off,
/// or says not to be asked.
#[tokio::test]
async fn a_password_set_anew_and_taken_off() {
    let srv = start().await;
    let user = srv.sign_in(101).await;
    let token = user.token.as_str();
    let body = |k: u8, name: &'static str, auth: &'static str| {
        let srv = &srv;
        async move {
            let (k, a) = (key(k), address_of(&key(k)));
            let ch = srv.challenge(&a).await;
            json!({"address": a, "nonce": ch["nonce"], "signature": sign(&k, ch["message"].as_str().unwrap()), "username": name,
                   "auth": auth.repeat(32), "boxNonce": "b2".repeat(12), "sealed": "b2".repeat(32)})
        }
    };
    let link = |t: Option<&'static str>, b: Value| srv.post("/api/auth/vault/link", t, b);
    let leak = |t: &str| -> &'static str { Box::leak(t.to_string().into_boxed_str()) };
    let open = |name: &str, auth: &str| srv.post("/api/auth/vault/open", None, json!({"username": name, "auth": auth.repeat(32)}));

    assert_eq!(link(Some(leak(token)), body(102, "carol", "a1").await).await.0, 200);
    // Nobody else takes the name.
    let (st, v) = link(Some(leak(&srv.sign_in(104).await.token)), body(107, "carol", "a1").await).await;
    assert_eq!((st, v["error"]["code"].as_str()), (409, Some("E_TAKEN")), "{v}");
    let phone = srv.sign_in(102).await;
    // Both forgotten: set anew from the wallet's sign-in. The old name is free, the phone is out.
    let (st, v) = link(Some(leak(token)), body(105, "carol_2", "c3").await).await;
    assert_eq!((st, v["username"].as_str()), (200, Some("carol_2")), "{v}");
    assert_eq!(srv.get("/api/me", Some(&phone.token)).await.0, 401);
    assert_eq!(srv.get("/api/me", Some(token)).await.0, 200);
    assert_eq!(open("carol", "a1").await.0, 401);
    // Changed with the password itself: still the same account.
    let ch = srv.challenge(&address_of(&key(105))).await;
    let reset = json!({"address": address_of(&key(105)), "nonce": ch["nonce"], "signature": sign(&key(105), ch["message"].as_str().unwrap()),
                       "auth": "e5".repeat(32), "boxNonce": "06".repeat(12), "sealed": "06".repeat(32)});
    let (st, v) = srv.post("/api/auth/vault/reset", None, reset).await;
    assert_eq!((st, v["account"]["address"].as_str()), (200, Some(user.address.as_str())), "{v}");
    let token = leak(v["token"].as_str().unwrap());

    // Taken off: the password opens nothing, and the page asks no more.
    let (st, v) = srv.call(reqwest::Method::DELETE, "/api/auth/vault/link", Some(token), None).await;
    assert_eq!((st, v["username"].is_null(), v["askPassword"].as_bool()), (200, true, Some(false)), "{v}");
    assert_eq!(open("carol_2", "e5").await.0, 401);
    // Set again, then the account deleted: the box goes with it.
    assert_eq!(link(Some(token), body(106, "carol", "a1").await).await.0, 200);
    assert_eq!(srv.call(reqwest::Method::DELETE, "/api/me", Some(token), None).await.0, 200);
    let n: i64 = srv.db().query_row("SELECT COUNT(*) FROM vaults", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);
}

/// A user-name account sets its password anew by an address linked to it; with none, only its
/// recovery words do, and its password cannot be taken off.
#[tokio::test]
async fn a_forgotten_password_and_a_linked_wallet() {
    let srv = start().await;
    let vault = |k: u8, name: &'static str| {
        let srv = &srv;
        async move {
            let (k, a) = (key(k), address_of(&key(k)));
            let ch = srv.challenge(&a).await;
            json!({"address": a, "nonce": ch["nonce"], "signature": sign(&k, ch["message"].as_str().unwrap()), "username": name,
                   "auth": "a1".repeat(32), "boxNonce": "b2".repeat(12), "sealed": "b2".repeat(32)})
        }
    };
    let (st, v) = srv.post("/api/auth/vault/create", None, vault(111, "dave").await).await;
    assert_eq!(
        (st, v["account"]["words"].as_bool(), v["account"]["made"].as_bool()),
        (200, Some(true), Some(true)),
        "{v}"
    );
    let own = v["account"]["address"].as_str().unwrap().to_string();
    let token = v["token"].as_str().unwrap().to_string();
    assert_eq!(srv.post("/api/auth/vault/link", Some(&token), vault(112, "dave").await).await.0, 403);
    assert_eq!(srv.call(reqwest::Method::DELETE, "/api/auth/vault/link", Some(&token), None).await.0, 403);
    // A wallet linked: signing in with it opens the account, and sets a new password.
    let w = key(113);
    let (_, q) = srv.post("/api/proofs/wallet", Some(&token), json!({"address": address_of(&w)})).await;
    let proof = json!({"nonce": q["nonce"], "signature": sign(&w, q["message"].as_str().unwrap())});
    assert_eq!(srv.post("/api/proofs", Some(&token), proof).await.0, 200);
    let by_wallet = srv.sign_in(113).await;
    assert_eq!(srv.get("/api/me", Some(&by_wallet.token)).await.1["address"].as_str(), Some(own.as_str()));
    let (st, v) = srv.post("/api/auth/vault/link", Some(&by_wallet.token), vault(114, "dave").await).await;
    assert_eq!(
        (st, v["username"].as_str(), v["words"].as_bool(), v["made"].as_bool()),
        (200, Some("dave"), Some(false), Some(true)),
        "{v}"
    );
    // The account's own address is still the page's key, not one to be paid at.
    let put = json!({"address": own});
    assert_eq!(
        srv.call(reqwest::Method::PUT, "/api/me/promoter", Some(&by_wallet.token), Some(put)).await.0,
        403
    );
    // The recovery words still work: they give the account's own key its box back.
    let (st, v) = srv.post("/api/auth/vault/create", None, vault(111, "dave").await).await;
    assert_eq!(
        (st, v["account"]["address"].as_str(), v["account"]["words"].as_bool()),
        (200, Some(own.as_str()), Some(true)),
        "{v}"
    );
}

/// What the vault routes refuse: a malformed name or box, a signature from another key, a
/// reset for an address that keeps no user name.
#[tokio::test]
async fn vault_refusals() {
    let srv = start().await;
    let (k, k2) = (key(83), key(84));
    let (a, a2) = (address_of(&k), address_of(&k2));
    let body = |name: &str| {
        json!({"address": a, "nonce": "0".repeat(32), "signature": format!("0x{}", "11".repeat(65)), "username": name,
                                    "auth": "a1".repeat(32), "boxNonce": "b2".repeat(12), "sealed": "b2".repeat(32)})
    };
    // Shape is checked before the signature, and spends no nonce.
    for bad in ["ab", "有中文", "-dash", "has space", &"a".repeat(25)] {
        assert_eq!(srv.post("/api/auth/vault/create", None, body(bad)).await.0, 400, "{bad}");
    }
    let mut short = body("carol");
    short["sealed"] = json!("b2".repeat(31));
    assert_eq!(srv.post("/api/auth/vault/create", None, short).await.0, 400);
    // A signature from another key creates nothing.
    let ch = srv.challenge(&a2).await;
    let forged = json!({"address": a2, "nonce": ch["nonce"], "signature": sign(&k, ch["message"].as_str().unwrap()),
                        "username": "mallory", "auth": "c3".repeat(32), "boxNonce": "d4".repeat(12), "sealed": "d4".repeat(32)});
    assert_eq!(srv.post("/api/auth/vault/create", None, forged).await.0, 401);
    assert_eq!(
        srv.post("/api/auth/vault/open", None, json!({"username": "mallory", "auth": "c3".repeat(32)}))
            .await
            .0,
        401
    );
    // An address with no user name has nothing to reset.
    let ch = srv.challenge(&a2).await;
    let reset = json!({"address": a2, "nonce": ch["nonce"], "signature": sign(&k2, ch["message"].as_str().unwrap()),
                       "auth": "c3".repeat(32), "boxNonce": "d4".repeat(12), "sealed": "d4".repeat(32)});
    assert_eq!(srv.post("/api/auth/vault/reset", None, reset).await.0, 404);
}

/// What the mock push service and the mock Bot API saw.
#[derive(Default)]
struct Seen {
    /// (path, authorization, content-encoding, ttl, body)
    pushes: Vec<(String, String, String, String, Vec<u8>)>,
    /// Bodies of sendMessage.
    sent: Vec<Value>,
    /// The bot's other calls: method and body.
    calls: Vec<(String, Value)>,
    /// Updates getUpdates hands out once.
    updates: Vec<Value>,
}

/// A push service and a Bot API on one loopback port.
async fn mock_services() -> (String, std::sync::Arc<std::sync::Mutex<Seen>>) {
    use axum::body::Bytes;
    use axum::extract::{Path, State};
    use axum::http::{HeaderMap, StatusCode};
    use axum::routing::post;
    type S = std::sync::Arc<std::sync::Mutex<Seen>>;
    let seen: S = Default::default();
    async fn push(State(s): State<S>, Path(id): Path<String>, h: HeaderMap, body: Bytes) -> StatusCode {
        let get = |k: &str| h.get(k).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
        s.lock()
            .unwrap()
            .pushes
            .push((id.clone(), get("authorization"), get("content-encoding"), get("ttl"), body.to_vec()));
        if id == "gone" {
            StatusCode::GONE
        } else {
            StatusCode::CREATED
        }
    }
    async fn bot(State(s): State<S>, Path((_, method)): Path<(String, String)>, axum::Json(body): axum::Json<Value>) -> axum::Json<Value> {
        match method.as_str() {
            "getUpdates" => {
                let got: Vec<Value> = std::mem::take(&mut s.lock().unwrap().updates);
                if got.is_empty() {
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                }
                axum::Json(json!({"ok": true, "result": got}))
            }
            "sendMessage" => {
                s.lock().unwrap().sent.push(body);
                axum::Json(json!({"ok": true, "result": {}}))
            }
            _ => {
                s.lock().unwrap().calls.push((method, body));
                axum::Json(json!({"ok": true, "result": {}}))
            }
        }
    }
    let router = axum::Router::new()
        .route("/push/{id}", post(push))
        .route("/{bot}/{method}", post(bot))
        .with_state(seen.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, router).await });
    (origin, seen)
}

async fn until<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    for _ in 0..80 {
        if let Some(v) = f() {
            return v;
        }
        tokio::time::sleep(std::time::Duration::from_millis(125)).await;
    }
    panic!("timed out waiting for {what}");
}

#[tokio::test]
async fn reminders() {
    use akhuzan_market::bot_words::w;
    use akhuzan_market::webpush;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
    use base64::Engine;
    use p256::ecdsa::signature::Verifier;
    use p256::elliptic_curve::sec1::ToSec1Point;

    let (mock, seen) = mock_services().await;
    let token = format!("123456:{}", "A".repeat(35));
    let srv = start_with(
        &format!("[notify]\ncontact = \"mailto:ops@example.org\"\npush_hosts = [\"{mock}\"]\n[telegram]\nbot = \"akhuzan_test_bot\"\ntoken = \"{token}\"\napi = \"{mock}\"\n"),
        "http",
    )
    .await;
    let buyer = srv.sign_in(40).await;
    let shop = srv.sign_in(41).await;
    let (b, s) = (Some(buyer.token.as_str()), Some(shop.token.as_str()));
    srv.add_item("e204ed08-teapot01", Some(&shop.address), "紫砂壶");

    // Nothing is subscribed yet; the key is the server's own.
    let (st, v) = srv.get("/api/me/notify", s).await;
    assert_eq!(st, 200, "{v}");
    assert_eq!(v["push"]["devices"], 0);
    assert_eq!(v["telegram"], json!({"bot": "akhuzan_test_bot", "linked": false}));
    let server_key = v["push"]["key"].as_str().unwrap().to_string();
    assert_eq!(srv.get("/api/me/notify", None).await.0, 401);

    // A browser's subscription: an endpoint at a push service and the browser's two keys.
    let ua = p256::SecretKey::from_slice(&[0x42; 32]).unwrap();
    let p256dh = B64.encode(ua.public_key().to_sec1_point(false).as_bytes());
    let auth = B64.encode([0x17u8; 16]);
    let sub = |endpoint: &str, p: &str, a: &str| json!({"endpoint": endpoint, "p256dh": p, "auth": a, "lang": "zh"});
    for bad in [
        sub("https://evil.example/push/1", &p256dh, &auth),
        sub("http://127.0.0.1:1/push/1", &p256dh, &auth),
        sub(&format!("{mock}/push/1"), "AAAA", &auth),
        sub(&format!("{mock}/push/1"), &p256dh, "AAAA"),
        json!({"endpoint": format!("{mock}/push/1"), "p256dh": p256dh, "auth": auth, "lang": "de"}),
    ] {
        assert_eq!(srv.post("/api/me/push", s, bad.clone()).await.0, 400, "{bad}");
    }
    let (st, v) = srv.post("/api/me/push", s, sub(&format!("{mock}/push/shop"), &p256dh, &auth)).await;
    assert_eq!((st, v["devices"].as_i64()), (200, Some(1)), "{v}");
    // The same endpoint again is the same device.
    assert_eq!(
        srv.post("/api/me/push", s, sub(&format!("{mock}/push/shop"), &p256dh, &auth)).await.1["devices"],
        1
    );

    // The buyer writes: the shop's browser is told that there is a message, not what it says.
    let id = srv.post("/api/conversations", b, json!({"item": "e204ed08-teapot01"})).await.1["id"]
        .as_i64()
        .unwrap();
    let canary = "PLAINTEXT-CANARY-9911";
    assert_eq!(srv.post(&format!("/api/conversations/{id}/messages"), b, json!({"text": canary})).await.0, 200);
    assert_eq!(
        srv.post(&format!("/api/conversations/{id}/messages"), b, json!({"text": "再问一句"})).await.0,
        200
    );
    let (path, authz, enc, ttl, body) = until("the push", || seen.lock().unwrap().pushes.first().cloned()).await;
    assert_eq!((path.as_str(), enc.as_str(), ttl.as_str()), ("shop", "aes128gcm", "86400"));
    let plain = webpush::decrypt(&body, &ua, &[0x17u8; 16]).unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&plain).unwrap(),
        json!({"title": "圣山市场", "body": "有新消息", "url": format!("/seller-messages.html#c={id}"), "tag": "message"})
    );
    assert!(!String::from_utf8_lossy(&body).contains(canary));
    // The request is signed by the key the browser subscribed with, for this push service.
    let (jwt, key) = authz.strip_prefix("vapid t=").unwrap().split_once(", k=").unwrap();
    assert_eq!(key, server_key);
    let parts: Vec<&str> = jwt.split('.').collect();
    let claims: Value = serde_json::from_slice(&B64.decode(parts[1]).unwrap()).unwrap();
    assert_eq!(
        (claims["aud"].as_str(), claims["sub"].as_str()),
        (Some(mock.as_str()), Some("mailto:ops@example.org"))
    );
    let vk = p256::ecdsa::VerifyingKey::from_sec1_bytes(&B64.decode(key).unwrap()).unwrap();
    let sig = p256::ecdsa::Signature::from_slice(&B64.decode(parts[2]).unwrap()).unwrap();
    assert!(vk.verify(format!("{}.{}", parts[0], parts[1]).as_bytes(), &sig).is_ok());
    // Two messages in a minute are one reminder.
    let notes: i64 = srv
        .db()
        .query_row("SELECT COUNT(*) FROM notes WHERE kind = 'message'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(notes, 1);

    // The buyer links a Telegram chat with a one-time address at the bot.
    let (st, v) = srv.post("/api/me/telegram", b, json!({"lang": "en"})).await;
    assert_eq!(st, 200, "{v}");
    let code = v["link"]
        .as_str()
        .unwrap()
        .strip_prefix("https://t.me/akhuzan_test_bot?start=")
        .unwrap()
        .to_string();
    assert_eq!(code.len(), 32);
    let update = |n: i64, chat: i64, text: &str| json!({"update_id": n, "message": {"chat": {"id": chat, "type": "private"}, "from": {"language_code": "en"}, "text": text}});
    seen.lock().unwrap().updates.push(update(5, 777, "/start not-the-code"));
    seen.lock().unwrap().updates.push(update(6, 777, &format!("/start {code}")));
    until("the bot's answers", || (seen.lock().unwrap().sent.len() >= 5).then_some(())).await;
    {
        let got = seen.lock().unwrap();
        assert_eq!(got.sent[0]["chat_id"], 777);
        assert_eq!(got.sent[0]["text"], w("stale", "en"));
        assert!(got.sent.iter().any(|m| m["text"] == w("linked", "en")), "{:?}", got.sent);
    }
    // The chat's number is not in the database as it is.
    let kept: String = srv.db().query_row("SELECT chat FROM telegram_links", [], |r| r.get(0)).unwrap();
    assert!(kept.starts_with('t') && !kept.contains("777"), "{kept}");
    assert_eq!(srv.get("/api/me/notify", b).await.1["telegram"]["linked"], true);
    // The shop answers: the buyer's chat is told, in the language the link was made in.
    assert_eq!(
        srv.post(&format!("/api/conversations/{id}/messages"), s, json!({"text": "容量 200 毫升"}))
            .await
            .0,
        200
    );
    let told = until("the Telegram reminder", || seen.lock().unwrap().sent.get(5).cloned()).await;
    assert_eq!(told["chat_id"], 777);
    assert_eq!(told["text"], "You have a new message");
    assert_eq!(
        told["reply_markup"]["inline_keyboard"][0][0]["url"],
        format!("{}/en/messages.html#c={id}", srv.base)
    );
    assert!(!told.to_string().contains("200 毫升"));
    // A language key under the bot's message: the message again, and the next notice, in that language.
    {
        let got = seen.lock().unwrap();
        assert_eq!(got.sent[3]["reply_markup"]["inline_keyboard"][1][1]["callback_data"], "lang:ar");
        let menus: Vec<&Value> = got.calls.iter().filter(|c| c.0 == "setMyCommands").map(|c| &c.1).collect();
        assert_eq!(menus.len(), 7);
        assert_eq!(menus[1]["commands"][0]["description"], w("c-menu", "zh"));
        assert!(!menus[1].to_string().contains("\"ask\""), "no AI here, no command for it");
    }
    seen.lock().unwrap().updates.push(json!({"update_id": 7, "callback_query": {"id": "q1", "data": "lang:fr", "from": {"language_code": "en"}, "message": {"message_id": 9, "chat": {"id": 777, "type": "private"}}}}));
    let edit = until("the message in French", || {
        let got = seen.lock().unwrap();
        got.calls.iter().find(|c| c.0 == "editMessageText").map(|c| c.1.clone())
    })
    .await;
    assert_eq!((&edit["chat_id"], &edit["message_id"]), (&json!(777), &json!(9)));
    assert_eq!(edit["text"], w("pick-lang", "fr"));
    let noted = seen
        .lock()
        .unwrap()
        .calls
        .iter()
        .find(|c| c.0 == "answerCallbackQuery")
        .map(|c| c.1.clone())
        .unwrap();
    assert_eq!(noted, json!({"callback_query_id": "q1", "text": w("lang-now", "fr")}));
    assert_eq!(srv.post("/api/me/notify/test", b, json!({})).await.1["queued"], true);
    let told = until("the notice in French", || {
        let got = seen.lock().unwrap();
        got.sent.iter().find(|m| m.to_string().contains("/fr/me.html#notify")).cloned()
    })
    .await;
    assert!(told["text"].as_str().is_some_and(|t| !t.contains("http")), "{told}");

    // A subscription the push service says is gone is dropped.
    assert_eq!(
        srv.post("/api/me/push", s, sub(&format!("{mock}/push/gone"), &p256dh, &auth)).await.1["devices"],
        2
    );
    assert_eq!(srv.post("/api/me/notify/test", s, json!({})).await.1["queued"], true);
    until("the dropped subscription", || {
        let n: i64 = srv.db().query_row("SELECT COUNT(*) FROM push_subs", [], |r| r.get(0)).unwrap();
        (n == 1).then_some(())
    })
    .await;
    // Other notifications for the shop may land around the same time: look for the test among them.
    until("the test reminder", || {
        let shop: Vec<Value> = seen
            .lock()
            .unwrap()
            .pushes
            .iter()
            .filter(|p| p.0 == "shop")
            .map(|p| serde_json::from_slice(&webpush::decrypt(&p.4, &ua, &[0x17u8; 16]).unwrap()).unwrap())
            .collect();
        shop.iter()
            .any(|t| (t["body"].as_str(), t["url"].as_str()) == (Some("通知已开启"), Some("/me.html#notify")))
            .then_some(())
    })
    .await;

    // Unsubscribing and unlinking; /stop in the chat unlinks too.
    let (st, v) = srv
        .call(
            reqwest::Method::DELETE,
            "/api/me/push",
            s,
            Some(json!({"endpoint": format!("{mock}/push/shop")})),
        )
        .await;
    assert_eq!((st, v["devices"].as_i64()), (200, Some(0)));
    assert_eq!(
        srv.post("/api/me/notify/test", s, json!({})).await.1["queued"],
        false,
        "no channel, nothing to send"
    );
    seen.lock().unwrap().updates.push(update(8, 777, "/stop"));
    until("the unlink", || {
        let n: i64 = srv.db().query_row("SELECT COUNT(*) FROM telegram_links", [], |r| r.get(0)).unwrap();
        (n == 0).then_some(())
    })
    .await;
    assert_eq!(srv.get("/api/me/notify", b).await.1["telegram"]["linked"], false);
    // Deleting the account takes its subscriptions with it.
    srv.post("/api/me/push", s, sub(&format!("{mock}/push/shop"), &p256dh, &auth)).await;
    assert_eq!(srv.call(reqwest::Method::DELETE, "/api/me", s, None).await.0, 200);
    let n: i64 = srv.db().query_row("SELECT COUNT(*) FROM push_subs", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);

    // A site without a bot says so.
    let plain = start().await;
    let u = plain.sign_in(42).await;
    assert_eq!(plain.get("/api/me/notify", Some(&u.token)).await.1["telegram"], Value::Null);
    assert_eq!(plain.post("/api/me/telegram", Some(&u.token), json!({})).await.0, 404);
}

#[tokio::test]
async fn agent_tokens() {
    let srv = start().await;
    let shop = srv.sign_in(50).await;
    let buyer = srv.sign_in(51).await;
    let (s, b) = (Some(shop.token.as_str()), Some(buyer.token.as_str()));
    srv.add_item("e204ed08-teapot01", Some(&shop.address), "紫砂壶");

    // Made in a session, shown once; the list names a token without being it.
    assert_eq!(srv.get("/api/me/tokens", b).await.1, json!({"tokens": []}));
    let (st, v) = srv.post("/api/me/tokens", b, json!({"label": "  我的 AI 代理 "})).await;
    assert_eq!(st, 200, "{v}");
    let token = v["token"].as_str().unwrap().to_string();
    assert!(token.starts_with("amk_") && token.len() == 68);
    assert_eq!(
        (v["tokens"][0]["label"].as_str(), v["tokens"][0]["id"].as_str()),
        (Some("我的 AI 代理"), v["id"].as_str())
    );
    assert!(!srv.get("/api/me/tokens", b).await.1.to_string().contains(&token[4..]));
    let stored: Vec<u8> = srv.db().query_row("SELECT token_hash FROM agent_tokens", [], |r| r.get(0)).unwrap();
    assert_eq!(stored, Sha256::digest(token.as_bytes()).to_vec(), "only the hash is kept");
    assert_eq!(srv.post("/api/me/tokens", b, json!({"label": "长".repeat(41)})).await.0, 400);

    // What an agent may do: read the account, talk, ask.
    let t = Some(token.as_str());
    let (st, me) = srv.get("/api/me", t).await;
    assert_eq!((st, me["address"].as_str()), (200, Some(buyer.address.as_str())));
    let id = srv.post("/api/conversations", t, json!({"item": "e204ed08-teapot01"})).await.1["id"]
        .as_i64()
        .unwrap();
    assert_eq!(
        srv.post(&format!("/api/conversations/{id}/messages"), t, json!({"text": "容量多大？"})).await.0,
        200
    );
    assert_eq!(srv.get("/api/conversations", t).await.1.as_array().unwrap().len(), 1);
    assert_eq!(srv.get(&format!("/api/conversations/{id}"), t).await.0, 200);
    assert_eq!(srv.get("/api/unread", t).await.0, 200);
    assert_eq!(srv.get("/api/me/saved", t).await.1, json!({"fav": [], "follow": [], "agents": []}));
    assert_eq!(srv.get("/api/me/notify", t).await.0, 200);
    // What it may not: anything that changes who the account is or what it holds.
    for (method, path, body) in [
        (reqwest::Method::PUT, "/api/me", Some(json!({"nickname": "x"}))),
        (reqwest::Method::DELETE, "/api/me", None),
        (reqwest::Method::GET, "/api/me/tokens", None),
        (reqwest::Method::POST, "/api/me/tokens", Some(json!({}))),
        (reqwest::Method::DELETE, "/api/me/avatar", None),
        (reqwest::Method::DELETE, "/api/me/buyer-avatar", None),
        (reqwest::Method::PUT, "/api/me/sellers/0x1111111111111111111111111111111111111111", None),
        (reqwest::Method::POST, "/api/me/telegram", Some(json!({}))),
        (reqwest::Method::DELETE, "/api/me/email", None),
        (reqwest::Method::POST, "/api/me/notify/test", Some(json!({}))),
        (reqwest::Method::GET, "/api/me/records", None),
        (reqwest::Method::POST, "/api/auth/logout", None),
        (
            reqwest::Method::POST,
            "/api/reports",
            Some(json!({"kind": "item", "target": "e204ed08-teapot01", "reason": "other"})),
        ),
    ] {
        let (st, v) = srv.call(method.clone(), path, t, body).await;
        assert_eq!((st, code(&v)), (401, "E_AUTH"), "{method} {path}");
    }
    assert_eq!(srv.get("/api/me", Some("amk_not-a-token")).await.0, 401);
    assert_eq!(srv.get("/api/me", Some(&format!("amk_{}", "0".repeat(64)))).await.0, 401);

    // At most five; a revoked one stops working at once; another account cannot revoke it.
    let mut ids = vec![v["id"].as_str().unwrap().to_string()];
    for n in 0..4 {
        ids.push(
            srv.post("/api/me/tokens", b, json!({"label": format!("t{n}")})).await.1["id"]
                .as_str()
                .unwrap()
                .to_string(),
        );
    }
    assert_eq!(srv.post("/api/me/tokens", b, json!({})).await.0, 403);
    assert_eq!(srv.call(reqwest::Method::DELETE, &format!("/api/me/tokens/{}", ids[0]), s, None).await.0, 404);
    assert_eq!(srv.call(reqwest::Method::DELETE, "/api/me/tokens/zz", b, None).await.0, 400);
    let (st, v) = srv.call(reqwest::Method::DELETE, &format!("/api/me/tokens/{}", ids[0]), b, None).await;
    assert_eq!((st, v["tokens"].as_array().unwrap().len()), (200, 4));
    assert_eq!(srv.get("/api/me", t).await.0, 401);
    // An expired token is no token; deleting the account takes the rest.
    let other = srv.post("/api/me/tokens", b, json!({})).await.1["token"].as_str().unwrap().to_string();
    srv.db()
        .execute(
            "UPDATE agent_tokens SET expires_at = 1 WHERE token_hash = ?",
            params![Sha256::digest(other.as_bytes()).to_vec()],
        )
        .unwrap();
    assert_eq!(srv.get("/api/me", Some(&other)).await.0, 401);
    assert_eq!(srv.call(reqwest::Method::DELETE, "/api/me", b, None).await.0, 200);
    let n: i64 = srv.db().query_row("SELECT COUNT(*) FROM agent_tokens", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);
}

/// The order `akhuzan-market rank` works out from files, as lines.
fn rank_cli(args: &[&str]) -> Vec<String> {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_akhuzan-market"))
        .arg("rank")
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).lines().map(str::to_string).collect()
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect()
}

#[tokio::test]
async fn records_and_ranking() {
    let srv = start().await;
    // The published files, from the ranking vectors' catalog.
    let fx: Value = serde_json::from_str(include_str!("fixtures/rank-vectors.json")).unwrap();
    let public = srv.data.join("public");
    std::fs::create_dir_all(&public).unwrap();
    let path = |n: &str| public.join(n).to_str().unwrap().to_string();
    std::fs::write(path("catalog.json"), fx["catalog"].to_string()).unwrap();
    std::fs::write(path("profiles.json"), fx["profiles"].to_string()).unwrap();
    std::fs::write(path("agents.json"), json!({"agents": fx["agents"]}).to_string()).unwrap();
    let (cat, prof, ags) = (path("catalog.json"), path("profiles.json"), path("agents.json"));
    let items = fx["catalog"]["items"].as_array().unwrap();
    let (first, other) = (&items[4], &items[20]);
    let id = |it: &Value| it["id"].as_str().unwrap().to_string();

    // A visitor: every item, in the order anyone can work out from the public files.
    let (st, v) = srv.post("/api/rank", None, json!({})).await;
    assert_eq!(st, 200, "{v}");
    let now = v["now"].as_i64().unwrap().to_string();
    assert_eq!(strs(&v["ids"]).len(), items.len());
    assert_eq!(strs(&v["ids"]), rank_cli(&["--catalog", &cat, "--profiles", &prof, "--now", &now]));
    // A search, in English, over a few named items.
    let named: Vec<String> = items.iter().take(12).map(id).collect();
    let (st, v) = srv
        .post("/api/rank", None, json!({"ids": named, "query": "tea", "lang": "en", "mode": "priceUp"}))
        .await;
    assert_eq!(st, 200, "{v}");
    let now2 = v["now"].as_i64().unwrap().to_string();
    assert_eq!(
        strs(&v["ids"]),
        rank_cli(&[
            "--catalog",
            &cat,
            "--profiles",
            &prof,
            "--now",
            &now2,
            "--ids",
            &named.join(","),
            "--query",
            "tea",
            "--lang",
            "en",
            "--mode",
            "priceUp"
        ])
    );
    let (st, v) = srv.post("/api/rank", None, json!({"mode": "best"})).await;
    assert_eq!((st, code(&v)), (400, "E_FORM"), "{v}");
    let (st, v) = srv.post("/api/rank", Some("not-a-token"), json!({})).await;
    assert_eq!((st, code(&v)), (401, "E_AUTH"), "{v}");

    // An account's records: nothing to begin with; the server writes what it looked at and saved.
    let u = srv.sign_in(70).await;
    let t = Some(u.token.as_str());
    let (st, v) = srv.get("/api/me/records", t).await;
    assert_eq!(st, 200, "{v}");
    assert_eq!(
        v,
        json!({"account": u.address, "hist": [], "seen": [], "fav": [], "follow": [], "agents": [], "wants": [], "tz": "", "place": "", "local": false, "private": false, "rules": null, "referredBy": ""})
    );
    // Only an agent in the directory can be saved or asked.
    let nobody = format!("0x{}", "ab".repeat(20));
    assert_eq!(srv.put(&format!("/api/me/agents/{nobody}"), t, json!({})).await.0, 404);
    assert_eq!(srv.put("/api/me/agents/0x12", t, json!({})).await.0, 400);
    assert_eq!(srv.post("/api/conversations", t, json!({"agent": nobody})).await.0, 404);
    assert_eq!(srv.post("/api/conversations", t, json!({})).await.0, 400);
    assert_eq!(srv.get("/api/me/records", None).await.0, 401);
    let (st, v) = srv.post("/api/me/records/event", t, json!({"id": id(first), "w": 1})).await;
    assert_eq!(st, 200, "{v}");
    assert_eq!(strs(&v["seen"]), vec![id(first)]);
    let (st, v) = srv.post("/api/me/records/event", t, json!({"id": "nope", "w": 1})).await;
    assert_eq!((st, code(&v)), (404, "E_NOT_FOUND"), "{v}");
    let (st, v) = srv.post("/api/me/records/event", t, json!({"id": id(first), "w": 9})).await;
    assert_eq!((st, code(&v)), (400, "E_FORM"), "{v}");
    let (st, v) = srv.put(&format!("/api/me/fav/{}", id(first)), t, json!({})).await;
    assert_eq!(st, 200, "{v}");
    assert_eq!(strs(&v["fav"]), vec![id(first)]);
    srv.put(&format!("/api/me/fav/{}", id(first)), t, json!({})).await;
    assert_eq!(srv.put("/api/me/fav/nope", t, json!({})).await.0, 404);
    let shop = first["seller"].as_str().unwrap();
    let (st, v) = srv.put(&format!("/api/me/follow/{shop}"), t, json!({})).await;
    assert_eq!(st, 200, "{v}");
    assert_eq!(strs(&v["follow"]), vec![shop.to_string()]);
    assert_eq!(srv.put("/api/me/follow/0x12", t, json!({})).await.0, 400);
    let (_, rec) = srv.get("/api/me/records", t).await;
    let hist = rec["hist"].as_array().unwrap();
    assert_eq!(hist.len(), 2, "looked at once, saved once: {rec}");
    assert_eq!((hist[0]["c"].as_str(), hist[0]["w"].as_f64()), (first["category"].as_str(), Some(1.0)));
    assert_eq!((hist[1]["s"].as_str(), hist[1]["w"].as_f64()), (Some(shop), Some(3.0)));

    // On disk the row is sealed.
    let body: Vec<u8> = srv
        .db()
        .query_row("SELECT body FROM records WHERE account = ?", [&u.address], |r| r.get(0))
        .unwrap();
    assert!(!body.windows(4).any(|w| w == b"hist") && !body.windows(shop.len()).any(|w| w == shop.as_bytes()));

    // Its order is made from those records, and it can work the same order out itself.
    let (st, v) = srv.post("/api/rank", t, json!({})).await;
    assert_eq!(st, 200, "{v}");
    let mine = strs(&v["ids"]);
    let now3 = v["now"].as_i64().unwrap().to_string();
    let recfile = srv.data.join("my-records.json");
    std::fs::write(&recfile, rec.to_string()).unwrap();
    let rf = recfile.to_str().unwrap();
    assert_eq!(mine, rank_cli(&["--catalog", &cat, "--profiles", &prof, "--records", rf, "--now", &now3]));
    assert_ne!(
        mine,
        rank_cli(&["--catalog", &cat, "--profiles", &prof, "--now", &now3]),
        "the records move the order"
    );
    let top = items.iter().find(|it| id(it) == mine[0]).unwrap();
    assert_eq!(top["category"], first["category"], "what it looked at comes first");
    // Another account's order is not moved by them.
    let o = srv.sign_in(71).await;
    let (_, v) = srv.post("/api/rank", Some(o.token.as_str()), json!({})).await;
    let now4 = v["now"].as_i64().unwrap().to_string();
    assert_eq!(strs(&v["ids"]), rank_cli(&["--catalog", &cat, "--profiles", &prof, "--now", &now4]));

    // Like this one, and the buying agents.
    let (st, v) = srv.post("/api/rank/similar", t, json!({"id": id(first), "n": 5})).await;
    assert_eq!(st, 200, "{v}");
    let like = strs(&v["ids"]);
    assert!(!like.is_empty() && like.len() <= 5 && !like.contains(&id(first)), "{like:?}");
    assert_eq!(srv.post("/api/rank/similar", None, json!({"id": "nope"})).await.0, 404);
    let (st, v) = srv.post("/api/rank/agents", t, json!({"platforms": ["jd"]})).await;
    assert_eq!(st, 200, "{v}");
    let now5 = v["now"].as_i64().unwrap().to_string();
    assert_eq!(
        strs(&v["accounts"]),
        rank_cli(&["--agents", &ags, "--records", rf, "--platform", "jd", "--now", &now5])
    );
    assert_eq!(strs(&v["accounts"]).len(), 4);
    let (st, v) = srv.post("/api/rank/agents", None, json!({"scope": "everywhere"})).await;
    assert_eq!((st, code(&v)), (400, "E_FORM"), "{v}");

    // The code the server ranks with, as text; unchanged, it answers 304.
    let res = fetch(&srv, "/api/rank/source").await;
    let etag = res.headers()["etag"].to_str().unwrap().to_string();
    assert_eq!(res.headers()["content-type"], "text/plain; charset=utf-8");
    assert_eq!(res.text().await.unwrap(), include_str!("../src/rank.rs"));
    let res = srv
        .http
        .get(format!("{}/api/rank/source", srv.base))
        .header("if-none-match", etag)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status().as_u16(), 304);

    // Ranking on its own devices: the server drops what the account looked at and keeps no more of it.
    let (st, v) = srv
        .put("/api/me/records", t, json!({"local": true, "tz": "Asia/Shanghai", "place": "VE"}))
        .await;
    assert_eq!(st, 200, "{v}");
    assert_eq!(
        (v["local"].as_bool(), v["hist"].as_array().unwrap().len(), v["seen"].as_array().unwrap().len()),
        (Some(true), 0, 0)
    );
    assert_eq!(
        (strs(&v["fav"]), strs(&v["follow"]), v["tz"].as_str()),
        (vec![id(first)], vec![shop.to_string()], Some("Asia/Shanghai"))
    );
    let (st, v) = srv.post("/api/me/records/event", t, json!({"id": id(other), "w": 1})).await;
    assert_eq!((st, code(&v)), (403, "E_FORBIDDEN"), "{v}");
    srv.put(&format!("/api/me/fav/{}", id(other)), t, json!({})).await;
    let (_, v) = srv.get("/api/me/records", t).await;
    assert_eq!((strs(&v["fav"]), v["hist"].as_array().unwrap().len()), (vec![id(other), id(first)], 0));
    let (_, v) = srv.post("/api/rank", t, json!({})).await;
    let now6 = v["now"].as_i64().unwrap().to_string();
    assert_eq!(
        strs(&v["ids"]),
        rank_cli(&["--catalog", &cat, "--profiles", &prof, "--now", &now6]),
        "nothing personal is left to rank by"
    );
    for place in ["IR", "ve", "CN-GD", "VEN"] {
        let (st, v) = srv.put("/api/me/records", t, json!({"place": place})).await;
        assert_eq!((st, code(&v)), (400, "E_FORM"), "{place}");
    }
    let (st, v) = srv.put("/api/me/records", t, json!({"tz": "no such/zone!"})).await;
    assert_eq!((st, code(&v)), (400, "E_FORM"), "{v}");

    // Back to the server's ranking; a device's own records fold in, and what does not check out stays behind.
    srv.put("/api/me/records", t, json!({"local": false})).await;
    let t_ms = now6.parse::<i64>().unwrap() - 60_000;
    let (st, v) = srv
        .post(
            "/api/me/records/merge",
            t,
            json!({
                "fav": [id(other), id(&items[2]), "gone"], "follow": [SELLER, "bad"], "seen": [id(&items[3]), "gone"], "tz": "Europe/Paris", "place": "FR",
                "hist": [{"c": "books", "b": "book", "s": SELLER, "t": t_ms, "w": 1}, {"c": "books", "b": "", "s": "nobody", "t": t_ms, "w": 1},
                         {"c": "b ad", "b": "", "s": SELLER, "t": t_ms, "w": 1}, {"c": "books", "b": "", "s": SELLER, "t": t_ms * 2, "w": 3},
                         {"c": "food", "b": "", "s": SELLER, "t": t_ms + 180_000, "w": 3}]
            }),
        )
        .await;
    assert_eq!(st, 200, "{v}");
    assert_eq!(strs(&v["fav"]), vec![id(other), id(first), id(&items[2])]);
    assert_eq!(strs(&v["follow"]), vec![shop.to_string(), SELLER.to_string()]);
    assert_eq!(strs(&v["seen"]), vec![id(&items[3])]);
    let h = v["hist"].as_array().unwrap();
    assert_eq!(h.len(), 2, "{v}");
    assert_eq!(h[0], json!({"c": "books", "b": "book", "s": SELLER, "t": t_ms, "w": 1.0}));
    // A device clock a little ahead: the record counts, dated no later than the server's now.
    assert_eq!((h[1]["c"].as_str(), h[1]["w"].as_f64()), (Some("food"), Some(3.0)));
    assert!(h[1]["t"].as_i64().unwrap() > t_ms && h[1]["t"].as_i64().unwrap() < t_ms + 180_000, "{v}");
    assert_eq!(
        (&v["tz"], &v["place"]),
        (&json!("Asia/Shanghai"), &json!("VE")),
        "the account's own settings stay"
    );
    let (_, v) = srv.call(reqwest::Method::DELETE, &format!("/api/me/fav/{}", id(other)), t, None).await;
    assert_eq!(strs(&v["fav"]), vec![id(first), id(&items[2])]);
    let (_, v) = srv.call(reqwest::Method::DELETE, &format!("/api/me/follow/{shop}"), t, None).await;
    assert_eq!(strs(&v["follow"]), vec![SELLER.to_string()]);
    let (st, v) = srv.call(reqwest::Method::DELETE, "/api/me/records/hist", t, None).await;
    assert_eq!(st, 200, "{v}");
    assert_eq!(
        (v["hist"].as_array().unwrap().len(), v["seen"].as_array().unwrap().len(), strs(&v["fav"]).len()),
        (0, 0, 2)
    );

    // The account's own rules: a checked set is kept in canonical form; a malformed one is refused.
    let set = json!({"format": "akhuzan.rules/1", "name": "careful", "items": {"hideSellers": [SELLER.to_uppercase().replace("0X", "0x")], "priceMax": 100},
                     "standard": {"depositMin": 500, "noDisputes": true}});
    let (st, v) = srv.put("/api/me/rules", t, set).await;
    assert_eq!(st, 200, "{v}");
    assert_eq!(v["rules"]["items"]["hideSellers"], json!([SELLER]));
    assert_eq!(
        (v["rules"]["standard"]["onFail"].as_str(), v["rules"]["agents"]["disputesMax"].as_i64()),
        (Some("mark"), Some(-1))
    );
    let (_, rec) = srv.get("/api/me/records", t).await;
    assert_eq!(rec["rules"], v["rules"]);
    let (st, v) = srv.put("/api/me/rules", t, json!({"format": "akhuzan.rules/1", "run": "alert(1)"})).await;
    assert_eq!((st, code(&v)), (400, "E_FORM"), "{v}");
    let (st, v) = srv
        .put("/api/me/rules", t, json!({"format": "akhuzan.rules/1", "items": {"delivery": "pigeon"}}))
        .await;
    assert_eq!((st, code(&v)), (400, "E_FORM"), "{v}");
    assert_eq!(srv.put("/api/me/rules", None, json!({"format": "akhuzan.rules/1"})).await.0, 401);
    // A device's set does not replace the account's; it is taken up when the account has none.
    let other_set = json!({"format": "akhuzan.rules/1", "name": "device"});
    let (_, v) = srv.post("/api/me/records/merge", t, json!({"rules": other_set})).await;
    assert_eq!(v["rules"]["name"], "careful");
    let (st, v) = srv.call(reqwest::Method::DELETE, "/api/me/rules", t, None).await;
    assert_eq!((st, v["rules"].is_null()), (200, true));
    let (_, v) = srv.post("/api/me/records/merge", t, json!({"rules": other_set})).await;
    assert_eq!(v["rules"]["name"], "device");

    // Who referred the account is set once: a later link does not replace it.
    let (_, v) = srv
        .put("/api/me/records", t, json!({"referredBy": SELLER.to_uppercase().replace("0X", "0x")}))
        .await;
    assert_eq!(v["referredBy"], SELLER);
    let (_, v) = srv.put("/api/me/records", t, json!({"referredBy": format!("0x{}", "77".repeat(20))})).await;
    assert_eq!(v["referredBy"], SELLER);
    let (_, v) = srv
        .post("/api/me/records/merge", t, json!({"referredBy": format!("0x{}", "77".repeat(20))}))
        .await;
    assert_eq!(v["referredBy"], SELLER);
    let (st, v) = srv.put("/api/me/records", t, json!({"referredBy": "nobody"})).await;
    assert_eq!((st, code(&v)), (400, "E_FORM"), "{v}");

    // The records go with the account.
    let (st, _) = srv.call(reqwest::Method::DELETE, "/api/me", t, None).await;
    assert_eq!(st, 200);
    let left: i64 = srv
        .db()
        .query_row("SELECT COUNT(*) FROM records WHERE account = ?", [&u.address], |r| r.get(0))
        .unwrap();
    assert_eq!(left, 0);
}

/// Signing in with an Eravon identity, and the account an address opens.
#[tokio::test]
async fn eravon_sign_in() {
    let off = start().await;
    let challenge = |secret: u8| hex(&Sha256::digest([secret; 32]));
    let (st, v) = off.post("/api/auth/eravon/link", None, json!({"challenge": challenge(1)})).await;
    assert_eq!((st, code(&v)), (403, "E_FORBIDDEN"), "off unless the config says so");
    assert_eq!(off.get("/api/config", None).await.1["eravonLogin"], false);
    assert_eq!(off.get("/api/config", None).await.1["eravonOpen"], false, "off until Eravon reads the links");

    let srv = start_with("eravon_login = true\nbuyer_proofs = true\n", "http").await;
    assert_eq!(srv.get("/api/config", None).await.1["eravonLogin"], true);
    let (seller, visitor) = (key(61), key(62));
    let address = address_of(&seller);
    // The nonce, the expiry and the return address Eravon reads out of a link.
    let ask = |secret: u8, body: Value| {
        let (srv, mut body) = (&srv, body);
        async move {
            body["challenge"] = json!(challenge(secret));
            let (st, v) = srv.post("/api/auth/eravon/link", None, body).await;
            assert_eq!(st, 200, "{v}");
            let link = v["link"].as_str().unwrap().strip_prefix("eravon://login?").unwrap().to_string();
            let part = |k: &str| link.split('&').find_map(|p| p.strip_prefix(&format!("{k}="))).map(str::to_string);
            let back = base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, part("back").unwrap()).unwrap();
            assert_eq!(part("n").as_deref(), v["nonce"].as_str());
            (part("n").unwrap(), part("x").unwrap(), String::from_utf8(back).unwrap(), part("a"))
        }
    };
    let text = |a: &str, n: &str, x: &str, back: &str| {
        let back = hex(&Sha256::digest(back));
        format!("eravon.login/1\nsite:127.0.0.1\naddress:{a}\nnonce:{n}\nexpires:{x}\nback:{back}")
    };
    let finish = |secret: u8, n: &str, a: &str, sig: String| {
        let (srv, body) = (&srv, json!({"nonce": n, "secret": hex(&[secret; 32]), "address": a, "signature": sig}));
        async move { srv.post("/api/auth/eravon", None, body).await }
    };
    for bad in [json!({"lang": "de"}), json!({"address": "0x12"})] {
        let mut b = bad.clone();
        b["challenge"] = json!(challenge(1));
        assert_eq!(srv.post("/api/auth/eravon/link", None, b).await.0, 400, "{bad}");
    }
    assert_eq!(srv.post("/api/auth/eravon/link", None, json!({"challenge": "12"})).await.0, 400);

    let (n, x, back, hint) = ask(1, json!({"lang": "en", "address": address})).await;
    assert_eq!((back.clone(), hint), (format!("{}/en/signin.html?n={n}", srv.base), Some(address.clone())));
    let sig = sign(&seller, &text(&address, &n, &x, &back));
    // A link sent to somebody else: it comes back to a browser without the secret.
    let (st, v) = finish(2, &n, &address, sig.clone()).await;
    assert_eq!((st, code(&v)), (404, "E_NOT_FOUND"), "another browser: {v}");
    assert_eq!(finish(1, &n, &address, "0x12".into()).await.0, 400, "a malformed signature spends nothing");
    let (st, v) = finish(1, &n, &address, sig.clone()).await;
    assert_eq!(
        (st, v["account"]["address"].as_str()),
        (200, Some(address.as_str())),
        "a new account of its own: {v}"
    );
    let own = v["token"].as_str().unwrap().to_string();
    assert_eq!(srv.get("/api/me", Some(&own)).await.1["address"], address.as_str());
    let (st, v) = finish(1, &n, &address, sig).await;
    assert_eq!((st, code(&v)), (404, "E_NOT_FOUND"), "a link works once: {v}");

    // What is signed for another site, by another key, or as an address proof signs nobody in.
    for wrong in ["site", "key", "kind", "nonce", "page"] {
        let (n, x, back, hint) = ask(3, json!({})).await;
        assert_eq!((back.clone(), hint), (format!("{}/signin.html?n={n}", srv.base), None));
        let good = text(&address, &n, &x, &back);
        let sig = match wrong {
            "site" => sign(&seller, &good.replace("127.0.0.1", "shop.example")),
            "key" => sign(&visitor, &good),
            "kind" => sign(
                &seller,
                &format!("eravon.address/1\nsite:127.0.0.1\naccount:{address}\naddress:{address}\nnonce:{n}\nexpires:{x}"),
            ),
            // The same link with its return address pointed at another page of this site.
            "page" => sign(&seller, &text(&address, &n, &x, &back.replace("signin.html", "shop.html"))),
            _ => sign(&seller, &good.replace(&n, &"0".repeat(32))),
        };
        let (st, v) = finish(3, &n, &address, sig).await;
        assert_eq!((st, code(&v)), (403, "E_FORBIDDEN"), "{wrong}: {v}");
    }
    let (n, _, back, _) = ask(4, json!({})).await;
    srv.db()
        .execute("UPDATE eravon_logins SET expires_at = 1700000000 WHERE nonce = ?", [&n])
        .unwrap();
    assert_eq!(
        finish(4, &n, &address, sign(&seller, &text(&address, &n, "1700000000", &back))).await.0,
        404,
        "expired"
    );
}

/// A promoter's link goes by a code: whoever signs up by it is theirs from that moment and for
/// good; a new address keeps the link and those it brought; nobody brings themselves.
#[tokio::test]
async fn invitations() {
    let srv = start().await;
    let (p, p2, new) = (srv.sign_in(61).await, srv.sign_in(62).await, srv.sign_in(63).await);
    let mine = srv.put("/api/me/promoter", Some(&p.token), json!({"address": p.address})).await.1["promoter"].clone();
    let code = mine["code"].as_str().unwrap().to_string();
    assert!(code.len() == 8 && code.bytes().all(|b| b.is_ascii_hexdigit()));
    srv.put("/api/me", Some(&p.token), json!({"nickname": "阿明"})).await;
    let (st, v) = srv.get(&format!("/api/invite/{code}"), None).await;
    assert_eq!((st, &v), (200, &json!({"nickname": "阿明", "avatar": null, "tail": &p.address[38..]})));
    assert_eq!(srv.get("/api/invite/00000000", None).await.0, 404);
    assert_eq!(srv.get(&format!("/api/invite/{}", p2.address), None).await.0, 404, "nobody's link");
    let by = |t: String, who: String| {
        let s = &srv;
        async move { s.put("/api/me/records", Some(&t), json!({"referredBy": who})).await.1["referredBy"].clone() }
    };
    assert_eq!(by(p.token.clone(), code.clone()).await, "", "not one's own");
    assert_eq!(by(new.token.clone(), code.to_uppercase()).await, p.address.as_str());
    assert_eq!(by(new.token.clone(), p2.address.clone()).await, p.address.as_str(), "the first stays");
    for bad in ["zz", "0x12"] {
        assert_eq!(srv.put("/api/me/records", Some(&new.token), json!({"referredBy": bad})).await.0, 400);
    }
    // What it is being set up as, and nothing else.
    assert_eq!(srv.put("/api/me", Some(&new.token), json!({"opening": "agent"})).await.1["opening"], "agent");
    assert_eq!(srv.put("/api/me", Some(&new.token), json!({"opening": "x"})).await.0, 400);
}

/// A promoter's share goes to an address known to be its holder's: the wallet or Eravon identity
/// the account signs in with, or one it proved. The key of a user-name account is neither.
#[tokio::test]
async fn promoters_prove_their_address() {
    let srv = start_with("eravon_login = true\n", "http").await;
    let kept = json!({"username": "promo", "auth": "a1".repeat(32), "boxNonce": "b2".repeat(12), "sealed": "b2".repeat(32)});
    let own = key(91);
    let user = address_of(&own);
    let ch = srv.challenge(&user).await;
    let mut body = json!({"address": user, "nonce": ch["nonce"], "signature": sign(&own, ch["message"].as_str().unwrap())});
    body.as_object_mut().unwrap().extend(kept.as_object().unwrap().clone());
    let (st, v) = srv.post("/api/auth/vault/create", None, body).await;
    assert_eq!(st, 200, "{v}");
    let token = v["token"].as_str().unwrap().to_string();
    let put = |t: String, a: String| {
        srv.call(
            reqwest::Method::PUT,
            "/api/me/promoter",
            Some(Box::leak(t.into_boxed_str())),
            Some(json!({"address": a})),
        )
    };
    let mine = || async { srv.get("/api/me/promoter", Some(&token)).await.1["promoter"].clone() };

    // Neither its own key, made by the page, nor an address nobody proved.
    let (wallet, wallet2, eravon) = (key(92), key(93), key(94));
    let (w, e) = (address_of(&wallet), address_of(&eravon));
    for a in [&user, &w] {
        let (st, v) = put(token.clone(), a.clone()).await;
        assert_eq!((st, code(&v)), (403, "E_FORBIDDEN"), "{a}: {v}");
    }

    // A browser wallet signs a message that names the address and the account.
    let ask = |a: String| {
        let (srv, token) = (&srv, token.clone());
        async move { srv.post("/api/proofs/wallet", Some(&token), json!({"address": a})).await }
    };
    let (_, v) = srv.post("/api/me/tokens", Some(&token), json!({"label": "agent"})).await;
    let agent = v["token"].as_str().unwrap().to_string();
    assert_eq!(srv.post("/api/proofs/wallet", Some(&agent), json!({"address": w})).await.0, 401);
    assert_eq!(srv.post("/api/proofs/wallet", None, json!({"address": w})).await.0, 401);
    assert_eq!(ask("0x12".into()).await.0, 400);
    let other = srv.sign_in(95).await;
    let (st, v) = ask(other.address.clone()).await;
    assert_eq!((st, code(&v)), (409, "E_TAKEN"), "an account of its own: {v}");
    let (st, v) = ask(w.clone()).await;
    assert_eq!(st, 200, "{v}");
    let (nonce, text) = (v["nonce"].as_str().unwrap().to_string(), v["message"].as_str().unwrap().to_string());
    assert!(text.to_lowercase().contains(&w) && text.to_lowercase().contains(&user), "{text}");
    let answer = |t: String, sig: String| {
        let (srv, body) = (&srv, json!({"nonce": nonce, "signature": sig}));
        async move { srv.post("/api/proofs", Some(&t), body).await }
    };
    assert_eq!(answer(token.clone(), sign(&wallet2, &text)).await.0, 403, "another key");
    assert_eq!(answer(other.token.clone(), sign(&wallet, &text)).await.0, 403, "another account");
    // Nor does a sign-in message signed by the same key pass for it.
    let login = srv.challenge(&w).await;
    assert_eq!(answer(token.clone(), sign(&wallet, login["message"].as_str().unwrap())).await.0, 403);
    assert_eq!(answer(token.clone(), sign(&wallet, &text)).await.0, 200);
    let (st, v) = put(token.clone(), w.clone()).await;
    assert_eq!(
        (st, v["promoter"]["address"].as_str(), v["promoter"]["bound"].as_bool()),
        (200, Some(w.as_str()), Some(true)),
        "{v}"
    );

    // An Eravon identity picked in Eravon answers a sign-in link of this browser.
    let link = |secret: u8| {
        let (srv, e, eravon) = (&srv, e.clone(), &eravon);
        async move {
            let ch = hex(&Sha256::digest([secret; 32]));
            let (_, v) = srv.post("/api/auth/eravon/link", None, json!({"challenge": ch})).await;
            let (n, link) = (v["nonce"].as_str().unwrap().to_string(), v["link"].as_str().unwrap().to_string());
            let x = link.split('&').find_map(|p| p.strip_prefix("x=")).unwrap();
            let back = hex(&Sha256::digest(format!("{}/signin.html?n={n}", srv.base)));
            let sig = sign(
                eravon,
                &format!("eravon.login/1\nsite:127.0.0.1\naddress:{e}\nnonce:{n}\nexpires:{x}\nback:{back}"),
            );
            json!({"nonce": n, "secret": hex(&[secret; 32]), "address": e, "signature": sig})
        }
    };
    let mut wrong = link(7).await;
    wrong["secret"] = json!(hex(&[8u8; 32]));
    assert_eq!(srv.post("/api/proofs/eravon", Some(&token), wrong).await.0, 404, "another browser");
    let good = link(7).await;
    assert_eq!(srv.post("/api/proofs/eravon", None, good.clone()).await.0, 401);
    assert_eq!(srv.post("/api/proofs/eravon", Some(&agent), good.clone()).await.0, 401);
    let (st, v) = srv.post("/api/proofs/eravon", Some(&token), good).await;
    assert_eq!(
        (st, v["account"].as_str(), v["address"].as_str()),
        (200, Some(user.as_str()), Some(e.as_str())),
        "{v}"
    );
    let mut both = vec![w.clone(), e.clone()];
    both.sort();
    assert_eq!(srv.get("/api/me", Some(&token)).await.1["proven"], json!(both));
    assert_eq!(put(token.clone(), e.clone()).await.0, 200, "it moves while nothing is declared");

    // An address taken off the account stands as registered, and says it is no longer proven.
    let path = format!("/api/proofs/{e}");
    srv.call(reqwest::Method::DELETE, &path, Some(&token), None).await;
    let p = mine().await;
    assert_eq!((p["address"].as_str(), p["bound"].as_bool()), (Some(e.as_str()), Some(false)), "{p}");
    // Once the guild has declared for it, it moves no more.
    srv.db()
        .execute(
            "INSERT INTO referrer_declarations (id, address, chain, bps, client_days, from_at, until_at, created_at, tx) VALUES ('0xd1', ?, 1, 2000, 90, 0, 9999999999, 0, '')",
            [&e],
        )
        .unwrap();
    assert_eq!(put(token.clone(), w.clone()).await.0, 400);

    // An account that signs in with a wallet needs nothing more.
    assert_eq!(put(other.token.clone(), other.address.clone()).await.0, 200);
}

/// An address proven for an account signs in to that account, by either road.
#[tokio::test]
async fn proven_addresses_open_the_account() {
    let srv = start_with("eravon_login = true\nbuyer_proofs = true\n", "http").await;
    let user = srv.sign_in(63).await;
    let (eravon, taken) = (key(64), srv.sign_in(65).await);
    let address = address_of(&eravon);
    // An agent token may not add a way in.
    let (_, v) = srv.post("/api/me/tokens", Some(&user.token), json!({"label": "agent"})).await;
    let agent = v["token"].as_str().unwrap().to_string();
    assert_eq!(srv.post("/api/proofs/link", Some(&agent), json!({"address": address})).await.0, 401);
    // An address that is an account is nobody else's to prove.
    let (st, v) = srv.post("/api/proofs/link", Some(&user.token), json!({"address": taken.address})).await;
    assert_eq!((st, code(&v)), (409, "E_TAKEN"), "{v}");

    let (st, v) = srv.post("/api/proofs/link", Some(&user.token), json!({"address": address})).await;
    assert_eq!(st, 200, "{v}");
    let link = v["link"].as_str().unwrap().to_string();
    let part = |k: &str| link.split(['?', '&']).find_map(|p| p.strip_prefix(&format!("{k}="))).unwrap().to_string();
    let text = format!(
        "eravon.address/1\nsite:127.0.0.1\naccount:{}\naddress:{address}\nnonce:{}\nexpires:{}\nback:{}",
        user.address,
        part("n"),
        part("x"),
        hex(&Sha256::digest(format!("{}/proven.html?n={}&u={}", srv.base, part("n"), user.address)))
    );
    let answer = json!({"nonce": part("n"), "signature": sign(&eravon, &text)});
    assert_eq!(srv.post("/api/proofs", Some(&user.token), answer).await.0, 200);

    let by_eravon = || async {
        let challenge = hex(&Sha256::digest([9; 32]));
        let (_, v) = srv.post("/api/auth/eravon/link", None, json!({"challenge": challenge})).await;
        let (n, link) = (v["nonce"].as_str().unwrap().to_string(), v["link"].as_str().unwrap().to_string());
        let x = link.split('&').find_map(|p| p.strip_prefix("x=")).unwrap();
        let back = hex(&Sha256::digest(format!("{}/signin.html?n={n}", srv.base)));
        let sig = sign(
            &eravon,
            &format!("eravon.login/1\nsite:127.0.0.1\naddress:{address}\nnonce:{n}\nexpires:{x}\nback:{back}"),
        );
        let body = json!({"nonce": n, "secret": hex(&[9; 32]), "address": address, "signature": sig});
        let (st, v) = srv.post("/api/auth/eravon", None, body).await;
        assert_eq!(st, 200, "{v}");
        (v["account"]["address"].as_str().unwrap().to_string(), v["token"].as_str().unwrap().to_string())
    };
    let (account, by_link) = by_eravon().await;
    assert_eq!(account, user.address, "the account the address was proven for");
    // The same key in a browser wallet opens the same account.
    let ch = srv.challenge(&address).await;
    let body = json!({"address": address, "nonce": ch["nonce"], "signature": sign(&eravon, ch["message"].as_str().unwrap())});
    let (st, v) = srv.post("/api/auth/login", None, body).await;
    assert_eq!((st, v["account"]["address"].as_str()), (200, Some(user.address.as_str())), "{v}");

    // Taken off, it opens the account no more, and what it opened is closed.
    let path = format!("/api/proofs/{address}");
    let del = |t: String| srv.call(reqwest::Method::DELETE, &path, Some(Box::leak(t.into_boxed_str())), None);
    assert_eq!(del(agent.clone()).await.0, 401);
    assert_eq!(del(taken.token.clone()).await.0, 200, "nothing of another account's goes");
    assert_eq!(srv.get("/api/me", Some(&by_link)).await.1["proven"], json!([address]));
    let (st, v) = del(user.token.clone()).await;
    assert_eq!((st, v["proven"].clone()), (200, json!([])), "{v}");
    assert_eq!(srv.get("/api/me", Some(&by_link)).await.0, 401, "sessions opened with it end");
    assert_eq!(srv.get("/api/me", Some(&user.token)).await.0, 200, "the one that asked stays");
    assert_eq!(by_eravon().await.0, address, "from here it is an account of its own");
}

/// The Android app: a device's own key fetches the account's reminders and nothing else.
#[tokio::test]
async fn the_phone_app_fetches_its_reminders() {
    let srv = start_with(
        "app_certs = [\"AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99:AA:BB:CC:DD:EE:FF:00:11:22:33:44:55:66:77:88:99\"]\n",
        "http",
    )
    .await;
    let u = srv.sign_in(61).await;
    let t = Some(u.token.as_str());
    assert_eq!(srv.post("/api/me/app", None, json!({"lang": "es"})).await.0, 401);
    assert_eq!(srv.post("/api/me/app", t, json!({"lang": "xx"})).await.0, 400);
    let (st, v) = srv.post("/api/me/app", t, json!({"lang": "es"})).await;
    let device = v["device"].as_str().unwrap().to_string();
    assert_eq!((st, device.len()), (200, 64));
    assert_eq!(srv.get("/api/me/notify", t).await.1["app"]["devices"], 1);
    assert_eq!(srv.get("/api/me", Some(&device)).await.0, 401, "a device's key signs nobody in");

    let ask = |seen: i64| json!({"device": device, "seen": seen});
    assert_eq!(srv.post("/api/app/notes", None, ask(0)).await.1["notes"], json!([]));
    assert_eq!(srv.post("/api/me/notify/test", t, json!({})).await.1["queued"], true);
    let mut got = Value::Null;
    for _ in 0..50 {
        let v = srv.post("/api/app/notes", None, ask(0)).await.1;
        if !v["notes"].as_array().unwrap().is_empty() {
            got = v["notes"][0].clone();
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    assert_eq!(
        (got["body"].as_str(), got["url"].as_str()),
        (Some("Las notificaciones están activas"), Some("/es/me.html#notify"))
    );
    // What it says it has is not handed over again.
    assert_eq!(srv.post("/api/app/notes", None, ask(got["id"].as_i64().unwrap())).await.1["notes"], json!([]));

    // A new key takes the old one's place; five devices at most; another account cannot drop one.
    let (_, v) = srv.post("/api/me/app", t, json!({"lang": "zh", "was": device})).await;
    let second = v["device"].as_str().unwrap().to_string();
    assert_eq!(srv.post("/api/app/notes", None, ask(0)).await.0, 404);
    for _ in 0..6 {
        srv.post("/api/me/app", t, json!({"lang": "zh"})).await;
    }
    assert_eq!(srv.get("/api/me/notify", t).await.1["app"]["devices"], 5);
    let other = srv.sign_in(62).await;
    let (_, v) = srv.post("/api/me/app", t, json!({"lang": "zh"})).await;
    let mine = v["device"].as_str().unwrap().to_string();
    let drop = |d: &str| Some(json!({"device": d}));
    srv.call(reqwest::Method::DELETE, "/api/me/app", Some(&other.token), drop(&mine)).await;
    assert_eq!(srv.post("/api/app/notes", None, json!({"device": mine})).await.0, 200);
    srv.call(reqwest::Method::DELETE, "/api/me/app", t, drop(&mine)).await;
    assert_eq!(srv.post("/api/app/notes", None, json!({"device": mine})).await.0, 404);
    let _ = second;
    // The account goes, its devices go.
    assert_eq!(srv.call(reqwest::Method::DELETE, "/api/me", t, None).await.0, 200);
    let n: i64 = srv.db().query_row("SELECT COUNT(*) FROM app_devices", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);

    let (st, v) = srv.get("/.well-known/assetlinks.json", None).await;
    assert_eq!((st, v[0]["target"]["package_name"].as_str()), (200, Some("xyz.akhuzanmarket.app")));
    assert_eq!(srv.get("/api/config", None).await.1["app"], true);
    assert_eq!(start().await.get("/.well-known/assetlinks.json", None).await.0, 404);
}

/// A mail service on this machine: takes every letter but those to `refused@…`, and keeps them
/// as (to, headers, the text part).
async fn mock_smtp() -> (String, std::sync::Arc<std::sync::Mutex<Vec<(String, String, String)>>>) {
    use base64::engine::general_purpose::STANDARD as B64;
    use base64::Engine;
    use tokio::io::{AsyncBufReadExt, BufReader};
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("smtp://{}", l.local_addr().unwrap());
    let seen: std::sync::Arc<std::sync::Mutex<Vec<(String, String, String)>>> = Default::default();
    let kept = seen.clone();
    tokio::spawn(async move {
        loop {
            let (s, _) = l.accept().await.unwrap();
            let kept = kept.clone();
            tokio::spawn(async move {
                let mut s = BufReader::new(s);
                let (mut to, mut line) = (String::new(), String::new());
                s.get_mut().write_all(b"220-hello\r\n220 ready\r\n").await.unwrap();
                loop {
                    line.clear();
                    if s.read_line(&mut line).await.unwrap_or(0) == 0 {
                        return;
                    }
                    let said = match line.trim_end() {
                        l if l.starts_with("EHLO ") => "250-mock\r\n250 AUTH PLAIN",
                        l if l.starts_with("AUTH PLAIN ") => {
                            if B64.decode(&l[11..]).unwrap() == b"\0resend\0the-key" {
                                "235 in"
                            } else {
                                "535 no"
                            }
                        }
                        "MAIL FROM:<noreply@market.example>" | "MAIL FROM:<support@market.example>" => "250 ok",
                        l if l.starts_with("RCPT TO:<refused@") => "550 no such box",
                        l if l.starts_with("RCPT TO:<") => {
                            to = l[9..l.len() - 1].to_string();
                            "250 ok"
                        }
                        "RSET" => "250 ok",
                        "DATA" => {
                            s.get_mut().write_all(b"354 go\r\n").await.unwrap();
                            let mut all = String::new();
                            loop {
                                line.clear();
                                s.read_line(&mut line).await.unwrap();
                                if line == ".\r\n" {
                                    break;
                                }
                                all.push_str(&line);
                            }
                            let (head, rest) = all.split_once("\r\n\r\n").unwrap();
                            let text = rest
                                .split("base64\r\n\r\n")
                                .nth(1)
                                .unwrap_or(rest)
                                .split("\r\n--")
                                .next()
                                .unwrap()
                                .replace("\r\n", "");
                            let text = String::from_utf8(B64.decode(text).unwrap()).unwrap();
                            kept.lock().unwrap().push((to.clone(), head.to_string(), text));
                            "250 taken"
                        }
                        "QUIT" => "221 bye",
                        other => panic!("unexpected: {other}"),
                    };
                    s.get_mut().write_all(format!("{said}\r\n").as_bytes()).await.unwrap();
                }
            });
        }
    });
    (at, seen)
}

#[tokio::test]
async fn mail_and_the_help_desk() {
    let (smtp, seen) = mock_smtp().await;
    let desk_at = address_of(&key(91));
    let srv = start_with(
        &format!("[mail]\nsmtp = \"{smtp}\"\nuser = \"resend\"\npassword = \"the-key\"\nfrom = \"noreply@market.example\"\n[support]\naccount = \"{desk_at}\"\nemail = \"support@market.example\"\n"),
        "http",
    )
    .await;
    let (user, desk) = (srv.sign_in(90).await, srv.sign_in(91).await);
    assert_eq!(desk.address, desk_at);
    let (u, d) = (Some(user.token.as_str()), Some(desk.token.as_str()));
    let (_, v) = srv.get("/api/config", None).await;
    assert_eq!(v["support"], json!({"chat": true, "email": "support@market.example", "ai": false}));
    assert_eq!(srv.get("/api/me/notify", u).await.1["email"], json!({"address": null}));

    // Only an address that is one; then a code goes to it, and nothing is on until it is back.
    for bad in ["", "nobody", "a@b", "a@b.co\r\nRCPT TO:<x@y.co>", "a b@c.co"] {
        assert_eq!(srv.post("/api/me/email", u, json!({"email": bad, "lang": "zh"})).await.0, 400, "{bad}");
    }
    assert_eq!(srv.post("/api/me/email", None, json!({"email": "u@mail.example", "lang": "zh"})).await.0, 401);
    let (st, v) = srv.post("/api/me/email", u, json!({"email": "refused@mail.example", "lang": "zh"})).await;
    assert_eq!((st, v["error"]["code"].as_str()), (400, Some("E_FORM")), "said at once, not waited for: {v}");
    assert!(seen.lock().unwrap().is_empty());
    let (st, v) = srv.post("/api/me/email", u, json!({"email": " User.Name@mail.example ", "lang": "zh"})).await;
    assert_eq!(st, 200, "{v}");
    let (to, head, text) = seen.lock().unwrap().pop().unwrap();
    assert_eq!(to, "User.Name@mail.example");
    assert!(head.contains("To: <User.Name@mail.example>") && head.contains("<noreply@market.example>") && !head.contains("List-Unsubscribe"));
    let code: String = text.lines().find(|l| l.len() == 6 && l.bytes().all(|b| b.is_ascii_digit())).unwrap().into();
    assert_eq!(srv.get("/api/me/notify", u).await.1["email"], json!({"address": null}));
    let wrong = if code == "000000" { "111111" } else { "000000" };
    assert_eq!(srv.post("/api/me/email/confirm", u, json!({"code": wrong})).await.0, 400);
    assert_eq!(
        srv.post("/api/me/email/confirm", d, json!({"code": code})).await.0,
        404,
        "another account's code"
    );
    let (st, v) = srv.post("/api/me/email/confirm", u, json!({"code": code})).await;
    assert_eq!((st, v), (200, json!({"address": "Us•••@mail.example"})));
    assert_eq!(srv.post("/api/me/email/confirm", u, json!({"code": code})).await.0, 404, "used once");
    // The address is in no file in the clear.
    for f in ["akhuzan-market.db", "akhuzan-market.db-wal"] {
        let b = std::fs::read(srv.data.join(f)).unwrap_or_default();
        assert!(!b.windows(12).any(|w| w.eq_ignore_ascii_case(b"mail.example")), "{f}");
    }

    // The help desk: one conversation for good, about no item, kept out of evidence and offers.
    assert_eq!(srv.post("/api/support", None, json!({})).await.0, 401);
    assert_eq!(srv.post("/api/support", d, json!({})).await.0, 403);
    let id = srv.post("/api/support", u, json!({})).await.1["id"].as_i64().unwrap();
    assert_eq!(srv.post("/api/support", u, json!({})).await.1["id"], id);
    assert_eq!(
        srv.post(&format!("/api/conversations/{id}/messages"), u, json!({"text": "怎样提取余额？"}))
            .await
            .0,
        200
    );
    let list = srv.get("/api/conversations", d).await.1;
    assert_eq!(
        (&list[0]["support"], &list[0]["role"], &list[0]["agent"]),
        (&json!(true), &json!("seller"), &Value::Null)
    );
    let canary = "PLAINTEXT-CANARY-7733";
    assert_eq!(srv.post(&format!("/api/conversations/{id}/messages"), d, json!({"text": canary})).await.0, 200);
    let offer = json!({"values": [], "qty": 1, "price": "1", "place": "", "note": ""});
    assert_eq!(srv.post(&format!("/api/conversations/{id}/offer"), d, offer).await.0, 403);
    assert_eq!(srv.get(&format!("/api/conversations/{id}/transcript"), u).await.0, 400);

    // The answer is told by letter: that there is one and where, not what it says.
    let (to, head, text) = until("the letter", || seen.lock().unwrap().pop()).await;
    assert_eq!(to, "User.Name@mail.example");
    assert!(
        text.contains("有新消息") && text.contains(&format!("{}/messages.html#c={id}", srv.base)) && !text.contains(canary) && !text.contains(&user.address),
        "{text}"
    );
    let one_click = head.split("List-Unsubscribe: <").nth(1).unwrap().split('>').next().unwrap().to_string();
    assert!(head.contains("List-Unsubscribe-Post: List-Unsubscribe=One-Click"));
    // Another message within the hour sends no second letter.
    srv.db().execute("UPDATE notes SET key = 'moved'", []).unwrap();
    assert_eq!(
        srv.post(&format!("/api/conversations/{id}/messages"), d, json!({"text": "还有一句"})).await.0,
        200
    );
    until("the note taken", || {
        let n: i64 = srv
            .db()
            .query_row("SELECT COUNT(*) FROM notes WHERE sent_at IS NOT NULL", [], |r| r.get(0))
            .unwrap();
        (n == 2).then_some(())
    })
    .await;
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    assert!(seen.lock().unwrap().is_empty());

    // Off from the letter, without signing in: by POST only, as a mail program does it.
    let path = one_click.strip_prefix(&srv.base).unwrap();
    assert!(text.contains(path.split_once("t=").unwrap().1));
    assert_eq!(srv.get(path, None).await.0, 404);
    assert!(srv.get("/api/me/notify", u).await.1["email"]["address"].is_string());
    let res = srv.http.post(&one_click).form(&[("List-Unsubscribe", "One-Click")]).send().await.unwrap();
    assert_eq!(res.status(), 200);
    assert_eq!(srv.get("/api/me/notify", u).await.1["email"], json!({"address": null}));
    assert_eq!(srv.post(path, None, json!({})).await.0, 404);

    // Five wrong codes and the right one is taken no more; five codes a day, to one address too.
    assert_eq!(srv.post("/api/me/email", u, json!({"email": "u@mail.example", "lang": "en"})).await.0, 200);
    let text = seen.lock().unwrap().pop().unwrap().2;
    let code: String = text.lines().find(|l| l.len() == 6 && l.bytes().all(|b| b.is_ascii_digit())).unwrap().into();
    let wrong = if code == "000000" { "111111" } else { "000000" };
    for _ in 0..5 {
        assert_eq!(srv.post("/api/me/email/confirm", u, json!({"code": wrong})).await.0, 400);
    }
    assert_eq!(srv.post("/api/me/email/confirm", u, json!({"code": code})).await.0, 404);
    for _ in 0..2 {
        assert_eq!(srv.post("/api/me/email", u, json!({"email": "u@mail.example", "lang": "en"})).await.0, 200);
    }
    assert_eq!(srv.post("/api/me/email", u, json!({"email": "other@mail.example", "lang": "en"})).await.0, 429);
    for _ in 0..2 {
        assert_eq!(srv.post("/api/me/email", d, json!({"email": "U@mail.example", "lang": "en"})).await.0, 200);
    }
    assert_eq!(
        srv.post("/api/me/email", d, json!({"email": "u@mail.example", "lang": "en"})).await.0,
        429,
        "one address, two accounts"
    );

    // A site without the two sections has neither.
    let plain = start().await;
    let p = plain.sign_in(92).await;
    assert_eq!(plain.get("/api/me/notify", Some(&p.token)).await.1["email"], Value::Null);
    assert_eq!(
        plain.post("/api/me/email", Some(&p.token), json!({"email": "a@b.co", "lang": "en"})).await.0,
        404
    );
    assert_eq!(plain.post("/api/support", Some(&p.token), json!({})).await.0, 404);
}

/// The model service, played: answers in pieces, as `how` says for the question's last word.
async fn mock_ai() -> (String, std::sync::Arc<std::sync::Mutex<Vec<Value>>>) {
    use axum::extract::State;
    use axum::http::{HeaderMap, StatusCode};
    use axum::response::IntoResponse;
    let seen: std::sync::Arc<std::sync::Mutex<Vec<Value>>> = Default::default();
    async fn messages(
        State(s): State<std::sync::Arc<std::sync::Mutex<Vec<Value>>>>,
        h: HeaderMap,
        axum::Json(b): axum::Json<Value>,
    ) -> axum::response::Response {
        let ok = h["x-api-key"] == "sk-test" && h["anthropic-version"] == "2026-10-21";
        let said = b["messages"].as_array().unwrap().last().unwrap()["content"].clone();
        let last = said.as_str().or(said[0]["text"].as_str()).unwrap().to_string();
        s.lock().unwrap().push(b);
        if !ok || last.ends_with("坏") {
            return (StatusCode::BAD_REQUEST, axum::Json(json!({"error": {"type": "x", "message": "SECRET-CAUSE"}}))).into_response();
        }
        let ev = |v: Value| format!("event: x\ndata: {v}\n\n");
        let text = |t: &str| ev(json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": t}}));
        let mut out = ev(json!({"type": "message_start", "message": {"usage": {"input_tokens": 10, "cache_read_input_tokens": 90, "output_tokens": 1}}}));
        out += &ev(json!({"type": "content_block_delta", "index": 0, "delta": {"type": "thinking_delta", "thinking": "HIDDEN"}}));
        if last.ends_with("SLIP") {
            // Asked again, with the language said once more.
            let again = said[1]["text"].as_str().is_some_and(|t| t.contains("not in Chinese"));
            for t in if again {
                ["Install Eravon first, ", "then pay in USDC."]
            } else {
                ["先安装 Eravon，把 USDC ", "转进去，然后在报价上点付款。"]
            } {
                out += &text(t);
            }
            out += &ev(json!({"type": "message_delta", "delta": {"stop_reason": "end_turn"}, "usage": {"output_tokens": 7}}));
            return (out + &ev(json!({"type": "message_stop"}))).into_response();
        }
        out += &text("先安装 ");
        if last.ends_with("换") {
            out += &ev(json!({"type": "content_block_start", "index": 1, "content_block": {"type": "fallback"}}));
        }
        out += &text("Eravon。");
        if last.ends_with("断") {
            return out.into_response();
        }
        let why = if last.ends_with("拒") { "refusal" } else { "end_turn" };
        out += &ev(json!({"type": "message_delta", "delta": {"stop_reason": why}, "usage": {"output_tokens": 7}}));
        out += &ev(json!({"type": "message_stop"}));
        out.into_response()
    }
    let router = axum::Router::new()
        .route("/v1/messages", axum::routing::post(messages))
        .with_state(seen.clone());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, router).await });
    (origin, seen)
}

/// Letters to the support address on the desk's page (spec §5.3.1): taken only with the secret,
/// put with the talk they belong to, answered from the support address, sealed, deletable.
#[tokio::test]
async fn support_mail() {
    let (smtp, seen) = mock_smtp().await;
    let desk_at = address_of(&key(91));
    let secret = "in-".repeat(12);
    let srv = start_with(
        &format!("[mail]\nsmtp = \"{smtp}\"\nuser = \"resend\"\npassword = \"the-key\"\nfrom = \"noreply@market.example\"\n[support]\naccount = \"{desk_at}\"\nemail = \"support@market.example\"\ninbound = \"{secret}\"\n"),
        "http",
    )
    .await;
    let (user, desk) = (srv.sign_in(90).await, srv.sign_in(91).await);
    let (u, d) = (Some(user.token.as_str()), Some(desk.token.as_str()));
    let s = Some(secret.as_str());
    let kept = |r: (u16, Value)| (r.0, r.1["kept"].clone());
    let ana = |id: &str, subject: &str, text: &str, refs: Value| json!({"from": "Ana@Mail.example", "name": "Ana\r\nBcc: x", "subject": subject, "text": text, "id": id, "refs": refs, "files": ["发票.pdf"], "verified": false});

    // Without the secret there is nothing here, whoever asks.
    for t in [None, d, Some("wrong")] {
        assert_eq!(srv.post("/api/mail/in", t, ana("<a1@m>", "x", "x", json!([]))).await.0, 404);
    }
    assert_eq!(
        kept(srv.post("/api/mail/in", s, ana("<a1@m>", "怎样付款", "你好\r\n怎样付款？", json!([]))).await),
        (200, json!(true))
    );
    // The same letter twice is one; a machine's letter and the site's own are none.
    assert_eq!(
        kept(srv.post("/api/mail/in", s, ana("<a1@m>", "怎样付款", "你好", json!([]))).await),
        (200, json!(true))
    );
    for bad in [
        json!({"from": "a@b.example", "auto": true}),
        json!({"from": "noreply@market.example"}),
        json!({"from": "a@b.example\r\nRCPT TO:<x@y.zz>"}),
    ] {
        assert_eq!(kept(srv.post("/api/mail/in", s, bad).await), (200, json!(false)));
    }

    // The desk's account reads them, nobody else.
    for (t, st) in [(None, 401), (u, 404)] {
        assert_eq!(srv.get("/api/desk/mail", t).await.0, st);
        assert_eq!(srv.get("/api/desk/mail/1", t).await.0, st);
        assert_eq!(srv.post("/api/desk/mail/1", t, json!({"text": "x"})).await.0, st);
    }
    assert_eq!(srv.get("/api/desk", d).await.1["mail"], true);
    let l = srv.get("/api/desk/mail", d).await.1["mail"].clone();
    assert_eq!(l.as_array().unwrap().len(), 1);
    assert_eq!(
        (&l[0]["address"], &l[0]["name"], &l[0]["subject"], &l[0]["lastText"], &l[0]["waiting"]),
        (
            &json!("ana@mail.example"),
            &json!("Ana Bcc: x"),
            &json!("怎样付款"),
            &json!("你好 怎样付款？"),
            &json!(true)
        )
    );
    let id = l[0]["id"].as_i64().unwrap();
    let v = srv.get(&format!("/api/desk/mail/{id}"), d).await.1;
    assert_eq!(
        (
            &v["letters"][0]["text"],
            &v["letters"][0]["files"],
            &v["letters"][0]["verified"],
            &v["letters"][0]["out"]
        ),
        (&json!("你好\n怎样付款？"), &json!(["发票.pdf"]), &json!(false), &json!(false))
    );

    // The answer comes from the support address, in the same thread, the letter quoted below.
    let path = format!("/api/desk/mail/{id}");
    assert_eq!(srv.post(&path, d, json!({"text": " "})).await.0, 400);
    seen.lock().unwrap().clear();
    let (st, v) = srv.post(&path, d, json!({"text": "请在 Eravon 中付款。"})).await;
    assert_eq!((st, v), (200, json!({"sent": true})));
    let (to, head, text) = seen.lock().unwrap().pop().unwrap();
    assert_eq!(to, "ana@mail.example");
    assert!(
        head.contains("<support@market.example>") && head.contains("In-Reply-To: <a1@m>") && head.contains("References: <a1@m>"),
        "{head}"
    );
    assert!(!head.contains("Auto-Submitted") && !head.contains("\nBcc:"), "{head}");
    assert!(
        text.starts_with("请在 Eravon 中付款。\r\n") && text.contains("> 你好\r\n> 怎样付款？"),
        "{text}"
    );
    assert_eq!(srv.get("/api/desk/mail", d).await.1["mail"][0]["waiting"], false);

    // Her answer joins the talk by the letters it names, or by its subject; another person who
    // names the same letter does not get into it.
    assert_eq!(
        kept(srv.post("/api/mail/in", s, ana("<a2@m>", "完全不同的标题", "谢谢", json!(["<a1@m>"]))).await).1,
        true
    );
    assert_eq!(
        kept(srv.post("/api/mail/in", s, ana("<a3@m>", "Re: 怎样付款", "还有一事", json!([]))).await).1,
        true
    );
    let other = json!({"from": "eve@mail.example", "subject": "Re: 怎样付款", "text": "给我看看", "id": "<e1@m>", "refs": ["<a1@m>"]});
    assert_eq!(kept(srv.post("/api/mail/in", s, other).await).1, true);
    let l = srv.get("/api/desk/mail", d).await.1["mail"].clone();
    assert_eq!(l.as_array().unwrap().len(), 2, "{l}");
    let v = srv.get(&path, d).await.1;
    assert_eq!((v["letters"].as_array().unwrap().len(), &v["waiting"]), (4, &json!(true)));

    // A mailbox that refuses: said, and not kept as sent.
    let gone = json!({"from": "refused@mail.example", "subject": "x", "text": "x", "id": "<r1@m>"});
    srv.post("/api/mail/in", s, gone).await;
    let r = srv.get("/api/desk/mail", d).await.1["mail"][0]["id"].as_i64().unwrap();
    assert_eq!(srv.post(&format!("/api/desk/mail/{r}"), d, json!({"text": "x"})).await.0, 400);
    assert_eq!(srv.get(&format!("/api/desk/mail/{r}"), d).await.1["letters"].as_array().unwrap().len(), 1);

    // One person cannot fill the desk.
    for n in 0..45 {
        srv.post(
            "/api/mail/in",
            s,
            json!({"from": "loud@mail.example", "subject": format!("{n}"), "text": "x", "id": format!("<l{n}@m>")}),
        )
        .await;
    }
    let loud = srv.get("/api/desk/mail", d).await.1["mail"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["address"] == "loud@mail.example")
        .count();
    assert_eq!(loud, 40);

    // Nothing of it stands in the clear; deleted, it is gone.
    for f in ["akhuzan-market.db", "akhuzan-market.db-wal"] {
        let b = std::fs::read(srv.data.join(f)).unwrap_or_default();
        for w in ["ana@mail.example", "怎样付款", "a1@m"] {
            assert!(!b.windows(w.len()).any(|x| x == w.as_bytes()), "{f} {w}");
        }
    }
    assert_eq!(srv.delete(&path, u).await.0, 404);
    assert_eq!(srv.delete(&path, d).await.0, 200);
    assert_eq!(srv.get(&path, d).await.0, 404);
    assert_eq!(srv.delete(&path, d).await.0, 404);
}

#[tokio::test]
async fn the_ai_and_the_help_desk_s_page() {
    let (api, seen) = mock_ai().await;
    let desk_at = address_of(&key(91));
    let srv = start_with(
        &format!("[support]\naccount = \"{desk_at}\"\n[ai]\nkey = \"sk-test\"\nper_day = 10\napi = \"{api}\"\n"),
        "http",
    )
    .await;
    // The pages the answers are drawn from.
    let web = srv.data.parent().unwrap().join("web");
    for l in ["", "es/"] {
        std::fs::create_dir_all(web.join(l)).unwrap();
        for p in ["start.html", "seller-start.html", "legal.html"] {
            std::fs::write(web.join(l).join(p), format!("<main><p>PAGE {l}{p}</p></main>")).unwrap();
        }
    }
    let (user, desk) = (srv.sign_in(93).await, srv.sign_in(91).await);
    let (u, d) = (Some(user.token.as_str()), Some(desk.token.as_str()));
    let me = |t: &str| json!({"from": "me", "text": t});
    let ask = |turns: Value, lang: &str| json!({"lang": lang, "turns": turns});
    assert_eq!(
        srv.get("/api/config", None).await.1["support"],
        json!({"chat": true, "email": null, "ai": true})
    );

    // Anyone may ask; the answer comes in pieces, the model's thinking not among them.
    let (st, v) = srv
        .post(
            "/api/support/ask",
            None,
            ask(json!([me("怎么付款？"), {"from": "ai", "text": "用 Eravon。"}, me("手机呢")]), "es"),
        )
        .await;
    assert_eq!(
        (st, v.as_str().unwrap()),
        (200, "data: {\"t\":\"先安装 \"}\n\ndata: {\"t\":\"Eravon。\"}\n\ndata: {\"end\":\"ok\"}\n\n")
    );
    let sent = seen.lock().unwrap().pop().unwrap();
    assert_eq!(
        (&sent["model"], &sent["stream"], &sent["fallbacks"]),
        (&json!("claude-sonnet-5-6"), &json!(true), &json!("default"))
    );
    assert_eq!(sent["messages"].as_array().unwrap().len(), 3);
    assert_eq!(sent["output_config"], json!({"effort": "medium"}));
    let system = sent["system"][0]["text"].as_str().unwrap();
    assert!(system.contains("PAGE es/legal.html") && system.contains("交易已开放") && !sent.to_string().contains(&user.address));
    assert_eq!(sent["system"][0]["cache_control"]["type"], "ephemeral");
    let chat = "ab".repeat(16);
    for (q, want) in [("拒", "\"declined\""), ("换", "{\"again\":true}"), ("断", "\"error\"")] {
        let mut a = ask(json!([me(q)]), "zh");
        a["chat"] = json!(chat);
        let (st, v) = srv.post("/api/support/ask", u, a).await;
        assert!(st == 200 && v.as_str().unwrap().contains(want), "{q}: {v}");
    }
    // Asked in English and answered in Chinese: asked for once more, the slip never shown.
    let (_, v) = srv.post("/api/support/ask", None, ask(json!([me("How do I pay SLIP")]), "es")).await;
    let v = v.as_str().unwrap_or_else(|| panic!("{v}"));
    assert!(
        v.contains("Install Eravon first") && v.contains("then pay in USDC.") && !v.contains("安装"),
        "{v}"
    );
    // A chat with a number is kept for the desk, without who asked; cleared, it is gone.
    for (t, st) in [(None, 401), (u, 404)] {
        assert_eq!(srv.get("/api/desk/ai", t).await.0, st);
        assert_eq!(srv.get("/api/desk/ai/1", t).await.0, st);
    }
    let mut v = Value::Null;
    for _ in 0..50 {
        v = srv.get("/api/desk/ai/1", d).await.1;
        if v["turns"].as_array().is_some_and(|l| l.len() == 6) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let l: Vec<(&str, &str, Option<&str>)> = v["turns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| (t["from"].as_str().unwrap(), t["text"].as_str().unwrap(), t["end"].as_str()))
        .collect();
    assert_eq!((l[0], l[1].0, l[1].2), (("me", "拒", None), "ai", Some("declined")), "{v}");
    assert!(l[2].1 == "换" && l[3].2 == Some("ok") && !l[3].1.is_empty(), "{v}");
    assert_eq!((l[4].1, l[5].2), ("断", Some("error")), "{v}");
    let list = srv.get("/api/desk/ai", d).await.1;
    assert_eq!(
        (&list["chats"][0]["first"], &list["chats"][0]["asked"], &list["chats"][0]["lang"]),
        (&json!("拒"), &json!(3), &json!("zh"))
    );
    assert!(!list.to_string().contains(&user.address) && !v.to_string().contains(&user.address));
    assert_eq!(srv.delete("/api/support/ask/nope", None).await.0, 400);
    assert_eq!(srv.delete(&format!("/api/support/ask/{chat}"), None).await.0, 200);
    assert_eq!(srv.get("/api/desk/ai", d).await.1["chats"], json!([]));
    // What went wrong at the service is for the operator, not the visitor.
    let (st, v) = srv.post("/api/support/ask", None, ask(json!([me("坏")]), "zh")).await;
    assert!(st == 500 && !v.to_string().contains("SECRET-CAUSE"), "{v}");
    for bad in [
        ask(json!([]), "zh"),
        ask(json!([{"from": "ai", "text": "x"}]), "zh"),
        ask(json!([{"from": "system", "text": "x"}]), "zh"),
        json!({"lang": "zh", "turns": [me("x")], "chat": "AB"}),
    ] {
        assert_eq!(srv.post("/api/support/ask", None, bad).await.0, 400);
    }

    // The help desk's page: for that account alone, and not for its agent tokens.
    for t in [None, u] {
        let (get, draft) = (srv.get("/api/desk", t).await.0, srv.post("/api/desk/draft", t, json!({"id": 1})).await.0);
        assert!(get == if t.is_none() { 401 } else { 404 } && draft == get, "{get} {draft}");
        assert_ne!(srv.put("/api/desk", t, json!({"ai": false})).await.0, 200);
    }
    let v = srv.get("/api/desk", d).await.1;
    assert_eq!((&v["ai"]["on"], &v["ai"]["today"], &v["ai"]["perDay"]), (&json!(true), &json!(6), &json!(10)));
    let id = srv.post("/api/support", u, json!({})).await.1["id"].as_i64().unwrap();
    let to = format!("/api/conversations/{id}/messages");
    srv.post(&to, u, json!({"text": "怎样提取余额？"})).await;
    assert_eq!(srv.get("/api/conversations", d).await.1[0]["waiting"], true);
    // A draft is shown to the desk and sent to nobody.
    let (st, v) = srv.post("/api/desk/draft", d, json!({"id": id})).await;
    assert!(st == 200 && v.as_str().unwrap().contains("Eravon"), "{v}");
    let sent = seen.lock().unwrap().pop().unwrap();
    assert_eq!(sent["messages"], json!([{"role": "user", "content": "怎样提取余额？"}]));
    assert_eq!(sent["system"].as_array().unwrap().len(), 2);
    assert_eq!(srv.get(&format!("/api/conversations/{id}"), u).await.1["messages"].as_array().unwrap().len(), 1);
    srv.post(&to, d, json!({"text": "在钱包页。"})).await;
    assert_eq!(srv.get("/api/conversations", d).await.1[0]["waiting"], false);
    assert_eq!(srv.post("/api/desk/draft", d, json!({"id": id})).await.0, 400);

    // Switched off by the desk, and it stays off; on again; the day's number is the ceiling.
    assert_eq!(srv.put("/api/desk", d, json!({"ai": false})).await.1["ai"]["on"], false);
    assert_eq!(srv.get("/api/config", None).await.1["support"]["ai"], false);
    assert_eq!(srv.post("/api/support/ask", None, ask(json!([me("在吗")]), "zh")).await.0, 404);
    let kept: String = srv.db().query_row("SELECT value FROM settings WHERE key = 'ai'", [], |r| r.get(0)).unwrap();
    assert_eq!(kept, "off");
    srv.put("/api/desk", d, json!({"ai": true})).await;
    srv.db().execute("UPDATE ai_days SET asked = 10", []).unwrap();
    assert_eq!(srv.post("/api/support/ask", None, ask(json!([me("在吗")]), "zh")).await.0, 429);
    // Nothing asked of the AI is in the database.
    let b = std::fs::read(srv.data.join("akhuzan-market.db")).unwrap();
    assert!(!b.windows(12).any(|w| w == "手机呢呢".as_bytes()) && !b.windows(9).any(|w| w == "手机呢".as_bytes()));
}
