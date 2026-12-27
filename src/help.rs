//! Answers about using the site (spec §5.3): the AI a visitor may choose to ask in place of the
//! help desk, and the help desk's own page.
//!
//! The AI reads the site's guides, questions and terms, and may look up orders as the chain shows
//! them to anyone (`lookup`); no account, message or anything else the site keeps reaches it. What
//! it may say is written in `support-prompt.md`.
//! The help desk's page answers one account only, the one the configuration names, and to any
//! other says there is no such thing.

use anyhow::{anyhow, bail, Result};
use axum::body::{Body, Bytes, HttpBody};
use axum::extract::State;
use axum::http::{header, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::sync::mpsc;

use crate::app::App;
use crate::auth::{Auth, Visitor};
use crate::db;
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::ratelimit::ClientIp;
use crate::telegram::Seat;

/// Turns of talk sent along with a question, and characters of each.
const TURNS_MAX: usize = 20;
const ASK_MAX: usize = 1000;
const SAID_MAX: usize = 6000;
/// Room for the model's thinking and its answer.
const MAX_TOKENS: u32 = 4000;
/// Answers one visitor may have in a day.
const DAILY_EACH: u32 = 200;
/// How long the model may take to begin, and to finish.
const BEGIN: Duration = Duration::from_secs(25);
const FINISH: Duration = Duration::from_secs(90);
/// Rounds of lookups in one answer; after the last the model has to answer with what it has.
const LOOKUPS_MAX: usize = 4;
/// Pages of the site the model reads, in the visitor's language.
const PAGES: [&str; 3] = ["start.html", "seller-start.html", "legal.html"];

/// The model that answers (`[ai]`).
#[derive(Clone)]
pub struct Ai {
    pub key: String,
    pub model: String,
    /// How hard it thinks before it answers.
    pub effort: String,
    /// Answers in a day, the help desk's drafts counted.
    pub per_day: i64,
    /// The API's origin.
    pub api: String,
}

impl std::fmt::Debug for Ai {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ai")
            .field("key", &"set")
            .field("model", &self.model)
            .field("effort", &self.effort)
            .field("per_day", &self.per_day)
            .field("api", &self.api)
            .finish()
    }
}

/// What the answers need beside the configuration.
pub struct Help {
    /// Whether visitors are offered the AI: the help desk's switch, kept in the database.
    on: AtomicBool,
    /// The site's own text, by language, read once.
    texts: Mutex<HashMap<&'static str, Arc<str>>>,
    /// Answers each visitor had since its day began. In memory only.
    had: Mutex<HashMap<String, (i64, u32)>>,
}

impl Help {
    pub fn open(c: &Connection) -> rusqlite::Result<Help> {
        let off: Option<String> = c.query_row("SELECT value FROM settings WHERE key = 'ai'", [], |r| r.get(0)).optional()?;
        Ok(Help {
            on: AtomicBool::new(off.as_deref() != Some("off")),
            texts: Default::default(),
            had: Default::default(),
        })
    }
}

/// Whether a visitor may ask the AI here now.
pub fn offered(app: &App) -> bool {
    app.cfg.ai.is_some() && !app.cfg.sample && app.help.on.load(Ordering::Relaxed)
}

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/support/ask", post(ask))
        .route("/desk", get(desk).put(switch))
        .route("/desk/draft", post(draft))
}

// ---------------------------------------------------------------- what the model reads

/// The words of a page's `<main>`, a line for each block.
fn words_of(html: &str) -> String {
    let main = html.split_once("<main").map(|(_, r)| r).unwrap_or(html);
    let main = main.split_once("</main>").map(|(m, _)| m).unwrap_or(main);
    let mut out = String::new();
    let mut rest = main.split_once('>').map(|(_, r)| r).unwrap_or(main);
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find('>') else { break };
        let tag = &rest[i + 1..i + j];
        let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        rest = &rest[i + j + 1..];
        match name.as_str() {
            "script" | "style" if !tag.starts_with('/') => {
                rest = rest.split_once(&format!("</{name}>")).map(|(_, r)| r).unwrap_or("");
            }
            "b" | "span" | "i" | "em" | "code" => {}
            "a" | "button" | "small" => out.push(' '),
            _ => out.push('\n'),
        }
    }
    let out = out
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&");
    out.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

fn texts(app: &App, lang: &'static str) -> Result<Arc<str>> {
    let mut held = app.help.texts.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = held.get(lang) {
        return Ok(t.clone());
    }
    let t: Arc<str> = read_texts(&app.cfg.web_dir, lang)?.into();
    held.insert(lang, t.clone());
    Ok(t)
}

fn read_texts(web: &Path, lang: &str) -> Result<String> {
    let mut all = String::new();
    for p in PAGES {
        let file = web.join(crate::consts::page_in(lang, p).trim_start_matches('/'));
        let html = std::fs::read_to_string(&file).map_err(|e| anyhow!("{}: {e}", file.display()))?;
        all.push_str(&format!("<page address=\"{p}\">\n{}\n</page>\n", words_of(&html)));
    }
    Ok(all)
}

/// What the AI is, may see and may say; and what is added when it drafts for the help desk.
const RULES: &str = include_str!("support-prompt.md");
const DRAFTING: &str = include_str!("support-draft.md");
/// What is different for it in the Telegram bot.
const BOT: &str = include_str!("support-bot.md");
/// Public facts of the site that its guides do not carry; and Eravon, the trade and the guild's
/// covenant, from their public manuals.
const FACTS: &str = include_str!("support-facts.md");
const ERAVON: &str = include_str!("support-eravon.md");

/// The language an answer is to be in: `say` for the model; `zh` whether that is Chinese.
#[derive(Clone, Copy, Debug)]
pub struct ReplyIn {
    say: &'static str,
    pub zh: bool,
}

/// That of the visitor's words, by their script; the page's where the script does not tell (a
/// bare number, or Latin letters).
pub fn reply_in(lang: &str, question: &str) -> ReplyIn {
    let words = question.split_whitespace().filter(|w| !w.contains("0x"));
    let (mut arabic, mut han, mut latin) = (false, false, false);
    for c in words.flat_map(str::chars) {
        match c as u32 {
            0x0600..=0x06ff | 0x0750..=0x077f => arabic = true,
            0x3400..=0x9fff => han = true,
            _ => latin |= c.is_alphabetic(),
        }
    }
    let say = match (arabic, han, latin, lang) {
        (true, ..) | (_, false, false, "ar") => "Write the whole answer in Arabic.",
        (_, true, ..) | (_, _, false, "zh") => {
            return ReplyIn {
                say: "全文用中文回答。",
                zh: true,
            }
        }
        (_, _, true, "zh" | "ar") => "Write the whole answer in the language of the user's last message (most likely English), not in Chinese.",
        (_, _, _, "es") => "Write the whole answer in Spanish (or, if the user's last message is in another language, in that one), not in Chinese.",
        (_, _, _, "fr") => "Write the whole answer in French (or, if the user's last message is in another language, in that one), not in Chinese.",
        (_, _, _, "id") => "Write the whole answer in Indonesian (or, if the user's last message is in another language, in that one), not in Chinese.",
        _ => "Write the whole answer in English (or, if the user's last message is in another language, in that one), not in Chinese.",
    };
    ReplyIn { say, zh: false }
}

/// Whether what is written so far is Chinese, though it should not be: a product's name in
/// quotes may be. None: too short to tell.
fn slipped(text: &str) -> Option<bool> {
    let (mut han, mut other, mut quoted) = (0, 0, false);
    for c in text.chars() {
        match c {
            '「' | '«' | '“' | '『' => quoted = true,
            '」' | '»' | '”' | '』' => quoted = false,
            _ if quoted => {}
            '\u{3400}'..='\u{9fff}' => han += 2,
            _ if c.is_alphabetic() => other += 1,
            _ => {}
        }
    }
    (han + other >= 24).then_some(han > other)
}

/// Where an answer goes, and with that what the model may do.
#[derive(Clone, Debug)]
enum Kit {
    /// A draft for the help desk: lookups, and nothing shown.
    Draft,
    /// The site's window.
    Web(ReplyIn),
    /// A chat of the Telegram bot: all that its keys do.
    Bot(ReplyIn, Seat),
}

impl Kit {
    fn reply(&self) -> Option<ReplyIn> {
        match self {
            Kit::Draft => None,
            Kit::Web(r) | Kit::Bot(r, _) => Some(*r),
        }
    }

    fn tools(&self) -> Value {
        let mut t = crate::lookup::tools(!matches!(self, Kit::Draft));
        if let (Kit::Bot(..), Some(l)) = (self, t.as_array_mut()) {
            l.extend(crate::telegram::tools());
        }
        t
    }

    async fn run(&self, app: &Arc<App>, name: &str, input: &Value) -> (Value, bool, Vec<Value>) {
        if let Kit::Bot(_, seat) = self {
            if let Some(done) = crate::telegram::run_tool(app, seat, name, input).await {
                return done;
            }
        }
        let r = self.reply();
        crate::lookup::run(app, name, input, r.is_some(), r.is_none_or(|r| r.zh)).await
    }
}

fn system(app: &App, lang: &'static str, kit: &Kit) -> Result<Value> {
    let trading = if app.cfg.trading {
        "交易已开放。"
    } else {
        "本站目前是预览：交易还没有开放，不能付款，也没有公布开放日期。"
    };
    let mail = app
        .cfg
        .support
        .email
        .as_ref()
        .map(|m| format!("- 客服邮箱是 {m}。条款页末尾的另一个邮箱是运营方的，用户问客服邮箱时不要给它。\n"))
        .unwrap_or_default();
    // The same bytes for every question in a language, so the service reads them from its cache.
    let mut s = vec![json!({
        "type": "text",
        "text": format!("{RULES}\n【目前】\n{trading}\n\n{}\n{ERAVON}\n{FACTS}{mail}", texts(app, lang)?),
        "cache_control": {"type": "ephemeral"}
    })];
    if matches!(kit, Kit::Bot(..)) {
        s.push(json!({"type": "text", "text": BOT}));
    }
    // Last, where it weighs most: a model may otherwise slip into the language of these rules.
    s.push(json!({"type": "text", "text": kit.reply().map(|r| r.say).unwrap_or(DRAFTING)}));
    Ok(json!(s))
}

// ---------------------------------------------------------------- one answer, as it is written

/// A piece of the answer on its way to the page.
enum Piece {
    Text(String),
    /// Cards of orders to show under the answer (`lookup`), and whether to ask which is meant.
    Orders(Vec<Value>, bool),
    /// What was written so far does not stand; a new answer follows.
    Again,
    End(&'static str),
}

impl Piece {
    fn line(&self) -> Bytes {
        let v = match self {
            Piece::Text(t) => json!({"t": t}),
            Piece::Orders(l, ask) => json!({"orders": l, "ask": ask}),
            Piece::Again => json!({"again": true}),
            Piece::End(how) => json!({"end": how}),
        };
        format!("data: {v}\n\n").into()
    }
}

/// The answer's body: the pieces as they come. Dropped when the visitor leaves, which ends the
/// reading from the model too.
struct Pieces(mpsc::Receiver<Piece>);

impl HttpBody for Pieces {
    type Data = Bytes;
    type Error = std::convert::Infallible;
    fn poll_frame(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<http_body::Frame<Bytes>, Self::Error>>> {
        self.0.poll_recv(cx).map(|p| p.map(|p| Ok(http_body::Frame::data(p.line()))))
    }
}

/// The model's request (`POST /v1/messages`, streamed).
fn request(ai: &Ai, system: &Value, tools: &Value, turns: &[Value], last: bool) -> Value {
    let mut v = json!({
        "model": ai.model, "max_tokens": MAX_TOKENS, "stream": true, "system": system, "messages": turns,
        "output_config": {"effort": ai.effort}, "tools": tools,
    });
    if last {
        v["tool_choice"] = json!({"type": "none"});
    }
    if falls_back(&ai.model) {
        v["fallbacks"] = json!("default");
    }
    v
}

/// Whether the service answers with another model of its choosing when this one declines.
fn falls_back(model: &str) -> bool {
    !model.contains("haiku")
}

/// Ask, and hand the pieces on. The answer begins before this returns, so a service that cannot
/// be reached is an error and not an empty answer. `chat` is the visitor's chat the answer is
/// kept in, and its language.
/// Begin an answer: its pieces come through the channel, and it is kept when it ends.
async fn begin(app: &Arc<App>, ai: Ai, system: Value, turns: Vec<Value>, chat: Option<(String, &'static str)>, kit: Kit) -> ApiResult<mpsc::Receiver<Piece>> {
    let sorry = |e: String| {
        tracing::warn!("ai: {e}");
        app.market.said(0, "ai", Some(e));
        ApiError::unavailable("no answer can be given just now; try again later")
    };
    let http = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(FINISH)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| sorry(e.to_string()))?;
    let tools = kit.tools();
    let first = call(&http, &ai, &request(&ai, &system, &tools, &turns, false)).await.map_err(sorry)?;
    app.market.said(0, "ai", None);
    let (tx, rx) = mpsc::channel(32);
    let app = app.clone();
    tokio::spawn(async move {
        let mut a = Answer::default();
        let how = match converse(&app, &http, &ai, (&system, &tools, &kit), turns, first, &tx, &mut a).await {
            Ok(how) => how,
            Err(e) => {
                tracing::warn!("ai: {e:#}");
                "error"
            }
        };
        let _ = tx.send(Piece::End(how)).await;
        // The desk's record of the chat names the orders shown beside the words.
        if !a.shown.is_empty() {
            a.said = format!("{}\n\n{}", a.said, a.shown.join("\n")).trim().to_string();
        }
        let me = app.clone();
        let kept = app
            .store
            .write(move |c| {
                let now = db::now();
                c.execute(
                    "UPDATE ai_days SET input = input + ?, output = output + ? WHERE day = ?",
                    params![a.input, a.output, now / 86_400],
                )?;
                if let Some((chat, lang)) = chat {
                    crate::asked::keep(&me, c, &chat, lang, Some(how), &a.said, now)?;
                }
                Ok::<_, ApiError>(())
            })
            .await;
        if let Err(e) = kept {
            tracing::warn!("ai: an answer was not kept: {e:?}");
        }
    });
    Ok(rx)
}

async fn stream(app: &Arc<App>, ai: Ai, system: Value, turns: Vec<Value>, chat: Option<(String, &'static str)>, kit: Kit) -> ApiResult<Response> {
    let rx = begin(app, ai, system, turns, chat, kit).await?;
    let mut out = Body::new(Pieces(rx)).into_response();
    let h = out.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/event-stream; charset=utf-8"));
    h.insert("x-accel-buffering", HeaderValue::from_static("no"));
    Ok(out)
}

/// One request to the model, begun. The error's words are for the operator's log.
async fn call(http: &reqwest::Client, ai: &Ai, body: &Value) -> Result<reqwest::Response, String> {
    let mut rb = http
        .post(format!("{}/v1/messages", ai.api))
        .header("x-api-key", &ai.key)
        .header("anthropic-version", "2026-10-21");
    if falls_back(&ai.model) {
        rb = rb.header("anthropic-beta", "server-side-fallback-2026-07-01");
    }
    let res = match tokio::time::timeout(BEGIN, rb.json(body).send()).await {
        Err(_) => return Err("the model took too long to begin".into()),
        Ok(Err(e)) => return Err(e.without_url().to_string()),
        Ok(Ok(r)) => r,
    };
    if !res.status().is_success() {
        let status = res.status().as_u16();
        // The error's type and words name the cause (a key, a balance, a limit); no visitor sees them.
        let v: Value = res.json().await.unwrap_or(Value::Null);
        let why = v["error"]["message"].as_str().unwrap_or_default().chars().take(200).collect::<String>();
        return Err(format!("the model service answered HTTP {status}: {why}"));
    }
    Ok(res)
}

/// What one answer came to, over all the requests it took.
#[derive(Default)]
struct Answer {
    said: String,
    /// Orders shown as cards.
    shown: Vec<String>,
    input: i64,
    output: i64,
}

/// Read the answer; when the model asks for a lookup, do it and let the model go on.
#[allow(clippy::too_many_arguments)]
async fn converse(
    app: &Arc<App>,
    http: &reqwest::Client,
    ai: &Ai,
    (system, tools, kit): (&Value, &Value, &Kit),
    mut turns: Vec<Value>,
    mut res: reqwest::Response,
    tx: &mpsc::Sender<Piece>,
    a: &mut Answer,
) -> Result<&'static str> {
    // A visitor who writes in another language is not answered in Chinese: the first words are
    // held until they show their language, and a slip is asked for once more.
    let reply = kit.reply();
    let mut guard = reply.is_some_and(|r| !r.zh);
    let mut round = 0;
    loop {
        let (how, blocks) = read(res, tx, a, guard).await?;
        if let ("slip", Some(r)) = (how, reply) {
            guard = false;
            if let Some(last) = turns.last_mut() {
                let mut c = match last["content"].take() {
                    Value::Array(l) => l,
                    said => vec![json!({"type": "text", "text": said})],
                };
                c.push(json!({"type": "text", "text": r.say}));
                last["content"] = json!(c);
            }
            res = call(http, ai, &request(ai, system, tools, &turns, round >= LOOKUPS_MAX))
                .await
                .map_err(|e| anyhow!(e))?;
            continue;
        }
        if how != "tool" {
            return Ok(how);
        }
        round += 1;
        let mut told = Vec::new();
        for b in blocks.iter().filter(|b| b["type"] == "tool_use") {
            let (said, bad, show) = kit.run(app, b["name"].as_str().unwrap_or_default(), &b["input"]).await;
            let text = said.as_str().map(str::to_string).unwrap_or_else(|| said.to_string());
            let text = reply.map(|r| format!("{text}\n{}", r.say)).unwrap_or(text);
            told.push(json!({"type": "tool_result", "tool_use_id": b["id"], "content": text, "is_error": bad}));
            let show: Vec<Value> = show
                .into_iter()
                .filter(|o| o["order"].as_str().is_none_or(|x| !a.shown.iter().any(|y| y == x)))
                .collect();
            if !show.is_empty() {
                a.shown.extend(show.iter().filter_map(|o| o["order"].as_str().map(str::to_string)));
                if tx.send(Piece::Orders(show, b["input"]["ask"] == true)).await.is_err() {
                    return Ok("left");
                }
            }
        }
        if told.is_empty() || round > LOOKUPS_MAX {
            bail!("the model asked for a lookup it may not have");
        }
        turns.push(json!({"role": "assistant", "content": blocks}));
        turns.push(json!({"role": "user", "content": told}));
        res = call(http, ai, &request(ai, system, tools, &turns, round == LOOKUPS_MAX))
            .await
            .map_err(|e| anyhow!(e))?;
    }
}

/// Read the model's events to the end: `ok`, `cut` (it ran out of room), `declined`, or `tool` when
/// it waits for a lookup, or `slip` when `guard` finds it writing Chinese. With it, the message's
/// blocks as they have to be sent back.
async fn read(mut res: reqwest::Response, tx: &mpsc::Sender<Piece>, a: &mut Answer, guard: bool) -> Result<(&'static str, Vec<Value>)> {
    let (mut buf, mut why) = (Vec::<u8>::new(), String::new());
    let (mut blocks, mut typed) = (Vec::<Value>::new(), String::new());
    let (before, mut fresh) = (a.output, !a.said.is_empty());
    let mut held = guard.then(String::new);
    while let Some(chunk) = res.chunk().await.map_err(|e| e.without_url())? {
        buf.extend_from_slice(&chunk);
        if buf.len() > 1 << 20 {
            bail!("an event of the model service has no end");
        }
        while let Some(i) = buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buf.drain(..=i).collect();
            let Some(data) = line.strip_prefix(b"data:") else { continue };
            let Ok(v) = serde_json::from_slice::<Value>(data) else { continue };
            let piece = match v["type"].as_str() {
                Some("message_start") => {
                    let u = &v["message"]["usage"];
                    a.input += ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"]
                        .iter()
                        .filter_map(|k| u[k].as_i64())
                        .sum::<i64>();
                    None
                }
                Some("content_block_start") => {
                    let b = v["content_block"].clone();
                    let switched = b["type"] == "fallback";
                    if switched {
                        // Another model goes on from here: of what came before only the words go back.
                        blocks.retain(|x| x["type"] == "text" || x["type"] == "fallback");
                    }
                    blocks.push(b);
                    typed.clear();
                    switched.then_some(Piece::Again)
                }
                Some("content_block_delta") => {
                    let (d, b) = (&v["delta"], blocks.last_mut());
                    let add = |k: &str| {
                        let more = d[k].as_str().unwrap_or_default();
                        if let Some(b) = b {
                            b[k] = json!(format!("{}{more}", b[k].as_str().unwrap_or_default()));
                        }
                        more.to_string()
                    };
                    match d["type"].as_str() {
                        Some("text_delta") => Some(Piece::Text(add("text"))),
                        Some("thinking_delta") => {
                            add("thinking");
                            None
                        }
                        Some("signature_delta") => {
                            add("signature");
                            None
                        }
                        Some("input_json_delta") => {
                            typed.push_str(d["partial_json"].as_str().unwrap_or_default());
                            None
                        }
                        _ => None,
                    }
                }
                Some("content_block_stop") => {
                    if let Some(b) = blocks.last_mut().filter(|b| b["type"] == "tool_use" && !typed.is_empty()) {
                        b["input"] = serde_json::from_str(&typed).ok().filter(Value::is_object).unwrap_or_else(|| json!({}));
                    }
                    None
                }
                Some("message_delta") => {
                    if let Some(s) = v["delta"]["stop_reason"].as_str() {
                        why = s.to_string();
                    }
                    a.output = v["usage"]["output_tokens"].as_i64().map(|n| before + n).unwrap_or(a.output);
                    None
                }
                Some("message_stop") => {
                    let how = match why.as_str() {
                        "refusal" => "declined",
                        "max_tokens" => "cut",
                        "tool_use" => "tool",
                        _ => "ok",
                    };
                    // An empty text block cannot be sent back.
                    blocks.retain(|b| b["type"] != "text" || b["text"].as_str().is_some_and(|t| !t.is_empty()));
                    return Ok((how, blocks));
                }
                Some("error") => bail!("the model service broke off: {}", v["error"]["type"].as_str().unwrap_or("error")),
                _ => None,
            };
            let ended = !why.is_empty();
            let mut piece = match (piece, held.as_mut()) {
                (Some(Piece::Text(t)), Some(h)) => {
                    h.push_str(&t);
                    match slipped(h) {
                        Some(true) => return Ok(("slip", Vec::new())),
                        Some(false) => held.take().map(Piece::Text),
                        None => None,
                    }
                }
                (Some(Piece::Again), Some(h)) => {
                    h.clear();
                    Some(Piece::Again)
                }
                (p, _) => p,
            };
            if ended && piece.is_none() {
                piece = held.take().filter(|h| !h.is_empty()).map(Piece::Text);
            }
            if let Some(mut p) = piece {
                match &mut p {
                    Piece::Text(t) => {
                        // Words said before a lookup and after it are two paragraphs.
                        if std::mem::take(&mut fresh) {
                            t.insert_str(0, "\n\n");
                        }
                        a.said.push_str(t);
                    }
                    _ => {
                        a.said.clear();
                        fresh = false;
                    }
                }
                if tx.send(p).await.is_err() {
                    return Ok(("left", Vec::new()));
                }
            }
        }
    }
    bail!("the model service closed the connection in the middle of an answer")
}

/// Count one answer against the day, before it is asked for. False: the day is used up.
fn count(c: &Connection, per_day: i64, now: i64) -> rusqlite::Result<bool> {
    let day = now / 86_400;
    c.execute("DELETE FROM ai_days WHERE day < ?", [day - 31])?;
    c.execute("INSERT OR IGNORE INTO ai_days (day, asked, input, output) VALUES (?, 0, 0, 0)", [day])?;
    Ok(c.execute("UPDATE ai_days SET asked = asked + 1 WHERE day = ? AND asked < ?", params![day, per_day])? > 0)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Turn {
    /// `me` or `ai`.
    from: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AskReq {
    #[serde(default)]
    lang: String,
    /// The talk so far, the question last.
    turns: Vec<Turn>,
    /// The number the visitor's tab gave this chat (`asked`); without it nothing is kept.
    chat: Option<String>,
}

/// The talk as the model takes it: from the visitor first, then by turns.
fn talk(turns: Vec<Turn>) -> ApiResult<Vec<Value>> {
    let bad = |m: &str| Err(ApiError::form(m.to_string()));
    if turns.last().is_none_or(|t| t.from != "me") {
        return bad("the last turn is the question, from me");
    }
    let skip = turns.len().saturating_sub(TURNS_MAX);
    let mut out: Vec<Value> = Vec::new();
    for t in turns.into_iter().skip(skip) {
        let (role, most) = match t.from.as_str() {
            "me" => ("user", ASK_MAX),
            "ai" => ("assistant", SAID_MAX),
            _ => return bad("from is me or ai"),
        };
        let text = crate::messages::clean_text(&t.text);
        if text.is_empty() || text.chars().count() > most {
            return Err(ApiError::form(format!("a turn is 1 to {most} characters")));
        }
        push(&mut out, role, text);
    }
    Ok(out)
}

/// Two turns of one side running are one; what the assistant said first of all is left out.
fn push(out: &mut Vec<Value>, role: &str, text: String) {
    match out.last_mut() {
        None if role == "assistant" => {}
        Some(l) if l["role"] == role => l["content"] = json!(format!("{}\n\n{text}", l["content"].as_str().unwrap_or_default())),
        _ => out.push(json!({"role": role, "content": text})),
    }
}

/// Count a question against its asker's day (a network address, or a chat of the bot).
fn may_ask(app: &App, who: &str, now: i64) -> bool {
    let mut had = app.help.had.lock().unwrap_or_else(|e| e.into_inner());
    if had.len() > 10_000 {
        had.retain(|_, (since, _)| *since > now - 86_400);
    }
    let h = had.entry(who.to_string()).or_insert((now, 0));
    if h.0 <= now - 86_400 {
        *h = (now, 0);
    }
    h.1 += 1;
    h.1 <= DAILY_EACH
}

/// Answer one of the Telegram bot's chats: the words, and what the tools left to show, with
/// whether the visitor is asked which it is. Err: the text of the bot that says why there is none.
pub async fn reply(
    app: &Arc<App>,
    who: &str,
    lang: &'static str,
    before: Vec<(bool, String)>,
    question: &str,
    chat: String,
    seat: Seat,
) -> Result<(String, Vec<(Value, bool)>), &'static str> {
    let ai = app.cfg.ai.clone().filter(|_| offered(app)).ok_or("ai-off")?;
    let question: String = question.chars().take(ASK_MAX).collect();
    let now = db::now();
    if !may_ask(app, who, now) {
        return Err("ai-day");
    }
    let mut turns: Vec<Value> = Vec::new();
    for (mine, text) in before {
        push(&mut turns, if mine { "user" } else { "assistant" }, text);
    }
    push(&mut turns, "user", question.clone());
    let kit = Kit::Bot(reply_in(lang, &question), seat);
    let system = system(app, lang, &kit).map_err(|e| {
        tracing::warn!("ai: {e:#}");
        "ai-fail"
    })?;
    let (a, k, per_day) = (app.clone(), chat.clone(), ai.per_day);
    let room = app.store.write(move |c| {
        if !count(c, per_day, now)? {
            return Ok(false);
        }
        crate::asked::keep(&a, c, &k, lang, None, &question, now)?;
        Ok::<_, ApiError>(true)
    });
    if !room.await.map_err(|_| "ai-fail")? {
        return Err("ai-day");
    }
    let mut rx = begin(app, ai, system, turns, Some((chat, lang)), kit).await.map_err(|_| "ai-fail")?;
    let (mut said, mut shows, mut end) = (String::new(), Vec::<(Value, bool)>::new(), "error");
    while let Some(p) = rx.recv().await {
        match p {
            Piece::Text(t) => said.push_str(&t),
            // Two tools may leave the same thing to show: once is enough.
            Piece::Orders(l, ask) => {
                for x in l {
                    if !shows.iter().any(|(y, _)| *y == x) {
                        shows.push((x, ask));
                    }
                }
            }
            Piece::Again => said.clear(),
            Piece::End(how) => end = how,
        }
    }
    match end {
        "ok" | "cut" => Ok((said.replace("**", "").trim().to_string(), shows)),
        _ => Err("ai-fail"),
    }
}

async fn ask(State(app): State<Arc<App>>, _who: Visitor, ip: Option<Extension<ClientIp>>, JsonBody(req): JsonBody<AskReq>) -> ApiResult<Response> {
    let Some(ai) = app.cfg.ai.clone().filter(|_| offered(&app)) else {
        return Err(ApiError::not_found("this site has no AI to ask"));
    };
    let lang = crate::consts::lang_of(&req.lang).ok_or_else(|| ApiError::form(crate::notify::LANG_FORM))?;
    if req.chat.as_deref().is_some_and(|c| !crate::asked::chat_ok(c)) {
        return Err(ApiError::form("chat is 32 hexadecimal digits"));
    }
    let question = req.turns.last().map(|t| crate::messages::clean_text(&t.text)).unwrap_or_default();
    let turns = talk(req.turns)?;
    let now = db::now();
    if let Some(Extension(ClientIp(ip))) = ip {
        if !may_ask(&app, &ip.to_string(), now) {
            return Err(ApiError::rate(format!("at most {DAILY_EACH} answers a day")));
        }
    }
    let kit = Kit::Web(reply_in(lang, &question));
    let system = system(&app, lang, &kit)?;
    let per_day = ai.per_day;
    let (a, chat) = (app.clone(), req.chat.clone());
    let room = app
        .store
        .write(move |c| {
            if !count(c, per_day, now)? {
                return Ok(false);
            }
            if let Some(chat) = &chat {
                crate::asked::keep(&a, c, chat, lang, None, &question, now)?;
            }
            Ok::<_, ApiError>(true)
        })
        .await?;
    if !room {
        return Err(ApiError::rate("the day's answers are used up; try again tomorrow, or write to support"));
    }
    stream(&app, ai, system, turns, req.chat.map(|c| (c, lang)), kit).await
}

// ---------------------------------------------------------------- the help desk's page

/// The help desk itself: the account the configuration names, signed in. An agent token of that
/// account is not enough. To everyone else there is nothing here.
fn only_desk(app: &App, auth: &Auth) -> ApiResult<()> {
    if app.cfg.support.account.as_deref() == Some(auth.address.as_str()) {
        Ok(())
    } else {
        Err(ApiError::not_found("no such endpoint"))
    }
}

async fn desk(State(app): State<Arc<App>>, auth: Auth) -> ApiResult<Json<Value>> {
    only_desk(&app, &auth)?;
    let today = db::now() / 86_400;
    let (asked, input, output): (i64, i64, i64) = app
        .store
        .read(move |c| {
            Ok::<_, ApiError>(
                c.query_row("SELECT asked, input, output FROM ai_days WHERE day = ?", [today], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })
                .optional()?
                .unwrap_or_default(),
            )
        })
        .await?;
    Ok(Json(json!({
        "ai": app.cfg.ai.as_ref().map(|a| json!({
            "model": a.model, "on": app.help.on.load(Ordering::Relaxed), "today": asked, "perDay": a.per_day, "input": input, "output": output,
        })),
        "email": app.cfg.support.email, "mail": app.cfg.support.inbound.is_some(),
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SwitchReq {
    ai: bool,
}

async fn switch(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<SwitchReq>) -> ApiResult<Json<Value>> {
    only_desk(&app, &auth)?;
    app.store
        .write(move |c| {
            c.execute(
                "INSERT OR REPLACE INTO settings (key, value) VALUES ('ai', ?)",
                [if req.ai { "on" } else { "off" }],
            )?;
            Ok::<_, ApiError>(())
        })
        .await?;
    app.help.on.store(req.ai, Ordering::Relaxed);
    desk(State(app), auth).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DraftReq {
    /// A conversation on the site, or a talk by mail (`inbox`).
    id: Option<i64>,
    mail: Option<i64>,
}

/// A reply for the help desk to correct and send. It goes to no one by itself.
async fn draft(State(app): State<Arc<App>>, auth: Auth, JsonBody(req): JsonBody<DraftReq>) -> ApiResult<Response> {
    only_desk(&app, &auth)?;
    let ai = app.cfg.ai.clone().ok_or_else(|| ApiError::not_found("this site has no AI to ask"))?;
    let (a, me) = (app.clone(), auth.address.clone());
    let said = app
        .store
        .read(move |c| match (req.id, req.mail) {
            (Some(id), None) => crate::messages::support_talk(&a, c, id, &me, TURNS_MAX),
            (None, Some(id)) => crate::inbox::said(&a, c, id, TURNS_MAX),
            _ => Err(ApiError::form("name one conversation: id or mail")),
        })
        .await?;
    let mut turns = Vec::new();
    for (mine, text) in said {
        push(&mut turns, if mine { "assistant" } else { "user" }, text);
    }
    if turns.last().is_none_or(|t| t["role"] != "user") {
        return Err(ApiError::form("the last word in this conversation is the help desk's"));
    }
    let system = system(&app, "zh", &Kit::Draft)?;
    let (now, per_day) = (db::now(), ai.per_day);
    if !app.store.write(move |c| Ok::<_, ApiError>(count(c, per_day, now)?)).await? {
        return Err(ApiError::rate("the day's answers are used up"));
    }
    stream(&app, ai, system, turns, None, Kit::Draft).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_reads_as_lines() {
        let html = "<html><nav>no</nav><main class=\"wrap\">\n<h1>买家上手</h1><ol><li><b>1</b><div>付款 &amp; 收货<a href=\"x\">发请求</a></div></li></ol><script>no()</script><p>a &lt; b</p></main><footer>no</footer>";
        assert_eq!(words_of(html), "买家上手\n1\n付款 & 收货 发请求\na < b");
    }

    /// Every language has the pages, with words in them and no markup left.
    #[test]
    fn the_site_s_own_pages() {
        let web = Path::new(env!("CARGO_MANIFEST_DIR")).join("web");
        for l in crate::consts::LANGS {
            let t = read_texts(&web, l).unwrap();
            assert!(
                t.chars().count() > 5000 && t.contains("Eravon") && !t.contains("</p>") && !t.contains("href="),
                "{l}"
            );
        }
    }

    #[test]
    fn the_answer_s_language() {
        let at = "0x3e5a4a407c63849c2b148974357cd4e2daff0100";
        for (page, q, want) in [
            ("ar", at.to_string(), "in Arabic"),
            ("zh", at.to_string(), "用中文"),
            ("en", format!("{at} 到哪了"), "用中文"),
            ("zh", "ما حالة الطلب؟".into(), "in Arabic"),
            ("fr", format!("Où en est {at} ?"), "in French"),
            ("zh", "Where is my order?".into(), "English"),
        ] {
            assert!(reply_in(page, &q).say.contains(want), "{page} {q}");
        }
        // A product's own name in quotes is no slip.
        assert_eq!(slipped("这张订单是「样品明信片」，价格 0.5 USDC，已经结案。"), Some(true));
        assert_eq!(
            slipped("Votre commande « 样品明信片 经济学经典 精装 五册 » est close depuis hier."),
            Some(false)
        );
        assert_eq!(slipped("الطلب"), None);
    }

    #[test]
    fn talk_goes_by_turns() {
        let t = |f: &str, x: &str| Turn {
            from: f.into(),
            text: x.into(),
        };
        let got = talk(vec![t("ai", "你好"), t("me", "一"), t("me", "二"), t("ai", "答"), t("me", "三")]).unwrap();
        assert_eq!(
            got,
            [
                json!({"role": "user", "content": "一\n\n二"}),
                json!({"role": "assistant", "content": "答"}),
                json!({"role": "user", "content": "三"})
            ]
        );
        for bad in [
            vec![],
            vec![t("ai", "x")],
            vec![t("me", "")],
            vec![t("system", "x"), t("me", "y")],
            vec![t("me", &"字".repeat(ASK_MAX + 1))],
        ] {
            assert!(talk(bad).is_err());
        }
    }
}
