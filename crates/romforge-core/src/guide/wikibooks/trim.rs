//! What a book's page repeats or says to Wikibooks' own editors, found by
//! what it holds, as nothing marks it reliably: the menu of chapters on
//! every page, and notices that a page needs work. Not a credit, however
//! like a notice it looks.

use super::page::{Piece, VOID, pieces, tag_name};

/// Said by Wikibooks' notices to its editors.
const NOTICES: &[&str] = &[
    "is an undeveloped draft or outline",
    "requests that more images be included",
    "needs to be de-wikified",
    "A printable version of",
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

/// The words of `html`, and how many of its characters are in links.
fn words(html: &str) -> (String, usize) {
    let (mut all, mut linked, mut link) = (String::new(), 0, false);
    for p in pieces(html) {
        match p {
            Piece::Tag(t) if tag_name(t) == "a" => link = !t.starts_with("</"),
            Piece::Tag(_) => {}
            Piece::Text(t) => {
                let t = t.trim();
                all += t;
                all.push(' ');
                if link {
                    linked += t.len();
                }
            }
        }
    }
    (all, linked)
}

/// Whether an element is a menu (links, with the page's own name among
/// them) or a notice to editors.
fn extra(html: &str) -> bool {
    let menu = html.contains("mw-selflink");
    if !menu && !NOTICES.iter().any(|n| html.contains(n)) {
        return false;
    }
    let (words, linked) = words(html);
    (menu && linked * 2 > words.len())
        || (words.len() < NOTICE
            && !html.contains("strategywiki.org")
            && NOTICES.iter().any(|n| words.contains(n)))
}

/// `html` without its menus and notices to editors.
pub fn trim(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut at = 0;
    while let Some(p) = pieces(&html[at..]).next() {
        let (Piece::Tag(s) | Piece::Text(s)) = p;
        let mut len = s.len();
        let block = matches!(p, Piece::Tag(t) if !t.starts_with("</")
            && ["table", "div", "p", "dl"].contains(&tag_name(t)));
        if block {
            let whole = element(&html[at..]);
            if extra(&html[at..at + whole]) {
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
