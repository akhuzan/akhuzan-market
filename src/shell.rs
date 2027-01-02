//! The market as it opens from a phone's home screen. `web/shell.html` keeps the tab bar and a
//! stack of screens; each screen is a page of the site in an iframe. Asked for by an iframe, a
//! page is served with the site's top bar, foot and tabs taken off and the layer in `web/shell/`
//! put on, so the addresses are the site's own and a change to the site shows here too.

/// The layer's scripts, and the site's script each group goes in front of (or after).
const BEFORE: (&str, [&str; 2]) = ("base.js", ["text.js", "pre.js"]);
const MIDDLE: (&str, [&str; 1]) = ("private.js", ["mid.js"]);
const AFTER: (&str, [&str; 2]) = ("help.js", ["post.js", "screens.js"]);

/// Screens that only the home-screen edition has, and the page each is built on.
const OWN: [(&str, &str); 4] = [("hello", "me"), ("help", "me"), ("about", "me"), ("goods", "index")];

/// Whether this page is fetched for an iframe: the browser says so, or the service worker that
/// keeps the screens at hand does (`web/sw.js`).
pub fn framed(h: &axum::http::HeaderMap) -> bool {
    h.get("sec-fetch-dest").is_some_and(|v| v.as_bytes() == b"iframe") || h.contains_key("x-screen")
}

/// The page a screen is built on: `en/goods.html` -> `en/index.html`.
pub fn built_on(rel: &str) -> Option<String> {
    let (dir, name) = rel.rsplit_once('/').map_or(("", rel), |(d, n)| (d, n));
    let name = name.strip_suffix(".html")?;
    let (_, base) = OWN.iter().find(|(own, _)| *own == name)?;
    Some(if dir.is_empty() {
        format!("{base}.html")
    } else {
        format!("{dir}/{base}.html")
    })
}

/// From `open` to the end of `close`, replaced; `None` if the page has no such part.
fn swap(s: &str, open: &str, close: &str, to: &str) -> Option<String> {
    let a = s.find(open)?;
    let b = a + s[a..].find(close)? + close.len();
    Some(format!("{}{to}{}", &s[..a], &s[b..]))
}

/// The page `html` at `rel` as a screen. `None` when a part it must change is not there, which
/// the test below catches for every page of the site.
pub fn face(html: &str, rel: &str) -> Option<String> {
    let name = rel.rsplit('/').next()?.strip_suffix(".html")?;
    let mut s = swap(html, "<html lang=", "\"", "<html class=\"app\" lang=\"")?;
    if let Some(t) = swap(&s, "<script type=\"speculationrules\">", "</script>", "") {
        s = t;
    }
    s = swap(&s, "<header class=\"top", "</header>", "<header class=\"abar\" id=\"abar\"></header>")?;
    // A page that walks through one task has neither foot nor tabs.
    if let Some(t) = swap(&s, "<footer class=\"foot\"", "</footer>", "") {
        s = swap(&t, "<nav class=\"tabbar\"", "</nav>", "")?;
    }
    let at = s.find("style.css\">")?;
    let root = s[..at].rsplit('"').next()?.to_string();
    s.insert_str(at + "style.css\">".len(), &format!("<link rel=\"stylesheet\" href=\"{root}shell/app.css\">"));
    let put = |s: &mut String, by: &str, own: &[&str], after: bool| -> Option<()> {
        let tag = format!("<script src=\"{root}{by}\"></script>");
        let at = s.find(&tag)? + if after { tag.len() } else { 0 };
        let own: String = own.iter().map(|f| format!("<script src=\"{root}shell/{f}\"></script>")).collect();
        s.insert_str(at, &own);
        Some(())
    };
    put(&mut s, BEFORE.0, &BEFORE.1, false)?;
    put(&mut s, MIDDLE.0, &MIDDLE.1, false)?;
    put(&mut s, AFTER.0, &AFTER.1, true)?;
    if let Some((_, base)) = OWN.iter().find(|(own, _)| *own == name) {
        if *base == "me" {
            s = s.replacen("data-page=\"me\"", &format!("data-page=\"{name}\""), 1);
            s = s.replacen("<div id=\"me\"></div>", &format!("<div id=\"{name}\"></div>"), 1);
        } else {
            // The items tab carries the word the site's own bar has for it.
            const NAV: &str = "<a href=\"category.html\"><span>";
            let a = html.find(NAV)? + NAV.len();
            let word = &html[a..a + html[a..].find('<')?];
            s = swap(&s, "<title>", "</title>", &format!("<title>{word}</title>"))?;
        }
    }
    Some(s)
}

/// The outer page with the scripts its first screen will ask for named at its head, so that they
/// come down while it opens. `index` is the site's own first page, which lists them.
pub fn hurry(shell: &str, index: &str) -> String {
    let mut links = String::new();
    for part in index.split("<script src=\"").skip(1) {
        let Some(f) = part.split('"').next() else { continue };
        if f == "shell/enter.js" {
            continue;
        }
        links.push_str(&format!("<link rel=\"preload\" as=\"script\" href=\"{f}\">"));
    }
    for f in BEFORE.1.iter().chain(&MIDDLE.1).chain(&AFTER.1) {
        links.push_str(&format!("<link rel=\"preload\" as=\"script\" href=\"shell/{f}\">"));
    }
    shell.replacen("</head>", &format!("{links}</head>"), 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const LANGS: [&str; 6] = ["", "en/", "es/", "ar/", "fr/", "id/"];

    #[test]
    fn every_page_has_a_screen() {
        let web = Path::new(env!("CARGO_MANIFEST_DIR")).join("web");
        let mut n = 0;
        for l in LANGS {
            let mut rels: Vec<String> = std::fs::read_dir(web.join(l))
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .filter(|f| f.ends_with(".html"))
                .map(|f| format!("{l}{f}"))
                .collect();
            rels.extend(OWN.iter().map(|(own, _)| format!("{l}{own}.html")));
            for rel in rels {
                let src = built_on(&rel).unwrap_or_else(|| rel.clone());
                let html = std::fs::read_to_string(web.join(&src)).unwrap();
                // Pages opened inside a wallet or an assistant have no bar of the site's: never a screen.
                if !html.contains("<header class=\"top") {
                    continue;
                }
                let s = face(&html, &rel).unwrap_or_else(|| panic!("no screen for {rel}"));
                assert!(s.contains("<html class=\"app\" lang=\"") && s.contains("id=\"abar\""), "{rel}");
                assert!(!s.contains("class=\"tabbar\"") && !s.contains("speculationrules"), "{rel}");
                let order: Vec<usize> = [
                    "/text.js",
                    "/pre.js",
                    "base.js\"",
                    "/mid.js",
                    "private.js\"",
                    "help.js\"",
                    "/post.js",
                    "/screens.js",
                ]
                .iter()
                .map(|f| s.find(f).unwrap_or_else(|| panic!("{rel}: {f}")))
                .collect();
                assert!(order.windows(2).all(|w| w[0] < w[1]), "{rel}: {order:?}");
                if built_on(&rel).is_some_and(|b| b.ends_with("me.html")) {
                    let id = rel.rsplit('/').next().unwrap().trim_end_matches(".html");
                    assert!(
                        s.contains(&format!("data-page=\"{id}\"")) && s.contains(&format!("<div id=\"{id}\"></div>")),
                        "{rel}"
                    );
                }
                n += 1;
            }
        }
        let [shell, index] = ["shell.html", "index.html"].map(|f| std::fs::read_to_string(web.join(f)).unwrap());
        let s = hurry(&shell, &index);
        for f in ["\"base.js\"", "\"shell/pre.js\"", "\"shell/screens.js\""] {
            assert!(s.contains(&format!("as=\"script\" href={f}")), "{f}");
        }
        assert!(!s.contains("preload\" as=\"script\" href=\"shell/enter.js"));
        assert!(n > 200, "{n}");
        assert!(face("<html><body></body></html>", "x.html").is_none());
        assert_eq!(built_on("ar/goods.html").as_deref(), Some("ar/index.html"));
        assert_eq!(built_on("item.html"), None);
    }
}
