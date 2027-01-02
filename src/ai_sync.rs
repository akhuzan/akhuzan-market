//! What the AIs are told and given, held against the site as it is now. Two kinds of AI read it:
//! the support AI (`support-*.md`), and the AIs people connect (`mcp`, `selling`, `buying`). A
//! change to the site that leaves either behind fails here, so that the words are replaced with
//! the change and never pile up beside it.

use std::collections::BTreeSet;
use std::path::Path;

/// Characters the support AI's own material may take (`support-facts.md`, `support-eravon.md`).
/// What is new takes the place of what is old; raise it only for a part of the site that is new.
const ROOM: usize = 28_500;

/// Names in the material that are no part of the site: Eravon's, and words quoted as speech.
const NOT_OURS: [&str; 1] = ["身份密钥"];

/// Interfaces no tool of an AI uses, by the start of their path, and why.
const NOT_FOR_AI: &[(&str, &str)] = &[
    ("/admin", "the operator's"),
    ("/desk/ai", "the help desk reads what the support AI said"),
    ("/desk/draft", "the support AI drafts for the help desk"),
    ("/judge", "the judge's own page"),
    ("/rehearsal", "of a rehearsal site alone"),
    ("/health", "for the machine that watches the site"),
    ("/mail/in", "the mail service delivers here"),
    ("/mail/off", "the link at the end of a letter"),
    ("/.well-known", "read by apps and by the phone"),
    ("/oauth", "how an AI is connected"),
    ("/connect", "the person agrees to a connection"),
    ("/me/connections", "the person ends a connection"),
    ("/me/tokens", "the person makes and revokes tokens"),
    ("/auth", "signing in is the person's alone"),
    ("/proofs", "what is bound can sign in: the person's alone"),
    ("/me/sellers", "what is bound can sign in: the person's alone"),
    ("/me/keys", "a replaced key is taken over by the person"),
    ("/receipts/challenge", "the buyer's key asks for its receipts, in Eravon"),
    ("/receipts/fetch", "the buyer's key asks for its receipts, in Eravon"),
    ("/me/former", "my_orders has the orders of a key left behind among the others"),
    ("/me/push", "of one browser"),
    ("/me/app", "of one phone"),
    ("/app/notes", "of one phone"),
    ("/me/records", "what the person looked at, kept by the page"),
    ("/me/rules", "what the person sees on the page"),
    ("/rank", "the order of things on a page"),
    ("/me/items", "the listing page reads an item back; change_listing does so on the server"),
    ("/packages", "a link that make_listing and quote_request answer with"),
    ("/reviews/right", "write_review says so itself when the account may not"),
    ("/texts", "a listing's words, which get_item gives"),
    ("/accounts", "a public profile, which get_shop gives"),
    ("/chains/live", "gas and prices drawn on the page"),
    ("/share", "the share panel; get_item and the others already answer with the page to send"),
    ("/images", "add_pictures takes them another way"),
    ("/me/buyer-avatar", "the person's picture"),
    ("/me/promoter", "the person signs up on the page"),
    ("/invite", "who invites, shown on the page an invitation opens"),
    ("/me/words", "the person writes down their recovery words"),
    ("/places", "the page and the Telegram bot offer it where no agent sends to"),
    ("/me/places", "the page and the Telegram bot offer it where no agent sends to"),
    ("/me/want", "the page keeps what a seller marked; search_wants finds it again"),
    ("/reports", "a person reports"),
    ("/support", "a person writes to the help desk, or asks the support AI"),
];

fn read(dir: &str, ends: &[&str]) -> Vec<(String, String)> {
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join(dir);
    let mut l: Vec<_> = std::fs::read_dir(at)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| ends.iter().any(|x| p.extension().is_some_and(|e| e == *x)))
        .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&p).unwrap()))
        .collect();
    l.sort();
    l
}

/// The names in 「」, outermost, a path of them (`我的 › 安全`) taken apart.
fn names(text: &str) -> BTreeSet<String> {
    let (mut out, mut deep, mut word) = (BTreeSet::new(), 0, String::new());
    for c in text.chars() {
        match c {
            '「' => {
                if deep > 0 {
                    word.push(c);
                }
                deep += 1;
            }
            '」' if deep > 0 => {
                deep -= 1;
                if deep > 0 {
                    word.push(c);
                } else {
                    out.extend(word.split('›').map(|w| w.trim().to_string()));
                    word.clear();
                }
            }
            _ if deep > 0 => word.push(c),
            _ => {}
        }
    }
    out
}

#[test]
fn the_support_ai_names_only_what_the_site_has() {
    let site: String = read("web", &["js", "html"]).into_iter().map(|f| f.1).collect();
    let gone: Vec<_> = names(include_str!("support-facts.md"))
        .into_iter()
        .filter(|n| !site.contains(n.as_str()) && !NOT_OURS.contains(&n.as_str()))
        .collect();
    assert!(gone.is_empty(), "support-facts.md names what the pages no longer have: {gone:?}");
}

#[test]
fn the_support_ai_s_material_does_not_pile_up() {
    let n = [include_str!("support-facts.md"), include_str!("support-eravon.md")]
        .iter()
        .map(|t| t.chars().count())
        .sum::<usize>();
    assert!(n <= ROOM, "{n} characters, {ROOM} at most: take out what the new words replace");
}

/// The paths of `.route("…"`, without what follows a parameter.
fn interfaces() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (_, s) in read("src", &["rs"]).into_iter().filter(|(f, _)| f != "ai_sync.rs") {
        for (i, w) in s.match_indices(".route(") {
            let rest = s[i + w.len()..].trim_start();
            if let Some(path) = rest.strip_prefix('"').and_then(|r| r.split('"').next()) {
                let head = path.split('{').next().unwrap_or_default().trim_end_matches('/');
                if !head.is_empty() {
                    out.insert(head.to_string());
                }
            }
        }
    }
    out
}

#[test]
fn every_interface_is_in_an_ai_s_hands_or_says_why_not() {
    let tools = [
        include_str!("mcp.rs"),
        include_str!("selling.rs"),
        include_str!("buying.rs"),
        include_str!("board.rs"),
    ]
    .concat();
    let under = |p: &str, head: &str| p == head || p.strip_prefix(head).is_some_and(|r| r.starts_with('/'));
    let all = interfaces();
    let left: Vec<_> = all
        .iter()
        .filter(|p| !tools.contains(&format!("/api{p}")) && !NOT_FOR_AI.iter().any(|(head, _)| under(p, head)))
        .collect();
    assert!(
        left.is_empty(),
        "no tool of an AI reaches these; add one, or say why not in NOT_FOR_AI: {left:?}"
    );
    let idle: Vec<_> = NOT_FOR_AI
        .iter()
        .map(|(head, _)| *head)
        .filter(|head| !all.iter().any(|p| under(p, head)))
        .collect();
    assert!(idle.is_empty(), "no longer there: {idle:?}");
}

#[test]
fn an_ai_can_set_every_part_of_a_terms_template() {
    let set = serde_json::to_value(crate::templates::Set::default()).unwrap();
    let tool = include_str!("selling.rs");
    let left: Vec<_> = set.as_object().unwrap().keys().filter(|k| !tool.contains(&format!("\"{k}\""))).collect();
    assert!(left.is_empty(), "terms_template does not reach {left:?}");
}

#[test]
fn the_manual_is_of_the_release_the_material_is_written_for() {
    let v = crate::manual::VERSION;
    assert!(
        include_str!("support-eravon.md").contains(&format!("下面按正式版 {v} 写")),
        "support-eravon.md is not written for {v}: replace the manuals and the words together"
    );
}
