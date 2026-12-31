//! The public terms at the head of a delivery note (spec §5.8): everything a shop or a buying
//! agent has declared in public that bears on one posting, written out in one fixed form, so
//! that it goes on chain with the terms and a judge reads the same words the buyer did.
//!
//! The text is made here and nowhere else, from two things only: the market block of the
//! posting, and what the account has declared. The sell page and an AI agent both ask for it.
use axum::extract::State;
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use crate::app::App;
use crate::auth::Actor;
use crate::error::{ApiError, ApiResult, JsonBody};
use crate::listing::{self, Freight, MarketBlock, Rate};
use crate::{agents, desk, shop};

/// The first line of the public terms, and of what the seller adds after them; Chinese, English.
pub const HEAD: [&str; 2] = ["【公开条款】", "[Public terms]"];
/// The same heading where the note is a private quote's and stays off the chain.
pub const HELD: [&str; 2] = ["【约定条款】", "[Agreed terms]"];
pub const OWN: [&str; 2] = ["【补充说明】", "[Additional notes]"];
/// Headings of this form and of the earlier one, which nobody's own words may start a line with.
const HEADINGS: [&str; 10] = [
    HEAD[0],
    HEAD[1],
    HELD[0],
    HELD[1],
    "【隐私条款】",
    "[Privacy terms]",
    OWN[0],
    OWN[1],
    "【店铺条款】",
    "[Shop terms]",
];
/// Places written out by name; with more, the first few and the count.
const NAMED_MAX: usize = 20;
/// Most postings asked about at once: one package's drafts.
const BLOCKS_MAX: usize = 64;
const BLOCK_BYTES_MAX: usize = 16 * 1024;

pub fn routes() -> Router<Arc<App>> {
    Router::new().route("/me/public-terms", post(write))
}

/// What an account has declared in public.
#[derive(Clone, Debug, Default)]
pub struct Declared {
    pub shop: Option<shop::Terms>,
    pub agent: Option<(agents::Declaration, desk::Terms)>,
}

pub fn declared(c: &rusqlite::Connection, account: &str) -> rusqlite::Result<Declared> {
    Ok(Declared {
        shop: shop::terms_of(c, account)?,
        agent: match agents::load(c, account)? {
            Some(d) => Some((d, desk::load(c, account)?)),
            None => None,
        },
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WriteReq {
    /// Each a goods text: its first line and the market block are what is read.
    goods: Vec<String>,
    /// The language the terms are written in: `zh` or `en`.
    lang: String,
    /// Shop terms not saved yet, to see how they will read; without it, the saved ones.
    #[serde(default)]
    shop: Option<shop::Terms>,
    /// For a private quote (spec §5.5.1): the terms go into the goods text, under a heading of
    /// their own, and `clause` is the whole of the delivery note.
    #[serde(default)]
    private: bool,
}

/// `{goods, lang}` → `{head, own, texts}`: the public terms of each posting, and the two headings.
async fn write(State(app): State<Arc<App>>, Actor(auth): Actor, JsonBody(req): JsonBody<WriteReq>) -> ApiResult<Json<Value>> {
    let zh = match req.lang.as_str() {
        "zh" => true,
        "en" => false,
        _ => return Err(ApiError::form("lang is zh or en")),
    };
    if req.goods.is_empty() || req.goods.len() > BLOCKS_MAX || req.goods.iter().any(|g| g.len() > BLOCK_BYTES_MAX) {
        return Err(ApiError::form(format!("goods is 1 to {BLOCKS_MAX} texts with a market block")));
    }
    let blocks: Vec<MarketBlock> = req
        .goods
        .iter()
        .map(|g| listing::market_block(g).map_err(|_| ApiError::form("a goods text carries no valid market block")))
        .collect::<ApiResult<_>>()?;
    let me = auth.address.clone();
    let mut said = app.store.read(move |c| Ok::<_, ApiError>(declared(c, &me)?)).await?;
    if let Some(t) = req.shop {
        said.shop = Some(t.checked()?);
    }
    if blocks.iter().any(goes_back) && !said.shop.as_ref().is_some_and(shop::Terms::timed) {
        return Err(ApiError::form(
            "the return policy comes first: give, send and check days in the shop's terms (set on the site, under the shop or the buying agent)",
        ));
    }
    let k = usize::from(!zh);
    let head = if req.private { HELD[k] } else { HEAD[k] };
    let texts: Vec<String> = blocks
        .iter()
        .map(|b| text(b, &said, zh))
        .map(|t| t.strip_prefix(HEAD[k]).map(|rest| format!("{head}{rest}")).unwrap_or(t))
        .collect();
    let mut out = json!({"head": head, "own": OWN[k], "texts": texts});
    if req.private {
        out["clause"] = json!(crate::originals::CLAUSES[k]);
    }
    Ok(Json(out))
}

/// The heading of the seller's own words in a delivery note.
pub fn own_heading(zh: bool) -> &'static str {
    OWN[usize::from(!zh)]
}

/// The form the note had before there were public terms, by language: its heading, then the two
/// lines on import duties that stood outside it.
const EARLIER: [[&str; 3]; 2] = [
    ["【店铺条款】", "寄往境外的进口关税由买家承担。", "进口关税已含在价格内，由卖家承担。"],
    [
        "[Shop terms]",
        "Import duties outside the country of dispatch are paid by the buyer.",
        "Import duties are included in the price and paid by the seller.",
    ],
];

/// A delivery note without the line of windows Eravon opens it with.
fn past_windows(note: &str) -> &str {
    let (first, rest) = note.split_once("\n\n").unwrap_or((note, ""));
    let zh = first.contains("内交付 · 交付后 ") && first.ends_with("内确认");
    let en = first.starts_with("Delivery within ") && first.contains(" · confirmation within ") && first.ends_with(" of delivery");
    if !first.contains('\n') && (zh || en) {
        rest
    } else {
        note
    }
}

/// What the seller wrote into a delivery note themselves: past the windows and the public terms.
pub fn own_words_of(note: &str) -> String {
    let s = past_windows(note);
    let at = |h: &str| {
        if s.starts_with(h) {
            Some(0)
        } else {
            s.find(&format!("\n{h}")).map(|i| i + 1)
        }
    };
    for o in OWN {
        if let Some(i) = at(&format!("{o}\n")) {
            return s[i + o.len() + 1..].trim().to_string();
        }
    }
    if HEAD.iter().any(|h| at(h).is_some()) {
        return String::new();
    }
    let mut o = s;
    for [h, ..] in EARLIER {
        if let Some(i) = o.rfind(h).filter(|i| *i == 0 || o.as_bytes()[i - 1] == b'\n') {
            o = &o[..i];
        }
    }
    let duties: Vec<&str> = EARLIER.iter().flatten().copied().collect();
    o.split('\n').filter(|l| !duties.contains(l)).collect::<Vec<_>>().join("\n").trim().to_string()
}

/// A delivery note without its windows and the two lines written from the freight: what a review
/// looks at (spec §六).
pub fn without_freight(note: &str) -> String {
    let lines = past_windows(note).split('\n').filter(|l| {
        !["寄送：", "进口税费：", "进口关税：", "Shipping: ", "Import taxes: ", "Import duties: "]
            .iter()
            .any(|k| l.starts_with(k))
    });
    lines.collect::<Vec<_>>().join("\n").trim().to_string()
}

/// The public terms of a private quote, which stand in its goods text under a heading of their own.
pub fn held(b: &MarketBlock, said: &Declared, zh: bool) -> String {
    let (t, k) = (text(b, said, zh), usize::from(!zh));
    t.strip_prefix(HEAD[k]).map(|rest| format!("{}{rest}", HELD[k])).unwrap_or(t)
}

/// Whether what a posting sells can be sent back. A freight order carries goods another order
/// sold: they go back under that one.
fn goes_back(b: &MarketBlock) -> bool {
    b.physical() && b.ship.as_ref().is_none_or(|x| x.stage != "freight")
}

/// The public terms of one posting; empty when nothing declared bears on it.
pub fn text(b: &MarketBlock, said: &Declared, zh: bool) -> String {
    let lines = lines(b, said, zh);
    if lines.is_empty() {
        return String::new();
    }
    let colon = if zh { "：" } else { ": " };
    let body: Vec<String> = lines.iter().map(|(k, v)| format!("{k}{colon}{v}")).collect();
    format!("{}\n{}", HEAD[usize::from(!zh)], body.join("\n"))
}

fn lines(b: &MarketBlock, said: &Declared, zh: bool) -> Vec<(&'static str, String)> {
    let t = |z: &'static str, e: &'static str| if zh { z } else { e };
    let mut out: Vec<(&'static str, String)> = Vec::new();
    if let Some(f) = &b.freight {
        out.push((t("寄送", "Shipping"), sending(b.ship_from.as_deref(), f, zh)));
        // A price that stays in the country it is sent from has no import taxes to speak of.
        if let Some(d) = f.duty.as_ref().filter(|_| b.goes_abroad()) {
            let abroad = t("寄往境外的，", "outside the country of dispatch, ");
            out.push((t("进口税费", "Import taxes"), format!("{abroad}{}", taxes(d == "paid", false, zh))));
            if let Some(n) = f.duty_note.as_ref().map(|n| own_words(n, zh)).filter(|n| !n.is_empty()) {
                out.push((t("卖家的税费说明", "Seller's note on taxes"), ended(n, zh)));
            }
        }
    }
    // A quote that says where it sends within `serves` is a shop's own offer to one buyer; any
    // other physical quote is a buying agent's.
    let agent = said.agent.as_ref().filter(|_| b.quote.is_some() && b.physical() && b.freight.is_none());
    if let Some((d, terms)) = agent {
        agent_lines(b, d, terms, zh, &mut out);
    }
    if !b.proofs.is_empty() {
        let names: Vec<&str> = b.proofs.iter().map(|p| proof(p, zh)).collect();
        out.push((t("交付凭证", "Proof handed over"), names.join(t("、", ", ")) + t("。", ".")));
    }
    if goes_back(b) {
        return_lines(&said.shop.clone().unwrap_or_default(), agent.is_some() && b.source.is_some(), zh, &mut out);
    }
    if let Some(words) = said.shop.as_ref().map(|s| own_words(&s.words, zh)).filter(|w| !w.is_empty()) {
        out.push((t("其他条款", "Other terms"), ended(words, zh)));
    }
    if let Some(r) = b.ruling {
        out.push((
            t("判决书", "Judgment"),
            match (r, zh) {
                ("digest", true) => "只公布哈希摘要，买卖双方开案即为同意。",
                ("digest", false) => "published as its hash only; both sides agree to it when the case opens.",
                (_, true) => "买家在裁决前提出的，只公布哈希摘要，卖家同意。",
                (_, false) => "published as its hash only if the buyer asks for it before the ruling; the seller agrees.",
            }
            .into(),
        ));
    }
    out
}

fn sending(from: Option<&str>, f: &Freight, zh: bool) -> String {
    let named: Vec<&str> = f.serves.iter().map(String::as_str).filter(|c| *c != "*").collect();
    let rest = f.serves.iter().any(|c| c == "*");
    let mut to = places(&named, zh);
    if rest {
        to = match (named.is_empty(), zh) {
            (true, true) => "各地".into(),
            (true, false) => "everywhere".into(),
            (false, true) => format!("{to}及其余所有地区"),
            (false, false) => format!("{to} and everywhere else"),
        };
    }
    let mut s = match (from, zh) {
        (Some(p), true) => format!("从{}寄往{to}", place(p, true)),
        (None, true) => format!("寄往{to}"),
        (Some(p), false) => format!("from {} to {to}", place(p, false)),
        (None, false) => format!("to {to}"),
    };
    s += &match (f.postage == "0", zh) {
        (true, true) => "，包邮。".into(),
        (true, false) => ", free of charge.".into(),
        (false, true) => format!("，运费 {} USDC 已含在价格内。", f.postage),
        (false, false) => format!(", freight of {} USDC included in the price.", f.postage),
    };
    if f.ask {
        s += if zh { "其他地区先询价。" } else { " Ask first for other places." };
    }
    s
}

/// Who pays the destination's import taxes, and so who looks them up. The site states neither a
/// rate nor an exemption: those are the paying side's to find out.
fn taxes(paid: bool, agent: bool, zh: bool) -> String {
    let who = match (agent, zh) {
        (true, true) => "代购",
        (false, true) => "卖家",
        (true, false) => "agent",
        (false, false) => "seller",
    };
    match (paid, zh) {
        (true, true) => format!("目的国的关税、进口增值税与清关手续费已含在价格内，由{who}查询并支付。实际税费高于预估的，由{who}承担。"),
        (false, true) => "目的国的关税、进口增值税与清关手续费由买家承担。税率与免税额度由买家自行向当地海关查询。".into(),
        (true, false) => format!("the destination's customs duty, import VAT and clearance fees are included in the price. The {who} looks them up and pays them, and bears whatever they come to above the estimate."),
        (false, false) => "the destination's customs duty, import VAT and clearance fees are paid by the buyer, who checks the rates and exemptions with the local customs.".into(),
    }
}

/// How the line on import duties read before it named every tax. A posting already on chain
/// carries it, and is reviewed under the same key as before.
const EARLIER_DUTIES: [&str; 4] = [
    "进口关税：寄往境外的，已含在价格内，由卖家承担。",
    "进口关税：寄往境外的，由买家承担。",
    "Import duties: outside the country of dispatch, included in the price and paid by the seller.",
    "Import duties: outside the country of dispatch, paid by the buyer.",
];

fn agent_lines(b: &MarketBlock, d: &agents::Declaration, terms: &desk::Terms, zh: bool, out: &mut Vec<(&'static str, String)>) {
    let t = |z: &'static str, e: &'static str| if zh { z } else { e };
    if b.source.is_some() {
        let fee = terms.fee.as_ref().map(|f| {
            let pct = percent(f.bps);
            match (&f.min, zh, f.bps) {
                (Some(m), true, 0) => format!("每单加价 {m} 元。"),
                (Some(m), false, 0) => format!("¥{m} an order."),
                (Some(m), true, _) => format!("平台标价的 {pct}%，每单最低加价 {m} 元。"),
                (Some(m), false, _) => format!("{pct}% of the platform’s price, with a minimum markup of ¥{m} an order."),
                (None, true, _) => format!("平台标价的 {pct}%。"),
                (None, false, _) => format!("{pct}% of the platform’s price."),
            }
        });
        let rule = own_words(&d.rule, zh);
        let all: Vec<String> = fee.into_iter().chain((!rule.is_empty()).then(|| ended(rule, zh))).collect();
        if !all.is_empty() {
            out.push((t("代购加价", "Agent’s markup"), all.join(t("", " "))));
        }
    }
    let Some(s) = &b.ship else { return };
    match s.stage.as_str() {
        "goods" => {
            let days = s.storage.unwrap_or_default();
            out.push((
                t("放款与仓储", "Release and storage"),
                if zh {
                    format!("货款在海外签收后结清。商品入库后享 {days} 天免费仓储，买家申请合箱后按下列运价开运费单。代购已按该运价开出运费单，买家逾免费仓储期仍未付款的，按入库视为交付。")
                } else {
                    format!("the price is released after delivery abroad. Goods in the warehouse have {days} days of free storage; the buyer asks for them to be packed, and the freight order is priced at the rate below. If the buyer leaves a freight order opened at that rate unpaid past the free storage, arrival in the warehouse counts as delivery.")
                },
            ));
            if let Some(r) = &s.rate {
                out.push((t("约定运价", "Agreed freight rate"), rate(r, zh)));
            }
        }
        "freight" => out.push((
            t("寄出", "Dispatch"),
            t(
                "合箱后寄出，运单号在案内消息中提供；包裹签收后提交交付。",
                "sent after packing; the tracking number is given in the case messages, and delivery is submitted once the parcel is signed for.",
            )
            .into(),
        )),
        _ => out.push((
            t("寄送", "Shipping"),
            match (&s.freight, zh) {
                (Some(f), true) => format!("寄往{}，国际运费 {f} 元已含在价格内。", place(&s.to, true)),
                (Some(f), false) => format!("to {}, international freight of ¥{f} included in the price.", place(&s.to, false)),
                (None, true) => format!("寄往{}。", place(&s.to, true)),
                (None, false) => format!("to {}.", place(&s.to, false)),
            },
        )),
    }
    let channel = s.rate.as_ref().map(|r| r.channel.as_str());
    let transit: Vec<String> = terms
        .rates
        .iter()
        .filter(|r| r.to.contains(&s.to) && channel.is_none_or(|c| c == r.rate.channel))
        .filter_map(|r| r.days.map(|[a, z]| (channel_name(&r.rate.channel, zh), a, z)))
        .map(|(c, a, z)| match (a == z, zh) {
            (true, true) => format!("{c}约 {a} 天"),
            (false, true) => format!("{c}约 {a} 至 {z} 天"),
            (true, false) => format!("{c} about {a} days"),
            (false, false) => format!("{c} about {a} to {z} days"),
        })
        .collect();
    if !transit.is_empty() {
        out.push((
            t("时效", "Transit"),
            if zh {
                format!("寄出后{}。", transit.join("，"))
            } else {
                format!("after dispatch, {}.", transit.join(", "))
            },
        ));
    }
    if s.stage != "goods" {
        out.push((t("进口税费", "Import taxes"), taxes(s.duty_paid, true, zh)));
        if let Some(n) = s.duty_note.as_ref().map(|n| own_words(n, zh)).filter(|n| !n.is_empty()) {
            out.push((t("代购的税费说明", "Agent's note on taxes"), ended(n, zh)));
        }
    }
    if let Some(f) = d.ship.as_ref().map(|x| own_words(&x.forwarder, zh)).filter(|f| !f.is_empty()) {
        out.push((t("合作转运", "Forwarder"), ended(f, zh)));
    }
    let mut bans: Vec<&desk::Ban> = terms.banned.iter().filter(|x| x.to.is_empty() || x.to.contains(&s.to)).collect();
    // What this destination bars first, then what no parcel may hold.
    bans.sort_by_key(|x| x.to.is_empty());
    let bans: Vec<String> = bans.iter().map(|x| own_words(&x.text, zh)).filter(|x| !x.is_empty()).collect();
    if !bans.is_empty() {
        out.push((t("禁寄物品", "Not sent"), ended(bans.join(t("；", "; ")), zh)));
    }
}

/// What a posting's terms promise of returns, as `returns` holds the two sides to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Promise {
    /// Days for the return address, for sending the goods back, for checking and refunding.
    pub give: u32,
    pub send: u32,
    pub check: u32,
    /// Days from delivery for a return without a reason; 0: none promised.
    pub days: u32,
    /// The buyer may send goods straight back to the platform's shop.
    pub platform: bool,
}

impl Default for Promise {
    /// Terms that name no times are held to the covenant's.
    fn default() -> Promise {
        let (give, send, check) = COVENANT;
        Promise {
            give,
            send,
            check,
            days: 0,
            platform: false,
        }
    }
}

/// The covenant's own days for a return once the order is in dispute (section 9, article 11):
/// address, sending, checking.
pub const COVENANT: (u32, u32, u32) = (3, 7, 3);

const GOING_BACK: [&str; 2] = ["退货：", "Returns: "];
const NO_REASON: [&str; 2] = ["无理由退货：签收后 ", "Returns without a reason: within "];
const TO_PLATFORM: [&str; 2] = ["寄回原平台：", "Back to the platform: "];

/// Read back from the lines this module wrote into a delivery note or a private goods text.
pub fn promise(text: &str) -> Promise {
    let mut out = Promise::default();
    let own = |l: &str| OWN.contains(&l);
    for l in text.lines().skip_while(|l| !HEAD.contains(l) && !HELD.contains(l)).take_while(|l| !own(l)) {
        if let Some(d) = NO_REASON.iter().find_map(|h| l.strip_prefix(h)).and_then(|r| r.split(' ').next()) {
            out.days = d.parse().unwrap_or(0);
        }
        if let Some(r) = GOING_BACK.iter().find_map(|h| l.strip_prefix(h)) {
            let mut n = r.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse::<u32>().ok());
            if let (Some(a), Some(b), Some(c)) = (n.next(), n.next(), n.next()) {
                (out.give, out.send, out.check) = (a, b, c);
            }
        }
        out.platform |= TO_PLATFORM.iter().any(|h| l.starts_with(h));
    }
    out
}

/// How goods go back (spec §5.14). Written for every posting of goods, by a shop that has set
/// nothing too; a promise it does not make is not mentioned.
fn return_lines(s: &shop::Terms, agent: bool, zh: bool, out: &mut Vec<(&'static str, String)>) {
    let t = |z: &'static str, e: &'static str| if zh { z } else { e };
    let who = |w: &str| match (w == "buyer", zh) {
        (true, true) => "买家",
        (false, true) => "卖家",
        (true, false) => "the buyer",
        (false, false) => "the seller",
    };
    let (a, b, c) = if s.timed() { (s.give, s.send, s.check) } else { COVENANT };
    out.push((
        t("退货", "Returns"),
        if zh {
            format!("买家在确认期限内提出，卖家在 {a} 天内于案内消息中提供退货地址；买家收到地址后 {b} 天内寄出，卖家收到退货后 {c} 天内核对并退款。只退一部分的，卖家在 {a} 天内答复，双方同意后 {c} 天内发出和解。退回途中丢失或损坏的，由买家承担。进入争议后，退货的期限以圣山契约行会的约法为准。")
        } else {
            format!("the buyer asks before the time to confirm runs out, and the seller gives a return address in the case messages within {a} days; the buyer sends the goods within {b} days of the address, and the seller checks and refunds within {c} days of receiving them. For a partial refund, the seller answers within {a} days and sends the settlement within {c} days of both agreeing. Loss or damage on the way back is the buyer’s. In a dispute, the times for a return are those of the Akhuzan covenant.")
        },
    ));
    out.push((
        t("商品与描述不符", "Goods not as described"),
        if zh {
            format!("买家寄回后全额退款，寄回运费由{}承担。", who(&s.fault))
        } else {
            format!("refunded in full after the buyer sends them back; {} pays the return freight.", who(&s.fault))
        },
    ));
    if s.days > 0 {
        let d = s.days;
        let back = match (agent, s.full, zh) {
            (false, _, _) => "",
            (true, true, true) => "退还全部货款。",
            (true, true, false) => " The whole price is refunded.",
            (true, false, true) => "退款为原平台实际退回的金额，代购加价与已付运费不退。",
            (true, false, false) => " The refund is what the platform gives back; the agent’s markup and freight already paid are kept.",
        };
        out.push((
            t("无理由退货", "Returns without a reason"),
            if zh {
                format!("签收后 {d} 天内，寄回运费由{}承担。{back}", who(&s.freight))
            } else {
                format!("within {d} days of delivery; {} pays the return freight.{back}", who(&s.freight))
            },
        ));
    }
    if agent && s.platform {
        out.push((
            t("寄回原平台", "Back to the platform"),
            t(
                "买家可以把商品直接寄给原平台的商家，代购收到原平台的退款后退款。",
                "the buyer may send the goods straight to the platform’s shop; the agent refunds once the platform has refunded it.",
            )
            .into(),
        ));
    }
    if let Some(k) = &s.keep {
        out.push((
            t("免寄回", "No need to send back"),
            if zh {
                format!("价格低于 {k} USDC 的商品。")
            } else {
                format!("goods priced below {k} USDC.")
            },
        ));
    }
}

/// Someone's own words on one line of the form: their lines joined, and no heading of the form
/// among them.
fn own_words(s: &str, zh: bool) -> String {
    let mut out = String::new();
    for l in s.lines() {
        let mut l = l.trim();
        while let Some(h) = HEADINGS.iter().find(|h| l.starts_with(**h)) {
            l = l[h.len()..].trim_start();
        }
        if l.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push_str(match (out.ends_with(['。', '.', '！', '!', '？', '?', '；', ';']), zh) {
                (true, true) => "",
                (true, false) => " ",
                (false, true) => "；",
                (false, false) => "; ",
            });
        }
        out.push_str(l);
    }
    out
}

/// Closed with a full stop, unless it already ends a sentence.
fn ended(mut s: String, zh: bool) -> String {
    if !s.ends_with(['。', '.', '！', '!', '？', '?', '；', ';']) {
        s.push(if zh { '。' } else { '.' });
    }
    s
}

fn percent(bps: u32) -> String {
    let s = format!("{}.{:02}", bps / 100, bps % 100);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn kilos(g: u32) -> String {
    let s = format!("{}.{:03}", g / 1000, g % 1000);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn rate(r: &Rate, zh: bool) -> String {
    let c = channel_name(&r.channel, zh);
    let (first, step) = (kilos(r.first), kilos(r.step));
    let mut s = if zh {
        format!("{c}，首重 {first} 千克 {} USDC，续重每 {step} 千克 {} USDC", r.first_price, r.step_price)
    } else {
        format!(
            "{c}, {} USDC for the first {first} kg, then {} USDC for each {step} kg",
            r.first_price, r.step_price
        )
    };
    if let Some(v) = r.volume {
        s += &if zh {
            format!("，实重与体积重（长×宽×高÷{v}）取大")
        } else {
            format!(", on the larger of actual and volumetric weight (L×W×H÷{v})")
        };
    }
    if let Some(u) = &r.until {
        s += &if zh { format!("，{u} 前有效") } else { format!(", valid until {u}") };
    }
    s + if zh { "。" } else { "." }
}

fn channel_name(c: &str, zh: bool) -> &'static str {
    match (c, zh) {
        ("post", true) => "邮政小包与 EMS",
        ("post", false) => "postal parcels and EMS",
        ("express", true) => "国际快递",
        ("express", false) => "international express",
        (_, true) => "专线与集运",
        (_, false) => "dedicated lines and consolidators",
    }
}

fn proof(p: &str, zh: bool) -> &'static str {
    match (p, zh) {
        ("waybill", true) => "运单号",
        ("waybill", false) => "waybill number",
        ("invoice", true) => "发票",
        ("invoice", false) => "invoice",
        ("serial", true) => "序列号",
        ("serial", false) => "serial number",
        (_, true) => "留证记录",
        (_, false) => "evidence record",
    }
}

fn places(codes: &[&str], zh: bool) -> String {
    let sep = if zh { "、" } else { ", " };
    let names = |l: &[&str]| l.iter().map(|c| place(c, zh)).collect::<Vec<_>>().join(sep);
    if codes.len() <= NAMED_MAX {
        return names(codes);
    }
    let some = names(&codes[..NAMED_MAX]);
    if zh {
        format!("{some}等 {} 地（全部见商品说明标记块的 serves 一行）", codes.len())
    } else {
        format!(
            "{some} and others, {} places in all (listed on the serves line of the block in the goods text)",
            codes.len()
        )
    }
}

/// A place by its code, in Chinese or English; the code itself when it has no name here.
pub fn place(code: &str, zh: bool) -> String {
    static NAMES: OnceLock<HashMap<&'static str, (&'static str, &'static str)>> = OnceLock::new();
    let names = NAMES.get_or_init(|| {
        include_str!("place-names.tsv")
            .lines()
            .filter_map(|l| {
                let mut f = l.split('\t');
                Some((f.next()?, (f.next()?, f.next()?)))
            })
            .collect()
    });
    names.get(code).map_or(code, |(z, e)| if zh { z } else { e }).to_string()
}

/// A delivery text without the lines a review does not read: places, freight and who pays the
/// duties, when they are exactly what the posting's own block makes them. They follow the
/// figures of the block, which a review leaves out too (`listing::plain_goods`).
pub fn plain_delivery(text: &str, b: &MarketBlock) -> String {
    let Some(f) = &b.freight else { return text.to_string() };
    let mut made = Vec::new();
    for zh in [true, false] {
        let alone = MarketBlock {
            proofs: Vec::new(),
            quote: None,
            freight: Some(f.clone()),
            ..b.clone()
        };
        let colon = if zh { "：" } else { ": " };
        made.extend(lines(&alone, &Declared::default(), zh).into_iter().map(|(k, v)| format!("{k}{colon}{v}")));
    }
    made.extend(EARLIER_DUTIES.map(str::to_string));
    text.split('\n').filter(|l| !made.iter().any(|m| m == l)).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(body: &str) -> MarketBlock {
        listing::market_block(&format!("帆布鞋\n\n```akhuzan.market/1\nitem abcdefgh12\n{body}\n```")).unwrap()
    }

    fn said() -> Declared {
        Declared {
            shop: Some(
                serde_json::from_value(
                    json!({"days": 7, "freight": "buyer", "fault": "seller", "keep": "20", "words": "保修一年。\n【补充说明】凭订单号联系"}),
                )
                .unwrap(),
            ),
            agent: Some((
                agents::Declaration {
                    account: "0x00".into(),
                    platforms: vec!["jd".into()],
                    rule: "满 2000 元按 7%".into(),
                    proofs: vec!["waybill".into()],
                    home: true,
                    ship: Some(
                        serde_json::from_value(json!({"to": ["JP", "AU"], "channels": ["express", "line"], "forwarder": "杭州自营集运仓", "merge": true, "storage": 30}))
                            .unwrap(),
                    ),
                    cap: None,
                    key: String::new(),
                    updated_at: 0,
                },
                serde_json::from_value(json!({
                    "paused": false, "fee": {"bps": 850, "min": "20"},
                    "rates": [
                        {"to": ["JP"], "rate": {"channel": "express", "first": 500, "firstPrice": "12", "step": 500, "stepPrice": "4.5", "volume": 6000}, "days": [4, 7]},
                        {"to": ["JP", "AU"], "rate": {"channel": "line", "first": 1000, "firstPrice": "15", "step": 500, "stepPrice": "4"}, "days": [12, 20]}
                    ],
                    "banned": [{"to": [], "text": "单独的锂电池\n喷雾"}, {"to": ["AU"], "text": "木制品"}, {"to": ["JP"], "text": "肉类制品"}]
                }))
                .unwrap(),
            )),
        }
    }

    #[test]
    fn a_shop_item_says_what_the_shop_declared() {
        let b = block("category apparel/shoes\nship-from CN-GD\nserves JP KR\npostage 6\nelsewhere ask\nduty buyer");
        assert_eq!(
            text(&b, &said(), true),
            "【公开条款】\n寄送：从广东寄往日本、韩国，运费 6 USDC 已含在价格内。其他地区先询价。\n进口税费：寄往境外的，目的国的关税、进口增值税与清关手续费由买家承担。税率与免税额度由买家自行向当地海关查询。\n退货：买家在确认期限内提出，卖家在 3 天内于案内消息中提供退货地址；买家收到地址后 7 天内寄出，卖家收到退货后 3 天内核对并退款。只退一部分的，卖家在 3 天内答复，双方同意后 3 天内发出和解。退回途中丢失或损坏的，由买家承担。进入争议后，退货的期限以圣山契约行会的约法为准。\n商品与描述不符：买家寄回后全额退款，寄回运费由卖家承担。\n无理由退货：签收后 7 天内，寄回运费由买家承担。\n免寄回：价格低于 20 USDC 的商品。\n其他条款：保修一年。凭订单号联系。"
        );
        assert!(text(&b, &said(), false).starts_with(
            "[Public terms]\nShipping: from Guangdong to Japan, South Korea, freight of 6 USDC included in the price. Ask first for other places.\nImport taxes: outside the country of dispatch, the destination's customs duty"
        ));
        let near = text(&block("category apparel/shoes\nship-from CN-GD\nserves CN CN-XJ\nduty buyer"), &said(), true);
        assert!(near.contains("寄往中国境内、新疆，包邮。") && !near.contains("进口税费"), "{near}");
        // Nothing declared: goods still say how they go back, and not that a promise is missing.
        assert_eq!(
            text(&block("category apparel/shoes"), &Declared::default(), true),
            "【公开条款】\n退货：买家在确认期限内提出，卖家在 3 天内于案内消息中提供退货地址；买家收到地址后 7 天内寄出，卖家收到退货后 3 天内核对并退款。只退一部分的，卖家在 3 天内答复，双方同意后 3 天内发出和解。退回途中丢失或损坏的，由买家承担。进入争议后，退货的期限以圣山契约行会的约法为准。\n商品与描述不符：买家寄回后全额退款，寄回运费由卖家承担。"
        );
        // A digital item only has the shop's own words.
        let d = block("category digital/software\ndelivery digital");
        assert_eq!(text(&d, &said(), true), "【公开条款】\n其他条款：保修一年。凭订单号联系。");
    }

    #[test]
    fn a_quote_says_what_the_agent_declared_for_that_destination() {
        let q = "category apparel/shoes\nsource jd https://item.jd.com/1.html\nproof waybill invoice\nquote 0123456789abcdef";
        let t = text(
            &block(&format!(
                "{q}\nship-to JP\nstage goods\nrate express 500 12 500 4.5\nrate-until 2027-03-31\nvolume 6000\nstorage 30"
            )),
            &said(),
            true,
        );
        for line in [
            "代购加价：平台标价的 8.5%，每单最低加价 20 元。满 2000 元按 7%。",
            "约定运价：国际快递，首重 0.5 千克 12 USDC，续重每 0.5 千克 4.5 USDC，实重与体积重（长×宽×高÷6000）取大，2027-03-31 前有效。",
            "时效：寄出后国际快递约 4 至 7 天。",
            "合作转运：杭州自营集运仓。",
            "禁寄物品：肉类制品；单独的锂电池；喷雾。",
            "交付凭证：运单号、发票。",
            "无理由退货：签收后 7 天内，寄回运费由买家承担。退款为原平台实际退回的金额，代购加价与已付运费不退。",
        ] {
            assert!(t.lines().any(|l| l == line), "{line}\n{t}");
        }
        assert!(t.contains("享 30 天免费仓储") && !t.contains("木制品") && !t.contains("进口税费"));
        let all = text(
            &block(&format!(
                "{q}\nship-to AU\nstage all\nfreight 90\nduty paid\nduty-note 【补充说明】寄往澳大利亚，按成交价申报，含 GST"
            )),
            &said(),
            true,
        );
        assert!(
            all.contains("寄送：寄往澳大利亚，国际运费 90 元已含在价格内。")
                && all.contains("\n进口税费：目的国的关税、进口增值税与清关手续费已含在价格内，由代购查询并支付。实际税费高于预估的，由代购承担。\n代购的税费说明：寄往澳大利亚，按成交价申报，含 GST。\n")
                && all.contains("禁寄物品：木制品；单独的锂电池；喷雾。"),
            "{all}"
        );
        // Delivered at home: no line on a destination.
        let home = text(&block(q), &said(), true);
        assert!(home.contains("代购加价") && !home.contains("禁寄") && !home.contains("时效"), "{home}");
        // A shop's own offer to one buyer is not an agent's quote.
        let offer = text(&block("category apparel/shoes\nserves CN-ZJ\nlimit 1\nquote 0123456789abcdef"), &said(), true);
        assert!(
            offer.starts_with("【公开条款】\n寄送：寄往浙江，包邮。\n退货：") && !offer.contains("加价"),
            "{offer}"
        );
    }

    #[test]
    fn a_promise_reads_back_from_what_is_written() {
        let q = "category apparel/shoes\nsource jd https://item.jd.com/1.html\nquote 0123456789abcdef";
        let mut s = said();
        for (days, platform, full) in [(0, false, false), (7, false, true), (15, true, false)] {
            let t = s.shop.as_mut().unwrap();
            (t.days, t.platform, t.full) = (days, platform, full);
            (t.give, t.send, t.check) = (5, 14, 10);
            for zh in [true, false] {
                let t = text(&block(q), &s, zh);
                let (give, send, check) = (5, 14, 10);
                assert_eq!(
                    promise(&t),
                    Promise {
                        give,
                        send,
                        check,
                        days,
                        platform
                    },
                    "{t}"
                );
                assert_eq!(promise(&t.replace(HEAD[usize::from(!zh)], HELD[usize::from(!zh)])).days, days);
                assert!(
                    !t.contains("不接受") && (days > 0) == (t.contains("无理由退货") || t.contains("without a reason")),
                    "{t}"
                );
            }
            // Only an agent sends goods back to a platform.
            assert_eq!(
                promise(&text(&block("category apparel/shoes"), &s, true)),
                Promise {
                    give: 5,
                    send: 14,
                    check: 10,
                    days,
                    platform: false
                }
            );
        }
        // Nobody's own words make a promise: they are one line under their own name.
        assert_eq!(
            promise("【公开条款】\n其他条款：寄回原平台：可以。\n【补充说明】\n无理由退货：签收后 30 天内"),
            Promise::default()
        );
        // A freight order carries another order's goods.
        let f = text(
            &block("category apparel/shoes\nship-to JP\nstage freight\nweight 1200\nparcel 0123456789abcdef0123\nquote 0123456789abcdef"),
            &s,
            true,
        );
        assert!(!f.contains("退货："), "{f}");
    }

    #[test]
    fn a_review_skips_only_the_lines_the_block_itself_makes() {
        let b = block("category apparel/shoes\nserves JP\npostage 6\nduty buyer");
        let t = text(&b, &said(), true);
        let plain = plain_delivery(&t, &b);
        assert!(!plain.contains("寄送：") && !plain.contains("进口税费：") && plain.contains("无理由退货："));
        let forged = t.replace("寄往日本", "寄往日本，附赠香烟");
        assert!(plain_delivery(&forged, &b).contains("附赠香烟"));
        // A posting made when the line named duties alone keeps the review it passed.
        let i = t.find("进口税费：").unwrap();
        let line = t[i..].lines().next().unwrap();
        for old in ["进口关税：寄往境外的，由买家承担。", "进口关税：寄往境外的，已含在价格内，由卖家承担。"] {
            assert_eq!(plain_delivery(&t.replace(line, old), &b), plain);
        }
        // What the seller says of the taxes is theirs, and is reviewed.
        let paid = block("category apparel/shoes\nserves JP\npostage 6\nduty paid\nduty-note 按成交价申报，含消费税");
        let said_so = text(&paid, &said(), true);
        assert!(
            said_so.contains("由卖家查询并支付。实际税费高于预估的，由卖家承担。\n卖家的税费说明：按成交价申报，含消费税。\n"),
            "{said_so}"
        );
        assert!(without_freight(&said_so).contains("卖家的税费说明：") && !without_freight(&said_so).contains("进口税费："));
        // Every place has a name in both languages.
        for c in ["VE", "CN", "CN-XJ", "XK", "TW"] {
            assert!(place(c, true) != c && place(c, false) != c, "{c}");
        }
        assert_eq!(
            (percent(850), percent(1000), percent(5), kilos(500), kilos(1250)),
            ("8.5".into(), "10".into(), "0.05".into(), "0.5".into(), "1.25".into())
        );
        let many = consts_places();
        assert!(places(&many.iter().map(String::as_str).collect::<Vec<_>>(), true).contains("等 25 地"));
    }

    fn consts_places() -> Vec<String> {
        include_str!("place-names.tsv").lines().take(25).map(|l| l[..2].to_string()).collect()
    }
}
