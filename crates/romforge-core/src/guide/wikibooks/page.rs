//! A MediaWiki page's HTML: its content, the links and pictures in it,
//! and the content made ready for one file. MediaWiki writes regular
//! HTML (lower-case tags, attributes in double quotes), so a walk over
//! its tags is enough; the reader sanitizes the result like any guide.

use std::collections::BTreeMap;

use super::{SITE, named};

/// Left out, with all inside: menus and edit links. Not the notices
/// (`messagebox`): some credit where the text is from.
const DROP: &[&str] = &[
    "mw-editsection",
    "navbox",
    "noprint",
    "toc",
    "sidebar",
    "mw-cite-backlink",
    "mw-empty-elt",
];
const DROP_TAGS: &[&str] = &["style", "script", "noscript", "link", "meta"];
const VOID: &[&str] = &["br", "hr", "img", "link", "meta", "wbr", "input", "col", "source"];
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
enum Piece<'a> {
    Tag(&'a str),
    Text(&'a str),
}

fn pieces(html: &str) -> impl Iterator<Item = Piece<'_>> {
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

fn tag_name(tag: &str) -> &str {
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
            // A picture the page names but the site doesn't have.
            || attr(t, "typeof").is_some_and(|c| c.contains("mw:Error"))
            || attr(t, "class").is_some_and(|c| c.split(' ').any(|c| DROP.contains(&c)));
        if drop && !closing && !VOID.contains(&name) {
            out = Some((name, 1));
        }
        !drop
    })
}

/// The pages of `book` the content links to, in order.
pub fn links(html: &str, book: &str) -> Vec<String> {
    let mut out = Vec::new();
    for p in kept(html) {
        let Piece::Tag(t) = p else { continue };
        let Some((page, _)) = attr(t, "href").filter(|_| tag_name(t) == "a").and_then(page_of) else {
            continue;
        };
        let sub = page.strip_prefix(book).and_then(|r| r.strip_prefix('/'));
        if sub.is_some_and(|s| !s.is_empty() && s != "Printable version") && !out.contains(&page) {
            out.push(page);
        }
    }
    out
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

/// Chapter `n`'s content for the file: links between chapters (`names`: each one's number)
/// stay in it, others go to the site, and ids are the chapter's own.
pub fn clean(
    html: &str,
    n: usize,
    names: &BTreeMap<String, usize>,
    pictures: &BTreeMap<String, String>,
) -> String {
    let mut out = String::with_capacity(html.len());
    for p in kept(html) {
        let t = match p {
            Piece::Text(t) => {
                out += t;
                continue;
            }
            Piece::Tag(t) => t,
        };
        if tag_name(t) == "img" {
            let alt = attr(t, "alt").unwrap_or("");
            match picture(t).and_then(|u| pictures.get(&u)) {
                Some(data) => out += &format!("<img src=\"{data}\" alt=\"{alt}\">"),
                None if alt.is_empty() => {}
                None => out += &format!("[{alt}]"),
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
