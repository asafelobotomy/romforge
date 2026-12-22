//! What a book's page repeats or says to Wikibooks' own editors, found by
//! what it holds, as nothing marks it reliably: the menu of chapters on
//! every page, and notices that a page needs work. Not a credit, however
//! like a notice it looks.

use super::page::{Piece, VOID, pieces, tag_name};

/// Said by Wikibooks' notices to its editors.
const NOTICES: &[&str] = &[
    "undeveloped draft",
    "more images be included",
    "de-wikified",
    "rintable version",
    "this page for cleanup",
];
/// A notice is short: more is a page's own text around one.
const NOTICE: usize = 600;

/// How long the element `html` starts with is.
fn element(html: &str) -> usize {
    let (mut at, mut depth, mut of) = (0, 0u32, "");
    for p in pieces(html) {
        let (Piece::Tag(s) | Piece::Text(s)) = p;
        at += s.len();
        let Piece::Tag(t) = p else { continue };
        let name = tag_name(t);
        if of.is_empty() {
            of = name;
        }
        if name != of || VOID.contains(&name) {
            continue;
        }
        if t.starts_with("</") {
            depth -= 1;
            if depth == 0 {
                break;
            }
        } else {
            depth += 1;
        }
    }
    at
}

/// How many characters `html`'s words have, how many of them are in
/// links, and how many links there are.
fn words(html: &str) -> (usize, usize, usize) {
    let (mut all, mut linked, mut links, mut link) = (0, 0, 0, false);
    for p in pieces(html) {
        match p {
            Piece::Tag(t) if tag_name(t) == "a" => {
                link = !t.starts_with("</");
                links += usize::from(link);
            }
            Piece::Tag(_) => {}
            Piece::Text(t) => {
                let n = t.trim().len();
                all += n;
                if link {
                    linked += n;
                }
            }
        }
    }
    (all, linked, links)
}

/// Whether an element is a menu (links, with the page's own name among
/// them; unless `menus` stay) or a notice to editors.
fn extra(html: &str, menus: bool) -> bool {
    let menu = !menus && html.contains("mw-selflink");
    let notice = !html.contains("strategywiki.org") && NOTICES.iter().any(|n| html.contains(n));
    if !menu && !notice {
        return false;
    }
    let (all, linked, links) = words(html);
    // A row of numbers is a menu too, whatever is said before it.
    (menu && (linked * 2 > all || (links >= 8 && all < 200))) || (notice && all < NOTICE)
}

/// `html` without its notices to editors and, unless `menus`, its menus
/// (the first page's is the book's contents).
pub fn trim(html: &str, menus: bool) -> String {
    let mut out = String::with_capacity(html.len());
    let mut at = 0;
    while let Some(p) = pieces(&html[at..]).next() {
        let (Piece::Tag(s) | Piece::Text(s)) = p;
        let mut len = s.len();
        let block = matches!(p, Piece::Tag(t) if !t.starts_with("</")
            && ["table", "div", "p", "dl"].contains(&tag_name(t)));
        if block {
            let whole = element(&html[at..]);
            if extra(&html[at..at + whole], menus) {
                len = whole;
            } else {
                out += s;
            }
        } else {
            out += s;
        }
        at += len;
    }
    out
}
