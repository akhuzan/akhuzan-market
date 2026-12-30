//! What an AI is told about buying (spec §5.7): which step is done here, which in the buyer's
//! Eravon, and by which of Eravon's tools. The tools for the steps done here are in `mcp`.

use serde_json::{json, Value};

pub const TOPICS: [&str; 4] = ["start", "pay", "after", "back"];
/// The step after a look at an item.
pub const NEXT: &str = "To buy it: buying_guide, topic pay. One payment link is one variant, at one freight, on one network.";

pub fn tool() -> Value {
    json!({
        "name": "buying_guide",
        "description": "How buying on this market is done from end to end: paying through Eravon, the shipping address, confirming, and getting money back; which step is done here and which in Eravon, with its tools by name. Read topic pay before paying anything.",
        "inputSchema": {"type": "object", "additionalProperties": false, "properties": {
            "topic": {"type": "string", "enum": TOPICS, "description": "Left out: start."}
        }}
    })
}

pub fn guide(topic: &str) -> Option<&'static str> {
    Some(match topic {
        "start" => "Two places do the work. This site has the goods, the shops, the buying agents, the conversations and the orders' progress. Eravon, an app on the buyer's own computer or phone, holds the buyer's key: it pays, sends the shipping address, confirms and claims. Neither can do the other's part.\n\n1. Find it: search_items, then get_item. Something from a Chinese shopping platform: list_agents, send_request, and the quotes come in get_quotes. A question to the shop: ask_about_item. Not on sale here, or better left to the shops to price: post_want asks for it in public (no agent and no link needed), my_wants has the prices that came, pick_price takes one.\n2. Before paying, tell the person or check against what they said: the variant, the price with freight, the network, the time to deliver, what is returned and when. Buy nothing whose soldOut is true. To wait for a lower price, for stock or for a shop's next item: save_item, follow_shop; my_saved lists them.\n3. Pay: topic pay. Then topic after. To get money back at any time: topic back.\n\nIntroducing a seller to this market pays, by the guild's own programme: {site}/en/promote.html has the terms, and the person signs up there themselves.\n\nEravon comes from {site}/en/start.html (Download Eravon). It has tools of its own for an AI on the same computer: in its window, Settings › Command line and AI control › Connect an AI app › Copy config, pasted into the AI app's settings; the person turns on, under Automation level, Through the desktop app (Eravon stays open and unlocked) or With a credential. A chat in a browser or on a phone cannot reach it: there, give the person the item's page on this site, whose pay button opens Eravon.\n\nEravon's tools for a buyer are named buyer-… and take desktop (the data folder, shown under Settings › Local data) and now (the current Unix time), all values as text. Those that send take send \"true\": run them without it first and read what it answers, show it to the person if they chose to be asked each time, then send. Never ask for a passcode, recovery words or a private key; these tools take none.",
        "pay" => "1. Take the payLink of the variant wanted, at the freight that serves the destination, on a network where the person holds USDC and a little ETH for gas: buyer-wallet-balance. A quote's link is in get_quotes.\n2. buyer-open with link. Compare what it answers with this site: the amount (in millionths of a USDC), the network, the goods. Anything different: stop and tell the person.\n3. buyer-link-pay with link, and count for several pieces. Without send it answers what it costs, gas included, and whether the balance is enough. With send \"true\" it signs the order, pays it and gives its receipt, all in one. It is the whole payment: do not run buyer-order-sign or buyer-pay besides.\n4. hand_in_receipt here with each order's receipt, until it says told: the shop needs it to open the case. The account is then reminded when the case opens, when the shop delivers, when the time to confirm runs out and when the order closes; if my_notices shows no channel, offer one that it names.\n\nNever pay twice. If the answer names unopened, that order is paid already: carry on with it. If buyer-link-pay stops or its answer is lost, look at buyer-list first; orders it lists as paid are paid, and their receipt is there. Say afterwards which orders were paid, their addresses and how much, and give the person the page hand_in_receipt answers with: it shows the orders on their own phone. A staged item is paid one stage at a time: list_orders gives nextStage with its link once the stage before is confirmed.",
        "after" => "The shop opens the case, within 24 hours unless the listing says otherwise; until then buyer-cancel takes all the money back. list_orders with the buyer's address, or list_buying, says where each order stands and until when.\n\nGoods to be sent: once the case is open and a judge has accepted, send the address in Eravon, never in a conversation on this site. buyer-shipto-list shows the saved ones; buyer-shipto-add saves one the person gave you; buyer-shipto-send with instance (the order's address) and label shows the whole text first, and sends it with send \"true\". It is hidden from the judge. If case messages are off, buyer-settings-messages with on \"true\" turns them on; that publishes the buyer's contact address, so ask first.\n\nA judgment is published in full unless both sides agreed to its hash only. An order whose digest is digest has that in its terms; one whose digest is ask needs the buyer's word before the ruling: if the person wants it, ask_private_ruling, once the case is open.\n\nDigital goods come in Eravon's case messages.\n\nWhen the goods are there and right, and the person says so: buyer-confirm with instance pays the shop. It cannot be taken back. If nobody does anything, the shop collects once the time to confirm has passed, so tell the person before then. A finished order can be reviewed: write_review. A review and a return need the buyer address to be proven the account's own; if it is not, the person presses Send to AI assistant in the window the site opens for it, and that message says how to sign.",
        "back" => "Not opened yet: buyer-cancel with id (buyer-list has it), everything comes back. The time to open has passed: buyer-expire with id, the same.\n\nDelivered, and something is wrong or not wanted: goods_return with do ask. Without bps the goods go back for a refund; with bps, a share of the price and nothing sent back. list_buying shows whose turn it is and until when. It moves no money: the shop refunds in Eravon. For a share both agreed to, the shop sends a settlement: buyer-offers with instance lists it; if its share is the one agreed, buyer-settle accepts it and the order closes: save the offer's document, exactly as it is and with no newline added, in a file, and give that file as settle, with send true.\n\nNo agreement, or no answer, and the time to confirm is running out: buyer-dispute with instance, while the order waits for confirmation. The buyer prepays a litigation fee, and a judge decides between the refund shares of the listing on what both sides show. After the time to confirm there is no dispute any more. Ask the person before opening one, and keep the pictures and tracking. Hand them in before the ruling: files with buyer-commit, instance, case (caseId in list_buying), manifest-dir (a folder with only those files, their names in English letters and digits) and send true; case messages with buyer-message-evidence, instance, messages (their ids, from buyer-message-list) and send true. buyer-complaint-write is something else, a complaint about the judge.\n\nNot delivered in time: buyer-show with instance says what can be done; the price comes back in full.",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_topic_has_words() {
        for t in TOPICS {
            assert!(guide(t).is_some_and(|g| g.len() > 300), "{t}");
        }
        assert!(guide("x").is_none());
    }
}
