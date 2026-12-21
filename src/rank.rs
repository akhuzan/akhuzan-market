//! Ranking and search, akhuzan.rank/1 (spec/rank.md). This file is the whole of it: the
//! server compiles it in, and serves this very text at `/api/rank/source` for anyone to read.
//!
//! Recommended order of items. Each item's score is the sum of
//!
//! - what the account looked at: for every record, its weight, halved every fourteen days,
//!   times 1 when the item is in the same sub-category, 0.5 when only the category matches,
//!   plus 0.4 when it is by the same seller;
//! - the day's rotation: 0 to 0.6, from the item's id and the date, new every day;
//! - a bonus for new listings: 0.3, halved every seven days from the posting time on the board.
//!
//! Order counts, clicks, reviews, deposits and prices play no part, and nothing here can be
//! bought. Once ordered, any eight items in a row hold at most two by one seller.
//!
//! Search needs no dictionary: every word of the query must be a substring of the title or of
//! the category and shop names, or (for words of two or more CJK characters) have six in ten of
//! its adjacent character pairs there. A whole word in the title counts most.
//!
//! Buying agents are ordered by the day's rotation (0 to 1, from the account and the date), plus
//! 1 when the account follows one of the agent's seller keys, plus 0.4 times the decayed weight
//! of the account's records with those seller keys. Order counts, disputes, deposits and markups
//! play no part.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

pub const VERSION: &str = "akhuzan.rank/1";

const DAY: f64 = 86_400_000.0;
const HALF_HIST: f64 = 14.0 * DAY;
const HALF_FRESH: f64 = 7.0 * DAY;
const W_SUB: f64 = 1.0;
const W_CAT: f64 = 0.5;
const W_SELLER: f64 = 0.4;
const ROT_MAX: f64 = 0.6;
const FRESH_MAX: f64 = 0.3;
const WINDOW: usize = 8;
const PER_SELLER: usize = 2;

/// An item as ranking sees it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub seller: String,
    pub category: String,
    pub sub: String,
    pub price: f64,
    /// `YYYY-MM-DDTHH:MM:SSZ`, the posting time on the board.
    pub posted_at: String,
    /// The title in the reader's language.
    pub title: String,
    /// Category name, sub-category name, shop name and the original title, space-separated.
    pub words: String,
}

/// One record of an account: it looked at (weight 1) or saved (weight 3) an item of category
/// `c`, sub-category `b`, seller `s`, at `t` milliseconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub c: String,
    #[serde(default)]
    pub b: String,
    pub s: String,
    pub t: i64,
    #[serde(default)]
    pub w: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The recommended order.
    Local,
    Latest,
    PriceUp,
    PriceDn,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Mode> {
        Some(match s {
            "local" => Mode::Local,
            "latest" => Mode::Latest,
            "priceUp" => Mode::PriceUp,
            "priceDn" => Mode::PriceDn,
            _ => return None,
        })
    }
}

pub struct Ctx<'a> {
    pub mode: Mode,
    pub hist: &'a [Event],
    /// Milliseconds.
    pub now: i64,
    /// `YYYY-MM-DD` (UTC).
    pub day: &'a str,
    pub query: &'a str,
}

/// The day's rotation: FNV-1a of `id:day`, its last three decimal digits as a fraction of
/// `ROT_MAX`.
pub fn rot(id: &str, day: &str) -> f64 {
    let mut x: u32 = 2_166_136_261;
    for u in id.encode_utf16().chain(":".encode_utf16()).chain(day.encode_utf16()) {
        x ^= u32::from(u);
        x = x.wrapping_mul(16_777_619);
    }
    f64::from(x % 1000) / 1000.0 * ROT_MAX
}

/// Each record's weight after decay.
fn decays(hist: &[Event], now: i64) -> Vec<f64> {
    hist.iter()
        .map(|e| 0.5f64.powf((now - e.t) as f64 / HALF_HIST) * if e.w == 0.0 || e.w.is_nan() { 1.0 } else { e.w })
        .collect()
}

fn posted_ms(s: &str) -> Option<i64> {
    crate::db::parse_iso(s).map(|t| t * 1000)
}

pub fn score(it: &Item, ctx: &Ctx, decayed: &[f64]) -> f64 {
    let mut s = rot(&it.id, ctx.day);
    for (e, d) in ctx.hist.iter().zip(decayed) {
        if e.c == it.category {
            s += (if !e.b.is_empty() && e.b == it.sub { W_SUB } else { W_CAT }) * d;
        }
        if e.s == it.seller {
            s += W_SELLER * d;
        }
    }
    if let Some(posted) = posted_ms(&it.posted_at) {
        if posted != 0 && posted <= ctx.now {
            s += FRESH_MAX * 0.5f64.powf((ctx.now - posted) as f64 / HALF_FRESH);
        }
    }
    s
}

/// Keep one seller from crowding: any `WINDOW` items in a row hold at most `PER_SELLER` of
/// theirs; the ones that do not fit move down.
fn spread(list: Vec<&Item>) -> Vec<&Item> {
    fn room(out: &[&Item], seller: &str) -> bool {
        let from = out.len().saturating_sub(WINDOW - 1);
        out[from..].iter().filter(|x| x.seller == seller).count() < PER_SELLER
    }
    let mut out: Vec<&Item> = Vec::with_capacity(list.len());
    let mut wait: Vec<&Item> = Vec::new();
    for it in list {
        if !room(&out, &it.seller) {
            wait.push(it);
            continue;
        }
        out.push(it);
        let mut i = 0;
        while i < wait.len() {
            if room(&out, &wait[i].seller) {
                out.push(wait.remove(i));
                i = 0;
            } else {
                i += 1;
            }
        }
    }
    out.extend(wait);
    out
}

fn norm(s: &str) -> String {
    s.to_lowercase().nfkc().collect()
}

fn is_cjk(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{3040}'..='\u{30ff}' | '\u{ac00}'..='\u{d7af}')
}

/// What separates the words of a query.
fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

/// Adjacent pairs of CJK characters.
fn bigrams(t: &str) -> Vec<String> {
    let cs: Vec<char> = t.chars().collect();
    cs.windows(2).filter(|w| is_cjk(w[0]) && is_cjk(w[1])).map(|w| w.iter().collect()).collect()
}

fn term_score(term: &str, title: &str, words: &str) -> f64 {
    if title.contains(term) {
        return 3.0;
    }
    if words.contains(term) {
        return 1.5;
    }
    let bg = bigrams(term);
    if bg.len() >= 2 {
        let n = bg.len() as f64;
        let in_title = bg.iter().filter(|b| title.contains(b.as_str())).count() as f64 / n;
        if in_title >= 0.6 {
            return 2.0 * in_title;
        }
        let in_all = bg.iter().filter(|b| title.contains(b.as_str()) || words.contains(b.as_str())).count() as f64 / n;
        if in_all >= 0.6 {
            return in_all;
        }
    }
    0.0
}

/// How well an item answers a query; 0 when it does not. Every word has to match.
pub fn matches(it: &Item, query: &str) -> f64 {
    let q = norm(query);
    let terms: Vec<&str> = q.split(is_space).filter(|t| !t.is_empty()).collect();
    if terms.is_empty() {
        return 1.0;
    }
    let (title, words) = (norm(&it.title), norm(&it.words));
    let mut total = 0.0;
    for t in &terms {
        // The 的 of spoken phrases such as 降噪的耳机 does not count as a character.
        let bare = if t.encode_utf16().count() > 2 {
            t.replace('的', "")
        } else {
            (*t).to_string()
        };
        let mut s = term_score(t, &title, &words);
        if !bare.is_empty() && bare != *t {
            s = s.max(term_score(&bare, &title, &words));
        }
        if s == 0.0 {
            return 0.0;
        }
        total += s;
    }
    total / terms.len() as f64
}

fn by_id(a: &Item, b: &Item) -> Ordering {
    a.id.cmp(&b.id)
}

fn desc(a: f64, b: f64) -> Ordering {
    b.partial_cmp(&a).unwrap_or(Ordering::Equal)
}

/// The items in order. With a query, only those that match it.
pub fn rank<'a>(items: &[&'a Item], ctx: &Ctx) -> Vec<&'a Item> {
    let mut rel: Option<HashMap<&str, f64>> = None;
    let mut list: Vec<&Item> = items.to_vec();
    if !ctx.query.is_empty() {
        let mut m = HashMap::new();
        list.retain(|it| {
            let r = matches(it, ctx.query);
            if r > 0.0 {
                m.insert(it.id.as_str(), r);
            }
            r > 0.0
        });
        rel = Some(m);
    }
    match ctx.mode {
        Mode::Latest => {
            list.sort_by(|a, b| b.posted_at.cmp(&a.posted_at).then_with(|| by_id(a, b)));
            return list;
        }
        Mode::PriceUp => {
            list.sort_by(|a, b| a.price.partial_cmp(&b.price).unwrap_or(Ordering::Equal).then_with(|| by_id(a, b)));
            return list;
        }
        Mode::PriceDn => {
            list.sort_by(|a, b| desc(a.price, b.price).then_with(|| by_id(a, b)));
            return list;
        }
        Mode::Local => {}
    }
    let decayed = decays(ctx.hist, ctx.now);
    // With a query, relevance comes first in steps of a half; within a step, the score.
    let mut scored: Vec<(&Item, f64, f64)> = list
        .into_iter()
        .map(|it| {
            let r = rel.as_ref().map_or(0.0, |m| (m[it.id.as_str()] * 2.0 + 0.5).floor() / 2.0);
            (it, score(it, ctx, &decayed), r)
        })
        .collect();
    scored.sort_by(|a, b| desc(a.2, b.2).then_with(|| desc(a.1, b.1)).then_with(|| by_id(a.0, b.0)));
    let ordered: Vec<&Item> = scored.into_iter().map(|x| x.0).collect();
    if rel.is_some() {
        ordered
    } else {
        spread(ordered)
    }
}

/// Items like this one: other sellers' in the same sub-category first, then in the same
/// category, then the rest of the category, then the whole market; each part in recommended
/// order.
pub fn similar<'a>(item: &Item, items: &[&'a Item], ctx: &Ctx, n: usize) -> Vec<&'a Item> {
    let n = if n == 0 { 10 } else { n };
    let others: Vec<&Item> = items.iter().copied().filter(|x| x.id != item.id).collect();
    let tiers: [&dyn Fn(&Item) -> bool; 4] = [
        &|x| x.sub == item.sub && x.category == item.category && x.seller != item.seller,
        &|x| x.category == item.category && x.seller != item.seller,
        &|x| x.category == item.category,
        &|_| true,
    ];
    let inner = Ctx {
        mode: Mode::Local,
        hist: ctx.hist,
        now: ctx.now,
        day: ctx.day,
        query: "",
    };
    let mut out: Vec<&Item> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for f in tiers {
        let part: Vec<&Item> = others.iter().copied().filter(|y| f(y) && !seen.contains(y.id.as_str())).collect();
        for x in rank(&part, &inner) {
            out.push(x);
            seen.insert(x.id.as_str());
            if out.len() >= n {
                return out;
            }
        }
        // Enough from the nearer parts: go no further out.
        if out.len() >= 4 {
            break;
        }
    }
    out
}

/// A buying agent as ranking sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct Agent {
    pub account: String,
    pub platforms: Vec<String>,
    /// The seller keys bound to the account.
    pub sellers: Vec<String>,
    /// Takes orders delivered inside China.
    pub home: bool,
    /// The countries it ships to, ISO 3166-1 alpha-2.
    pub ship_to: Vec<String>,
}

pub struct AgentCtx<'a> {
    pub day: &'a str,
    pub now: i64,
    /// Only agents that take every one of these platforms.
    pub platforms: &'a [String],
    /// Where the goods go: `CN` keeps the agents that take domestic orders, another country
    /// those that ship there.
    pub country: Option<&'a str>,
    /// The list page's filter: `home` or `abroad`.
    pub scope: Option<&'a str>,
    /// The seller keys the account follows.
    pub follow: &'a [String],
    pub hist: &'a [Event],
}

pub fn rank_agents<'a>(agents: &'a [Agent], c: &AgentCtx) -> Vec<&'a Agent> {
    let follow: HashSet<&str> = c.follow.iter().map(String::as_str).collect();
    let country = c.country.filter(|s| !s.is_empty());
    let scope = c.scope.filter(|s| !s.is_empty());
    let mut list: Vec<(f64, &Agent)> = agents
        .iter()
        .filter(|a| {
            c.platforms.iter().all(|p| a.platforms.contains(p))
                && country.is_none_or(|k| if k == "CN" { a.home } else { a.ship_to.iter().any(|t| t == k) })
                && scope.is_none_or(|k| if k == "home" { a.home } else { !a.ship_to.is_empty() })
        })
        .map(|a| {
            let mut s = rot(&a.account, c.day) / ROT_MAX;
            let mine: HashSet<&str> = a.sellers.iter().map(String::as_str).collect();
            if mine.iter().any(|k| follow.contains(k)) {
                s += 1.0;
            }
            for e in c.hist {
                if mine.contains(e.s.as_str()) {
                    s += W_SELLER * 0.5f64.powf((c.now - e.t) as f64 / HALF_HIST) * if e.w == 0.0 || e.w.is_nan() { 1.0 } else { e.w };
                }
            }
            (s, a)
        })
        .collect();
    list.sort_by(|x, y| desc(x.0, y.0).then_with(|| x.1.account.cmp(&y.1.account)));
    list.into_iter().map(|x| x.1).collect()
}
