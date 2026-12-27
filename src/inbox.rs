//! The help desk's mail (spec §5.3.1): letters to the support address, handed over by the small
//! program at the mail provider (`deploy/mail-worker.js`), and the replies the desk writes,
//! which go out from the support address through `[mail]`.
//!
//! The same letter also goes on to the operator's own mailbox, so nothing here is the only copy.
//! Kept sealed, for a year after the last letter of a talk, or until the desk deletes it.

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::routing::{get, post};
use axum::{Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Arc;

use crate::app::App;
use crate::auth::{Actor, Auth};
use crate::crypto::{ct_eq, derive, hex_encode, sha256};
use crate::db::{self, iso};
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::mail::{self, Letter, MailError};

const DAY: i64 = 86_400;
/// Letters kept in a day: from one address, and in all. Past that they are in the operator's
/// own mailbox only.
const DAILY_FROM: i64 = 40;
const DAILY_IN: i64 = 400;
const TEXT_MAX: usize = 60_000;
const REPLY_MAX: usize = 8_000;
/// Talks listed, and letters of one shown.
const THREADS_MAX: usize = 200;
const LETTERS_MAX: usize = 200;
const KEEP: i64 = 365 * DAY;
/// Ids of earlier letters a reply names.
const REFS_MAX: usize = 12;

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/mail/in", post(arrive))
        .route("/desk/mail", get(list))
        .route("/desk/mail/{id}", get(read).post(reply).delete(remove))
}

/// What a talk is about, sealed.
#[derive(Serialize, Deserialize)]
struct Talk {
    address: String,
    name: String,
    subject: String,
}

/// One letter, sealed.
#[derive(Serialize, Deserialize)]
struct Kept {
    text: String,
    /// `<…>`, as the letter names itself; empty when it does not, or for a reply of ours.
    id: String,
    refs: Vec<String>,
    /// Names of the files that came with it. The files are in the operator's mailbox.
    files: Vec<String>,
    /// Whether the sender's domain vouches for the letter; None when the provider did not say.
    verified: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArriveReq {
    from: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    subject: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    refs: Vec<String>,
    #[serde(default)]
    files: Vec<String>,
    #[serde(default)]
    verified: Option<bool>,
    /// Sent by a machine: an out-of-office answer, a bounce, a list.
    #[serde(default)]
    auto: bool,
}

/// One line without control characters, at most `max` characters.
fn line(s: &str, max: usize) -> String {
    let s: String = s.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !c.is_control()).collect();
    s.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ").chars().take(max).collect()
}

/// Text with its line breaks, without other control characters.
fn body(s: &str, max: usize) -> String {
    let s = s.replace("\r\n", "\n").replace('\r', "\n");
    let s: String = s.chars().filter(|c| *c == '\n' || *c == '\t' || !c.is_control()).collect();
    let mut end = s.len().min(max);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].trim().to_string()
}

/// A letter's id as headers may carry it back: `<…>` of printable ASCII.
fn letter_id(s: &str) -> Option<String> {
    let t = s.trim().strip_prefix('<')?.strip_suffix('>')?;
    (t.len() <= 250 && !t.is_empty() && t.bytes().all(|b| (0x21..0x7f).contains(&b) && b != b'<' && b != b'>')).then(|| format!("<{t}>"))
}

fn tag(app: &App, what: &str, s: &str) -> String {
    let key = derive(&app.cfg.secret, "akhuzan.market support mail");
    hex_encode(&sha256(&[&key[..], what.as_bytes(), b"\n", s.as_bytes()].concat())[..16])
}

/// A subject without the marks replies put before it.
fn bare(subject: &str) -> String {
    let mut s = subject.trim();
    loop {
        let low = s.to_lowercase();
        let Some(m) = ["re:", "fw:", "fwd:", "回复:", "回复：", "答复:", "答复：", "转发:", "转发："]
            .iter()
            .find(|m| low.starts_with(**m))
        else {
            return s.to_string();
        };
        s = s.get(m.len()..).unwrap_or("").trim_start();
    }
}

fn seal<T: Serialize>(app: &App, thread: i64, v: &T) -> ApiResult<crate::crypto::Sealed> {
    let plain = serde_json::to_vec(v).map_err(anyhow::Error::from)?;
    Ok(app.records.seal(&format!("support mail:{thread}"), &plain)?)
}

fn unseal<T: for<'a> Deserialize<'a>>(app: &App, thread: i64, nonce: &[u8], b: &[u8]) -> ApiResult<T> {
    let plain = app.records.open(&format!("support mail:{thread}"), nonce, b)?;
    Ok(serde_json::from_slice(&plain).map_err(anyhow::Error::from)?)
}

/// A letter to the support address, from the program at the mail provider, which proves itself
/// with the secret of `[support] inbound`.
async fn arrive(State(app): State<Arc<App>>, headers: HeaderMap, JsonBody(req): JsonBody<ArriveReq>) -> ApiResult<Json<Value>> {
    let gone = || ApiError::not_found("no such endpoint");
    let (Some(secret), Some(desk), Some(own)) = (&app.cfg.support.inbound, &app.cfg.support.account, &app.cfg.support.email) else {
        return Err(gone());
    };
    let given = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("");
    if !ct_eq(given.as_bytes(), secret.as_bytes()) {
        return Err(gone());
    }
    let from = req.from.trim().to_ascii_lowercase();
    let host = |a: &str| a.rsplit('@').next().unwrap_or("").to_string();
    // A machine's letter, or one of this site's own, needs no answer; answering it could go on
    // for ever.
    if req.auto || !mail::address_ok(&from) || host(&from) == host(own) {
        return Ok(Json(json!({"kept": false})));
    }
    let talk = Talk {
        address: from.clone(),
        name: line(&req.name, 80),
        subject: line(&req.subject, 200),
    };
    let kept = Kept {
        text: body(&req.text, TEXT_MAX),
        id: letter_id(&req.id).unwrap_or_default(),
        refs: req.refs.iter().rev().filter_map(|r| letter_id(r)).take(REFS_MAX).collect(),
        files: req.files.iter().take(20).map(|f| line(f, 120)).filter(|f| !f.is_empty()).collect(),
        verified: req.verified,
    };
    let (a, desk, now) = (app.clone(), desk.clone(), db::now());
    let stored = app
        .store
        .write(move |c| {
            let tx = c.transaction()?;
            let who = tag(&a, "from", &from);
            // A letter without an id is told by what it says.
            let mid = match kept.id.is_empty() {
                false => tag(&a, "id", &kept.id),
                true => tag(&a, "text", &format!("{from}\n{}\n{}", talk.subject, kept.text)),
            };
            let twice: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM mail_letters WHERE mid = ?)", [&mid], |r| r.get(0))?;
            if twice {
                return Ok(true);
            }
            let count = |sql: &str, p: &[&dyn rusqlite::ToSql]| tx.query_row(sql, p, |r| r.get::<_, i64>(0));
            let all = count("SELECT COUNT(*) FROM mail_letters WHERE out = 0 AND at > ?", &[&(now - DAY)])?;
            let his = count(
                "SELECT COUNT(*) FROM mail_letters l JOIN mail_talks t ON t.id = l.talk WHERE l.out = 0 AND l.at > ? AND t.who = ?",
                &[&(now - DAY), &who],
            )?;
            if all >= DAILY_IN || his >= DAILY_FROM {
                tracing::warn!("support mail: the day's letters are used up; one went to the operator's mailbox only");
                return Ok(false);
            }
            // The talk it answers: by the letters it names, else the same person's newest with
            // the same subject. Only ever a talk with the same address.
            let mut found = None;
            for r in &kept.refs {
                found = tx
                    .query_row(
                        "SELECT t.id FROM mail_letters l JOIN mail_talks t ON t.id = l.talk WHERE l.mid = ? AND t.who = ?",
                        [&tag(&a, "id", r), &who],
                        |x| x.get::<_, i64>(0),
                    )
                    .optional()?;
                if found.is_some() {
                    break;
                }
            }
            let topic = tag(&a, "subject", &bare(&talk.subject).to_lowercase());
            if found.is_none() {
                found = tx
                    .query_row(
                        "SELECT id FROM mail_talks WHERE who = ? AND topic = ? ORDER BY last_at DESC LIMIT 1",
                        [&who, &topic],
                        |r| r.get(0),
                    )
                    .optional()?;
            }
            let id = match found {
                Some(id) => {
                    tx.execute("UPDATE mail_talks SET last_at = ?, waiting = 1 WHERE id = ?", params![now, id])?;
                    id
                }
                None => {
                    tx.execute(
                        "INSERT INTO mail_talks (who, topic, nonce, body, last_at, waiting) VALUES (?,?,x'',x'',?,1)",
                        params![who, topic, now],
                    )?;
                    let id = tx.last_insert_rowid();
                    let s = seal(&a, id, &talk)?;
                    tx.execute("UPDATE mail_talks SET nonce = ?, body = ? WHERE id = ?", params![&s.nonce[..], s.body, id])?;
                    id
                }
            };
            let s = seal(&a, id, &kept)?;
            tx.execute(
                "INSERT INTO mail_letters (talk, out, mid, nonce, body, at) VALUES (?,0,?,?,?,?)",
                params![id, mid, &s.nonce[..], s.body, now],
            )?;
            crate::notify::queue(&tx, &format!("sm:{id}:{}", now / 60), &desk, "mail-in", &format!("desk.html#m={id}"), now)?;
            tx.commit()?;
            Ok::<_, ApiError>(true)
        })
        .await?;
    Ok(Json(json!({"kept": stored})))
}

fn only_desk(app: &App, auth: &Auth) -> ApiResult<()> {
    match app.cfg.support.account.as_deref() == Some(auth.address.as_str()) {
        true => Ok(()),
        false => Err(ApiError::not_found("no such endpoint")),
    }
}

fn talk_of(app: &App, c: &Connection, id: i64) -> ApiResult<(Talk, bool)> {
    let row: Option<(Vec<u8>, Vec<u8>, bool)> = c
        .query_row("SELECT nonce, body, waiting FROM mail_talks WHERE id = ?", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?;
    let (nonce, b, waiting) = row.ok_or_else(|| ApiError::not_found("no such talk"))?;
    Ok((unseal(app, id, &nonce, &b)?, waiting))
}

/// The letters of a talk, oldest first: (id, ours, at, letter).
fn letters_of(app: &App, c: &Connection, id: i64, last: usize) -> ApiResult<Vec<(i64, bool, i64, Kept)>> {
    type Row = (i64, bool, i64, Vec<u8>, Vec<u8>);
    let rows: Vec<Row> = c
        .prepare("SELECT id, out, at, nonce, body FROM mail_letters WHERE talk = ? ORDER BY id DESC LIMIT ?")?
        .query_map(params![id, last as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<rusqlite::Result<_>>()?;
    rows.into_iter()
        .rev()
        .map(|(n, out, at, nonce, b)| Ok((n, out, at, unseal(app, id, &nonce, &b)?)))
        .collect()
}

/// What was said in a talk, for a draft: (by the desk, text).
pub(crate) fn said(app: &App, c: &Connection, id: i64, last: usize) -> ApiResult<Vec<(bool, String)>> {
    let (talk, _) = talk_of(app, c, id)?;
    let mut out: Vec<(bool, String)> = letters_of(app, c, id, last)?.into_iter().map(|(_, ours, _, k)| (ours, k.text)).collect();
    if let Some((false, t)) = out.first_mut() {
        *t = format!("{}\n\n{t}", talk.subject);
    }
    Ok(out)
}

/// The desk's letters, the newest talk first. An agent token of the desk's account may read and
/// answer them, as it may its conversations.
async fn list(State(app): State<Arc<App>>, Actor(auth): Actor) -> ApiResult<Json<Value>> {
    only_desk(&app, &auth)?;
    let a = app.clone();
    let out = app
        .store
        .read(move |c| {
            let ids: Vec<(i64, i64)> = c
                .prepare("SELECT id, last_at FROM mail_talks ORDER BY last_at DESC, id DESC LIMIT ?")?
                .query_map([THREADS_MAX as i64], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            let mut out = Vec::new();
            for (id, at) in ids {
                let (t, waiting) = talk_of(&a, c, id)?;
                let last = letters_of(&a, c, id, 1)?.pop();
                let text = last.map(|l| line(&l.3.text, 120)).unwrap_or_default();
                out.push(
                    json!({"id": id, "address": t.address, "name": t.name, "subject": t.subject, "lastText": text, "lastAt": iso(at), "waiting": waiting}),
                );
            }
            Ok::<_, ApiError>(out)
        })
        .await?;
    Ok(Json(json!({"mail": out})))
}

async fn read(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    only_desk(&app, &auth)?;
    let a = app.clone();
    let v = app
        .store
        .read(move |c| {
            let (t, waiting) = talk_of(&a, c, id)?;
            let l: Vec<Value> = letters_of(&a, c, id, LETTERS_MAX)?
                .into_iter()
                .map(|(n, out, at, k)| json!({"id": n, "out": out, "at": iso(at), "text": k.text, "files": k.files, "verified": k.verified}))
                .collect();
            Ok::<_, ApiError>(json!({"id": id, "address": t.address, "name": t.name, "subject": t.subject, "waiting": waiting, "letters": l}))
        })
        .await?;
    Ok(Json(v))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplyReq {
    text: String,
}

/// Answer the talk from the support address. Kept only once the mail service has taken it.
async fn reply(State(app): State<Arc<App>>, Actor(auth): Actor, Path(id): Path<i64>, JsonBody(req): JsonBody<ReplyReq>) -> ApiResult<Json<Value>> {
    only_desk(&app, &auth)?;
    let (Some(m), Some(own)) = (app.cfg.mail.clone(), app.cfg.support.email.clone()) else {
        return Err(ApiError::unavailable("this site sends no mail"));
    };
    let text = body(&req.text, REPLY_MAX + 1);
    if text.is_empty() || text.len() > REPLY_MAX {
        return Err(ApiError::form(format!("text is 1 to {REPLY_MAX} bytes")));
    }
    let (a, now) = (app.clone(), db::now());
    let (talk, letters) = app
        .store
        .write(move |c| {
            let tx = c.transaction()?;
            let got = (talk_of(&a, &tx, id)?.0, letters_of(&a, &tx, id, LETTERS_MAX)?);
            if !mail::room(&a, &tx, now)? {
                return Err(ApiError::rate("the day's letters are used up"));
            }
            mail::note(&tx, "", "support", "", now)?;
            tx.commit()?;
            Ok::<_, ApiError>(got)
        })
        .await?;
    let last = letters.iter().rev().find(|l| !l.1);
    let mut refs: Vec<String> = Vec::new();
    for k in letters.iter().map(|l| &l.3) {
        for r in k.refs.iter().rev().chain(std::iter::once(&k.id)) {
            if !r.is_empty() && !refs.contains(r) {
                refs.push(r.clone());
            }
        }
    }
    let skip = refs.len().saturating_sub(REFS_MAX);
    let subject = match bare(&talk.subject) {
        s if s.is_empty() => "Re:".to_string(),
        s => format!("Re: {s}"),
    };
    let letter = Letter::answer(
        talk.address,
        own,
        subject,
        text.clone(),
        last.map(|l| (iso(l.2), l.3.text.clone())),
        last.map(|l| l.3.id.clone()).unwrap_or_default(),
        refs.split_off(skip),
    );
    match mail::deliver(&m, &[letter]).await.pop() {
        Some(Ok(())) => {}
        Some(Err(MailError::Refused(s))) => return Err(ApiError::form(format!("the mail service refuses this address ({s})"))),
        other => {
            tracing::warn!("support mail: a reply did not go: {other:?}");
            return Err(ApiError::unavailable("the mail service did not take the letter; try again"));
        }
    }
    let a = app.clone();
    app.store
        .write(move |c| {
            let tx = c.transaction()?;
            let k = Kept {
                text,
                id: String::new(),
                refs: Vec::new(),
                files: Vec::new(),
                verified: None,
            };
            let s = seal(&a, id, &k)?;
            tx.execute(
                "INSERT INTO mail_letters (talk, out, mid, nonce, body, at) SELECT id,1,NULL,?,?,? FROM mail_talks WHERE id = ?",
                params![&s.nonce[..], s.body, now, id],
            )?;
            tx.execute("UPDATE mail_talks SET last_at = ?, waiting = 0 WHERE id = ?", params![now, id])?;
            tx.commit()?;
            Ok::<_, ApiError>(())
        })
        .await?;
    Ok(Json(json!({"sent": true})))
}

/// Delete a talk for good. The person at the desk does that, no agent.
async fn remove(State(app): State<Arc<App>>, auth: Auth, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    only_desk(&app, &auth)?;
    let n = app
        .store
        .write(move |c| {
            let tx = c.transaction()?;
            tx.execute("DELETE FROM mail_letters WHERE talk = ?", [id])?;
            let n = tx.execute("DELETE FROM mail_talks WHERE id = ?", [id])?;
            tx.commit()?;
            Ok::<_, ApiError>(n)
        })
        .await?;
    match n {
        0 => Err(ApiError::not_found("no such talk")),
        _ => Ok(Json(json!({"removed": true}))),
    }
}

/// Drop talks nobody has written in for a year.
pub fn sweep(c: &Connection, now: i64) -> rusqlite::Result<()> {
    c.execute(
        "DELETE FROM mail_letters WHERE talk IN (SELECT id FROM mail_talks WHERE last_at < ?)",
        [now - KEEP],
    )?;
    c.execute("DELETE FROM mail_talks WHERE last_at < ?", [now - KEEP])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_letter_brings_is_cleaned() {
        assert_eq!(line(" a\r\n b\u{7}\tc ", 80), "a b c");
        assert_eq!(body("a\r\nb\u{0}\rc\n\n", 99), "a\nb\nc");
        assert_eq!(body("中文", 4), "中");
        assert_eq!(letter_id(" <a.b@c> ").as_deref(), Some("<a.b@c>"));
        for bad in ["a@b", "<>", "<a b>", "<a>\r\nBcc: <x@y.z>", "<a<b>", "<é@b>"] {
            assert_eq!(letter_id(bad), None, "{bad}");
        }
        for s in ["Order", "Re: Order", "RE: Fwd: Order", "回复：Order", "re:Order"] {
            assert_eq!(bare(s), "Order", "{s}");
        }
        assert_eq!(bare("Re:"), "");
    }
}
