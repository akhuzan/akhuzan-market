//! An AI's tools for wants (spec §5.7, §5.15): what buyers ask for in public, both sides of it.

use reqwest::Method;
use serde_json::{json, Map, Value};

use crate::mcp::{bool_arg, check_keys, int_arg, str_arg, strs_arg, Fault, Site};
use crate::selling;

type Args = Map<String, Value>;

pub const READS: [&str; 3] = ["search_wants", "my_wants", "my_prices"];
/// Another person has seen what these did.
pub const FINAL: [&str; 3] = ["pick_price", "price_want", "ask_buyer"];

const SHOWN: usize = 50;

pub fn tools() -> Vec<Value> {
    vec![
        json!({
            "name": "search_wants",
            "description": "What buyers ask for in public (求购): goods or work they want, to which country, at what budget, with how many shops have named a price. Nothing says who asks. With id, one of them in full; with a token it also has this shop's own price on it (bid) and the conversation about it.",
            "inputSchema": {"type": "object", "additionalProperties": false, "properties": {
                "id": {"type": "string"}, "query": {"type": "string", "description": "Text to find in the title and the words."},
                "country": {"type": "string", "description": "CN or two upper-case letters: only what goes there. What is delivered as files or text always shows."},
                "min_budget": {"type": "integer", "description": "USDC; those who ask the shops for a price always show."},
                "limit": {"type": "integer", "minimum": 1, "maximum": SHOWN}
            }}
        }),
        json!({
            "name": "my_wants",
            "description": "Needs --token-file. What the account asks for in public, each with its state (pending review, live, rejected with codes, found, withdrawn, expired) and offers: every shop's price with what that shop has done here. Compare the whole price, the days and the record, not the price alone.",
            "inputSchema": {"type": "object", "additionalProperties": false, "properties": {}}
        }),
        json!({
            "name": "post_want",
            "description": "Needs --token-file. Ask for something in public, so that shops name their price; or change one (id with all its fields), or take one down, mark it found or put it up again (id with do). It is reviewed by the rules of listings, then stays up 30 days, five at a time. Everything in it is public: no name, address, phone or city goes into it, only the country. Say what matters to a shop: model, size, colour, condition, what will not do.",
            "inputSchema": {"type": "object", "additionalProperties": false, "properties": {
                "id": {"type": "string"}, "do": {"type": "string", "enum": ["withdraw", "found", "reopen"], "description": "With id alone."},
                "title": {"type": "string", "description": "The thing itself, up to 60 characters, without words such as Wanted: the shop's listing and the order take this name."},
                "country": {"type": "string", "description": "CN, or the country it goes to; left out for digital."}, "digital": {"type": "boolean", "description": "Delivered as files or text."},
                "budget": {"type": "string", "description": "USDC for all of it with freight. Left out: the shops say."}, "qty": {"type": "integer", "minimum": 1, "maximum": 999},
                "within": {"type": "integer", "description": "Days after paying it should have come."}, "condition": {"type": "string", "enum": crate::wants::CONDITIONS},
                "similar": {"type": "boolean", "description": "True: something like it will do."}, "proofs": {"type": "array", "items": {"type": "string", "enum": crate::consts::PROOFS}},
                "links": {"type": "array", "items": {"type": "string"}, "description": "Up to 10 links that show what is meant."}, "note": {"type": "string", "description": "Up to 1000 characters."},
                "pictures": {"type": "array", "items": {"type": "string"}, "description": "sha256 of pictures handed in with add_pictures, up to 9."},
                "lang": {"type": "string", "enum": crate::consts::LANGS}
            }}
        }),
        json!({
            "name": "pick_price",
            "description": "Needs --token-file. Take one shop's price on a want of the account's: that shop then publishes it in Eravon, and get_quotes with the ref has the payment link. The want comes down; post_want with do reopen puts it up again if nothing comes of it. Prices that name an item on sale are not picked: buy the item.",
            "inputSchema": {"type": "object", "additionalProperties": false, "required": ["id", "ref"], "properties": {
                "id": {"type": "string", "description": "The want."}, "ref": {"type": "string", "description": "The price's ref, from my_wants."}
            }}
        }),
        json!({
            "name": "price_want",
            "description": "Needs --token-file. Name this shop's price for a want, or change it (at most ten times), or take it back. Only the buyer reads it; nothing goes on chain until the buyer picks it. Either price, freight and days, or item alone: one of the shop's own on sale that answers it, at the price it has there times the pieces asked for; for another price leave item out. The seller says the price; do not guess it.",
            "inputSchema": {"type": "object", "additionalProperties": false, "required": ["id"], "properties": {
                "id": {"type": "string", "description": "The want."}, "price": {"type": "string", "description": "USDC for all pieces, without freight."}, "freight": {"type": "string", "description": "USDC; left out: 0."},
                "days": {"type": "integer", "description": "Days until it arrives."}, "valid": {"type": "integer", "description": "Days the price stands, 1 to 30; left out: as before, 7 the first time."},
                "note": {"type": "string", "description": "Up to 300 characters: condition, what comes with it."}, "pictures": {"type": "array", "items": {"type": "string"}, "description": "sha256 from add_pictures."},
                "item": {"type": "string", "description": "An item of this shop, from my_items."}, "withdraw": {"type": "boolean"}
            }}
        }),
        json!({
            "name": "ask_buyer",
            "description": "Needs --token-file. Ask a want's buyer something before naming a price. One message until they answer; after that send_message in the conversation it gives.",
            "inputSchema": {"type": "object", "additionalProperties": false, "required": ["id", "text"], "properties": {"id": {"type": "string"}, "text": {"type": "string"}}}
        }),
        json!({
            "name": "my_prices",
            "description": "Needs --token-file. The wants this shop named a price for and how each stands: waiting, picked (publish it now: publish_price), ordered (paid, the case runs), done, over (the buyer took another or stopped), expired, withdrawn. unread counts what the buyer wrote there since: read it before asking or changing anything.",
            "inputSchema": {"type": "object", "additionalProperties": false, "properties": {}}
        }),
        json!({
            "name": "publish_price",
            "description": format!("Make the listing for a price the buyer picked (my_prices, state picked). The name, place, price, freight and time are those of the price; say the rest: category, words, pictures, place of dispatch, terms. {}", selling::PACKAGE_SAYS),
            "inputSchema": selling::schema(&["ref", "category"], selling::with(selling::goods_properties(), json!({"ref": {"type": "string", "description": "The price's ref."}}),
                &["code", "name", "price", "shipping", "elsewhere", "deliver_within", "stock", "options", "variants", "phases", "referrer"]))
        }),
    ]
}

fn id(args: &Args) -> Result<String, Fault> {
    let v = str_arg(args, "id")?.map(str::trim).unwrap_or_default();
    if v.len() > 40 || v.is_empty() || !v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return Err(Fault::Params("id is a want's id".into()));
    }
    Ok(v.to_string())
}

async fn get(site: &Site, path: &str) -> Result<Value, Fault> {
    if site.signed() {
        site.act(Method::GET, path, None).await
    } else {
        Ok(site.json(path).await?)
    }
}

/// Pictures by their addresses, and the page a person opens.
fn shown(site: &Site, mut w: Value) -> Value {
    let pics: Vec<String> = w["images"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| Some(format!("{}/img/{}.jpg", site.base, i["sha256"].as_str()?)))
        .collect();
    w["page"] = json!(format!("{}/want.html?id={}", site.base, w["id"].as_str().unwrap_or_default()));
    if let Some(m) = w.as_object_mut() {
        m.remove("images");
    }
    w["pictures"] = json!(pics);
    w
}

async fn search(site: &Site, args: &Args) -> Result<Value, Fault> {
    check_keys(args, &["id", "query", "country", "min_budget", "limit"])?;
    if args.contains_key("id") {
        let mut v = get(site, &format!("/api/wants/{}", id(args)?)).await?;
        v["want"] = shown(site, v["want"].take());
        return Ok(v);
    }
    let all = site.json("/api/wants").await?;
    let q = str_arg(args, "query")?.map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty());
    let (country, least) = (str_arg(args, "country")?, int_arg(args, "min_budget")?);
    let limit = int_arg(args, "limit")?.unwrap_or(20).clamp(1, SHOWN as u64) as usize;
    let fits = |w: &&Value| {
        let s = |k: &str| w[k].as_str().unwrap_or_default();
        q.as_ref().is_none_or(|q| {
            q.split_whitespace()
                .all(|t| s("title").to_lowercase().contains(t) || s("note").to_lowercase().contains(t))
        }) && country.is_none_or(|c| w["digital"] == true || s("country") == c)
            && least.is_none_or(|n| w["budget"].is_null() || s("budget").parse::<f64>().is_ok_and(|b| b >= n as f64))
    };
    let hits: Vec<&Value> = all["wants"].as_array().into_iter().flatten().filter(fits).collect();
    Ok(json!({"site": site.base, "total": hits.len(), "wants": hits.into_iter().take(limit).cloned().map(|w| shown(site, w)).collect::<Vec<_>>()}))
}

/// Prices a buyer picked that no listing carries yet.
pub(crate) async fn to_publish(site: &Site) -> Result<usize, Fault> {
    let v = site.act(Method::GET, "/api/me/bids", None).await?;
    Ok(v["bids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b["state"] == "picked" && b["posted"] == false)
        .count())
}

pub(crate) async fn call(site: &Site, name: &str, args: &Args) -> Result<Option<Value>, Fault> {
    let v = match name {
        "search_wants" => search(site, args).await?,
        "my_wants" => {
            check_keys(args, &[])?;
            let v = site.act(Method::GET, "/api/me/wants", None).await?;
            let l: Vec<Value> = v["wants"].as_array().into_iter().flatten().cloned().map(|w| shown(site, w)).collect();
            json!({"site": site.base, "wants": l, "upAtATime": v["max"]})
        }
        "post_want" => {
            let mut body = args.clone();
            body.retain(|_, v| !v.is_null());
            if let Some(b) = body.get("budget").filter(|b| b.is_number()).map(|b| json!(b.to_string())) {
                body.insert("budget".into(), b);
            }
            let act = body.remove("do");
            let had = body.remove("id");
            match (had, act) {
                (Some(_), Some(act)) => {
                    let i = id(args)?;
                    if !body.is_empty() {
                        return Err(Fault::Params("do goes with id alone".into()));
                    }
                    site.act(Method::POST, &format!("/api/wants/{i}/state"), Some(json!({"do": act}))).await?
                }
                (Some(_), None) => site.act(Method::PUT, &format!("/api/wants/{}", id(args)?), Some(Value::Object(body))).await?,
                (None, Some(_)) => return Err(Fault::Params("do needs an id".into())),
                (None, None) => {
                    let mut v = site.act(Method::POST, "/api/wants", Some(Value::Object(body))).await?;
                    v["next"] = json!("It is reviewed first; my_wants says when it is up and who named a price. The person is told too, over whatever channel my_notices has.");
                    v
                }
            }
        }
        "pick_price" => {
            check_keys(args, &["id", "ref"])?;
            let r = str_arg(args, "ref")?.ok_or_else(|| Fault::Params("ref is required".into()))?;
            let mut v = site
                .act(Method::POST, &format!("/api/wants/{}/pick", id(args)?), Some(json!({"ref": r})))
                .await?;
            v["next"] = json!("The shop publishes the price in Eravon now. get_quotes with this ref has it with a payment link once it is on chain; then buying_guide, topic pay. Before paying, hold its price against the one picked (agreed).");
            v
        }
        "price_want" => {
            check_keys(args, &["id", "price", "freight", "days", "valid", "note", "pictures", "item", "withdraw"])?;
            let path = format!("/api/wants/{}/bid", id(args)?);
            if bool_arg(args, "withdraw")? == Some(true) {
                return Ok(Some(site.act(Method::DELETE, &path, None).await?));
            }
            let mut body = Map::new();
            for k in ["price", "freight"] {
                if let Some(v) = args.get(k).filter(|v| !v.is_null()) {
                    body.insert(k.into(), json!(v.as_str().map_or_else(|| v.to_string(), str::to_string)));
                }
            }
            for k in ["days", "valid"] {
                body.extend(int_arg(args, k)?.map(|n| (k.to_string(), json!(n))));
            }
            for k in ["note", "item"] {
                body.extend(str_arg(args, k)?.map(|s| (k.to_string(), json!(s))));
            }
            body.insert("pictures".into(), json!(strs_arg(args, "pictures")?));
            let mut v = site.act(Method::PUT, &path, Some(Value::Object(body))).await?;
            v["next"] = json!("The buyer reads it in a private conversation and is reminded. my_prices says when it is picked; only then publish_price.");
            if v["unread"].as_i64().unwrap_or(0) > 0 {
                v["next"] = json!("The buyer wrote in this conversation and it has not been read: read it now with read_conversation, and change the price if it asks for that. Do not ask what it answers.");
            }
            v
        }
        "ask_buyer" => {
            check_keys(args, &["id", "text"])?;
            let text = str_arg(args, "text")?.ok_or_else(|| Fault::Params("text is required".into()))?;
            site.act(Method::POST, &format!("/api/wants/{}/ask", id(args)?), Some(json!({"text": text})))
                .await?
        }
        "my_prices" => {
            check_keys(args, &[])?;
            let v = site.act(Method::GET, "/api/me/bids", None).await?;
            let l: Vec<Value> = v["bids"]
                .as_array()
                .into_iter()
                .flatten()
                .cloned()
                .map(|mut b| {
                    b["want"] = shown(site, b["want"].take());
                    b
                })
                .collect();
            json!({"site": site.base, "prices": l})
        }
        "publish_price" => {
            let (mut goods, lang, check) = selling::parted(args, &[]);
            let r = goods.remove("ref").ok_or_else(|| Fault::Params("ref is required".into()))?;
            let set = goods.remove("template").unwrap_or(Value::Null);
            selling::made(
                site,
                json!({"goods": goods, "bid": r, "lang": lang, "check": check, "template": set}),
                "offered",
            )
            .await?
        }
        _ => return Ok(None),
    };
    Ok(Some(v))
}
