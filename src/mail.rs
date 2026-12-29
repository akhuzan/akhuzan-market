//! E-mail reminders (spec §5.6): an address an account chose to add, proved by a code sent to
//! it, and the letters. The third channel beside Web Push and Telegram, and by the same rule:
//! a letter says that something happened and where to look, never what a message says, a price
//! or an address on chain.
//!
//! Letters go out over SMTP with TLS from the first byte, through whatever service the
//! configuration names. The address is sealed in the database, opens nothing here, and goes
//! when the account takes it off, is deleted, or follows the link at the foot of any letter.

use anyhow::{anyhow, bail, Result};
use axum::extract::{RawQuery, State};
use axum::routing::post;
use axum::{Json, Router};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio_rustls::rustls;

use crate::app::App;
use crate::auth::Keeper;
use crate::crypto::{derive, hex_encode, random, sha256};
use crate::db;
use crate::error::{ApiError, ApiResult, JsonBody};

/// Seconds a code is good for, and how many wrong ones are taken.
const CODE_LIFE: i64 = 600;
const CODE_TRIES: i64 = 5;
/// Codes an account may ask for in a day, and codes that may go to one address in a day.
const DAILY_CODES: i64 = 5;
/// Letters to one account in a day, codes apart.
const DAILY_LETTERS: i64 = 30;
/// One letter about a conversation in this many seconds, however much is said in it.
const MESSAGE_GAP: i64 = 3600;
const DAY: i64 = 86_400;
/// A whole exchange with the mail service, one letter; each further letter adds `EACH`.
const PATIENCE: Duration = Duration::from_secs(20);
const EACH: Duration = Duration::from_secs(5);

/// The service that takes the letters (`[mail]`).
#[derive(Clone)]
pub struct Mail {
    pub host: String,
    pub port: u16,
    /// False only for a server on this machine, in tests.
    pub tls: bool,
    pub user: String,
    pub password: String,
    /// The address letters come from.
    pub from: String,
    /// Letters the service takes in a day. A fifth is kept for codes.
    pub per_day: i64,
}

impl std::fmt::Debug for Mail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mail")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("user", &self.user)
            .field("password", &"set")
            .field("from", &self.from)
            .field("per_day", &self.per_day)
            .finish()
    }
}

/// An address this server writes to: plain ASCII, one `@`, a host name with a dot. Nothing
/// that could end a line or a bracket in the exchange with the mail service.
pub fn address_ok(s: &str) -> bool {
    let Some((local, host)) = s.split_once('@') else { return false };
    let atom = |b: u8| b.is_ascii_alphanumeric() || b"!#$%&'*+-/=?^_`{|}~.".contains(&b);
    let label = |l: &str| (1..=63).contains(&l.len()) && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') && !l.starts_with('-') && !l.ends_with('-');
    s.len() <= 254
        && (1..=64).contains(&local.len())
        && local.bytes().all(atom)
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..")
        && host.contains('.')
        && host.split('.').all(label)
        && host
            .rsplit('.')
            .next()
            .is_some_and(|t| t.len() >= 2 && t.bytes().any(|b| b.is_ascii_alphabetic()))
}

/// What the account sees of its own address: enough to know which one it is.
fn masked(s: &str) -> String {
    let (local, host) = s.split_once('@').unwrap_or((s, ""));
    let shown: String = local.chars().take(if local.len() > 3 { 2 } else { 1 }).collect();
    format!("{shown}•••@{host}")
}

// ---------------------------------------------------------------- what is kept

fn seal(app: &App, account: &str, address: &str) -> Result<crate::crypto::Sealed> {
    app.records.seal(&format!("email:{account}"), address.as_bytes())
}

fn unseal(app: &App, account: &str, nonce: &[u8], body: &[u8]) -> Result<String> {
    Ok(String::from_utf8(app.records.open(&format!("email:{account}"), nonce, body)?)?)
}

/// A name for an address in the day's log that does not tell the address.
fn tag(app: &App, address: &str) -> String {
    hex_encode(&derive(&app.cfg.secret, &format!("akhuzan.market mail tag {}", address.to_ascii_lowercase()))[..16])
}

fn code_hash(app: &App, account: &str, code: &str) -> [u8; 32] {
    derive(&app.cfg.secret, &format!("akhuzan.market mail code {account} {code}"))
}

/// The key in a letter's last line, which takes the address off without signing in. The
/// database holds its hash.
fn off_key(app: &App, account: &str, since: i64) -> String {
    hex_encode(&derive(&app.cfg.secret, &format!("akhuzan.market mail off {account} {since}"))[..20])
}

/// The account's address as it may be shown to it; None without one.
pub fn shown(app: &App, c: &Connection, account: &str) -> ApiResult<Option<String>> {
    Ok(load(app, c, account)?.map(|l| masked(&l.address)))
}

/// An account's address, ready to write to.
#[derive(Clone, Debug)]
pub struct Letterbox {
    pub address: String,
    pub lang: &'static str,
    off: String,
}

fn load(app: &App, c: &Connection, account: &str) -> Result<Option<Letterbox>> {
    let row: Option<(Vec<u8>, Vec<u8>, String, i64)> = c
        .query_row("SELECT nonce, body, lang, created_at FROM emails WHERE account = ?", [account], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .optional()?;
    let Some((nonce, body, lang, since)) = row else { return Ok(None) };
    Ok(Some(Letterbox {
        address: unseal(app, account, &nonce, &body)?,
        lang: crate::consts::lang_of(&lang).unwrap_or("en"),
        off: off_key(app, account, since),
    }))
}

fn sent(c: &Connection, now: i64) -> rusqlite::Result<i64> {
    c.query_row("SELECT COUNT(*) FROM mail_log WHERE at > ?", [now - DAY], |r| r.get(0))
}

/// Where a reminder of `account` goes by letter, when it has an address and the day still has
/// room; counted here, in the transaction that marks the reminder sent.
pub fn due(app: &App, c: &Connection, account: &str, kind: &str, link: &str, now: i64) -> Result<Option<Letterbox>> {
    let Some(m) = app.cfg.mail.as_ref() else { return Ok(None) };
    let Some(to) = load(app, c, account)? else { return Ok(None) };
    let what = format!("{kind} {link}");
    if kind == "message" {
        let lately: bool = c.query_row(
            "SELECT EXISTS (SELECT 1 FROM mail_log WHERE account = ? AND what = ? AND at > ?)",
            params![account, what, now - MESSAGE_GAP],
            |r| r.get(0),
        )?;
        if lately {
            return Ok(None);
        }
    }
    let own: i64 = c.query_row(
        "SELECT COUNT(*) FROM mail_log WHERE account = ? AND what != 'code' AND at > ?",
        params![account, now - DAY],
        |r| r.get(0),
    )?;
    if own >= DAILY_LETTERS {
        return Ok(None);
    }
    if sent(c, now)? >= m.per_day - m.per_day / 5 {
        tracing::warn!("mail: the day's letters are used up; a reminder did not go by mail");
        return Ok(None);
    }
    note(c, account, &what, "", now)?;
    Ok(Some(to))
}

/// Whether the day has room for a letter somebody wrote. A fifth is kept for codes.
pub(crate) fn room(app: &App, c: &Connection, now: i64) -> rusqlite::Result<bool> {
    let Some(m) = app.cfg.mail.as_ref() else { return Ok(false) };
    Ok(sent(c, now)? < m.per_day - m.per_day / 5)
}

pub(crate) fn note(c: &Connection, account: &str, what: &str, tag: &str, now: i64) -> rusqlite::Result<()> {
    c.execute(
        "INSERT INTO mail_log (at, account, what, tag) VALUES (?,?,?,?)",
        params![now, account, what, tag],
    )?;
    Ok(())
}

/// Drop what no count reads any more.
pub fn sweep(c: &Connection, now: i64) -> rusqlite::Result<()> {
    c.execute("DELETE FROM mail_log WHERE at <= ?", [now - DAY])?;
    c.execute("DELETE FROM email_codes WHERE expires_at <= ?", [now])?;
    Ok(())
}

// ---------------------------------------------------------------- the account's settings

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/me/email", post(ask).delete(remove))
        .route("/me/email/confirm", post(confirm))
        .route("/mail/off", post(off))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AskReq {
    email: String,
    #[serde(default)]
    lang: String,
}

/// Send a code to the address. The answer comes once the mail service has taken the letter,
/// so an address it refuses is said here and not waited for.
async fn ask(State(app): State<Arc<App>>, Keeper(auth): Keeper, JsonBody(req): JsonBody<AskReq>) -> ApiResult<Json<Value>> {
    let Some(m) = app.cfg.mail.clone() else {
        return Err(ApiError::not_found("this site sends no mail"));
    };
    let lang = crate::consts::lang_of(&req.lang).ok_or_else(|| ApiError::form(crate::notify::LANG_FORM))?;
    let address = req.email.trim().to_string();
    if !address_ok(&address) {
        return Err(ApiError::form("email is an address like name@example.org, in ASCII"));
    }
    let code = format!("{:06}", u32::from_be_bytes(random::<4>()?) % 1_000_000);
    let (account, now) = (auth.address.clone(), db::now());
    let sealed = seal(&app, &account, &address)?;
    let (hash, tag) = (code_hash(&app, &account, &code), tag(&app, &address));
    app.store
        .write(move |c| {
            let tx = c.transaction()?;
            sweep(&tx, now)?;
            let asked: i64 = tx.query_row(
                "SELECT COUNT(*) FROM mail_log WHERE what = 'code' AND (account = ? OR tag = ?) AND at > ?",
                params![account, tag, now - DAY],
                |r| r.get(0),
            )?;
            if asked >= DAILY_CODES {
                return Err(ApiError::rate(format!("at most {DAILY_CODES} codes a day")));
            }
            if sent(&tx, now)? >= m.per_day {
                return Err(ApiError::rate("the market sends no more mail today; try again tomorrow"));
            }
            tx.execute(
                "INSERT OR REPLACE INTO email_codes (account, nonce, body, code, lang, tries, expires_at) VALUES (?,?,?,?,?,0,?)",
                params![account, sealed.nonce, sealed.body, hash, lang, now + CODE_LIFE],
            )?;
            note(&tx, &account, "code", &tag, now)?;
            tx.commit()?;
            Ok::<_, ApiError>(())
        })
        .await?;
    let m = app.cfg.mail.as_ref().expect("read above");
    let letter = code_letter(&code, lang, &address);
    match deliver(m, std::slice::from_ref(&letter)).await.pop() {
        Some(Ok(())) => Ok(Json(json!({"sent": true, "expiresAt": db::iso(now + CODE_LIFE)}))),
        Some(Err(MailError::Refused(_))) => Err(ApiError::form("the mail service does not take this address")),
        other => {
            if let Some(Err(e)) = other {
                tracing::warn!("mail: {e}");
            }
            Err(ApiError::unavailable("the code could not be sent; try again later"))
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfirmReq {
    code: String,
}

async fn confirm(State(app): State<Arc<App>>, Keeper(auth): Keeper, JsonBody(req): JsonBody<ConfirmReq>) -> ApiResult<Json<Value>> {
    let (account, now, a) = (auth.address.clone(), db::now(), app.clone());
    let hash = code_hash(&app, &account, req.code.trim());
    let shown = app
        .store
        .write(move |c| {
            let tx = c.transaction()?;
            type Row = (Vec<u8>, Vec<u8>, Vec<u8>, String, i64);
            let row: Option<Row> = tx
                .query_row(
                    "SELECT nonce, body, code, lang, tries FROM email_codes WHERE account = ? AND expires_at > ?",
                    params![account, now],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
                )
                .optional()?;
            let Some((nonce, body, code, lang, tries)) = row.filter(|r| r.4 < CODE_TRIES) else {
                return Err(ApiError::not_found("no code is waiting; ask for a new one"));
            };
            if !crate::crypto::ct_eq(&code, &hash) {
                tx.execute("UPDATE email_codes SET tries = ? WHERE account = ?", params![tries + 1, account])?;
                tx.commit()?;
                return Err(ApiError::form("that is not the code"));
            }
            let address = unseal(&a, &account, &nonce, &body)?;
            tx.execute("DELETE FROM email_codes WHERE account = ?", [&account])?;
            tx.execute(
                "INSERT OR REPLACE INTO emails (account, nonce, body, lang, off, created_at) VALUES (?,?,?,?,?,?)",
                params![account, nonce, body, lang, sha256(off_key(&a, &account, now).as_bytes()), now],
            )?;
            tx.commit()?;
            Ok(masked(&address))
        })
        .await?;
    Ok(Json(json!({"address": shown})))
}

async fn remove(State(app): State<Arc<App>>, Keeper(auth): Keeper) -> ApiResult<Json<Value>> {
    let account = auth.address.clone();
    app.store.write(move |c| Ok::<_, ApiError>(forget(c, &account)?)).await?;
    Ok(Json(json!({"address": null})))
}

/// From the last line of a letter, or a mail program's own unsubscribe button (RFC 8058). Only
/// a POST acts: programs that look at links ahead of the reader use GET.
async fn off(State(app): State<Arc<App>>, RawQuery(q): RawQuery) -> ApiResult<Json<Value>> {
    let key = q.as_deref().and_then(|q| q.split('&').find_map(|p| p.strip_prefix("t="))).unwrap_or_default();
    let hash = sha256(key.as_bytes());
    let gone = app
        .store
        .write(move |c| Ok::<_, ApiError>(c.execute("DELETE FROM emails WHERE off = ?", [hash])?))
        .await?;
    if gone == 0 {
        return Err(ApiError::not_found("this link is no longer good"));
    }
    Ok(Json(json!({"off": true})))
}

/// Everything about an account's address goes with it. The day's log keeps its count: it holds
/// no address.
pub fn forget(c: &Connection, account: &str) -> rusqlite::Result<()> {
    c.execute("DELETE FROM emails WHERE account = ?", [account])?;
    c.execute("DELETE FROM email_codes WHERE account = ?", [account])?;
    Ok(())
}

// ---------------------------------------------------------------- the letters

/// One letter, ready to be written out.
#[derive(Clone, Debug)]
pub struct Letter {
    to: String,
    lang: &'static str,
    subject: String,
    /// The text, a line each.
    lines: Vec<String>,
    /// Set large, for a code.
    big: Option<String>,
    /// A page of the site, and what its button says.
    go: Option<(String, &'static str)>,
    /// The page that takes the address off, and the address a mail program posts to.
    off: Option<(String, String)>,
    /// Written by the help desk in answer to a letter; the parts above except `to`, `subject`
    /// and `lines` are then unused.
    answer: Option<Answer>,
}

/// What a reply of the help desk carries besides its words.
#[derive(Clone, Debug)]
struct Answer {
    /// The support address the letter comes from.
    from: String,
    /// The letter it answers, and those before it (`<…>`).
    to_id: String,
    refs: Vec<String>,
    /// When that letter came, and what it said.
    quoted: Option<(String, String)>,
}

impl Letter {
    /// The help desk's answer to a letter (`inbox`).
    pub fn answer(to: String, from: String, subject: String, text: String, quoted: Option<(String, String)>, to_id: String, refs: Vec<String>) -> Letter {
        Letter {
            to,
            lang: "en",
            subject,
            lines: vec![text],
            big: None,
            go: None,
            off: None,
            answer: Some(Answer { from, to_id, refs, quoted }),
        }
    }
}

/// How much of the letter answered is quoted under the answer.
const QUOTE_MAX: usize = 4000;

/// A help desk's answer as it goes over the wire: plain text, with what it answers quoted below.
fn compose_answer(l: &Letter, a: &Answer, id: &str, now: SystemTime) -> String {
    let mut text = l.lines.join("\n");
    if let Some((at, said)) = &a.quoted {
        let cut: String = said.chars().take(QUOTE_MAX).collect();
        let on = at.get(..16).unwrap_or(at).replace('T', " ");
        text.push_str(&format!("\n\nOn {on} UTC, {} wrote:\n", l.to));
        for q in cut.lines() {
            text.push_str(&format!("> {q}\n"));
        }
    }
    let host = a.from.rsplit('@').next().unwrap_or("localhost");
    let mut h = format!(
        "From: {} <{}>\r\nTo: <{}>\r\nSubject: {}\r\nDate: {}\r\nMessage-ID: <{id}@{host}>\r\nMIME-Version: 1.0\r\n",
        header_text("圣山市场 Akhuzan Market"),
        a.from,
        l.to,
        header_text(&l.subject),
        httpdate::fmt_http_date(now).replace("GMT", "+0000"),
    );
    if !a.to_id.is_empty() {
        h.push_str(&format!("In-Reply-To: {}\r\n", a.to_id));
    }
    if !a.refs.is_empty() {
        h.push_str(&format!("References: {}\r\n", a.refs.join("\r\n ")));
    }
    format!(
        "{h}Content-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n",
        wrapped(&text.replace('\n', "\r\n"))
    )
}

struct Words {
    code_subject: &'static str,
    code: &'static str,
    code_life: &'static str,
    code_not_you: &'static str,
    open: &'static str,
    why: &'static str,
    off: &'static str,
}

fn say(lang: &str) -> &'static Words {
    match lang {
        "zh" => &Words {
            code_subject: "圣山市场邮箱验证码",
            code: "你的邮箱验证码：",
            code_life: "10 分钟内有效。",
            code_not_you: "如非本人操作，请忽略这封邮件。",
            open: "查看",
            why: "你在圣山市场开启了邮箱通知。",
            off: "关闭邮箱通知",
        },
        "es" => &Words {
            code_subject: "Código de verificación de Akhuzan Market",
            code: "Tu código para verificar este correo:",
            code_life: "Vale 10 minutos.",
            code_not_you: "Si no lo pediste, ignora este correo.",
            open: "Ver",
            why: "Activaste los avisos por correo en Akhuzan Market.",
            off: "Desactivar los avisos por correo",
        },
        "ar" => &Words {
            code_subject: "رمز التحقق من سوق أخوزان",
            code: "رمز التحقق من بريدك الإلكتروني:",
            code_life: "صالح لمدة 10 دقائق.",
            code_not_you: "إن لم تطلب هذا الرمز فتجاهل هذه الرسالة.",
            open: "عرض",
            why: "فعّلت إشعارات البريد الإلكتروني في سوق أخوزان.",
            off: "إيقاف إشعارات البريد الإلكتروني",
        },
        "fr" => &Words {
            code_subject: "Code de vérification Akhuzan Market",
            code: "Votre code pour vérifier cette adresse :",
            code_life: "Valable 10 minutes.",
            code_not_you: "Si vous n’avez rien demandé, ignorez ce message.",
            open: "Voir",
            why: "Vous avez activé les notifications par e-mail sur Akhuzan Market.",
            off: "Désactiver les notifications par e-mail",
        },
        "id" => &Words {
            code_subject: "Kode verifikasi Akhuzan Market",
            code: "Kode untuk memverifikasi email Anda:",
            code_life: "Berlaku 10 menit.",
            code_not_you: "Jika Anda tidak memintanya, abaikan email ini.",
            open: "Lihat",
            why: "Anda mengaktifkan notifikasi email di Akhuzan Market.",
            off: "Matikan notifikasi email",
        },
        _ => &Words {
            code_subject: "Akhuzan Market verification code",
            code: "Your code to verify this email address:",
            code_life: "Good for 10 minutes.",
            code_not_you: "If you did not ask for it, please ignore this email.",
            open: "View",
            why: "You turned on email notifications at Akhuzan Market.",
            off: "Turn off email notifications",
        },
    }
}

fn code_letter(code: &str, lang: &'static str, to: &str) -> Letter {
    let w = say(lang);
    Letter {
        to: to.to_string(),
        lang,
        subject: w.code_subject.to_string(),
        lines: vec![
            w.code.to_string(),
            format!("{}{}{}", w.code_life, if lang == "zh" { "" } else { " " }, w.code_not_you),
        ],
        big: Some(code.to_string()),
        go: None,
        off: None,
        answer: None,
    }
}

/// The letter for one reminder.
pub fn reminder(app: &App, to: &Letterbox, kind: &str, link: &str) -> Letter {
    let (_, body) = crate::notify::words(kind, to.lang);
    let page = |p: &str| format!("{}{}", app.cfg.site_origin, crate::consts::page_in(to.lang, p));
    Letter {
        to: to.address.clone(),
        lang: to.lang,
        subject: body.to_string(),
        lines: vec![body.to_string()],
        big: None,
        go: Some((page(link), say(to.lang).open)),
        off: Some((
            page(&format!("mail-off.html#t={}", to.off)),
            format!("{}/api/mail/off?t={}", app.cfg.site_origin, to.off),
        )),
        answer: None,
    }
}

/// Text for a header line: as it is when plain, else as encoded words (RFC 2047).
fn header_text(s: &str) -> String {
    if s.bytes().all(|b| (0x20..0x7f).contains(&b)) && !s.contains("=?") && s.len() <= 60 {
        return s.to_string();
    }
    let (mut out, mut part) = (Vec::new(), String::new());
    for ch in s.chars() {
        if part.len() + ch.len_utf8() > 42 {
            out.push(std::mem::take(&mut part));
        }
        part.push(ch);
    }
    out.push(part);
    out.iter().map(|p| format!("=?UTF-8?B?{}?=", B64.encode(p))).collect::<Vec<_>>().join("\r\n ")
}

fn wrapped(s: &str) -> String {
    let b = B64.encode(s);
    b.as_bytes()
        .chunks(76)
        .map(|c| std::str::from_utf8(c).expect("base64"))
        .collect::<Vec<_>>()
        .join("\r\n")
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The letter as it goes over the wire: headers, then the same words as plain text and as HTML.
fn compose(m: &Mail, l: &Letter, id: &str, now: SystemTime) -> String {
    if let Some(a) = &l.answer {
        return compose_answer(l, a, id, now);
    }
    let w = say(l.lang);
    let brand = crate::notify::words("test", l.lang).0;
    let mut text = Vec::new();
    let mut html = String::new();
    let dir = if l.lang == "ar" { "rtl" } else { "ltr" };
    for (i, line) in l.lines.iter().enumerate() {
        text.push(line.clone());
        html.push_str(&format!("<p style=\"margin:0 0 16px;font-size:16px;line-height:1.6\">{}</p>", escape(line)));
        if let (0, Some(big)) = (i, &l.big) {
            text.push(big.clone());
            html.push_str(&format!(
                "<p dir=\"ltr\" style=\"margin:0 0 16px;font-size:32px;font-weight:600;letter-spacing:6px\">{}</p>",
                escape(big)
            ));
        }
    }
    if let Some((url, label)) = &l.go {
        text.push(url.clone());
        html.push_str(&format!(
            "<p style=\"margin:24px 0\"><a href=\"{}\" style=\"display:inline-block;padding:12px 28px;border-radius:999px;background:#d8ecdf;color:#1f5a3f;font-weight:600;text-decoration:none\">{}</a></p>",
            escape(url),
            escape(label)
        ));
    }
    let mut foot = String::new();
    if let Some((page, _)) = &l.off {
        text.push(format!("--\r\n{}\r\n{}\r\n{page}", w.why, w.off));
        foot = format!(
            "<p style=\"margin:32px 0 0;padding-top:16px;border-top:1px solid #e3e6e4;font-size:13px;color:#6b7370\">{} <a href=\"{}\" style=\"color:#6b7370\">{}</a></p>",
            escape(w.why),
            escape(page),
            escape(w.off)
        );
    }
    let html = format!(
        "<!doctype html><html lang=\"{}\" dir=\"{dir}\"><head><meta charset=\"utf-8\"><title>{}</title></head><body style=\"margin:0;padding:32px 20px;background:#ffffff;color:#1c211f;font-family:-apple-system,'Segoe UI',Roboto,'PingFang SC','Noto Sans',sans-serif\"><div style=\"max-width:480px;margin:0 auto\"><p style=\"margin:0 0 24px;font-size:14px;color:#6b7370\">{}</p>{html}{foot}</div></body></html>",
        l.lang,
        escape(&l.subject),
        escape(brand)
    );
    let host = m.from.rsplit('@').next().unwrap_or("localhost");
    let mut h = format!(
        "From: {} <{}>\r\nTo: <{}>\r\nSubject: {}\r\nDate: {}\r\nMessage-ID: <{id}@{host}>\r\nMIME-Version: 1.0\r\nAuto-Submitted: auto-generated\r\n",
        header_text(brand),
        m.from,
        l.to,
        header_text(&l.subject),
        httpdate::fmt_http_date(now).replace("GMT", "+0000"),
    );
    if let Some((_, post)) = &l.off {
        h.push_str(&format!("List-Unsubscribe: <{post}>\r\nList-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n"));
    }
    format!(
        "{h}Content-Type: multipart/alternative; boundary=\"b{id}\"\r\n\r\n--b{id}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n--b{id}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n--b{id}--\r\n",
        wrapped(&(text.join("\r\n\r\n") + "\r\n")),
        wrapped(&html),
    )
}

// ---------------------------------------------------------------- SMTP

/// Why a letter did not go. Neither carries the address or the password.
#[derive(Debug, Clone)]
pub enum MailError {
    /// The service will not write to this address (a 5xx answer to it).
    Refused(u16),
    Other(String),
}

impl std::fmt::Display for MailError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MailError::Refused(s) => write!(f, "the mail service answered {s} to an address"),
            MailError::Other(m) => f.write_str(m),
        }
    }
}

struct Wire<S> {
    s: BufReader<S>,
}

impl<S: AsyncRead + AsyncWrite + Unpin> Wire<S> {
    /// The status of the next answer, all its lines read.
    async fn answer(&mut self) -> Result<u16> {
        for _ in 0..100 {
            let mut line = Vec::new();
            (&mut self.s).take(4096).read_until(b'\n', &mut line).await?;
            let code = line.get(..3).and_then(|d| std::str::from_utf8(d).ok()).and_then(|d| d.parse::<u16>().ok());
            let Some(code) = code.filter(|_| line.ends_with(b"\n")) else {
                bail!("the mail service closed the connection or answered out of form");
            };
            if line.get(3) != Some(&b'-') {
                return Ok(code);
            }
        }
        bail!("the mail service's answer has no end")
    }

    async fn say(&mut self, line: &str) -> Result<u16> {
        self.s.get_mut().write_all(format!("{line}\r\n").as_bytes()).await?;
        self.s.get_mut().flush().await?;
        self.answer().await
    }

    async fn want(&mut self, what: &str, line: &str, code: u16) -> Result<()> {
        let got = self.say(line).await?;
        if got != code {
            bail!("the mail service answered {got} to {what}");
        }
        Ok(())
    }
}

/// Greet, sign in, hand over the letters one after another. Outer error: nothing went.
async fn session<S: AsyncRead + AsyncWrite + Unpin>(m: &Mail, stream: S, letters: &[Letter], out: &mut Vec<Result<(), MailError>>) -> Result<()> {
    let mut w = Wire { s: BufReader::new(stream) };
    let hello = w.answer().await?;
    if hello != 220 {
        bail!("the mail service greeted with {hello}");
    }
    let host = m.from.rsplit('@').next().unwrap_or("localhost");
    w.want("EHLO", &format!("EHLO {host}"), 250).await?;
    if !m.user.is_empty() {
        let key = B64.encode(format!("\0{}\0{}", m.user, m.password));
        w.want("the sign-in", &format!("AUTH PLAIN {key}"), 235).await?;
    }
    for l in letters {
        w.want("MAIL FROM", &format!("MAIL FROM:<{}>", l.answer.as_ref().map_or(&m.from, |a| &a.from)), 250)
            .await?;
        let took = w.say(&format!("RCPT TO:<{}>", l.to)).await?;
        if !matches!(took, 250 | 251) {
            out.push(Err(match took {
                500..=599 => MailError::Refused(took),
                s => MailError::Other(format!("the mail service answered {s} to an address")),
            }));
            w.want("RSET", "RSET", 250).await?;
            continue;
        }
        w.want("DATA", "DATA", 354).await?;
        let id = hex_encode(&random::<12>()?);
        // Every line is a header or base64, so none begins with a dot.
        let body = compose(m, l, &id, SystemTime::now());
        let done = w.say(&format!("{body}.")).await?;
        out.push(if done == 250 {
            Ok(())
        } else {
            Err(MailError::Other(format!("the mail service answered {done} to a letter")))
        });
    }
    let _ = w.say("QUIT").await;
    Ok(())
}

/// The same provider the site's other connections use; the newer default needs a C library this
/// build leaves out.
#[allow(deprecated)]
fn tls() -> Result<tokio_rustls::TlsConnector> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let cfg = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(cfg).into())
}

async fn exchange(m: &Mail, letters: &[Letter], out: &mut Vec<Result<(), MailError>>) -> Result<()> {
    let all = async {
        let tcp = tokio::net::TcpStream::connect((m.host.as_str(), m.port)).await?;
        if m.tls {
            let name = rustls::pki_types::ServerName::try_from(m.host.clone())?;
            session(m, tls()?.connect(name, tcp).await?, letters, out).await
        } else {
            session(m, tcp, letters, out).await
        }
    };
    match tokio::time::timeout(PATIENCE + EACH * letters.len() as u32, all).await {
        Ok(r) => r,
        Err(_) => bail!("the mail service took too long"),
    }
}

/// `akhuzan-market mail check`: reach the service and sign in; no letter goes.
pub async fn run_cli(cfg: &crate::config::Config, args: &[String]) -> Result<()> {
    if args.first().map(String::as_str) != Some("check") {
        bail!("usage: akhuzan-market mail check");
    }
    let m = cfg.mail.as_ref().ok_or_else(|| anyhow!("the configuration has no [mail]"))?;
    exchange(m, &[], &mut Vec::new()).await?;
    println!("{}:{} takes mail from {}", m.host, m.port, m.from);
    Ok(())
}

/// Send letters over one connection; an answer for each.
pub async fn deliver(m: &Mail, letters: &[Letter]) -> Vec<Result<(), MailError>> {
    let mut out = Vec::new();
    let why = match exchange(m, letters, &mut out).await {
        Ok(()) => "the letter was not sent".to_string(),
        Err(e) => format!("{e:#}"),
    };
    while out.len() < letters.len() {
        out.push(Err(MailError::Other(why.clone())));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        for ok in ["a@b.co", "first.last+tag@mail.example.org", "x_1@xn--fiqs8s.com"] {
            assert!(address_ok(ok), "{ok}");
        }
        let long = format!("{}@example.org", "a".repeat(65));
        for bad in [
            "",
            "a",
            "a@b",
            "@b.co",
            "a@",
            "a@b.co\r\nRCPT TO:<c@d.co>",
            "a b@c.co",
            "a@b..co",
            "a@-b.co",
            ".a@b.co",
            "a.@b.co",
            "a..b@c.co",
            "a@b.1",
            "a@b@c.co",
            "<a@b.co>",
            "名@例.中国",
            "a@[127.0.0.1]",
            &long,
        ] {
            assert!(!address_ok(bad), "{bad}");
        }
        assert_eq!(masked("someone@example.org"), "so•••@example.org");
        assert_eq!(masked("bob@example.org"), "b•••@example.org");
    }

    #[test]
    fn headers_carry_any_language_in_short_lines() {
        assert_eq!(header_text("You have a new order"), "You have a new order");
        for s in [
            "订单已开案 · 等待卖家交付，请在确认期限之内核对商品",
            "أوشكت مهلة تأكيد الاستلام على الانتهاء",
            "=?odd?=",
        ] {
            let h = header_text(s);
            assert!(h.split("\r\n ").all(|l| l.len() <= 75 && l.is_ascii()), "{h}");
            let back: Vec<u8> = h
                .split("\r\n ")
                .flat_map(|w| B64.decode(w.strip_prefix("=?UTF-8?B?").unwrap().strip_suffix("?=").unwrap()).unwrap())
                .collect();
            assert_eq!(String::from_utf8(back).unwrap(), s);
        }
    }

    #[test]
    fn a_letter_has_no_line_the_wire_would_misread() {
        let m = Mail {
            host: "h".into(),
            port: 465,
            tls: true,
            user: "u".into(),
            password: "secret".into(),
            from: "noreply@example.org".into(),
            per_day: 100,
        };
        assert!(!format!("{m:?}").contains("secret"));
        for lang in ["zh", "en", "es", "ar", "fr", "id"] {
            let l = code_letter("012345", lang, "a@b.co");
            let t = compose(&m, &l, "id1", SystemTime::UNIX_EPOCH);
            assert!(t.lines().all(|l| l.len() <= 998 && !l.starts_with('.') && l.is_ascii()), "{t}");
            assert!(t.contains("Date: Thu, 01 Jan 1970 00:00:00 +0000\r\n") && !t.contains("List-Unsubscribe"));
        }
    }
}
