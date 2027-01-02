//! Eravon's own manual, whole, for the support AI to look things up in (spec §5.3): it reads the
//! sections a question is about, and no question carries the rest. The two files are the ones
//! released with `VERSION`, word for word; a new release replaces them and the number.
//!
//! Eravon speaks Chinese and English, and so do its manuals, section for section: an answer in
//! Chinese is given from the one, in any other language from the other, whose names are those on
//! the reader's screen.

use serde_json::{json, Value};

/// The release the manuals are of.
pub const VERSION: &str = "0.1.7";
const ZH: &str = include_str!("eravon-manual.zh.md");
const EN: &str = include_str!("eravon-manual.en.md");

/// Sections read at once, and characters of them and of what a search finds.
const SECTIONS_MAX: usize = 4;
const READ_MAX: usize = 24_000;
const FOUND_MAX: usize = 8;
const LINE_MAX: usize = 1_200;

/// A section: its number, its title, and its text with the headings below it.
struct Part<'a> {
    no: &'a str,
    title: &'a str,
    text: &'a str,
}

fn parts(book: &str) -> Vec<Part<'_>> {
    let mut at = Vec::new();
    let mut from = 0;
    for l in book.split_inclusive('\n') {
        let head = l.strip_prefix("## ").or_else(|| l.strip_prefix("### "));
        if let Some((no, title)) = head.and_then(|h| h.trim().split_once(' ')) {
            at.push((from, from + l.len(), no.trim_end_matches('.'), title));
        }
        from += l.len();
    }
    let end = |i: usize| at.get(i + 1).map(|n| n.0).unwrap_or(book.len());
    at.iter()
        .enumerate()
        .map(|(i, (_, from, no, title))| Part {
            no,
            title,
            text: book[*from..end(i)].trim(),
        })
        .collect()
}

/// The tool as the model sees it, with what there is to read.
pub fn tool() -> Value {
    let list: String = parts(ZH)
        .iter()
        .filter(|p| !p.text.is_empty())
        .map(|p| format!("{} {}；", p.no, p.title))
        .collect();
    json!({
        "name": "read_manual",
        "description": format!("Read Eravon's own manual (version {VERSION}), the whole of it: every page, button, setting and message of the app, for buyers and sellers. Use it whenever a question is about how something in Eravon works, looks or is called, or what one of its messages means, and the material you already have does not fully answer it. Give sections to read them whole, or words to find the passages that have them, such as the words of a message on the user's screen. Sections: {list}"),
        "input_schema": {"type": "object", "additionalProperties": false, "properties": {
            "sections": {"type": "array", "items": {"type": "string"}, "description": "Up to 4 section numbers, such as 5.12"},
            "words": {"type": "array", "items": {"type": "string"}, "description": "Words or short phrases as they stand on the screen, in Chinese when the answer is to be in Chinese, else in English"}
        }}
    })
}

fn cut(s: &str, n: usize) -> &str {
    s.char_indices().nth(n).map(|(i, _)| &s[..i]).unwrap_or(s)
}

/// What the model asked for, or why it cannot have it.
pub fn run(input: &Value, zh: bool) -> Result<String, &'static str> {
    let list = |k: &str| -> Vec<String> {
        let l = input[k].as_array().cloned().unwrap_or_default();
        l.iter()
            .filter_map(|x| x.as_str())
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect()
    };
    let all = parts(if zh { ZH } else { EN });
    let (asked, words) = (list("sections"), list("words"));
    let mut out = String::new();
    for no in asked.iter().take(SECTIONS_MAX) {
        for p in all.iter().filter(|p| p.no == no.trim_end_matches('.')) {
            out.push_str(&format!("【{} {}】\n{}\n\n", p.no, p.title, p.text));
        }
    }
    if !words.is_empty() {
        // The passages with the most of the words first, then in the manual's order.
        let mut hits: Vec<(usize, &str, &str, &str)> = all
            .iter()
            .flat_map(|p| p.text.lines().map(move |l| (p, l)))
            .filter_map(|(p, l)| {
                let low = l.to_lowercase();
                let n = words.iter().filter(|w| low.contains(w.as_str())).count();
                (n > 0).then_some((n, p.no, p.title, l))
            })
            .collect();
        hits.sort_by_key(|h| std::cmp::Reverse(h.0));
        for (_, no, title, l) in hits.iter().take(FOUND_MAX) {
            out.push_str(&format!("【{no} {title}】{}\n\n", cut(l, LINE_MAX)));
        }
    }
    if out.is_empty() {
        return Err("the manual has nothing under that; give section numbers from the list, or other words");
    }
    Ok(cut(&out, READ_MAX).trim_end().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_manuals_have_the_same_sections() {
        let nos = |b| parts(b).iter().map(|p| p.no.to_string()).collect::<Vec<_>>();
        assert_eq!(nos(ZH), nos(EN));
        assert!(nos(ZH).contains(&"5.12".to_string()) && nos(ZH).len() > 40);
        // Nothing of the manual is out of reach.
        let held: usize = parts(ZH).iter().map(|p| p.text.chars().count()).sum();
        assert!(held * 100 > ZH.chars().count() * 97, "{held}");
    }

    #[test]
    fn a_section_is_read_and_words_are_found() {
        let s = run(&json!({"sections": ["5.12"]}), true).unwrap();
        assert!(s.starts_with("【5.12 卖家钱包】") && s.contains("调整额度") && !s.contains("【5.13"), "{s}");
        assert!(run(&json!({"sections": ["5.12."]}), false).unwrap().contains("Adjust allowance"));
        let s = run(&json!({"words": ["额度", "登记金库"]}), true).unwrap();
        assert!(s.lines().next().unwrap().contains("登记金库"), "{s}");
        assert!(run(&json!({"sections": ["99"]}), true).is_err() && run(&json!({}), true).is_err());
        // The longest reading there is stays within its bounds.
        let s = run(&json!({"sections": ["5.13", "8", "5.1", "6.2"], "words": ["钱包"]}), false).unwrap();
        assert!(s.chars().count() <= READ_MAX);
    }
}
