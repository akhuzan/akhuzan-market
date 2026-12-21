//! Encrypted backups of the data directory: `akhuzan-market backup now|list|verify|restore`,
//! `POST /admin/backup`, and the schedule.
//!
//! A backup is one file, `<data_dir>/backups/akhuzan-market-<UTC yyyymmdd-HHMMSS>.bak`, with a
//! `.sha256` beside it (`shasum -a 256 -c` reads it). Inside: a tar of a consistent SQLite
//! snapshot (`VACUUM INTO`), `img/` and `public/`, compressed with zstd, then encrypted.
//!
//! The encryption: a header of `MAGIC`, the format version, the chunk size and a random
//! 32-byte salt; a file key derived from the backup key and the salt (HKDF-SHA256), so no two
//! files share a key; then the stream in 1 MiB chunks, each sealed with AES-256-GCM under the
//! nonce `0⁷ ‖ counter (u32, big-endian) ‖ final flag`, the header as associated data. A chunk
//! that is altered, moved, dropped or added, or a file cut short at a chunk boundary, fails.
//!
//! The server secret and the backup key are not in the backup. They live in the environment
//! file; keep a copy of both offline.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use anyhow::{anyhow, bail, Context, Result};
use hkdf::Hkdf;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, BufReader, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::app::{private_dir, App};
use crate::config::Config;
use crate::crypto::{hex_encode, random};
use crate::db::{self, iso};

pub const NO_KEY: &str = "no backup key is configured ([backup] key in the config): backups are off";
pub const USAGE: &str = "akhuzan-market backup now
akhuzan-market backup list
akhuzan-market backup verify <file>               decrypt every chunk and check the database snapshot
akhuzan-market backup restore <file> --into <dir> unpack into a new, empty data directory";

const MAGIC: &[u8; 8] = b"AKHZMBAK";
const VERSION: u8 = 1;
const CHUNK: usize = 1 << 20;
const TAG: usize = 16;
const HEADER: usize = 8 + 1 + 4 + 32;
const INFO: &[u8] = b"akhuzan.market backup v1";
const PREFIX: &str = "akhuzan-market-";
const EXT: &str = ".bak";
/// The database's name inside a backup, and in a data directory.
const DB_NAME: &str = "akhuzan-market.db";
/// zstd level: fast, and most of the bytes (JPEG, WebP) do not compress anyway.
const LEVEL: i32 = 3;
/// After a failed scheduled backup, the next try comes at most this much later.
const RETRY: Duration = Duration::from_secs(3600);
/// With no backup yet, the first scheduled one runs this long after the server starts.
const FIRST_DELAY: i64 = 600;

/// The schedule's state, and one backup at a time from this process.
#[derive(Default)]
pub struct Backups {
    running: tokio::sync::Mutex<()>,
    last: Mutex<Option<(i64, std::result::Result<String, String>)>>,
}

/// A backup written.
#[derive(Debug, Clone)]
pub struct Made {
    pub file: String,
    pub sha256: String,
    pub bytes: u64,
}

fn file_key(key: &[u8; 32], salt: &[u8; 32]) -> Aes256Gcm {
    let mut k = [0u8; 32];
    // 32 bytes is far below HKDF-SHA256's output limit, so expand cannot fail.
    let _ = Hkdf::<Sha256>::new(Some(salt), key).expand(INFO, &mut k);
    Aes256Gcm::new(&k.into())
}

fn nonce(counter: u32, last: bool) -> [u8; 12] {
    let mut n = [0u8; 12];
    n[7..11].copy_from_slice(&counter.to_be_bytes());
    n[11] = last as u8;
    n
}

/// Seals what is written to it, chunk by chunk.
struct Sealer<W: Write> {
    out: W,
    aead: Aes256Gcm,
    header: [u8; HEADER],
    buf: Vec<u8>,
    counter: u32,
}

impl<W: Write> Sealer<W> {
    fn new(mut out: W, key: &[u8; 32]) -> Result<Sealer<W>> {
        let salt = random::<32>()?;
        let mut header = [0u8; HEADER];
        header[..8].copy_from_slice(MAGIC);
        header[8] = VERSION;
        header[9..13].copy_from_slice(&(CHUNK as u32).to_be_bytes());
        header[13..].copy_from_slice(&salt);
        out.write_all(&header)?;
        Ok(Sealer {
            out,
            aead: file_key(key, &salt),
            header,
            buf: Vec::with_capacity(CHUNK),
            counter: 0,
        })
    }

    fn seal(&mut self, last: bool) -> io::Result<()> {
        let n = nonce(self.counter, last);
        let ct = self
            .aead
            .encrypt(
                Nonce::from_slice(&n),
                Payload {
                    msg: &self.buf,
                    aad: &self.header,
                },
            )
            .map_err(|_| io::Error::other("encryption failed"))?;
        self.out.write_all(&ct)?;
        self.buf.clear();
        self.counter = self
            .counter
            .checked_add(1)
            .ok_or_else(|| io::Error::other("the backup is larger than the format allows"))?;
        Ok(())
    }

    /// Seal the final chunk and hand back the writer.
    fn finish(mut self) -> io::Result<W> {
        self.seal(true)?;
        self.out.flush()?;
        Ok(self.out)
    }
}

impl<W: Write> Write for Sealer<W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.buf.len() == CHUNK && !data.is_empty() {
            // More follows, so the full chunk is not the last.
            self.seal(false)?;
        }
        let n = data.len().min(CHUNK - self.buf.len());
        self.buf.extend_from_slice(&data[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Opens a sealed stream chunk by chunk; any fault is an `InvalidData` error.
struct Opener<R: Read> {
    input: R,
    aead: Aes256Gcm,
    header: [u8; HEADER],
    /// Ciphertext read ahead: one byte past a chunk tells whether it is the last.
    pending: Vec<u8>,
    plain: Vec<u8>,
    pos: usize,
    counter: u32,
    done: bool,
}

fn bad(m: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, m.to_string())
}

const WRONG: &str = "the backup does not decrypt: a different key, or the file was altered or cut short";

impl<R: Read> Opener<R> {
    fn new(mut input: R, key: &[u8; 32]) -> Result<Opener<R>> {
        let mut header = [0u8; HEADER];
        input.read_exact(&mut header).map_err(|_| anyhow!("not an akhuzan-market backup (too short)"))?;
        if &header[..8] != MAGIC {
            bail!("not an akhuzan-market backup");
        }
        if header[8] != VERSION {
            bail!("backup format {} is not one this program reads (it reads {VERSION})", header[8]);
        }
        if u32::from_be_bytes([header[9], header[10], header[11], header[12]]) as usize != CHUNK {
            bail!("the backup names a chunk size this program does not use");
        }
        let mut salt = [0u8; 32];
        salt.copy_from_slice(&header[13..]);
        Ok(Opener {
            input,
            aead: file_key(key, &salt),
            header,
            pending: Vec::with_capacity(CHUNK + TAG + 1),
            plain: Vec::new(),
            pos: 0,
            counter: 0,
            done: false,
        })
    }

    /// Whether the final chunk was opened and nothing followed it.
    fn finished(&self) -> bool {
        self.done && self.pos == self.plain.len()
    }

    fn next_chunk(&mut self) -> io::Result<()> {
        let want = CHUNK + TAG + 1;
        while self.pending.len() < want {
            let mut tmp = vec![0u8; want - self.pending.len()];
            let n = self.input.read(&mut tmp)?;
            if n == 0 {
                break;
            }
            self.pending.extend_from_slice(&tmp[..n]);
        }
        let last = self.pending.len() < want;
        let take = if last { self.pending.len() } else { CHUNK + TAG };
        if take < TAG {
            return Err(bad(WRONG));
        }
        let n = nonce(self.counter, last);
        let ct: Vec<u8> = self.pending.drain(..take).collect();
        self.plain = self
            .aead
            .decrypt(Nonce::from_slice(&n), Payload { msg: &ct, aad: &self.header })
            .map_err(|_| bad(WRONG))?;
        self.pos = 0;
        self.done = last;
        self.counter = self.counter.checked_add(1).ok_or_else(|| bad(WRONG))?;
        Ok(())
    }
}

impl<R: Read> Read for Opener<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        while self.pos == self.plain.len() {
            if self.done {
                return Ok(0);
            }
            self.next_chunk()?;
        }
        let n = out.len().min(self.plain.len() - self.pos);
        out[..n].copy_from_slice(&self.plain[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

/// Counts and hashes what passes through.
struct Hashing<W: Write> {
    out: W,
    h: Sha256,
    n: u64,
}

impl<W: Write> Write for Hashing<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = self.out.write(b)?;
        self.h.update(&b[..n]);
        self.n += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

/// Create a file only this user can read, failing if it exists.
fn create_private(path: &Path) -> Result<File> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(path).with_context(|| format!("creating {}", path.display()))
}

/// A directory removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(parent: &Path) -> Result<TempDir> {
        let p = parent.join(format!(".tmp-{}", hex_encode(&random::<8>()?)));
        private_dir(&p)?;
        Ok(TempDir(p))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_dir_all(&self.0) {
            tracing::warn!("removing {}: {e}", self.0.display());
        }
    }
}

/// `akhuzan-market-20261217-083000.bak` for a Unix time.
pub fn file_name(unix: i64) -> String {
    let t = iso(unix);
    let digits: String = t.chars().filter(|c| c.is_ascii_digit()).collect();
    format!("{PREFIX}{}-{}{EXT}", &digits[..8], &digits[8..14])
}

/// The time in a backup's name.
pub fn time_of(name: &str) -> Option<i64> {
    let s = name.strip_prefix(PREFIX)?.strip_suffix(EXT)?;
    let (d, t) = s.split_once('-')?;
    if d.len() != 8 || t.len() != 6 || !d.bytes().chain(t.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    db::parse_iso(&format!("{}-{}-{}T{}:{}:{}Z", &d[..4], &d[4..6], &d[6..], &t[..2], &t[2..4], &t[4..]))
}

/// The backups in a directory, oldest first.
pub fn existing(dir: &Path) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let rd = match std::fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(e).with_context(|| format!("listing {}", dir.display())),
    };
    for e in rd {
        let name = e?.file_name().to_string_lossy().into_owned();
        if time_of(&name).is_some() {
            out.push(name);
        }
    }
    out.sort();
    Ok(out)
}

/// Add the regular files under `dir` to the archive as `<prefix>/<relative path>`. Links and
/// temporary files are left out.
fn add_tree<W: Write>(tar: &mut tar::Builder<W>, dir: &Path, prefix: &str) -> Result<usize> {
    let mut n = 0;
    let mut stack = vec![(dir.to_path_buf(), prefix.to_string())];
    while let Some((d, p)) = stack.pop() {
        let rd = match std::fs::read_dir(&d) {
            Ok(rd) => rd,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e).with_context(|| format!("listing {}", d.display())),
        };
        let mut entries: Vec<_> = rd.collect::<io::Result<Vec<_>>>()?;
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || name.contains(".tmp-") {
                continue;
            }
            let meta = std::fs::symlink_metadata(e.path())?;
            let inside = format!("{p}/{name}");
            if meta.is_dir() {
                stack.push((e.path(), inside));
            } else if meta.is_file() {
                let mut f = File::open(e.path()).with_context(|| format!("reading {}", e.path().display()))?;
                let mut h = tar::Header::new_gnu();
                h.set_size(meta.len());
                h.set_mode(0o600);
                h.set_mtime(
                    meta.modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0),
                );
                h.set_entry_type(tar::EntryType::Regular);
                tar.append_data(&mut h, &inside, &mut f).with_context(|| format!("packing {inside}"))?;
                n += 1;
            }
        }
    }
    Ok(n)
}

/// Write a file through a temporary name and a rename, readable by this user only.
fn put_private(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension(format!("tmp-{}", hex_encode(&random::<6>()?)));
    let mut f = create_private(&tmp)?;
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .with_context(|| format!("writing {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("renaming into {}", path.display()))
}

/// Make a backup now, then remove the oldest beyond `keep`. Blocking.
pub fn make(cfg: &Config) -> Result<Made> {
    let key = cfg.backup.key.ok_or_else(|| anyhow!(NO_KEY))?;
    let dir = cfg.backup_dir();
    private_dir(&dir)?;
    let mut name = file_name(db::now());
    while dir.join(&name).exists() {
        std::thread::sleep(Duration::from_millis(250));
        name = file_name(db::now());
    }
    let scratch = TempDir::new(&dir)?;
    let snap = scratch.0.join(DB_NAME);
    {
        let c = rusqlite::Connection::open(cfg.db_path()).with_context(|| format!("opening {}", cfg.db_path().display()))?;
        c.busy_timeout(Duration::from_secs(60))?;
        let target = snap.to_str().ok_or_else(|| anyhow!("the backup directory's path is not UTF-8"))?;
        c.execute("VACUUM INTO ?", [target]).context("taking the database snapshot")?;
    }
    let tmp = scratch.0.join(format!("{name}.part"));
    let file = create_private(&tmp)?;
    let hashing = Hashing {
        out: file,
        h: Sha256::new(),
        n: 0,
    };
    let sealer = Sealer::new(hashing, &key)?;
    let zst = zstd::stream::write::Encoder::new(sealer, LEVEL).context("starting zstd")?;
    let mut tar = tar::Builder::new(zst);
    let mut h = tar::Header::new_gnu();
    h.set_size(std::fs::metadata(&snap)?.len());
    h.set_mode(0o600);
    h.set_mtime(db::now().max(0) as u64);
    h.set_entry_type(tar::EntryType::Regular);
    tar.append_data(&mut h, DB_NAME, &mut File::open(&snap)?).context("packing the database")?;
    add_tree(&mut tar, &cfg.img_dir(), "img")?;
    add_tree(&mut tar, &cfg.public_dir(), "public")?;
    let zst = tar.into_inner().context("finishing the archive")?;
    let sealer = zst.finish().context("finishing zstd")?;
    let hashing = sealer.finish().context("sealing the last chunk")?;
    hashing.out.sync_all()?;
    let sha256 = hex_encode(&hashing.h.finalize());
    let bytes = hashing.n;
    let final_path = dir.join(&name);
    let sidecar = dir.join(format!("{name}.sha256"));
    std::fs::rename(&tmp, &final_path).with_context(|| format!("renaming into {}", final_path.display()))?;
    put_private(&sidecar, format!("{sha256}  {name}\n").as_bytes())?;
    #[cfg(unix)]
    if let Ok(d) = File::open(&dir) {
        let _ = d.sync_all();
    }
    prune(&dir, cfg.backup.keep)?;
    Ok(Made { file: name, sha256, bytes })
}

/// Remove the oldest backups (and their checksums) beyond `keep`.
fn prune(dir: &Path, keep: usize) -> Result<()> {
    let all = existing(dir)?;
    let extra = all.len().saturating_sub(keep);
    for name in &all[..extra] {
        std::fs::remove_file(dir.join(name)).with_context(|| format!("removing {name}"))?;
        match std::fs::remove_file(dir.join(format!("{name}.sha256"))) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e).with_context(|| format!("removing {name}.sha256")),
            _ => {}
        }
        tracing::info!(file = %name, "old backup removed");
    }
    Ok(())
}

/// Run a backup now from the server (one at a time) and remember how it went.
pub async fn run_now(app: &Arc<App>) -> Result<Made> {
    let _one = app.backups.running.lock().await;
    let cfg = app.cfg.clone();
    let out = tokio::task::spawn_blocking(move || make(&cfg))
        .await
        .map_err(|e| anyhow!("backup task: {e}"))
        .and_then(|r| r);
    let record = match &out {
        Ok(m) => Ok(m.file.clone()),
        Err(e) => Err(format!("{e:#}")),
    };
    *app.backups.last.lock().unwrap_or_else(|e| e.into_inner()) = Some((db::now(), record));
    out
}

/// `{schedule, everyHours, keep, latest, lastRun}` for /admin/health.
pub async fn health(app: &Arc<App>) -> Value {
    let b = &app.cfg.backup;
    let dir = app.cfg.backup_dir();
    let latest = tokio::task::spawn_blocking(move || existing(&dir).ok().and_then(|v| v.last().cloned()))
        .await
        .ok()
        .flatten();
    let last = app.backups.last.lock().unwrap_or_else(|e| e.into_inner()).clone();
    json!({
        "key": b.key.is_some(),
        "everyHours": if b.key.is_some() { b.every_hours } else { 0 },
        "keep": b.keep,
        "latest": latest.as_ref().map(|n| json!({"file": n, "at": time_of(n).map(iso)})),
        "lastRun": last.map(|(at, r)| match r {
            Ok(f) => json!({"at": iso(at), "ok": true, "file": f}),
            Err(e) => json!({"at": iso(at), "ok": false, "error": e}),
        }),
    })
}

/// The schedule: one interval after the newest backup (or ten minutes after start when
/// there is none, or it is overdue), then every interval. Off without a key or with
/// `every_hours = 0`.
pub async fn schedule(app: Arc<App>) {
    let b = &app.cfg.backup;
    if b.key.is_none() {
        tracing::warn!("{NO_KEY}");
        return;
    }
    if b.every_hours == 0 {
        tracing::info!("scheduled backups are off (backup.every_hours = 0)");
        return;
    }
    let every = b.every_hours as i64 * 3600;
    let dir = app.cfg.backup_dir();
    let newest = tokio::task::spawn_blocking(move || existing(&dir).ok().and_then(|v| v.last().and_then(|n| time_of(n))))
        .await
        .ok()
        .flatten();
    let mut next = first_due(newest, db::now(), every);
    tracing::info!(every_hours = b.every_hours, first = %iso(next), "backups scheduled");
    loop {
        let wait = (next - db::now()).max(0) as u64;
        tokio::time::sleep(Duration::from_secs(wait)).await;
        match run_now(&app).await {
            Ok(m) => {
                tracing::info!(file = %m.file, bytes = m.bytes, "backup written");
                next = db::now() + every;
            }
            Err(e) => {
                tracing::error!("scheduled backup failed: {e:#}");
                next = db::now() + every.min(RETRY.as_secs() as i64);
            }
        }
    }
}

/// When the first scheduled backup runs: one interval after the newest, but not sooner than
/// `FIRST_DELAY` after start (an overdue one runs then); with none, `FIRST_DELAY` after start.
fn first_due(newest: Option<i64>, now: i64, every: i64) -> i64 {
    match newest {
        Some(t) => t.saturating_add(every).max(now + FIRST_DELAY),
        None => now + FIRST_DELAY,
    }
}

/// What a backup holds, as `verify` found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contents {
    pub images: usize,
    pub public: usize,
    pub bytes: u64,
}

/// Where an archive entry may go: the database, or a file under img/ or public/.
fn entry_path(p: &Path) -> Option<PathBuf> {
    let parts: Vec<&str> = p
        .components()
        .map(|c| match c {
            Component::Normal(s) => s.to_str(),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    match parts.as_slice() {
        [db] if *db == DB_NAME => Some(PathBuf::from(DB_NAME)),
        [top, rest @ ..] if (*top == "img" || *top == "public") && !rest.is_empty() => {
            if rest.iter().any(|s| s.is_empty() || s.starts_with('.')) {
                return None;
            }
            Some(parts.iter().collect())
        }
        _ => None,
    }
}

/// Read a backup through, calling `each` on every file entry. Checks the stream to its last
/// authenticated byte.
fn read_through(file: &Path, key: &[u8; 32], mut each: impl FnMut(&Path, &mut dyn Read) -> Result<()>) -> Result<u64> {
    let f = File::open(file).with_context(|| format!("opening {}", file.display()))?;
    let bytes = f.metadata()?.len();
    let opener = Opener::new(BufReader::new(f), key)?;
    let zst = zstd::stream::read::Decoder::new(opener).context("starting zstd")?;
    let mut ar = tar::Archive::new(zst);
    for e in ar.entries().map_err(explain)? {
        let mut e = e.map_err(explain)?;
        let path = e.path().map_err(explain)?.into_owned();
        let kind = e.header().entry_type();
        if kind.is_dir() {
            continue;
        }
        let rel = entry_path(&path)
            .filter(|_| kind.is_file())
            .ok_or_else(|| anyhow!("unexpected entry {} in the backup", path.display()))?;
        each(&rel, &mut e)?;
    }
    // Past the archive's end: the rest of the stream must decompress to nothing and open
    // to its final chunk.
    let mut zst = ar.into_inner();
    let tail = io::copy(&mut zst, &mut io::sink()).map_err(explain)?;
    let mut rest = zst.finish();
    let extra = io::copy(&mut rest, &mut io::sink()).map_err(explain)?;
    if extra != 0 || !rest.get_ref().finished() || tail > 2 * 512 * 10 {
        bail!("{WRONG}");
    }
    Ok(bytes)
}

fn explain(e: io::Error) -> anyhow::Error {
    if e.kind() == io::ErrorKind::InvalidData {
        anyhow!("{e}")
    } else {
        anyhow!("reading the backup: {e}")
    }
}

/// `PRAGMA integrity_check` of a database file.
fn check_db(path: &Path) -> Result<()> {
    let c = rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .with_context(|| format!("opening the database snapshot {}", path.display()))?;
    let r: String = c
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .context("checking the database snapshot")?;
    if r != "ok" {
        bail!("the database snapshot fails its integrity check: {r}");
    }
    Ok(())
}

/// Decrypt the whole backup and check the database snapshot in it.
pub fn verify(cfg: &Config, file: &Path) -> Result<Contents> {
    let key = cfg.backup.key.ok_or_else(|| anyhow!(NO_KEY))?;
    let scratch = TempDir::new(&std::env::temp_dir())?;
    let db_copy = scratch.0.join(DB_NAME);
    let (mut images, mut public, mut has_db) = (0, 0, false);
    let bytes = read_through(file, &key, |rel, r| {
        if rel == Path::new(DB_NAME) {
            let mut out = create_private(&db_copy)?;
            io::copy(r, &mut out).map_err(explain)?;
            has_db = true;
        } else {
            io::copy(r, &mut io::sink()).map_err(explain)?;
            if rel.starts_with("img") {
                images += 1;
            } else {
                public += 1;
            }
        }
        Ok(())
    })?;
    if !has_db {
        bail!("the backup holds no database");
    }
    check_db(&db_copy)?;
    // A checksum file beside it must agree too.
    let side = PathBuf::from(format!("{}.sha256", file.display()));
    if let Ok(text) = std::fs::read_to_string(&side) {
        let want = text.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
        let mut h = Sha256::new();
        io::copy(&mut File::open(file)?, &mut h)?;
        if hex_encode(&h.finalize()) != want {
            bail!("the file's SHA-256 differs from {}", side.display());
        }
    }
    Ok(Contents { images, public, bytes })
}

/// Unpack a backup into `into`, a directory that does not exist or is empty. The result is a
/// data directory the server starts on with the same secret.
pub fn restore(cfg: &Config, file: &Path, into: &Path) -> Result<Contents> {
    let key = cfg.backup.key.ok_or_else(|| anyhow!(NO_KEY))?;
    if into.exists() {
        let mut rd = std::fs::read_dir(into).with_context(|| format!("{} is not a directory", into.display()))?;
        if rd.next().is_some() {
            bail!("{} is not empty: restore only into a new or empty directory", into.display());
        }
    }
    // Everything is checked before anything is written.
    let contents = verify(cfg, file)?;
    private_dir(into)?;
    let unpack = || -> Result<()> {
        read_through(file, &key, |rel, r| {
            let target = into.join(rel);
            if let Some(parent) = target.parent() {
                private_dir(parent)?;
            }
            let mut out = create_private(&target)?;
            io::copy(r, &mut out).map_err(explain)?;
            Ok(())
        })?;
        for d in ["img", "public"] {
            private_dir(&into.join(d))?;
        }
        check_db(&into.join(DB_NAME))
    };
    if let Err(e) = unpack() {
        let _ = std::fs::remove_dir_all(into);
        return Err(e.context(format!("restoring into {} (removed again)", into.display())));
    }
    Ok(contents)
}

/// `akhuzan-market backup …`.
pub fn run(cfg: &Config, args: &[String]) -> Result<()> {
    match args.first().map(String::as_str) {
        Some("now") if args.len() == 1 => {
            let m = make(cfg)?;
            println!("{}  {} bytes  sha256 {}", cfg.backup_dir().join(&m.file).display(), m.bytes, m.sha256);
            Ok(())
        }
        Some("list") if args.len() == 1 => {
            let dir = cfg.backup_dir();
            let all = existing(&dir)?;
            if all.is_empty() {
                println!("no backups in {}", dir.display());
            }
            for n in all {
                let size = std::fs::metadata(dir.join(&n)).map(|m| m.len()).unwrap_or(0);
                let sha = std::fs::read_to_string(dir.join(format!("{n}.sha256")))
                    .ok()
                    .and_then(|t| t.split_whitespace().next().map(str::to_string))
                    .unwrap_or_else(|| "(no .sha256)".into());
                println!("{n}  {size} bytes  {}  sha256 {sha}", time_of(&n).map(iso).unwrap_or_default());
            }
            if cfg.backup.key.is_none() {
                println!("{NO_KEY}");
            }
            Ok(())
        }
        Some("verify") if args.len() == 2 => {
            let c = verify(cfg, Path::new(&args[1]))?;
            println!(
                "ok: {} bytes decrypt and authenticate; the database snapshot passes its integrity check; {} pictures, {} data files",
                c.bytes, c.images, c.public
            );
            Ok(())
        }
        Some("restore") if args.len() == 4 && args[2] == "--into" => {
            let into = Path::new(&args[3]);
            let c = restore(cfg, Path::new(&args[1]), into)?;
            println!(
                "restored into {}: the database, {} pictures, {} data files. Point data_dir at it and start the server with the same secret.",
                into.display(),
                c.images,
                c.public
            );
            Ok(())
        }
        Some("-h" | "--help" | "help") => {
            println!("{USAGE}");
            Ok(())
        }
        _ => bail!("{USAGE}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seal(data: &[u8], key: &[u8; 32]) -> Vec<u8> {
        let mut s = Sealer::new(Vec::new(), key).unwrap();
        s.write_all(data).unwrap();
        s.finish().unwrap()
    }

    fn open(sealed: &[u8], key: &[u8; 32]) -> io::Result<Vec<u8>> {
        let mut o = Opener::new(sealed, key).map_err(|e| io::Error::other(e.to_string()))?;
        let mut out = Vec::new();
        o.read_to_end(&mut out)?;
        assert!(o.finished());
        Ok(out)
    }

    #[test]
    fn chunks_round_trip_and_fail_when_touched() {
        let key = [5u8; 32];
        for len in [0, 1, CHUNK - 1, CHUNK, CHUNK + 1, 2 * CHUNK, 2 * CHUNK + 7] {
            let data: Vec<u8> = (0..len).map(|i| (i * 31 % 251) as u8).collect();
            let s = seal(&data, &key);
            let chunks = data.len().div_ceil(CHUNK).max(1);
            assert_eq!(s.len(), HEADER + data.len() + chunks * TAG, "{len}");
            assert_eq!(open(&s, &key).unwrap(), data, "{len}");
        }
        let data = vec![7u8; 2 * CHUNK + 100];
        let s = seal(&data, &key);
        assert!(open(&s, &[6u8; 32]).is_err(), "another key");
        let mut flipped = s.clone();
        flipped[HEADER + CHUNK + 40] ^= 1;
        assert!(open(&flipped, &key).is_err(), "a changed byte");
        let mut header = s.clone();
        header[20] ^= 1;
        assert!(open(&header, &key).is_err(), "a changed salt");
        assert!(open(&s[..HEADER + 2 * (CHUNK + TAG)], &key).is_err(), "cut at a chunk boundary");
        let mut longer = s.clone();
        longer.extend_from_slice(&[0u8; 40]);
        assert!(open(&longer, &key).is_err(), "bytes appended");
        let mut swapped = s[..HEADER].to_vec();
        swapped.extend_from_slice(&s[HEADER + CHUNK + TAG..HEADER + 2 * (CHUNK + TAG)]);
        swapped.extend_from_slice(&s[HEADER..HEADER + CHUNK + TAG]);
        swapped.extend_from_slice(&s[HEADER + 2 * (CHUNK + TAG)..]);
        assert!(open(&swapped, &key).is_err(), "chunks reordered");
        assert_ne!(seal(&data, &key)[..HEADER], s[..HEADER], "every file has its own salt");
    }

    #[test]
    fn schedule_start() {
        let week = 168 * 3600;
        let now = 1_800_000_000;
        assert_eq!(first_due(None, now, week), now + FIRST_DELAY);
        assert_eq!(first_due(Some(now - 3600), now, week), now - 3600 + week);
        assert_eq!(first_due(Some(now - 2 * week), now, week), now + FIRST_DELAY, "overdue: soon, not at once");
    }

    #[test]
    fn names_and_paths() {
        assert_eq!(file_name(1_797_465_600 + 8 * 3600 + 61), "akhuzan-market-20261217-080101.bak");
        assert_eq!(time_of("akhuzan-market-20261217-080101.bak"), Some(1_797_465_600 + 8 * 3600 + 61));
        assert_eq!(time_of("akhuzan-market-20261217-080101.bak.sha256"), None);
        assert_eq!(time_of("other-20261217-080101.bak"), None);
        assert_eq!(entry_path(Path::new("akhuzan-market.db")), Some(PathBuf::from("akhuzan-market.db")));
        assert_eq!(entry_path(Path::new("img/ab.jpg")), Some(PathBuf::from("img/ab.jpg")));
        assert_eq!(entry_path(Path::new("public/items/x.json")), Some(PathBuf::from("public/items/x.json")));
        for bad in ["../x", "/etc/passwd", "img/../../x", "other/x", "img", "img/.hidden", "./img/x"] {
            assert_eq!(entry_path(Path::new(bad)), None, "{bad}");
        }
    }
}
