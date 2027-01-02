//! What a seller does on the site, as tools for their own AI (spec §5.7): the shop's profile and
//! return policy, pictures, putting an item together, changing and renewing it, a price for one
//! buyer, a buying agent's quotes, what the review said, and what every order waits for. Each
//! ends where the site's part ends, and says what comes next in Eravon, which signs.

use reqwest::Method;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

use crate::mcp::{bool_arg, check_keys, conv_id, item_id, str_arg, strs_arg, Fault, Site};

type Args = Map<String, Value>;

// ---------------------------------------------------------------- the tools

const PLACES: &str = "Places: a country by ISO 3166 (US, DE), CN for mainland China, a province of China (CN-ZJ), \"*\" for everywhere else.";

/// The properties a listing is described by, for a new one and for a change alike.
pub(crate) fn goods_properties() -> Map<String, Value> {
    let money = json!({"type": "string", "description": "USDC, at most two decimals."});
    let v = json!({
        "name": {"type": "string", "description": "Up to 60 characters."},
        "description": {"type": "string", "description": "What is sold, in the seller's words: what it is, condition, size, what is in the box. The delivery terms go into note."},
        "category": {"type": "string", "description": "category/subcategory as market_info lists them, e.g. home/tableware."},
        "pictures": {"type": "array", "items": {"type": "string"}, "description": "sha256 of up to 9 pictures handed in with add_pictures, the cover first."},
        "digital": {"type": "object", "additionalProperties": false, "description": "Only for goods delivered as files or text; leave out ship_from and shipping.", "properties": {
            "contents": {"type": "string", "description": "What the buyer receives."}, "format": {"type": "string"}, "licence": {"type": "string"}
        }},
        "ship_from": {"type": "string", "description": PLACES},
        "shipping": {"type": "array", "maxItems": 3, "description": format!("Where it goes and what the freight is, 1 to 3 tiers; left out: the terms template, where it has them; the freight is added to the price. {PLACES}"), "items": {"type": "object", "additionalProperties": false, "required": ["to", "freight"], "properties": {
            "to": {"type": "array", "items": {"type": "string"}}, "freight": {"type": "string", "description": "USDC; \"0\" is free."}
        }}},
        "elsewhere": {"type": "string", "enum": ["no", "ask"], "description": "Places in no tier: not sent there (no), or buyers ask first (ask)."},
        "duty": {"type": "string", "enum": ["buyer", "paid"], "description": "The destination's import taxes (customs duty, import VAT and clearance fees), when it is sent abroad: paid by the buyer, or included in the price and paid by the seller. With paid, duty_note is needed."},
        "duty_note": {"type": "string", "description": "When the seller pays the import taxes: one line of up to 200 characters on where it goes, what they were reckoned on, what they include and when they were looked up. You may look the rules up with the destination's customs; show the seller the words and use them only once they agree. The market states no rate itself."},
        "price": {"type": "string", "description": "USDC for one piece without freight. Leave out with options or phases."},
        "stock": {"type": "integer", "minimum": -1, "description": "Pieces for sale; left out, or -1 when an item had a number: not counted. Freight tiers of one item share them."},
        "options": {"type": "array", "maxItems": 2, "description": "Up to two, e.g. Color and Size.", "items": {"type": "object", "additionalProperties": false, "required": ["name", "values"], "properties": {
            "name": {"type": "string", "description": "Up to 12 characters."}, "values": {"type": "array", "items": {"type": "string"}, "description": "Up to 20, each up to 24 characters."}
        }}},
        "variants": {"type": "array", "description": "With options: the combinations for sale. One left out is not sold.", "items": {"type": "object", "additionalProperties": false, "required": ["values", "price"], "properties": {
            "values": {"type": "array", "items": {"type": "string"}, "description": "One value of each option, in their order."}, "price": money, "stock": {"type": "integer", "minimum": -1, "description": "Left out or -1: not counted."},
            "picture": {"type": "integer", "description": "Which of pictures shows it, from 1."}
        }}},
        "phases": {"type": "array", "description": "For work paid in stages, 2 to 16, instead of price and options. Each is an order of its own; the next opens once the one before is paid out.", "items": {"type": "object", "additionalProperties": false, "required": ["name", "price", "deliver_within"], "properties": {
            "name": {"type": "string"}, "price": money, "deliver_within": {"type": "string", "description": "e.g. 7d"}, "note": {"type": "string"}
        }}},
        "deliver_within": {"type": "string", "description": "By when, counted from the judge taking the case, the seller has sent the goods and submitted the delivery in Eravon: 7d, 24h. Past it the buyer can take the whole price back, so ask the seller unless a terms template (my_shop, termTemplates) has it, and leave room for slow post (the site suggests 7d inside one country, 15d to 60d abroad)."},
        "confirm_within": {"type": "string", "description": "How long the buyer has to check after delivery; it must leave room for a return. Left out: the terms template, else 30d when it only goes inside one country, 90d for all places when any is abroad, 7d for digital goods."},
        "open_within": {"type": "string", "description": "How long the seller has to open the case after payment, at most 72h. Left out: the terms template, else 24h."},
        "refunds": {"type": "array", "description": "The shares a judge may give back, with what each is for; 0 and 100 are among them. Left out: the terms template, else 0, 30 and 100 with the site's words, given back in filled.", "items": {"type": "object", "additionalProperties": false, "required": ["percent", "when"], "properties": {
            "percent": {"type": "number", "minimum": 0, "maximum": 100}, "when": {"type": "string"}
        }}},
        "note": {"type": "string", "description": "The seller's own additions to the delivery terms. The public terms (shipping, returns) are written by the site."},
        "template": {"type": "string", "description": "Which of the shop's sets of terms fills in what is left out (times, shipping, refund tiers, note, place of dispatch, networks, proofs, format and licence), by id or name: my_shop lists them under termTemplates. Left out: the default one; an item being changed or copied keeps its own terms unless one is named here, and what the set says then replaces them. none: the site's own defaults."},
        "chains": {"type": "array", "items": {"type": "integer"}, "description": "Networks to sell on by chain id, of those market_info lists. Left out: the terms template, else Base. Each needs its own deposit and gas."},
        "source": {"type": "object", "additionalProperties": false, "description": "For goods bought for the buyer on another platform.", "properties": {
            "url": {"type": "string"}, "price": {"type": "string", "description": "The listed price there, in yuan."}
        }},
        "proofs": {"type": "array", "items": {"type": "string", "enum": crate::consts::PROOFS}, "description": "With source: what is handed over with the goods."},
        "private_ruling": {"type": "boolean", "description": "Whether the buyer may ask, before a ruling, that only its hash be published. Left out: yes."},
        "language": {"type": "string", "enum": ["zh", "en"], "description": "The language of the terms the site writes. Left out: that of the item changed, else Chinese for sellers writing Chinese (say en otherwise)."},
        "check_only": {"type": "boolean", "description": "Only say what is not right and how it would read; make no package."},
        "code": {"type": "string", "description": "The code an earlier answer gave: keep it, so that a package made again takes the place of the drafts imported before."}
    });
    match v {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}

pub(crate) fn schema(required: &[&str], properties: Map<String, Value>) -> Value {
    json!({"type": "object", "additionalProperties": false, "required": required, "properties": properties})
}

pub(crate) fn with(mut m: Map<String, Value>, more: Value, less: &[&str]) -> Map<String, Value> {
    less.iter().for_each(|k| drop(m.remove(*k)));
    if let Value::Object(x) = more {
        m.extend(x);
    }
    m
}

pub(crate) const PACKAGE_SAYS: &str = "The answer has listings as buyers will read them, filled (what was left out and the site filled in; tell the person), and packages: each a link that lives a day to the file Eravon imports. Then publish in Eravon (next says how): at once, or after showing the person the name, price, times, places and terms, whichever they chose. If problems comes back instead, settle each with the person and call again.";

pub fn tools() -> Vec<Value> {
    let photo = json!({"type": "object", "properties": {
        "download_url": {"type": "string"}, "file_id": {"type": "string"}, "mime_type": {"type": "string"}, "file_name": {"type": "string"}
    }, "required": ["download_url", "file_id"]});
    vec![
        json!({
            "name": "selling_guide",
            "description": "How selling on this market is done from end to end, and which step is done here and which in Eravon. Read start first, then the topic at hand.",
            "inputSchema": {"type": "object", "additionalProperties": false, "properties": {
                "topic": {"type": "string", "enum": TOPICS, "description": "Left out: start."}
            }}
        }),
        json!({
            "name": "my_shop",
            "description": "The shop at a glance: its profile, whether an Eravon seller address is linked, the return policy, the buying-agent declaration, what is on sale, and everything that waits for the seller now.",
            "inputSchema": schema(&[], Map::new())
        }),
        json!({
            "name": "set_shop_profile",
            "description": "Change the shop's public profile; what is left out stays. Show the person the new text first.",
            "inputSchema": {"type": "object", "additionalProperties": false, "properties": {
                "name": {"type": "string", "description": "The shop's name, up to 24 characters."}, "about": {"type": "string", "description": "A few words about the shop."},
                "city": {"type": "string"}, "picture": {"type": "string", "description": "sha256 of a picture handed in with add_pictures, for the shop's picture."}
            }}
        }),
        json!({
            "name": "set_return_terms",
            "description": "Set the shop's return policy; what is left out stays, and in a first policy is: days 0, freight buyer, fault seller, keep none. The answer has the whole of it: show that. It becomes part of the terms of everything published afterwards and binds the seller, so ask for each number and show the result before saving. give, send and check are needed before any physical goods can be listed.",
            "inputSchema": {"type": "object", "additionalProperties": false, "properties": {
                "give": {"type": "integer", "minimum": 1, "maximum": 90, "description": "Days for the seller to give a return address."},
                "send": {"type": "integer", "minimum": 1, "maximum": 90, "description": "Days for the buyer to send the goods back."},
                "check": {"type": "integer", "minimum": 1, "maximum": 90, "description": "Days for the seller to check them and refund."},
                "days": {"type": "integer", "minimum": 0, "maximum": 90, "description": "Days from delivery for a return without a reason; 0 promises none."},
                "freight": {"type": "string", "enum": ["buyer", "seller"], "description": "Who pays to send back goods the buyer no longer wants."},
                "fault": {"type": "string", "enum": ["buyer", "seller"], "description": "Who pays to send back goods that are not as described."},
                "keep": {"type": "string", "description": "Below this many USDC the goods need not be sent back; \"0\" for none."},
                "platform": {"type": "boolean", "description": "A buying agent's: goods may go straight back to the platform's shop."},
                "full": {"type": "boolean", "description": "A buying agent's: a return without a reason gives back the whole price."},
                "words": {"type": "string", "description": "Anything else, up to 800 characters."}
            }}
        }),
        json!({
            "name": "terms_template",
            "description": "The shop's sets of listing terms, each under a name, kept like addresses in an address book: times, where it ships to and the freight, refund tiers, the seller's own words, where it ships from, networks, and what else stays the same from item to item. New listings and quotes begin with the default one; make_listing, change_listing and quote_request take another by template. my_shop lists them under termTemplates. do add: a new set, named; the first is the default. do change: what is left out stays; 0, or an empty list or text, goes back to the site's own default. do default: new listings begin with it. do delete: takes it away; where it was the default, the oldest left becomes it. Items on sale and open orders keep their terms whatever is done here. Ask for each value and show the result. The return policy is separate: set_return_terms.",
            "inputSchema": {"type": "object", "additionalProperties": false, "required": ["do"], "properties": {
                "do": {"type": "string", "enum": ["add", "change", "default", "delete"]},
                "template": {"type": "string", "description": "change, default, delete: which one, by id or name."},
                "name": {"type": "string", "description": "add: its name, up to 24 characters, e.g. Small parcels. change: a new name."},
                "make_default": {"type": "boolean", "description": "add, change: also make it the default."},
                "deliver_home": {"type": "integer", "minimum": 0, "maximum": 365, "description": "Days to deliver inside the seller's own country. The site's default: 7 on its page; an AI has to say one."},
                "deliver_abroad": {"type": "integer", "minimum": 0, "maximum": 365, "description": "Days to deliver abroad."},
                "deliver_digital": {"type": "integer", "minimum": 0, "maximum": 2160, "description": "Hours to deliver digital goods."},
                "confirm_home": {"type": "integer", "minimum": 0, "maximum": 365, "description": "Days the buyer has to confirm after delivery, inside the country; leave room for a return. The seller is paid when it ends if the buyer says nothing. The site's default: 30."},
                "confirm_abroad": {"type": "integer", "minimum": 0, "maximum": 365, "description": "The same for goods sent abroad. The site's default: 90."},
                "confirm_digital": {"type": "integer", "minimum": 0, "maximum": 365, "description": "The same for digital goods. The site's default: 7."},
                "open_hours": {"type": "integer", "minimum": 0, "maximum": 72, "description": "Hours to open the case after payment. The site's default: 24."},
                "refunds": {"type": "array", "description": "The refund tiers of make_listing. Quotes keep tiers of their own.", "items": {"type": "object", "additionalProperties": false, "required": ["percent", "when"], "properties": {
                    "percent": {"type": "number", "minimum": 0, "maximum": 100}, "when": {"type": "string"}
                }}},
                "note": {"type": "string", "description": "The seller's own additions to the delivery terms, up to 800 characters."},
                "ship_from": {"type": "string", "description": PLACES},
                "chains": {"type": "array", "items": {"type": "integer"}, "description": "Networks by chain id."},
                "shipping": {"type": "array", "maxItems": 3, "description": format!("Where it ships to and the freight, as in make_listing; freight \"\" is said for each item. The site's default: its own country, free. {PLACES}"), "items": {"type": "object", "additionalProperties": false, "required": ["to", "freight"], "properties": {
                    "to": {"type": "array", "items": {"type": "string"}}, "freight": {"type": "string", "description": "USDC; \"0\" is free, \"\" is left open."}
                }}},
                "elsewhere": {"type": "string", "enum": ["", "no", "ask"], "description": "Places in no tier: not sent there (no), or buyers ask first (ask)."},
                "duty": {"type": "string", "enum": ["", "buyer", "paid"], "description": "Import duties of goods sent abroad: paid by the buyer, or included in the price."},
                "bought": {"type": "boolean", "description": "The shop sells goods bought for the buyer on another platform; each listing then gives source."},
                "proofs": {"type": "array", "items": {"type": "string", "enum": crate::consts::PROOFS}, "description": "What is handed over with goods from another platform, in listings with source and in quotes."},
                "digital_format": {"type": "string", "description": "Digital goods: the format, e.g. PDF, ZIP."},
                "digital_licence": {"type": "string", "description": "Digital goods: the licence, e.g. Personal use. No resale."},
                "private_ruling": {"type": "boolean", "description": "Whether buyers may ask, before a ruling, that only its hash be published. The site's default: true."},
                "referrer": {"type": "string", "description": "Address of the guild's referrer the shop works with. An account that came through a referrer's link keeps that one."}
            }}
        }),
        json!({
            "name": "add_pictures",
            "description": "Hand in pictures (JPEG, PNG or WebP) and get the sha256 each listing names them by (of the picture as the site keeps it: at most 1600 pixels, JPEG). Three ways: photos, files the person attached in this chat, where the app can pass them on; urls, public https links that open the picture alone; or neither, which answers with a link that lives an hour. Give the person its page to choose photographs on their phone or computer, or, if you can run commands, send each file to its upload address yourself: curl --data-binary @photo.jpg <upload>. Then call again with key to read what came in.",
            "inputSchema": {"type": "object", "additionalProperties": false, "properties": {
                "photos": {"type": "array", "maxItems": 9, "items": photo},
                "urls": {"type": "array", "maxItems": 9, "items": {"type": "string"}},
                "key": {"type": "string", "description": "Of a link given before: the pictures it has taken so far."}
            }},
            "_meta": {"openai/fileParams": ["photos"]}
        }),
        json!({
            "name": "make_listing",
            "description": format!("Put a new item together. Ask the seller for what only they know: price, stock, times, where it goes and the freight; do not guess these. {PACKAGE_SAYS}"),
            "inputSchema": schema(&["name", "category", "pictures"], goods_properties())
        }),
        json!({
            "name": "change_listing",
            "description": format!("Change an item of this shop: give only what changes, the rest stays as it is on chain. With nothing but the item it renews it for another term. With copy, a new item starts from it. A change of price, stock, freight or networks alone needs no new review (review: kept); any other is reviewed again, and the item is off the shelf until it passes. {PACKAGE_SAYS}"),
            "inputSchema": schema(&["item"], with(goods_properties(), json!({
                "item": {"type": "string", "description": "Its id from my_items, or its code. It has to be on chain; a package not published yet is made again with make_listing and its code."}, "copy": {"type": "boolean"}
            }), &["code"]))
        }),
        json!({
            "name": "offer_price",
            "description": format!("A price for one buyer who asked about an item of this shop: say the variant, how many pieces, the whole price with freight and where it goes. It appears in that conversation, can be paid once, and is in no list. {PACKAGE_SAYS}"),
            "inputSchema": {"type": "object", "additionalProperties": false, "required": ["conversation", "qty", "price"], "properties": {
                "conversation": {"type": "integer", "description": "The conversation's id, from list_conversations."}, "values": {"type": "array", "items": {"type": "string"}, "description": "One value of each of the item's options."},
                "qty": {"type": "integer", "minimum": 1, "maximum": 99}, "price": {"type": "string", "description": "USDC for all of it, freight included."},
                "place": {"type": "string", "description": PLACES}, "deliver_within": {"type": "string", "description": "Left out: the item's own."},
                "note": {"type": "string", "description": "Up to 200 characters, added to the terms."}, "chain": {"type": "integer"},
                "language": {"type": "string", "enum": ["zh", "en"]}, "check_only": {"type": "boolean"}
            }}
        }),
        json!({
            "name": "quote_request",
            "description": format!("A buying agent's answer to a buying request (list_requests), or the freight of a packed parcel (parcel). Goods sent abroad: stage goods quotes the goods alone, one of the request's items a quote, with the rate the freight will be charged at once they are packed together; stage all quotes goods and freight at one price. What the buyer asked to keep private is kept so. {PACKAGE_SAYS}"),
            "inputSchema": schema(&["name", "price"], with(goods_properties(), json!({
                "request": {"type": "string", "description": "The request's ref."},
                "covers": {"type": "array", "items": {"type": "integer"}, "description": "Which of the request's items, from 1; left out: all (at home)."},
                "stage": {"type": "string", "enum": ["goods", "all"], "description": "Sent abroad only; left out: goods."},
                "freight_yuan": {"type": "string", "description": "Stage all: the freight inside the price."},
                "weight": {"type": "integer", "description": "Grams: stage all, what the freight was reckoned on; with parcel, what the packed parcel weighs."},
                "box_cm": {"type": "array", "items": {"type": "number"}, "description": "With parcel: length, width, height."},
                "duty_paid": {"type": "boolean", "description": "The agent pays the destination's import taxes: customs duty, import VAT and clearance fees. Then duty_note is needed."},
                "rate": {"type": "object", "description": "Stage goods: {channel: post|express|line, first, firstPrice, step, stepPrice, volume}, grams and USDC. Left out: the agent's own table.", "properties": {
                    "channel": {"type": "string"}, "first": {"type": "integer"}, "firstPrice": {"type": "string"}, "step": {"type": "integer"}, "stepPrice": {"type": "string"}, "volume": {"type": "integer"}
                }},
                "rate_until": {"type": "string", "description": "YYYY-MM-DD; left out: 60 days past the free storage."},
                "storage_days": {"type": "integer", "minimum": 7, "maximum": 365},
                "parcel": {"type": "string", "description": "A parcel's number, from list_buying: this quote is its freight, and price is worked out from the agreed rate when left out."}
            }), &["code", "options", "variants", "phases", "stock", "digital", "ship_from", "shipping", "elsewhere", "duty", "private_ruling"]))
        }),
        json!({
            "name": "listing_status",
            "description": "What became of a package after it was published in Eravon: for each network whether it is on chain yet, and whether it is under review, on the shelf or turned down, with the reasons.",
            "inputSchema": {"type": "object", "additionalProperties": false, "required": ["code"], "properties": {
                "code": {"type": "string", "description": "The code answered by make_listing, change_listing, offer_price or quote_request; an item's id works too."}
            }}
        }),
        json!({
            "name": "my_items",
            "description": "Every item this shop has published: price, networks, pieces left, review and its reasons, and when its listing ends.",
            "inputSchema": {"type": "object", "additionalProperties": false, "properties": {
                "all": {"type": "boolean", "description": "Also what is no longer on sale."}
            }}
        }),
        json!({
            "name": "my_orders",
            "description": "The shop's orders with what each waits for, whose turn it is, until when, and what to do next. Paid orders whose case is not open come first.",
            "inputSchema": {"type": "object", "additionalProperties": false, "properties": {
                "all": {"type": "boolean", "description": "Also the finished ones."}
            }}
        }),
        json!({
            "name": "export_conversation",
            "description": "The signed record of a conversation on this site, for handing in as evidence in Eravon: save the answer's file as it is.",
            "inputSchema": {"type": "object", "additionalProperties": false, "required": ["id"], "properties": {
                "id": {"type": "integer", "description": "The conversation's id."}, "orders": {"type": "array", "items": {"type": "string"}, "description": "Addresses of the orders it belongs to."}
            }}
        }),
    ]
}

// ---------------------------------------------------------------- calling them

pub(crate) async fn call(site: &Site, name: &str, args: &Args) -> Result<Option<Value>, Fault> {
    let v = match name {
        "selling_guide" => {
            check_keys(args, &["topic"])?;
            let t = str_arg(args, "topic")?.unwrap_or("start");
            let text = guide(t).ok_or_else(|| Fault::Params(format!("topic is one of {}", TOPICS.join(", "))))?;
            json!({"topic": t, "guide": text.replace("{site}", &site.base), "topics": TOPICS})
        }
        "my_shop" => my_shop(site, args).await?,
        "set_shop_profile" => set_profile(site, args).await?,
        "set_return_terms" => set_terms(site, args).await?,
        "terms_template" => template(site, args).await?,
        "add_pictures" => add_pictures(site, args).await?,
        "make_listing" => {
            let (mut goods, lang, check) = parted(args, &[]);
            let code = goods.remove("code").unwrap_or(Value::Null);
            let set = goods.remove("template").unwrap_or(Value::Null);
            made(
                site,
                json!({"goods": goods, "lang": lang, "check": check, "code": code, "template": set}),
                "published",
            )
            .await?
        }
        "change_listing" => {
            let (mut goods, lang, check) = parted(args, &[]);
            let item = goods
                .remove("item")
                .and_then(|v| v.as_str().map(str::to_string))
                .ok_or_else(|| Fault::Params("item is required".into()))?;
            let copy = goods.remove("copy") == Some(Value::Bool(true));
            let set = goods.remove("template").unwrap_or(Value::Null);
            let kind = if copy { "published" } else { "changed" };
            made(
                site,
                json!({"item": item_id(&item)?, "copy": copy, "goods": goods, "lang": lang, "check": check, "template": set}),
                kind,
            )
            .await?
        }
        "offer_price" => {
            let (mut offer, lang, check) = parted(args, &[]);
            if let Some(p) = offer.get("price").filter(|p| p.is_number()) {
                let p = json!(p.to_string());
                offer.insert("price".into(), p);
            }
            made(site, json!({"offer": offer, "lang": lang, "check": check}), "offered").await?
        }
        "quote_request" => {
            let own = [
                "request",
                "covers",
                "stage",
                "freight_yuan",
                "weight",
                "box_cm",
                "duty_paid",
                "rate",
                "rate_until",
                "storage_days",
                "parcel",
            ];
            let (mut goods, lang, check) = parted(args, &own);
            let set = goods.remove("template").unwrap_or(Value::Null);
            let mut quote = Map::new();
            for k in own {
                if let Some(v) = args.get(k).filter(|v| !v.is_null()) {
                    quote.insert(if k == "freight_yuan" { "freight".into() } else { k.to_string() }, v.clone());
                }
            }
            made(
                site,
                json!({"goods": goods, "quote": quote, "lang": lang, "check": check, "template": set}),
                "offered",
            )
            .await?
        }
        "listing_status" => status(site, args).await?,
        "my_items" => my_items(site, args).await?,
        "my_orders" => my_orders(site, args).await?,
        "export_conversation" => {
            check_keys(args, &["id", "orders"])?;
            let mut q = Vec::new();
            for o in strs_arg(args, "orders")? {
                q.push(format!(
                    "order={}",
                    crate::eth::parse_address(&o).ok_or_else(|| Fault::Params(format!("{o} is not an address")))?
                ));
            }
            let q = if q.is_empty() { String::new() } else { format!("?{}", q.join("&")) };
            let file = site
                .act(Method::GET, &format!("/api/conversations/{}/transcript{q}", conv_id(args)?), None)
                .await?;
            json!({
                "site": site.base, "file": file,
                "next": "Save file, exactly as it is, as a .json file; in a dispute, put it in a folder by itself and hand it in with Eravon's seller-commit (buyer-commit for a buyer): instance, case (the caseId of the order in my_orders or list_buying), manifest-dir with that folder, and send true, the file named in English letters and digits; or Submit evidence in its window. Messages here are enquiries: what was agreed after the case opened belongs in the case messages.",
            })
        }
        _ => return Ok(None),
    };
    Ok(Some(v))
}

/// The arguments of a listing without the ones that are not the listing's, the language, and
/// whether it is only looked at.
pub(crate) fn parted(args: &Args, not: &[&str]) -> (Map<String, Value>, Value, bool) {
    let mut m = args.clone();
    let lang = m.remove("language").unwrap_or(Value::Null);
    let check = m.remove("check_only") == Some(Value::Bool(true));
    not.iter().for_each(|k| drop(m.remove(*k)));
    // No number is said as -1: not every AI app can say null.
    let none = |v: &mut Value| {
        if v.as_i64() == Some(-1) {
            *v = Value::Null;
        }
    };
    if let Some(v) = m.get_mut("stock") {
        none(v);
    }
    for v in m.get_mut("variants").and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(s) = v.get_mut("stock") {
            none(s);
        }
    }
    m.retain(|k, v| !v.is_null() || k == "stock");
    (m, lang, check)
}

pub(crate) async fn made(site: &Site, body: Value, how: &str) -> Result<Value, Fault> {
    let mut v = site.act(Method::POST, "/api/me/package", Some(body)).await?;
    if v["problems"].is_array() {
        return Ok(json!({"site": site.base, "problems": v["problems"], "next": "Nothing was made. Settle each point with the person, then call again."}));
    }
    if let Some(m) = v.as_object_mut() {
        let (watch, drafts) = (m.remove("watch").unwrap_or_default(), m.remove("drafts").unwrap_or_default());
        m.insert(
            "listings".into(),
            json!(drafts.as_array().into_iter().flatten().map(|d| plain(d, &watch)).collect::<Vec<_>>()),
        );
        if let Some(c) = m.remove("item") {
            m.insert("code".into(), c);
        }
        let next = if m.contains_key("packages") {
            published(how)
        } else {
            "Only looked at: nothing was made. Call again without check_only to make the package; if the person chose to be asked each time, show them this first.".to_string()
        };
        m.insert("next".into(), json!(next));
        m.insert("site".into(), json!(site.base));
    }
    Ok(v)
}

/// A draft as a person reads it: no block, no picture list, times in words.
fn plain(d: &Value, watch: &Value) -> Value {
    let text = d["description"].as_str().unwrap_or_default();
    let words = text.split("```akhuzan.market/1").next().unwrap_or_default().trim();
    let n = |k: &str| d[k].as_str().and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
    let secs = |k: &str| n(k) * 86_400 + n(&format!("{k}h")) * 3600 + n(&format!("{k}m")) * 60;
    json!({
        "name": d["name"], "price": d["price"], "currency": "USDC", "pieces": d["maxOrders"], "description": words, "terms": d["deliveryNote"],
        "deliver_within": crate::goods::span_text(secs("t1")), "confirm_within": crate::goods::span_text(secs("t2")),
        "open_within": crate::goods::span_text(d["openWindow"].as_u64().unwrap_or(0)),
        "refunds": d["ladder"].as_array().into_iter().flatten().map(|r| json!({"percent": r["pct"], "when": r["name"]})).collect::<Vec<_>>(),
        "pictures": watch["images"].as_array().map_or(0, Vec::len), "description_private": d["goodsPrivate"] == true,
    })
}

/// What follows once there is a package.
fn published(how: &str) -> String {
    let mut s = String::from(
        "1. If the person chose to be asked each time, show them what the drafts say and wait for their word. 2. Publish in Eravon. If its tools are connected and you can save files: download the package from url, run seller-product-import with file (first with dry-run \"true\", then without; Eravon takes every value as text), then seller-product-publish with bundle set to the fingerprint it answers (the one given here) and send \"true\", on every package. If the import lists something missing: payout, the person sets the payout address in Eravon once; cands, the judges' quotes could not be read, so check Eravon's network and import again. If you cannot save files, give the person the link; once it is downloaded, import it by its path, or they drop it on Eravon's Products page and press Publish. ",
    );
    s += match how {
        "changed" => {
            "Eravon takes the older version off the shelf once the new one is on chain; if it lists the old one still, seller-product-revoke takes it down. "
        }
        "offered" => "It shows in the conversation, with a way to pay, as soon as it is on chain. ",
        _ => "",
    };
    s += "3. Then listing_status with this code: it says when it is on chain and what the review said.";
    s
}

// ---------------------------------------------------------------- the shop

async fn set_profile(site: &Site, args: &Args) -> Result<Value, Fault> {
    check_keys(args, &["name", "about", "city", "picture"])?;
    let mut body = Map::new();
    for (k, to) in [("name", "nickname"), ("about", "bio"), ("city", "city")] {
        if let Some(v) = str_arg(args, k)? {
            body.insert(to.into(), json!(v));
        }
    }
    let mut me = Value::Null;
    if !body.is_empty() {
        me = site.act(Method::PUT, "/api/me", Some(Value::Object(body))).await?;
    }
    if let Some(sha) = str_arg(args, "picture")? {
        if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Fault::Params("picture is a sha256 answered by add_pictures".into()));
        }
        let b = site
            .file(&format!("/img/{}.jpg", sha.to_lowercase()), 16 * 1024 * 1024)
            .await
            .map_err(|_| Fault::Tool("that picture is not on this site: hand it in with add_pictures".into()))?;
        me = site.send(Method::PUT, "/api/me/avatar", Some(("image/jpeg", b)), true).await?;
    }
    if me.is_null() {
        return Err(Fault::Params("say what to change: name, about, city or picture".into()));
    }
    Ok(json!({"site": site.base, "shop": profile(&me)}))
}

fn profile(me: &Value) -> Value {
    json!({"account": me["address"], "name": me["nickname"], "about": me["bio"], "city": me["city"], "picture": me["avatar"], "sellerAddresses": me["sellers"]})
}

async fn set_terms(site: &Site, args: &Args) -> Result<Value, Fault> {
    let keys = ["give", "send", "check", "days", "freight", "fault", "keep", "platform", "full", "words"];
    check_keys(args, &keys)?;
    let me = site.act(Method::GET, "/api/me", None).await?;
    let mut t = match &me["terms"] {
        Value::Object(m) => m.clone(),
        _ => match json!({"give": 0, "send": 0, "check": 0, "days": 0, "freight": "buyer", "fault": "seller"}) {
            Value::Object(m) => m,
            _ => Map::new(),
        },
    };
    t.remove("at");
    t.extend(args.clone());
    if t.get("keep").and_then(Value::as_str) == Some("0") {
        t.insert("keep".into(), Value::Null);
    }
    let me = site.act(Method::PUT, "/api/me/terms", Some(json!({"terms": t}))).await?;
    Ok(
        json!({"site": site.base, "terms": me["terms"], "next": "It applies to what is published from now on. Items on sale keep the terms they were signed with until they are renewed (change_listing with the item alone)."}),
    )
}

async fn template(site: &Site, args: &Args) -> Result<Value, Fault> {
    const TIMES: [(&str, &str, &str); 6] = [
        ("deliver_home", "deliver", "home"),
        ("deliver_abroad", "deliver", "abroad"),
        ("deliver_digital", "deliver", "digital"),
        ("confirm_home", "confirm", "home"),
        ("confirm_abroad", "confirm", "abroad"),
        ("confirm_digital", "confirm", "digital"),
    ];
    let mut keys: Vec<&str> = TIMES.iter().map(|t| t.0).collect();
    keys.extend(["open_hours", "refunds", "note", "ship_from", "chains", "shipping", "elsewhere", "duty"]);
    keys.extend(["bought", "proofs", "digital_format", "digital_licence", "private_ruling", "referrer"]);
    let parts = keys.clone();
    keys.extend(["do", "template", "name", "make_default"]);
    check_keys(args, &keys)?;
    let what = str_arg(args, "do")?.unwrap_or_default();
    let name = str_arg(args, "name")?.map(str::to_string);
    let held = site.act(Method::GET, "/api/me/templates", None).await?["templates"].clone();
    let one = |w: &str| {
        let l = held.as_array().map(Vec::as_slice).unwrap_or(&[]);
        l.iter().find(|t| t["id"] == w).or_else(|| l.iter().find(|t| t["name"] == w)).cloned()
    };
    let mut set = json!({"deliver": {}, "confirm": {}});
    let mut old = Value::Null;
    if what != "add" {
        let w = str_arg(args, "template")?.ok_or_else(|| Fault::Params("template is required: the id or name of the set".into()))?;
        old = one(w).ok_or_else(|| Fault::Tool(format!("no set of terms is called {w}; my_shop lists them")))?;
        set = old.clone();
        if let Some(m) = set.as_object_mut() {
            ["id", "name", "default", "at"].iter().for_each(|k| drop(m.remove(*k)));
        }
    }
    let at = format!("/api/me/templates/{}", old["id"].as_str().unwrap_or_default());
    let v = match what {
        "delete" => site.act(Method::DELETE, &at, None).await?,
        "default" => site.act(Method::PUT, &format!("{at}/default"), None).await?,
        "add" | "change" => {
            let make = bool_arg(args, "make_default")? == Some(true);
            if what == "change" && !make && name.is_none() && !parts.iter().any(|k| args.contains_key(*k)) {
                return Err(Fault::Params("say what to change".into()));
            }
            let time = |v: &Value| if *v == 0 { Value::Null } else { v.clone() };
            for (arg, part, kind) in TIMES {
                if let Some(v) = args.get(arg) {
                    set[part][kind] = time(v);
                }
            }
            if let Some(v) = args.get("open_hours") {
                set["open"] = time(v);
            }
            let empty = [
                ("refunds", "refunds", json!([])),
                ("note", "note", json!("")),
                ("ship_from", "shipFrom", json!("")),
                ("chains", "chains", json!([])),
                ("shipping", "shipping", json!([])),
                ("elsewhere", "elsewhere", json!("")),
                ("duty", "duty", json!("")),
                ("bought", "bought", json!(false)),
                ("proofs", "proofs", json!([])),
                ("digital_format", "format", json!("")),
                ("digital_licence", "licence", json!("")),
                ("private_ruling", "privateRuling", Value::Null),
                ("referrer", "referrer", json!("")),
            ];
            for (arg, key, none) in empty {
                if let Some(v) = args.get(arg) {
                    set[key] = if v.is_null() { none } else { v.clone() };
                }
            }
            let name = name
                .or_else(|| old["name"].as_str().map(str::to_string))
                .ok_or_else(|| Fault::Params("name is required".into()))?;
            let body = json!({"name": name, "terms": set, "default": make});
            let (how, to) = if what == "add" {
                (Method::POST, "/api/me/templates")
            } else {
                (Method::PUT, at.as_str())
            };
            site.act(how, to, Some(body)).await?
        }
        _ => return Err(Fault::Params("do is add, change, default or delete".into())),
    };
    Ok(
        json!({"site": site.base, "termTemplates": v["templates"], "next": "New listings and quotes begin with the one whose default is true, unless template names another. deliver.digital and open are in hours, the other times in days; what is null or empty is the site's own default."}),
    )
}

async fn add_pictures(site: &Site, args: &Args) -> Result<Value, Fault> {
    check_keys(args, &["photos", "urls", "key"])?;
    if let Some(k) = str_arg(args, "key")? {
        if k.is_empty() || !k.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Fault::Params("key is the one answered with the link".into()));
        }
        return site.act(Method::GET, &format!("/api/pictures/{k}"), None).await;
    }
    let mut urls = strs_arg(args, "urls")?;
    for p in args.get("photos").and_then(Value::as_array).into_iter().flatten() {
        urls.extend(p["download_url"].as_str().map(str::to_string));
    }
    if !urls.is_empty() {
        return site.act(Method::POST, "/api/me/pictures/fetch", Some(json!({"urls": urls}))).await;
    }
    let mut v = site.act(Method::POST, "/api/me/picture-link", None).await?;
    v["next"] =
        json!("Give the person page (pageZh for Chinese) to choose the photographs, or send files to upload yourself; then call add_pictures with key.");
    Ok(v)
}

async fn my_shop(site: &Site, args: &Args) -> Result<Value, Fault> {
    check_keys(args, &[])?;
    let (me, unread, items, orders, requests, prices) = tokio::join!(
        site.act(Method::GET, "/api/me", None),
        site.act(Method::GET, "/api/unread", None),
        items(site, false),
        orders(site, false),
        site.act(Method::GET, "/api/requests", None),
        crate::board::to_publish(site),
    );
    let (me, items, orders) = (me?, items?, orders?);
    let agent = me["agent"].is_object();
    let mut todo: Vec<String> = Vec::new();
    let halted = stops(site, &me).await;
    if !halted.is_empty() {
        todo.push(STOPPED.into());
    }
    if me["sellers"].as_array().is_none_or(Vec::is_empty) {
        todo.push(format!(
            "No Eravon seller address is linked yet: the person links it once, signed in on {}/en/connect-ai.html or under Me. Without it nothing can be put on sale here.",
            site.base
        ));
    }
    if me["terms"]["give"].as_u64().unwrap_or(0) == 0 {
        todo.push("No return policy: set_return_terms, before any physical goods can be listed.".into());
    }
    if me["nickname"].as_str().unwrap_or_default().is_empty() {
        todo.push("The shop has no name: set_shop_profile.".into());
    }
    let count = |f: &dyn Fn(&Value) -> bool| items.iter().filter(|i| f(i)).count();
    for (n, say) in [
        (
            count(&|i| i["state"] == "turned down"),
            "item(s) turned down in review: my_items has the reasons",
        ),
        (
            count(&|i| i["state"] == "ending"),
            "item(s) whose listing ends within three days: change_listing with the item alone renews it",
        ),
        (count(&|i| i["state"] == "sold out"), "item(s) sold out: set_stock, or change_listing"),
    ] {
        if n > 0 {
            todo.push(format!("{n} {say}"));
        }
    }
    let turn = orders.iter().filter(|o| o["turn"] == "seller").count();
    if turn > 0 {
        todo.push(format!("{turn} order(s) wait for the seller: my_orders"));
    }
    let open = requests.ok().map_or(0, |r| {
        r.as_array()
            .into_iter()
            .flatten()
            .filter(|q| q["role"] == "seller" && q["quotes"].as_u64() == Some(0) && q["declined"] == false)
            .count()
    });
    if agent && open > 0 {
        todo.push(format!("{open} buying request(s) without a quote: list_requests"));
    }
    let picked = prices.unwrap_or(0);
    if picked > 0 {
        todo.push(format!(
            "{picked} price(s) a buyer picked and that are not on chain yet: my_prices, then publish_price"
        ));
    }
    let unread = unread.unwrap_or_default();
    if unread["seller"].as_u64().unwrap_or(0) > 0 {
        todo.push("Unread messages: list_conversations".into());
    }
    Ok(json!({
        "site": site.base, "shop": profile(&me), "returnTerms": me["terms"], "termTemplates": me["templates"], "buyingAgent": me["agent"], "onSale": count(&|i| i["onSale"].as_array().is_some_and(|l| !l.is_empty())),
        "openOrders": orders.len(), "stopped": halted, "todo": todo,
        "eravon": "Not seen from here: the payout address, the deposit and gas. Before the first listing check them in Eravon (selling_guide, topic eravon).",
    }))
}

// ---------------------------------------------------------------- items

/// Why a review turned something down, in words (spec §六).
fn reason(code: &str) -> &'static str {
    match code {
        "R1" => "passing money through for others: collecting, paying or exchanging on their behalf",
        "R2" => "other people's data or identity",
        "R3" => "doing in someone's name what is theirs to do: ghost-writing, sitting exams, fake sales or reviews",
        "R4" => "intrusion or malware",
        "R5" => "gambling or adult content",
        "R6" => "trade in people, sexual services, drugs, controlled medicines or weapons",
        "R7" => "promised returns, trading for others, unsecured loans, offerings of tokens or shares",
        "R8" => "a party on the US or EU sanctions lists, or in a region under full sanctions",
        "R9" => "stolen goods or counterfeits",
        "R10" => "pirated works or cracked licences",
        "M-BLOCK" => "the market block is missing or not valid: make the package again and publish it unchanged",
        "M-CATEGORY" => "not a category of this market",
        "M-GUILD" => "the guild is not among the candidate judges: publish the package as it is",
        "M-IMAGE" => "no usable picture: hand it in again with add_pictures",
        "M-TOKEN" => "not priced in this network's USDC",
        "M-TEXT" => "control or direction-changing characters in the text",
        "M-MISMATCH" => "the pictures, words and category do not agree",
        "M-PAUSED" => "a category the site does not take for now: physical precious metals and gemstones, and pieces priced by fineness. The list is on the site under Terms and privacy",
        _ => "see the note, and the covenant on the guild's site",
    }
}

fn review_of(p: &Value) -> Value {
    let codes: Vec<Value> = p["review"]["codes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|c| json!({"code": c, "why": reason(c)}))
        .collect();
    json!({"result": p["review"]["result"], "reasons": codes, "note": p["review"]["note"]})
}

async fn items(site: &Site, all: bool) -> Result<Vec<Value>, Fault> {
    let me = site.act(Method::GET, "/api/me", None).await?;
    let (catalog, stock) = tokio::join!(site.json("/data/catalog.json"), site.json("/data/stock.json"));
    let (catalog, stock) = (catalog.unwrap_or_default(), stock.unwrap_or_default());
    let mut by: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for k in me["sellers"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        let l = site.act(Method::GET, &format!("/api/seller/{k}/listings"), None).await?;
        for p in l.as_array().into_iter().flatten() {
            if p["quote"].is_null() {
                if let Some(id) = p["item"].as_str() {
                    by.entry(id.to_string()).or_default().push(p.clone());
                }
            }
        }
    }
    let soon = crate::db::iso(crate::db::now() + 3 * 86_400);
    let mut out = Vec::new();
    for (id, l) in by {
        let live: Vec<&Value> = l.iter().filter(|p| p["onSale"] == true).collect();
        if live.is_empty() && !all {
            continue;
        }
        // The newest version speaks for the item.
        let Some(top) = live
            .iter()
            .copied()
            .chain(&l)
            .max_by_key(|p| (p["onSale"] == true, p["postedAt"].as_str().map(str::to_string)))
        else {
            continue;
        };
        let shelf = catalog["items"].as_array().into_iter().flatten().find(|i| i["id"] == id.as_str());
        let prices: std::collections::BTreeSet<String> = live.iter().filter_map(|p| p["price"].as_str().map(str::to_string)).collect();
        let ends = live.iter().filter_map(|p| p["expiry"].as_str()).min().map(str::to_string);
        let result = top["review"]["result"].as_str().unwrap_or("pending");
        let stopped = top["stopped"] == true;
        let state = match result {
            _ if stopped => "stopped by the market",
            _ if live.is_empty() => "not on sale",
            "reject" | "invalid" => "turned down",
            "pass" if shelf.is_some_and(|i| crate::stock::sold_out(i, &stock)) => "sold out",
            "pass" if ends.as_deref().is_some_and(|e| e < soon.as_str()) => "ending",
            "pass" => "on the shelf",
            _ => "under review",
        };
        let left = shelf.map(|i| match i["options"].as_array().filter(|o| !o.is_empty()) {
            Some(o) => {
                let seen: BTreeMap<String, Value> = i["parts"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|p| {
                        let k = p["option"].as_str()?;
                        let names: Vec<&str> = p["picks"]
                            .as_array()?
                            .iter()
                            .zip(o)
                            .filter_map(|(n, x)| x["values"][n.as_u64()? as usize - 1].as_str())
                            .collect();
                        Some((names.join(" / "), json!({"option": k, "left": crate::stock::left_of(i, Some(k), &stock)})))
                    })
                    .collect();
                json!(seen)
            }
            None => json!(crate::stock::left_of(i, None, &stock)),
        });
        let title = top["itemTitle"].as_str().or(top["title"].as_str()).unwrap_or_default();
        out.push(json!({
            "id": id, "title": title, "state": state, "prices": prices, "onSale": live.iter().filter(|_| !stopped).filter_map(|p| p["chain"].as_u64()).collect::<std::collections::BTreeSet<_>>(),
            "left": left, "review": review_of(top), "ends": ends, "settling": live.iter().any(|p| p["settling"] == true), "page": format!("{}/en/item.html?id={id}", site.base),
        }));
    }
    Ok(out)
}

/// The public stops on this account or one of its seller addresses: since when, why, and the order
/// whose ruling is cited. What a stopped shop publishes is on chain and shown to nobody.
async fn stops(site: &Site, me: &Value) -> Vec<Value> {
    let l = site.json("/data/stops.json").await.unwrap_or_default();
    let mine = |a: &Value| *a == me["address"] || me["sellers"].as_array().is_some_and(|s| s.contains(a));
    l["stops"].as_array().into_iter().flatten().filter(|s| mine(&s["address"])).cloned().collect()
}

const STOPPED: &str = "The market has stopped showing this shop: nothing it publishes is seen by buyers or can be bought here, and publishing again changes nothing. `stopped` has the reason and the ruling it cites. Orders already open go on. To have it looked at again, the person writes to the operator: Contact support on the site.";

async fn my_items(site: &Site, args: &Args) -> Result<Value, Fault> {
    check_keys(args, &["all"])?;
    let l = items(site, bool_arg(args, "all")? == Some(true)).await?;
    if l.iter().any(|i| i["state"] == "stopped by the market") {
        let me = site.act(Method::GET, "/api/me", None).await?;
        return Ok(json!({"site": site.base, "items": l, "stopped": stops(site, &me).await, "next": STOPPED}));
    }
    Ok(
        json!({"site": site.base, "items": l, "next": "left null: no count is kept. set_stock (with option for a variant) changes the pieces left without a new version; change_listing changes anything else."}),
    )
}

async fn status(site: &Site, args: &Args) -> Result<Value, Fault> {
    check_keys(args, &["code"])?;
    let code = str_arg(args, "code")?
        .map(|c| c.get(17..).filter(|_| c.as_bytes()[16] == b'-').unwrap_or(c))
        .filter(|c| crate::listing::item_ok(c))
        .ok_or_else(|| Fault::Params("code is the one answered with the package".into()))?;
    let me = site.act(Method::GET, "/api/me", None).await?;
    let account = me["address"].as_str().unwrap_or_default();
    let v = site.act(Method::GET, &format!("/api/postings?account={account}&item={code}"), None).await?;
    let l: Vec<&Value> = v["postings"].as_array().into_iter().flatten().collect();
    let live: Vec<&&Value> = l.iter().filter(|p| p["onSale"] == true).collect();
    let of = |r: &str| live.iter().any(|p| p["review"]["result"] == r);
    let stopped = l.iter().any(|p| p["stopped"] == true);
    let keys = &me["sellers"];
    let unlinked = live.iter().any(|p| !keys.as_array().is_some_and(|l| l.contains(&p["seller"])));
    let say = if l.is_empty() {
        "Nothing of it is on chain yet. Publish the package in Eravon; it is seen here some seconds after."
    } else if stopped {
        STOPPED
    } else if live.is_empty() {
        "It was on chain and has been taken down or has ended."
    } else if unlinked {
        "It is on chain, but this account has not linked the Eravon address that published it, so its shop does not show it as its own: the person links it once, signed in under Me on this site."
    } else if of("reject") || of("invalid") {
        "Turned down: the reasons are below. Put it right with change_listing."
    } else if of("pending") {
        "On chain and under review. It comes onto the shelf by itself once it passes."
    } else if of("quote") {
        "On chain: the buyer sees it in the conversation."
    } else {
        "On the shelf."
    };
    let id = l.iter().find_map(|p| p["item"].as_str());
    Ok(json!({
        "site": site.base, "say": say, "stopped": if stopped { stops(site, &me).await } else { Vec::new() }, "id": id, "page": id.map(|i| format!("{}/en/item.html?id={i}", site.base)),
        "listings": l.iter().map(|p| json!({
            "chain": p["chain"], "title": p["title"], "price": p["price"], "onSale": p["onSale"], "settling": p["settling"], "ends": p["expiry"], "review": review_of(p), "tx": p["tx"],
        })).collect::<Vec<_>>(),
    }))
}

// ---------------------------------------------------------------- orders

fn percent(bps: &Value) -> String {
    format!("{}%", bps.as_f64().unwrap_or(0.0) / 100.0)
}

/// How a seller hands in evidence.
fn evidence(at: &str, case: &str) -> String {
    format!("Hand in the proof of delivery in Eravon, all of it within 20 days of the dispute: files with seller-commit, instance {at}, case {case}, manifest-dir (a folder with only those files, their names in English letters and digits) and send true; case messages with seller-message-evidence, instance {at}, messages (their ids, from seller-message-list) and send true.")
}

/// Whose turn an order is, until when, and what to do: (turn, by, next).
fn waits(o: &Value) -> (&'static str, Value, String) {
    let at = o["order"].as_str().unwrap_or_default();
    let r = &o["return"];
    let id = &r["id"];
    // A settlement the seller has already sent waits for the buyer, whether or not it was asked for
    // here; one at another share than the two agreed to does not count.
    let sent = &o["settlement"];
    if sent.is_object() && (r["phase"] != "settle" || r["settlement"].is_object()) {
        let more = if o["status"] == "disputed" {
            format!(
                " The dispute goes on meanwhile, and the judge may rule: evidence is still handed in. {}",
                evidence(at, o["caseId"].as_str().unwrap_or_default())
            )
        } else {
            String::new()
        };
        return (
            "buyer",
            sent["until"].clone(),
            format!(
                "The settlement of {} is posted in Eravon, and the buyer accepts it there; the order then closes. Do not send it again.{more}",
                percent(&sent["bps"])
            ),
        );
    }
    if r.is_object() {
        let (due, bps) = (r["due"].clone(), percent(&r["offer"]["bps"]));
        let share = r["offer"].is_object();
        match r["phase"].as_str().unwrap_or_default() {
            "asked" if share => {
                return (
                    "seller",
                    due,
                    format!("The buyer asks for {bps} of the price back. goods_return id {id}: agree with that bps, offer another share, or decline with the reason in note, which ends the request."),
                )
            }
            "asked" => {
                let no = if r["canDecline"] == true { ", or decline with the reason in note" } else { "; the terms promise this return, so it cannot be declined" };
                return (
                    "seller",
                    due,
                    format!("The buyer asks to send the goods back. Give them the return address in the case messages (Eravon: seller-message-send, instance {at}), then goods_return id {id} do given{no}."),
                );
            }
            "given" => return ("buyer", due, "The buyer has the return address and sends the goods.".into()),
            "sent" => return ("seller", Value::Null, format!("The goods are on their way back ({}). Once they arrive: goods_return id {id} do got.", r["number"].as_str().unwrap_or_default())),
            "settle" if r["offer"]["bps"] == 10_000 => {
                return ("seller", due, format!("Both agreed to the whole price back: refund it in Eravon, seller-refund, instance {at}."))
            }
            "got" => {
                return (
                    "seller",
                    due,
                    format!("Check what came back. In order: refund it all in Eravon (seller-refund, instance {at}), or name a share with goods_return id {id} do offer, which is also the step when something is wrong with it and a smaller refund is fair. Only when no refund is agreed to: do object, with what is wrong. That ends this request: no share can be offered after it, and the buyer may open a dispute for the judge to rule on."),
                )
            }
            "bid" => return ("buyer", Value::Null, format!("The buyer has your offer of {bps}. Nothing moves until they agree.")),
            "settle" => {
                return (
                    "seller",
                    due,
                    format!("Both agreed to {bps} back. Send that settlement in Eravon: seller-settle-offer, instance {at}, buyer-bps {}, expiry (Unix seconds, some days ahead) and send true; the buyer accepts it there.", r["offer"]["bps"]),
                )
            }
            _ => {}
        }
    }
    match o["status"].as_str().unwrap_or_default() {
        "opened" if o["deliverBy"].is_null() => ("judge", Value::Null, "The case is open and a judge is being drawn; the time to deliver starts when they take it.".into()),
        "opened" => (
            "seller",
            o["deliverBy"].clone(),
            format!("Deliver, then submit it in Eravon: seller-claim, instance {at}, with a note of what was sent. Goods that are sent: read the address in the case messages first (seller-message-list), and once they are sent report it here, report_progress step shipped with the tracking number: the buyer's order page and reminders come from that. Report received when they arrive. Past the time the buyer can take the whole price back."),
        ),
        "delivered" => (
            "buyer",
            o["confirmBy"].clone(),
            format!(
                "Waiting for the buyer to confirm. If the time passes without a word, collect the price in Eravon: seller-advance, instance {at}, case {}, seat one less than status.seats in seller-order-show.",
                o["caseId"].as_str().unwrap_or_default()
            ),
        ),
        "disputed" => (
            "seller",
            Value::Null,
            format!("In dispute. {} Until the ruling both sides may still settle: seller-settle-offer, instance {at}, buyer-bps, expiry (Unix seconds) and send true.", evidence(at, o["caseId"].as_str().unwrap_or_default())),
        ),
        _ => ("nobody", Value::Null, "Finished.".into()),
    }
}

async fn orders(site: &Site, all: bool) -> Result<Vec<Value>, Fault> {
    let (paid, held) = tokio::join!(site.act(Method::GET, "/api/me/receipts", None), site.act(Method::GET, "/api/buying", None));
    let mut out: Vec<Value> = paid?["receipts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            json!({
                "order": r["order"], "chain": r["chain"], "title": r["title"], "price": r["price"], "status": "paid", "turn": "seller", "by": r["openBy"], "receipt": r["receipt"],
                "next": "Open the case in Eravon: seller-receipt-paste with this receipt. It has no send: it opens the case at once when the money is in and the item opens on payment, and returns the money when the time to open has passed. Not opened yet: seller-watch with scan and send true. Eravon opens paid orders by itself while its window is open and unlocked; past the time the buyer gets the money back.",
            })
        })
        .collect();
    for o in held?["orders"].as_array().into_iter().flatten().filter(|o| o["role"] == "seller") {
        let done = o["outcome"].is_string() || o["status"] == "closed";
        if done && !all {
            continue;
        }
        let (turn, by, next) = if done { ("nobody", Value::Null, "Finished.".to_string()) } else { waits(o) };
        out.push(json!({
            "order": o["order"], "caseId": o["caseId"], "chain": o["chain"], "title": o["title"], "price": o["price"], "status": o["status"], "outcome": o["outcome"], "refundBps": o["refundBps"],
            "openedAt": o["openedAt"], "turn": turn, "by": by, "next": next, "return": o["return"], "steps": o["steps"], "conversation": o["conversation"], "ref": o["ref"], "parcel": o["parcel"],
        }));
    }
    Ok(out)
}

async fn my_orders(site: &Site, args: &Args) -> Result<Value, Fault> {
    check_keys(args, &["all"])?;
    let l = orders(site, bool_arg(args, "all")? == Some(true)).await?;
    Ok(
        json!({"site": site.base, "now": crate::db::iso(crate::db::now()), "orders": l, "eravon": "Eravon's tools also take desktop (its data folder) and now (the current Unix time); the ones that send take send true, on your own or after asking, as the person chose."}),
    )
}

// ---------------------------------------------------------------- the guide

const TOPICS: [&str; 9] = ["start", "eravon", "list", "change", "wants", "orders", "returns", "buying-agent", "digital"];

fn guide(topic: &str) -> Option<&'static str> {
    Some(match topic {
        "start" => "Two places do the work. This site keeps the shop, the catalog, the conversations and the review. Eravon, an app on the seller's own computer, holds the key: it publishes listings, opens cases, delivers, refunds and collects. Neither can do the other's part.\n\n1. my_shop: what is set up and what waits.\n2. If something is missing, in this order: a linked seller address (the person, once), set_shop_profile, set_return_terms, a deposit in Eravon (topic eravon).\n3. To sell something: topic list. To change it: change. What buyers ask for in public: wants. Orders: orders. A buyer wants to send something back or some money back: returns. Buying for others on Chinese platforms: buying-agent. Files or codes: digital.\n\nIntroducing sellers or buying agents to this market pays: the guild shares with whoever introduced them part of what its judges earn on their orders, at no cost to buyer or seller. It is the guild's own programme, with its terms on {site}/en/promote.html, where the person signs up for it themselves.\n\nWhat others will see or that binds the seller (publishing, terms, prices, refunds, messages) is done as the person chooses: by you on your own, or shown to them each time with the exact words and numbers. Not told yet: ask once which they want. On your own, stay within the goods, prices and limits they gave, and say afterwards what was done. Never ask for a passcode, recovery words or a private key; Eravon's tools take none.",
        "eravon" => "Eravon comes from {site}/en/seller-start.html (Download Eravon). It has tools of its own for an AI on the same computer: in its window, Settings › Command line and AI control › Connect an AI app › Copy config, pasted into the AI app's settings. The person turns on, under Automation level, Through the desktop app (Eravon stays open and unlocked) or With a credential. A chat in a browser or on a phone cannot reach it: there, prepare everything here and tell the person which button to press.\n\nEvery tool is named seller-… and takes desktop (the data folder, shown under Settings › Local data) and now (the current Unix time), all values as text. Those that send take send \"true\": run them without it first and read what it answers, show it to the person if they chose to be asked each time, then send.\n\nFirst time: seller-payout-show says where the money goes; if it is empty, the person sets it in Eravon. For each network, seller-fund-check with chain, the network's number, and token, the address of its USDC; market_info lists both under chains. Every open order takes a deposit, kept in the seller's own vault: seller-fund-check says how much and what is missing. Gas is paid in the network's ETH. Putting money in: native USDC (not USDT, not USDC.e), withdrawn from an exchange or sent from another wallet to the seller's own address, on the network the goods are sold on; a small amount first. Then ETH: on Ethereum and Base seller-wallet-swap with gasless turns some of the USDC into ETH without needing any, and the commands that send take gasless too; opening by itself does not, so keep some ETH. OP Mainnet has no such swap: ETH is sent there. Then seller-fund-setup, which also takes gasless: its amount is only a ceiling on what the contract may take in all: it has nothing to do with the balance and may be far above it. A deposit that comes back serves the next order at once; the ceiling counts down with every case and does not go back up, so set it for many orders, and ask the person for the number. seller-wallet-bridge moves USDC between networks in about 15 to 19 minutes, and both ends need ETH. seller-settings-messages turns on case messages, without which buyers' addresses do not arrive; it publishes the seller's contact address, so ask first.",
        "list" => "Nothing in the covenant's R1 to R10 may be sold. Not taken for now, whether as an item, a request, a purchase or a private quote: physical precious metals and gemstones (gold and silver bars and coins, loose stones, pure-gold, karat-gold and other pieces priced by fineness). Plated pieces and imitation stones are fine. The list in force is at {site}/en/legal.html#paused. If the goods are of these, say so before doing anything.\n\n1. Pictures: add_pictures.\n2. Ask the seller for the price, pieces, times, places and freight, and whether there are variants. market_info has the categories.\n3. make_listing with check_only first; settle the problems it names, and keep the code it gives. A shop with more than a few items: keep what stays the same (times, where it ships to and the freight, refund tiers, notes, place of dispatch, networks, proofs, a digital item's format and licence) as a set with terms_template, one set for each kind of goods, and leave it out of each listing from then on: the default set fills it in, or the one named by template. Freight that differs from item to item is left empty in the set and said in the listing.\n4. make_listing with that code and without check_only. If the person chose to be asked each time, show them the listings and what was filled in first.\n5. Publish the package in Eravon as next says. Then listing_status: a new item is looked at by a person and comes onto the shelf once it passes.\n\nThe package must be published unchanged: the site matches what is on chain with what it wrote.",
        "change" => "my_items has every item with its id. change_listing takes the id and only what changes: price, stock, freight, words, pictures, variants. Alone, it renews the listing. Publish the package in Eravon; it replaces the version on sale. Orders already open keep the terms they were signed with. A package not published yet: make_listing again with the same code, and import it again.\n\nPieces left only: set_stock here and seller-product-left in Eravon with the same number, no new version needed. Taking an item off sale: seller-product-revoke in Eravon.\n\nThe seller key was changed in Eravon: the person opens Seller, Shop on this site, presses Move to the new address, and confirms with the new address in Eravon. The shop then goes on under it; list under the new address from then on.",
        "orders" => "my_orders says for each order whose turn it is, until when, and the next step.\n\nPaid: open the case in time (24 hours unless the listing says otherwise). Opened: a judge is drawn, then the time to deliver runs. Goods: the buyer sends the address in the case messages in Eravon; send the goods, report it here with report_progress (shipped with the tracking number, then received once they arrive: the buyer's order page shows these, and a promised return without a reason counts its days from received), submit delivery with seller-claim, whose note stays on the seller's machine: what the buyer needs, such as the tracking number, goes in a case message too. Delivered: the buyer confirms, or the time passes and seller-advance collects the price (instance, case, and seat: status.seats in seller-order-show, less one). seller-expire is only for a paid order whose case was never opened in time: it returns the money to the buyer. Finished: the deposit comes back.\n\nTo look after orders on your own, look again every few minutes: receipts expire and deadlines cost money.",
        "returns" => "The buyer asks on this site; my_orders shows it with the time to answer. goods_return moves it along: given (after sending the return address in the case messages), got, offer (a share of the price, also for goods that came back damaged or incomplete), agree, decline, object. decline and object are the end of that request on this site: no offer is taken after them, and what is left is to talk in the case messages or a dispute the judge rules on. Use them only when the seller agrees to no refund at all. It moves no money. A full refund: seller-refund in Eravon. A share: seller-settle-offer in Eravon with instance, buyer-bps (the share both agreed to) and expiry, which the buyer accepts there. Without an agreement the buyer may open a dispute, and a judge decides between the listing's refund shares: hand in evidence with seller-commit (files; my_orders writes out what it takes) or seller-message-evidence (case messages) before the ruling. seller-complaint-write is something else, a complaint about the judge.",
        "wants" => "Buyers ask in public for what they want, without a name. search_wants finds them, by words and by the country the shop sends to; look at the pictures and links before saying anything can be had. Do not price what the site does not take (topic list).\n\n1. Something unclear: ask_buyer, one message until they answer.\n2. price_want: the seller's price for the goods, the freight and the days, or item when one of the shop's own on sale answers it. Only the buyer reads it, other shops see just how many have answered, and nothing goes on chain, so it costs nothing. Say honestly what differs from what was asked.\n3. my_prices says when it is picked. Then publish_price makes the listing: what the price said is fixed; it needs a category (market_info), and ask the seller for the place of dispatch and anything still missing, and publish it in Eravon like any other (topic list). The buyer pays from the conversation.\n4. A picked price that cannot be kept: send_message to the buyer at once; they put the request up again.",
        "buying-agent" => "declare_agent says which platforms, how the price is marked up, where it is sent; it is reviewed. set_agent_terms has the freight table and what cannot be sent. Then list_requests: for each, quote_request or decline_request. Sent abroad, quote each item with stage goods; when it reaches the warehouse, report_progress stored with its weight; once the buyer has several there, the parcel is packed (pack_parcel) and its freight quoted with quote_request and parcel. report_progress tells the buyer of every step.",
        "digital" => "make_listing with digital: what the buyer gets, in which format, under which licence. After the case opens, deliver in Eravon's case messages (seller-message-send or seller-message-send-file to all), then seller-claim. seller-product-autodeliver does both by itself for each order, from one file or one entry of a list each. The buyer has to have case messages turned on; seller-message-lines says.",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_topic_has_words_and_every_tool_a_schema() {
        for t in TOPICS {
            assert!(guide(t).is_some_and(|g| g.len() > 100), "{t}");
        }
        for t in tools() {
            let (s, n) = (&t["inputSchema"], t["name"].as_str().unwrap());
            assert_eq!(s["type"], "object", "{n}");
            assert_eq!(s["additionalProperties"], false, "{n}");
            for r in s["required"].as_array().into_iter().flatten() {
                assert!(s["properties"][r.as_str().unwrap()].is_object(), "{n} {r}");
            }
        }
    }

    /// Gemini and others read one plain type for each value.
    #[test]
    fn schemas_name_one_type_each() {
        fn walk(v: &Value, at: &str) {
            match v {
                Value::Object(m) => {
                    assert!(!m.get("type").is_some_and(Value::is_array), "{at}: several types");
                    assert!(!["oneOf", "anyOf", "allOf"].iter().any(|k| m.contains_key(*k)), "{at}: a choice of schemas");
                    m.iter().for_each(|(k, x)| walk(x, &format!("{at}.{k}")));
                }
                Value::Array(a) => a.iter().for_each(|x| walk(x, at)),
                _ => {}
            }
        }
        for t in crate::mcp::own_and_selling() {
            walk(&t["inputSchema"], t["name"].as_str().unwrap());
        }
    }

    #[test]
    fn whose_turn() {
        let turn = |o: Value| waits(&o).0;
        assert_eq!(turn(json!({"status": "opened", "deliverBy": null})), "judge");
        assert_eq!(turn(json!({"status": "opened", "deliverBy": "x"})), "seller");
        assert_eq!(turn(json!({"status": "delivered"})), "buyer");
        let collect = waits(&json!({"status": "delivered", "order": "0xa1", "caseId": "0xca5e"})).2;
        assert!(
            collect.contains("seller-advance") && collect.contains("case 0xca5e") && !collect.contains("seller-expire"),
            "{collect}"
        );
        assert_eq!(turn(json!({"status": "delivered", "return": {"phase": "asked", "offer": null}})), "seller");
        assert_eq!(
            turn(json!({"status": "delivered", "return": {"phase": "bid", "offer": {"bps": 3000}}})),
            "buyer"
        );
        assert_eq!(turn(json!({"status": "delivered", "return": {"phase": "declined"}})), "buyer");
        assert!(waits(&json!({"status": "delivered", "return": {"phase": "settle", "offer": {"bps": 3050}}}))
            .2
            .contains("30.5%"));
        let sent = json!({"status": "delivered", "return": {"phase": "settle", "offer": {"bps": 3050}, "settlement": {"at": "a", "until": "b"}}});
        let mut sent = sent;
        sent["settlement"] = json!({"bps": 3050, "at": "a", "until": "b"});
        assert!(turn(sent.clone()) == "buyer" && waits(&sent).2.contains("Do not send it again"));
        // Sent straight in Eravon, in a dispute no return was asked for in.
        let mut sued = json!({"order": "0xa1", "caseId": "0xca5e", "status": "disputed"});
        assert!(turn(sued.clone()) == "seller" && waits(&sued).2.contains("seller-commit, instance 0xa1, case 0xca5e, manifest-dir"));
        sued["settlement"] = json!({"bps": 5000, "at": "a", "until": "b"});
        assert!(turn(sued.clone()) == "buyer" && waits(&sued).2.contains("settlement of 50%") && waits(&sued).2.contains("seller-commit"));
        // At another share than the two agreed to, the one agreed to is still to be sent.
        let other = json!({"status": "delivered", "settlement": {"bps": 2000, "until": "b"}, "return": {"phase": "settle", "offer": {"bps": 3050}, "settlement": null}});
        assert_eq!(turn(other), "seller");
        let whole = waits(&json!({"status": "delivered", "return": {"phase": "settle", "offer": {"bps": 10_000}}})).2;
        assert!(whole.contains("seller-refund"), "Eravon takes no settlement at the whole price: {whole}");
    }
}
