//! A MediaWiki page's HTML: its content, the links and pictures in it,
//! and the content made ready for one file. MediaWiki writes regular
//! HTML (lower-case tags, attributes in double quotes), so a walk over
//! its tags is enough; the reader sanitizes the result like any guide.

use std::collections::{BTreeMap, BTreeSet};

use super::{SITE, named};

/// Left out, with all inside: menus, edit links, the names of pictures the
/// site doesn't have (their captions stay) and errors in citations. Not
/// notices (`ambox`): some credit where the text is from.
const DROP: &[&str] = &[
    "mw-editsection",
    "navbox",
    "noprint",
    "toc",
    "sidebar",
    "mw-cite-backlink",
    "mw-empty-elt",
    "mw-broken-media",
    "cs1-visible-error",
];
const DROP_TAGS: &[&str] = &["style", "script", "noscript", "link", "meta"];
pub const VOID: &[&str] = &["br", "hr", "img", "link", "meta", "wbr", "input", "col", "source"];
/// Where Wikimedia Commons' pictures are: all under free licences.
const COMMONS: &[&str] = &[
    "//upload.wikimedia.org/wikipedia/commons/",
    "//thumb.wikimedia.org/wikipedia/commons/",
];

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#039;", "'")
        .replace("&amp;", "&")
}

/// The article's own HTML, inside its `mw-parser-output`.
pub fn content(html: &str) -> Option<&str> {
    // A main page has an earlier one, around its status icon.
    let rest = &html[html.find("id=\"mw-content-text\"")?..];
    let rest = &rest[rest.find("mw-parser-output")?..];
    let rest = &rest[rest.find('>')? + 1..];
    let end = [
        "<!-- \nNewPP limit report",
        "<!--\nNewPP limit report",
        "<div class=\"printfooter\"",
    ]
    .iter()
    .filter_map(|m| rest.find(m))
    .min()?;
    Some(&rest[..end])
}

/// The page's own name, when a redirect to it was asked for.
pub fn real_name(html: &str) -> Option<String> {
    let name = html.split_once("\"wgPageName\":\"")?.1.split_once("\",")?.0;
    let name: String = serde_json::from_str(&format!("\"{name}\"")).ok()?;
    Some(name.replace('_', " "))
}

/// A piece of HTML: a tag (with its brackets), or the text before one.
pub enum Piece<'a> {
    Tag(&'a str),
    Text(&'a str),
}

pub fn pieces(html: &str) -> impl Iterator<Item = Piece<'_>> {
    let mut rest = html;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let end = if let Some(c) = rest.strip_prefix("<!--") {
            c.find("-->").map_or(rest.len(), |i| i + 7)
        } else if rest.starts_with('<') {
            let mut quoted = false;
            rest.find(|c| {
                quoted ^= c == '"';
                c == '>' && !quoted
            })
            .map_or(rest.len(), |i| i + 1)
        } else {
            rest.find('<').unwrap_or(rest.len())
        };
        let (piece, after) = rest.split_at(end);
        rest = after;
        Some(if piece.starts_with('<') {
            Piece::Tag(piece)
        } else {
            Piece::Text(piece)
        })
    })
}

pub fn tag_name(tag: &str) -> &str {
    let t = tag.trim_start_matches(['<', '/']);
    &t[..t.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(t.len())]
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let rest = tag.split_once(&format!(" {name}=\""))?.1;
    rest.split_once('"').map(|(v, _)| v)
}

/// The book's page a link goes to, and its anchor.
fn page_of(href: &str) -> Option<(String, &str)> {
    let path = href.strip_prefix(SITE).unwrap_or(href).strip_prefix("/wiki/")?;
    let (path, anchor) = path.split_once('#').unwrap_or((path, ""));
    Some((named(&unescape(path)), anchor))
}

/// The content without what is left out.
fn kept(html: &str) -> impl Iterator<Item = Piece<'_>> {
    // The tag being left out, and how deep in tags of its name.
    let mut out: Option<(&str, u32)> = None;
    pieces(html).filter(move |p| {
        let Piece::Tag(t) = p else { return out.is_none() };
        let name = tag_name(t);
        let closing = t.starts_with("</");
        if let Some((of, depth)) = &mut out {
            if name == *of && !VOID.contains(&name) {
                *depth = if closing { *depth - 1 } else { *depth + 1 };
                if *depth == 0 {
                    out = None;
                }
            }
            return false;
        }
        if t.starts_with("<!--") {
            return false;
        }
        let drop = DROP_TAGS.contains(&name)
            || attr(t, "class").is_some_and(|c| c.split(' ').any(|c| DROP.contains(&c)));
        if drop && !closing && !VOID.contains(&name) {
            out = Some((name, 1));
        }
        !drop
    })
}

/// The pages of `book` the content links to, in order: a list's or a
/// heading's link gives a page its place, before one in a sentence.
pub fn links(html: &str, book: &str) -> Vec<String> {
    // Each page, and whether only sentences have named it so far.
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut sentence = false;
    for p in kept(html) {
        let Piece::Tag(t) = p else { continue };
        if tag_name(t) == "p" {
            sentence = !t.starts_with("</");
        }
        let Some((page, _)) = attr(t, "href").filter(|_| tag_name(t) == "a").and_then(page_of) else {
            continue;
        };
        let sub = page.strip_prefix(book).and_then(|r| r.strip_prefix('/'));
        if sub.is_none_or(|s| s.is_empty() || s == "Printable version") {
            continue;
        }
        match out.iter().position(|(p, _)| *p == page) {
            Some(i) if out[i].1 && !sentence => {
                out.remove(i);
            }
            Some(_) => continue,
            None => {}
        }
        out.push((page, sentence));
    }
    out.into_iter().map(|(p, _)| p).collect()
}

fn picture(tag: &str) -> Option<String> {
    let src = attr(tag, "src")?;
    let src = src.strip_prefix("https:").unwrap_or(src);
    // Without its query, which only says where it was seen.
    let src = src.split('?').next()?;
    COMMONS
        .iter()
        .any(|c| src.starts_with(c))
        .then(|| format!("https:{}", unescape(src)))
}

/// The pictures of Wikimedia Commons in the content.
pub fn pictures(html: &str) -> Vec<String> {
    kept(html)
        .filter_map(|p| match p {
            Piece::Tag(t) if tag_name(t) == "img" => picture(t),
            _ => None,
        })
        .collect()
}

/// What stands in for a picture left out: its words, unless they only
/// name an icon.
fn instead(alt: &str) -> Option<String> {
    let icon = alt.is_empty() || alt == "Information" || alt.starts_with("Logo of ");
    (!icon).then(|| format!("[{alt}]"))
}

/// The file with links to a place no chapter has going to the chapter.
pub fn settle(html: &str) -> String {
    let ids: BTreeSet<&str> = pieces(html)
        .filter_map(|p| match p {
            Piece::Tag(t) => attr(t, "id"),
            Piece::Text(_) => None,
        })
        .collect();
    let mut out = String::with_capacity(html.len());
    for p in pieces(html) {
        let (Piece::Tag(s) | Piece::Text(s)) = p;
        let dead = matches!(p, Piece::Tag(_))
            .then(|| attr(s, "href")?.strip_prefix('#').filter(|a| !ids.contains(a)))
            .flatten();
        match dead {
            Some(to) => {
                let chapter = to.split('-').next().filter(|c| ids.contains(c)).unwrap_or("");
                out += &s.replacen(&format!("\"#{to}\""), &format!("\"#{chapter}\""), 1);
            }
            None => out += s,
        }
    }
    out
}

/// Chapter `n`'s content for the file: links between chapters (`names`:
/// each one's number) stay in it, others go to the site, and ids are the chapter's own.
pub fn clean(
    html: &str,
    n: usize,
    names: &BTreeMap<String, usize>,
    pictures: &BTreeMap<String, String>,
) -> String {
    let mut out = String::with_capacity(html.len());
    // The words for a figure's left-out picture, unless it has a caption;
    // and whether the caption has begun.
    let mut words: Option<String> = None;
    let (mut figure, mut caption) = (false, false);
    // In a link to a page or picture that isn't there: only its words.
    let mut lost = false;
    for p in kept(html) {
        let t = match p {
            Piece::Text(t) => {
                if caption && !t.trim().is_empty() {
                    words = None;
                }
                out += t;
                continue;
            }
            Piece::Tag(t) => t,
        };
        match (tag_name(t), t.starts_with("</")) {
            ("figure", false) => figure = true,
            ("figcaption", closing) => caption = !closing,
            ("figure", true) => {
                figure = false;
                out += &words.take().unwrap_or_default();
            }
            ("a", false) if attr(t, "class").is_some_and(|c| c.split(' ').any(|c| c == "new")) => {
                lost = true;
                continue;
            }
            ("a", true) if std::mem::take(&mut lost) => continue,
            _ => {}
        }
        if tag_name(t) == "img" {
            let alt = attr(t, "alt").unwrap_or("");
            match picture(t).and_then(|u| pictures.get(&u)) {
                Some(data) => out += &format!("<img src=\"{data}\" alt=\"{alt}\">"),
                None if figure => words = instead(alt),
                None => out += &instead(alt).unwrap_or_default(),
            }
            continue;
        }
        let mut tag = t.to_owned();
        if let Some(id) = attr(t, "id") {
            tag = tag.replacen(&format!(" id=\"{id}\""), &format!(" id=\"c{n}-{id}\""), 1);
        }
        if let Some(href) = attr(t, "href") {
            let to = if let Some(a) = href.strip_prefix('#') {
                format!("#c{n}-{a}")
            } else if let Some((page, anchor)) = page_of(href) {
                match names.get(&page).copied() {
                    Some(i) if !anchor.is_empty() => format!("#c{i}-{anchor}"),
                    // The first page starts the file.
                    Some(0) => "#".into(),
                    Some(i) => format!("#c{i}"),
                    None => format!("{SITE}{}", href.strip_prefix(SITE).unwrap_or(href)),
                }
            } else if href.starts_with("//") {
                format!("https:{href}")
            } else if href.starts_with('/') {
                format!("{SITE}{href}")
            } else {
                href.to_owned()
            };
            tag = tag.replacen(&format!(" href=\"{href}\""), &format!(" href=\"{to}\""), 1);
        }
        out += &tag;
    }
    out
}
