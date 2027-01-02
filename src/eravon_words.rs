//! Every command of Eravon this site names to a person or an AI, held against Eravon's own table
//! (`tests/fixtures/eravon-verbs.txt`: `eravon contract`, one command a line with its flags). A
//! command written here for the first time fails the test until what it does has been read there and
//! put down in `READ`: a name that exists and does something else is worse than none.

use std::collections::{BTreeMap, BTreeSet};

/// What each named command does, as Eravon's reference has it.
const READ: &[(&str, &str)] = &[
    (
        "buyer-address-prove",
        "signs that an address belongs to a website account; sends no transaction",
    ),
    ("buyer-cancel", "takes back a paid order whose case is not open"),
    ("buyer-chain-add", "adds a network to this home"),
    ("buyer-commit", "commits a manifest of evidence files and delivers them to the judge"),
    ("buyer-complaint-write", "writes a complaint about the judge; sends nothing"),
    ("buyer-confirm", "confirms receipt: the shop is paid"),
    ("buyer-dispute", "asks for the refund before the judge while the order waits for confirmation"),
    ("buyer-expire", "returns the money of an order never opened, past its time"),
    ("buyer-link-pay", "signs, pays and gives the receipt in one"),
    ("buyer-list", "lists the buyer's orders"),
    ("buyer-login-sign", "signs a website sign-in link; sends no transaction"),
    ("buyer-message-evidence", "commits case messages as evidence"),
    ("buyer-message-lines", "says which lines of an order can be written on"),
    ("buyer-message-list", "lists an order's case messages"),
    ("buyer-message-status", "says whether case messages are on"),
    ("buyer-offers", "lists the settlements posted under an order"),
    ("buyer-open", "reads and checks a payment link"),
    ("buyer-order-sign", "signs an order and gives its receipt; pays nothing"),
    ("buyer-pay", "pays a signed order"),
    ("buyer-settings-messages", "turns case messages on or off"),
    ("buyer-settle", "accepts a settlement"),
    ("buyer-shipto-add", "saves a shipping address"),
    ("buyer-shipto-list", "lists the saved shipping addresses"),
    ("buyer-shipto-send", "sends a shipping address to the seller, hidden from the judge"),
    ("buyer-show", "shows one order"),
    ("buyer-vault-init", "makes the vault and its first identity; the words go to a file"),
    ("buyer-vault-list", "lists the identities of the vault, locked or not"),
    ("buyer-wallet-balance", "reads the wallet's balances"),
    (
        "seller-address-prove",
        "signs that an address belongs to a website account; sends no transaction",
    ),
    (
        "seller-advance",
        "moves an opened case past a deadline; collects once the time to confirm is over",
    ),
    ("seller-chain-add", "adds a network to this home"),
    ("seller-claim", "submits delivery"),
    ("seller-commit", "commits a manifest of evidence files and delivers them to the judge"),
    ("seller-complaint-write", "writes a complaint about the judge; sends nothing"),
    ("seller-expire", "returns the money of an order never opened, past its time"),
    ("seller-fund-check", "reads the deposit vault"),
    (
        "seller-fund-setup",
        "sets the most the contract may take from the deposit vault, in all; registers an outside vault",
    ),
    ("seller-login-sign", "signs a website sign-in link; sends no transaction"),
    ("seller-message-evidence", "commits case messages as evidence"),
    ("seller-message-lines", "says which lines of an order can be written on"),
    ("seller-message-list", "lists an order's case messages"),
    ("seller-message-send", "sends a case message"),
    ("seller-message-send-file", "sends a file as a case message"),
    ("seller-message-status", "says whether case messages are on"),
    ("seller-order-list", "lists the seller's orders"),
    ("seller-order-show", "shows one order, with its status and seats"),
    ("seller-payout-set", "sets the payout address"),
    ("seller-payout-show", "shows the payout address"),
    ("seller-product-autodeliver", "sets what a product delivers by itself"),
    ("seller-product-import", "imports a package of drafts"),
    ("seller-product-left", "sets the orders left of a limit product"),
    ("seller-product-list", "lists the products"),
    ("seller-product-new", "makes a draft"),
    ("seller-product-publish", "publishes a draft or a package"),
    ("seller-product-revoke", "takes a listing down"),
    (
        "seller-receipt-paste",
        "takes in a buyer's receipt; opens the case, or returns the money past its time, at once",
    ),
    ("seller-refund", "refunds the whole price"),
    ("seller-settings-messages", "turns case messages on or off"),
    ("seller-settle-offer", "signs a settlement and posts it for the buyer"),
    ("seller-vault-init", "makes the vault and its first identity; the words go to a file"),
    ("seller-vault-list", "lists the identities of the vault, locked or not"),
    (
        "seller-wallet-bridge",
        "moves ETH from mainnet, or USDC by Circle CCTP, to this key on another chain",
    ),
    (
        "seller-wallet-swap",
        "swaps coins of the wallet; with gasless, USDC to ETH by one signature on Ethereum and Base",
    ),
    ("seller-watch", "opens the orders that are paid"),
];

/// Names of that shape that are pages of this site or fields, not commands.
const OTHER: [&str; 2] = ["buyer-bps", "seller-start"];

fn named(text: &str) -> BTreeSet<String> {
    let word = |c: char| c.is_ascii_lowercase() || c == '-';
    let mut out = BTreeSet::new();
    for seat in ["buyer-", "seller-"] {
        for (i, _) in text.match_indices(seat) {
            let before = text[..i].chars().next_back();
            let w: String = text[i..].chars().take_while(|c| word(*c)).collect();
            let after = text[i + w.len()..].chars().next();
            let page = text[i + w.len()..].starts_with(".html");
            if !before.is_some_and(|c| word(c) || matches!(c, '/' | '.' | '#')) && !page && !w.ends_with('-') && after != Some('_') {
                out.insert(w);
            }
        }
    }
    out
}

#[test]
fn every_command_named_is_eravon_s_and_has_been_read() {
    let verbs: BTreeMap<&str, BTreeSet<&str>> = include_str!("../tests/fixtures/eravon-verbs.txt")
        .lines()
        .filter_map(|l| {
            let mut w = l.split(' ');
            Some((w.next()?, w.collect()))
        })
        .collect();
    let read: BTreeMap<&str, &str> = READ.iter().copied().collect();
    // The texts for either seat are written once, the seat left open.
    let written = include_str!("../web/prompts.js");
    let of = |seat: &str| written.replace("${seat}-", seat).replace("${p.seat}-", seat);
    let prompts = [of("buyer-"), of("seller-")].concat();
    let sources = [
        ("buying.rs", include_str!("buying.rs")),
        ("selling.rs", include_str!("selling.rs")),
        ("mcp.rs", include_str!("mcp.rs")),
        ("prompts.js", prompts.as_str()),
    ];
    let mut seen = BTreeSet::new();
    for (file, text) in sources {
        for w in named(text).into_iter().filter(|w| !OTHER.contains(&w.as_str())) {
            assert!(verbs.contains_key(w.as_str()), "{file} names {w}, which Eravon does not have");
            assert!(
                read.contains_key(w.as_str()),
                "{file} names {w}: read what it does in Eravon's reference, then add it to READ"
            );
            seen.insert(w);
        }
    }
    let idle: Vec<_> = read.keys().filter(|k| !seen.contains(**k)).collect();
    assert!(idle.is_empty(), "no longer named: {idle:?}");
    // The prompts write commands out with their flags.
    for (verb, flags) in &verbs {
        for (i, _) in prompts.match_indices(&format!("{verb} --")) {
            let line = prompts[i + verb.len()..]
                .split(['\n', '；', '：', '，', '。', ';', '`'])
                .next()
                .unwrap_or_default();
            for f in line.split(" --").skip(1) {
                let f: String = f.chars().take_while(|c| c.is_ascii_lowercase() || *c == '-').collect();
                assert!(flags.contains(f.as_str()), "{verb} has no --{f}");
            }
        }
    }
}
