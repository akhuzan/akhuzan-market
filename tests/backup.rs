//! Backups end to end: the real server holds a conversation and a picture; the real binary
//! makes, lists, verifies and restores backups; a server started on the restored directory
//! reads the messages again; tools/pull-backup.sh copies the newest with stand-ins for ssh
//! and scp.

use akhuzan_market::app::{self, App};
use akhuzan_market::config::Config;
use image::{DynamicImage, ImageFormat, RgbImage};
use k256::ecdsa::SigningKey;
use serde_json::{json, Value};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;
use tiny_keccak::{Hasher, Keccak};

const SECRET: &str = "5f1e0c8a9b7d6e3f2a1b0c9d8e7f6a5b4c3d2e1f0a9b8c7d6e5f4a3b2c1d0e9f";
const KEY: &str = "0a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f9";
const OTHER_KEY: &str = "f9e8d7c6b5a49382716f5e4d3c2b1a09f9e8d7c6b5a49382716f5e4d3c2b1a09";
const ADMIN: &str = "admin-token-for-the-backup-test";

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

fn config_text(dir: &Path, data: &Path, key: Option<&str>, extra: &str) -> String {
    let backup = match key {
        Some(k) => format!("[backup]\nkey = \"{k}\"\nkeep = 2\nevery_hours = 0\n"),
        None => String::new(),
    };
    format!(
        "data_dir = {:?}\nweb_dir = {:?}\nsite_origin = \"http://127.0.0.1:1\"\nsecret = \"{SECRET}\"\nadmin_token = \"{ADMIN}\"\n{extra}{backup}",
        data.to_str().unwrap(),
        dir.join("web").to_str().unwrap()
    )
}

struct Srv {
    base: String,
    admin: String,
    http: reqwest::Client,
}

async fn serve(text: &str) -> Srv {
    let app = App::open(Config::parse(text).unwrap()).unwrap();
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let a = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let admin = format!("http://{}", a.local_addr().unwrap());
    tokio::spawn(app::serve(app, l, Some(a), std::future::pending()));
    Srv {
        base,
        admin,
        http: reqwest::Client::new(),
    }
}

impl Srv {
    async fn sign_in(&self, seed: u8) -> (String, String) {
        let k = SigningKey::from_slice(&[seed; 32]).unwrap();
        let p = k.verifying_key().to_sec1_point(false);
        let address = format!("0x{}", hex(&keccak(&p.as_bytes()[1..])[12..]));
        let ch: Value = self
            .http
            .post(format!("{}/api/auth/challenge", self.base))
            .json(&json!({"address": address}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let msg = ch["message"].as_str().unwrap();
        let mut b = format!("\x19Ethereum Signed Message:\n{}", msg.len()).into_bytes();
        b.extend_from_slice(msg.as_bytes());
        let (sig, rid) = k.sign_prehash_recoverable(&keccak(&b));
        let mut raw = sig.to_bytes().to_vec();
        raw.push(27 + rid.to_byte());
        let v: Value = self
            .http
            .post(format!("{}/api/auth/login", self.base))
            .json(&json!({"address": address, "nonce": ch["nonce"], "signature": format!("0x{}", hex(&raw))}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        (address, v["token"].as_str().unwrap().to_string())
    }
    async fn call(&self, method: reqwest::Method, path: &str, token: &str, body: Option<Value>) -> (u16, Value) {
        let mut rb = self.http.request(method, format!("{}{path}", self.base)).bearer_auth(token);
        if let Some(b) = body {
            rb = rb.json(&b);
        }
        let res = rb.send().await.unwrap();
        (res.status().as_u16(), res.json().await.unwrap_or(Value::Null))
    }
}

fn cli(config: &Path, args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_akhuzan-market"))
        .arg("--config")
        .arg(config)
        .args(args)
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn backups(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok()?.file_name().into_string().ok())
                .filter(|n| n.ends_with(".bak"))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

#[cfg(unix)]
fn mode(p: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).unwrap().permissions().mode() & 0o777
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn backup_verify_restore() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("web")).unwrap();
    std::fs::write(dir.path().join("web/index.html"), "x").unwrap();
    let data = dir.path().join("data");
    let text = config_text(dir.path(), &data, Some(KEY), "");
    let config = dir.path().join("config.toml");
    std::fs::write(&config, &text).unwrap();
    let srv = serve(&text).await;

    // A conversation with a message, a picture and a data file to back up.
    let (_, buyer) = srv.sign_in(1).await;
    let (shop, shop_token) = srv.sign_in(2).await;
    {
        let c = rusqlite::Connection::open(data.join("akhuzan-market.db")).unwrap();
        c.busy_timeout(std::time::Duration::from_secs(10)).unwrap();
        c.execute(
            "INSERT INTO items (id, seller, account, title, image_sha, on_sale) VALUES ('e204ed08-lamp0001', '0x99', ?, '台灯', NULL, 1)",
            [&shop],
        )
        .unwrap();
        c.execute("INSERT INTO account_sellers (account, seller, created_at) VALUES (?, '0x99', 0)", [&shop])
            .unwrap();
    }
    let (_, c) = srv
        .call(reqwest::Method::POST, "/api/conversations", &buyer, Some(json!({"item": "e204ed08-lamp0001"})))
        .await;
    let conv = c["id"].as_i64().unwrap();
    let (st, _) = srv
        .call(
            reqwest::Method::POST,
            &format!("/api/conversations/{conv}/messages"),
            &shop_token,
            Some(json!({"text": "这盏灯明天发货"})),
        )
        .await;
    assert_eq!(st, 200);
    let img = RgbImage::from_fn(200, 300, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, 9]));
    let mut jpeg = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(img).write_to(&mut jpeg, ImageFormat::Jpeg).unwrap();
    let res = srv
        .http
        .post(format!("{}/api/images", srv.base))
        .bearer_auth(&buyer)
        .header("content-type", "image/jpeg")
        .body(jpeg.into_inner())
        .send()
        .await
        .unwrap();
    let pic: Value = res.json().await.unwrap();
    let sha = pic["sha256"].as_str().unwrap().to_string();
    std::fs::create_dir_all(data.join("public/items")).unwrap();
    std::fs::write(data.join("public/catalog.json"), "{\"format\":\"x\"}\n").unwrap();
    std::fs::write(data.join("public/items/e204ed08-lamp0001.json"), "{}\n").unwrap();

    // backup now, through the admin listener and the command line.
    let res = srv.http.post(format!("{}/admin/backup", srv.admin)).bearer_auth(ADMIN).send().await.unwrap();
    assert_eq!(res.status().as_u16(), 200);
    let made: Value = res.json().await.unwrap();
    let first = made["file"].as_str().unwrap().to_string();
    let bdir = data.join("backups");
    let side = std::fs::read_to_string(bdir.join(format!("{first}.sha256"))).unwrap();
    assert_eq!(side, format!("{}  {first}\n", made["sha256"].as_str().unwrap()));
    #[cfg(unix)]
    {
        assert_eq!(mode(&bdir.join(&first)), 0o600);
        assert_eq!(mode(&bdir.join(format!("{first}.sha256"))), 0o600);
        assert_eq!(mode(&bdir), 0o700);
    }
    let (ok, out, err) = cli(&config, &["backup", "now"]);
    assert!(ok, "{err}");
    assert!(out.contains("sha256"), "{out}");
    let all = backups(&bdir);
    assert_eq!(all.len(), 2, "{all:?}");
    let latest = all[1].clone();
    let file = bdir.join(&latest);
    // The checksum file is what shasum -a 256 -c reads.
    let check = Command::new("sh")
        .arg("-c")
        .arg(format!(
            "cd {:?} && (sha256sum -c {latest}.sha256 2>/dev/null || shasum -a 256 -c {latest}.sha256)",
            bdir
        ))
        .output()
        .unwrap();
    assert!(check.status.success(), "{}", String::from_utf8_lossy(&check.stdout));
    // The encrypted file shows none of what it holds.
    let raw = std::fs::read(&file).unwrap();
    for needle in ["SQLite format", "akhuzan-market.db", "catalog.json", sha.as_str()] {
        assert!(!raw.windows(needle.len()).any(|w| w == needle.as_bytes()), "{needle} readable in the backup");
    }

    let (ok, out, err) = cli(&config, &["backup", "list"]);
    assert!(ok, "{err}");
    assert!(out.contains(&first) && out.contains(&latest), "{out}");

    let (ok, out, err) = cli(&config, &["backup", "verify", file.to_str().unwrap()]);
    assert!(ok, "{out}{err}");
    assert!(
        out.contains("integrity check") && out.contains("3 pictures") && out.contains("2 data files"),
        "{out}"
    );

    // Altered: one byte in the middle.
    let bad = dir.path().join("altered.bak");
    let mut b = raw.clone();
    let mid = b.len() / 2;
    b[mid] ^= 0x40;
    std::fs::write(&bad, &b).unwrap();
    let (ok, _, err) = cli(&config, &["backup", "verify", bad.to_str().unwrap()]);
    assert!(!ok && err.contains("does not decrypt"), "{err}");
    // Cut short.
    std::fs::write(&bad, &raw[..raw.len() - 20]).unwrap();
    let (ok, _, err) = cli(&config, &["backup", "verify", bad.to_str().unwrap()]);
    assert!(!ok, "{err}");
    // A sidecar that disagrees.
    std::fs::write(&bad, &raw).unwrap();
    std::fs::write(dir.path().join("altered.bak.sha256"), format!("{}  altered.bak\n", "00".repeat(32))).unwrap();
    let (ok, _, err) = cli(&config, &["backup", "verify", bad.to_str().unwrap()]);
    assert!(!ok && err.contains("SHA-256 differs"), "{err}");

    // Another key opens nothing.
    let other_cfg = dir.path().join("other.toml");
    std::fs::write(&other_cfg, config_text(dir.path(), &data, Some(OTHER_KEY), "")).unwrap();
    let (ok, _, err) = cli(&other_cfg, &["backup", "verify", file.to_str().unwrap()]);
    assert!(!ok && err.contains("does not decrypt"), "{err}");
    // No key at all: refused with the reason.
    let nokey_cfg = dir.path().join("nokey.toml");
    std::fs::write(&nokey_cfg, config_text(dir.path(), &data, None, "")).unwrap();
    let (ok, _, err) = cli(&nokey_cfg, &["backup", "now"]);
    assert!(!ok && err.contains("no backup key is configured"), "{err}");

    // Restore: never into a directory that holds something.
    let full = dir.path().join("full");
    std::fs::create_dir_all(&full).unwrap();
    std::fs::write(full.join("x"), "x").unwrap();
    let (ok, _, err) = cli(&config, &["backup", "restore", file.to_str().unwrap(), "--into", full.to_str().unwrap()]);
    assert!(!ok && err.contains("not empty"), "{err}");
    let (ok, _, _) = cli(
        &config,
        &["backup", "restore", bad.to_str().unwrap(), "--into", dir.path().join("never").to_str().unwrap()],
    );
    assert!(!ok);
    assert!(!dir.path().join("never").exists(), "a failed restore leaves nothing");
    let restored = dir.path().join("restored");
    let (ok, out, err) = cli(&config, &["backup", "restore", file.to_str().unwrap(), "--into", restored.to_str().unwrap()]);
    assert!(ok, "{out}{err}");
    assert!(restored.join("akhuzan-market.db").is_file());
    assert!(restored.join(format!("img/{sha}.jpg")).is_file());
    assert_eq!(std::fs::read_to_string(restored.join("public/items/e204ed08-lamp0001.json")).unwrap(), "{}\n");
    #[cfg(unix)]
    assert_eq!(mode(&restored.join("akhuzan-market.db")), 0o600);

    // A server on the restored directory, with the same secret, reads the conversation.
    let text2 = config_text(dir.path(), &restored, Some(KEY), "");
    let srv2 = serve(&text2).await;
    let (st, v) = srv2.call(reqwest::Method::GET, &format!("/api/conversations/{conv}"), &buyer, None).await;
    assert_eq!(st, 200, "{v}");
    assert_eq!(v["messages"][0]["text"], "这盏灯明天发货");
    let res = srv2.http.get(format!("{}/img/{sha}.jpg", srv2.base)).send().await.unwrap();
    assert_eq!(res.status().as_u16(), 200);

    // Retention: keep = 2.
    let (ok, _, err) = cli(&config, &["backup", "now"]);
    assert!(ok, "{err}");
    let now = backups(&bdir);
    assert_eq!(now.len(), 2, "{now:?}");
    assert!(!now.contains(&first), "the oldest went");
    assert!(!bdir.join(format!("{first}.sha256")).exists());
    assert!(now.contains(&latest));
}

/// Stand-ins for ssh and scp that act on this machine: `ssh <opts> host command` runs the
/// command here; `scp <opts> host:path… dir` copies the paths.
fn stub_tools(bin: &Path) {
    std::fs::create_dir_all(bin).unwrap();
    std::fs::write(
        bin.join("ssh"),
        "#!/bin/sh\nwhile [ \"${1#-}\" != \"$1\" ]; do\n  case $1 in -o) shift 2 ;; *) shift ;; esac\ndone\nshift\nexec sh -c \"$*\"\n",
    )
    .unwrap();
    std::fs::write(
        bin.join("scp"),
        "#!/bin/sh\nwhile [ \"${1#-}\" != \"$1\" ]; do\n  case $1 in -o) shift 2 ;; *) shift ;; esac\ndone\n\
         for last; do :; done\nwhile [ $# -gt 1 ]; do cp \"${1#*:}\" \"$last\" || exit 1; shift; done\n",
    )
    .unwrap();
    #[cfg(unix)]
    for t in ["ssh", "scp"] {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(bin.join(t), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

fn pull(bin: &Path, data: &Path, local: &Path, keep: Option<&str>) -> (bool, String) {
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tools/pull-backup.sh");
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default());
    let mut c = Command::new("sh");
    c.arg(script).arg("backup-host").arg(data).arg(local);
    if let Some(k) = keep {
        c.arg(k);
    }
    let out = c.env("PATH", path).output().unwrap();
    (
        out.status.success(),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

#[test]
fn pull_backup_script() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("web")).unwrap();
    std::fs::write(dir.path().join("web/index.html"), "x").unwrap();
    let data = dir.path().join("data");
    let config = dir.path().join("config.toml");
    std::fs::write(&config, config_text(dir.path(), &data, Some(KEY), "")).unwrap();
    App::open(Config::parse(&std::fs::read_to_string(&config).unwrap()).unwrap()).unwrap();
    let bin = dir.path().join("bin");
    stub_tools(&bin);
    let local = dir.path().join("mirror");

    let (ok, out) = pull(&bin, &data, &local, None);
    assert!(!ok && out.contains("no backup found"), "{out}");
    let (ok, _, err) = cli(&config, &["backup", "now"]);
    assert!(ok, "{err}");
    let first = backups(&data.join("backups"))[0].clone();
    let (ok, out) = pull(&bin, &data, &local, None);
    assert!(ok, "{out}");
    assert_eq!(backups(&local), vec![first.clone()]);
    assert!(local.join(format!("{first}.sha256")).is_file());
    let (ok, out) = pull(&bin, &data, &local, None);
    assert!(ok && out.contains("here already"), "{out}");

    // A newer backup joins the older one (four are kept by default); keep 1 makes a mirror.
    let (ok, _, err) = cli(&config, &["backup", "now"]);
    assert!(ok, "{err}");
    let second = backups(&data.join("backups"))[1].clone();
    let (ok, out) = pull(&bin, &data, &local, None);
    assert!(ok, "{out}");
    assert_eq!(backups(&local), vec![first.clone(), second.clone()]);

    // A server that has been broken into hands over what it likes. A name dated in the
    // future is never taken, so it cannot sit on top as the newest for good; a file that
    // does not begin as a backup does is not kept.
    let future = "akhuzan-market-99991231-235959.bak";
    std::fs::write(data.join("backups").join(future), b"AKHZMBAK junk").unwrap();
    let (ok, out) = pull(&bin, &data, &local, None);
    assert!(ok && out.contains("dated in the future") && out.contains("here already"), "{out}");
    assert_eq!(backups(&local), vec![first.clone(), second.clone()]);
    std::fs::remove_file(data.join("backups").join(future)).unwrap();

    let (ok, out) = pull(&bin, &data, &local, Some("1"));
    assert!(ok, "{out}");
    assert_eq!(backups(&local), vec![second.clone()]);
    assert!(!local.join(format!("{first}.sha256")).exists());

    // A copy that does not match its checksum: refused, and nothing local is deleted.
    let (ok, _, err) = cli(&config, &["backup", "now"]);
    assert!(ok, "{err}");
    let third = backups(&data.join("backups"))[1].clone();
    let side = data.join(format!("backups/{third}.sha256"));
    std::fs::write(&side, format!("{}  {third}\n", "00".repeat(32))).unwrap();
    let (ok, out) = pull(&bin, &data, &local, Some("3"));
    assert!(!ok && out.contains("does not match"), "{out}");
    assert_eq!(backups(&local), vec![second.clone()]);
    // Garbage under a right checksum is refused as well.
    std::fs::write(data.join(format!("backups/{third}")), b"not a backup at all").unwrap();
    let sum = akhuzan_market::crypto::hex_encode(&akhuzan_market::crypto::sha256(b"not a backup at all"));
    std::fs::write(&side, format!("{sum}  {third}\n")).unwrap();
    let (ok, out) = pull(&bin, &data, &local, Some("3"));
    assert!(!ok && out.contains("does not begin as a backup"), "{out}");
    assert_eq!(backups(&local), vec![second.clone()]);
    assert!(!std::fs::read_dir(&local)
        .unwrap()
        .any(|e| e.unwrap().file_name().to_string_lossy().starts_with(".pull")));

    for bad in [vec!["0"], vec!["x"]] {
        let (ok, out) = pull(&bin, &data, &local, Some(bad[0]));
        assert!(!ok && out.contains("keep"), "{out}");
    }
}
