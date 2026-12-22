//! Wikibooks' game guides (en.wikibooks.org), downloaded on the user's
//! click and kept as a guide like their own files.
//!
//! The text is CC BY-SA 4.0: the copy says where it is from, who wrote
//! it, its licence and what romforge changed. Its pictures are only
//! Wikimedia Commons' (free licences; each links to the page that names
//! its author), as Wikibooks' own may be there as fair use. The books
//! offered are the ones read through and found usable (`books.tsv`);
//! many others are stubs.
//!
//! Only `/wiki/` pages are read, as its robots.txt allows (not its API),
//! one at a time. A book's chapters are joined into one HTML file with
//! its pictures inside, so it reads offline.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use base64::Engine as _;
use rusqlite::Connection;
use serde::Serialize;

use super::Guide;
use crate::fetch::{self, decode_segment};
use crate::job::{Cancel, Step};
use crate::{Error, wikidata};

mod page;

const SITE: &str = "https://en.wikibooks.org";
/// Book page, how much it covers, system keys, titles (`|` between).
const BOOKS: &str = include_str!("wikibooks/books.tsv");
/// The longest page is well under this.
const MAX_PAGE: u64 = 8 << 20;
/// The most chapters taken, and bytes of pictures put in the file (its
/// Base64 is a third more, and a text guide is 16 MB at most).
const MAX_CHAPTERS: usize = 80;
const MAX_PICTURES: usize = 9 << 20;

/// A book Wikibooks has for a game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Offer {
    /// Its page: "Final Fantasy VI".
    pub book: String,
    /// How much it covers, in words.
    pub covers: String,
    pub url: String,
}

fn address(page: &str) -> String {
    let path: Vec<String> = page
        .replace(' ', "_")
        .split('/')
        .map(fetch::encode_segment)
        .collect();
    format!("{SITE}/wiki/{}", path.join("/"))
}

/// What a downloaded book is called among the game's guides.
pub fn name(book: &str) -> String {
    format!("{} (Wikibooks)", book.replace('/', " - "))
}

/// The books for a game, by its system and title.
pub fn offers(system: &str, title: &str) -> Vec<Offer> {
    let want = wikidata::normalize(title);
    BOOKS
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let mut f = l.split('\t');
            let (book, covers, systems, titles) = (f.next()?, f.next()?, f.next()?, f.next()?);
            (systems.split('|').any(|s| s == system)
                && titles.split('|').any(|t| wikidata::normalize(t) == want))
            .then(|| Offer {
                book: book.to_owned(),
                covers: covers.to_owned(),
                url: address(book),
            })
        })
        .collect()
}

fn get_page(page: &str) -> Result<Option<String>, Error> {
    let body = fetch::request(&fetch::Request {
        max_body: Some(MAX_PAGE),
        timeout: Some(Duration::from_secs(60)),
        ..fetch::Request::get(&address(page))
    })?;
    Ok(body.map(|b| String::from_utf8_lossy(&b).into_owned()))
}

/// The book's pages in reading order, each with its content's HTML: the
/// main page, its chapters as it links them, and theirs after each.
fn chapters(
    book: &str,
    get: &mut dyn FnMut(&str) -> Result<Option<String>, Error>,
    cancel: &Cancel,
    step: &mut dyn FnMut(Step),
) -> Result<Vec<(String, String)>, Error> {
    let gone = || Error::Guide(format!("Wikibooks has no page “{book}” romforge can read"));
    let mut out: Vec<(String, String)> = Vec::new();
    let mut todo = vec![(book.to_owned(), 0)];
    let mut seen = vec![book.to_owned()];
    while let Some((name, depth)) = todo.pop() {
        cancel.check()?;
        step(Step::new(out.len() as u64, seen.len() as u64, "Chapters"));
        let html = get(&name)?;
        let Some(text) = html.as_deref().and_then(page::content) else {
            if out.is_empty() {
                return Err(gone());
            }
            continue;
        };
        if depth < 2 {
            let mut next: Vec<(String, u8)> = Vec::new();
            for link in page::links(text, book) {
                if seen.len() < MAX_CHAPTERS && !seen.contains(&link) {
                    seen.push(link.clone());
                    next.push((link, depth + 1));
                }
            }
            // Taken from the end: the first link is read next.
            todo.extend(next.into_iter().rev());
        }
        out.push((name, text.to_owned()));
    }
    Ok(out)
}

/// One HTML file of the chapters, its pictures' places given by
/// `picture` (a `data:` address, or none).
fn bind(book: &str, pages: &[(String, String)], pictures: &BTreeMap<String, String>) -> String {
    let title = page::escape(book);
    let url = address(book);
    let names: Vec<&str> = pages.iter().map(|(n, _)| n.as_str()).collect();
    let mut out = format!(
        "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>{title}</title></head><body>\n\
         <h1>{title}</h1>\n\
         <p>From <a href=\"{url}\">{title}</a> on Wikibooks, written by \
         <a href=\"{SITE}/w/index.php?title={}&amp;action=history\">its contributors</a>. The text is under the \
         <a href=\"https://creativecommons.org/licenses/by-sa/4.0/\">Creative Commons \
         Attribution-ShareAlike 4.0 licence</a>, and so is this copy. romforge joined its chapters into one page \
         and left out menus and some pictures. Each picture links to the page naming its author and licence.</p>\n",
        fetch::encode_segment(&book.replace(' ', "_")),
    );
    for (i, (name, text)) in pages.iter().enumerate() {
        if i > 0 {
            let short = name.strip_prefix(book).unwrap_or(name).trim_start_matches('/');
            out += &format!("<h1 id=\"c{i}\">{}</h1>\n", page::escape(short));
        }
        out += &page::clean(text, i, &names, pictures);
        out.push('\n');
    }
    out + "</body></html>\n"
}

/// Where a downloaded book goes, and whether the antivirus looks at it
/// first (Settings' "Check downloads for malware").
pub struct To<'a> {
    pub media: &'a Path,
    pub staging: &'a Path,
    pub scan: bool,
}

/// Download `book` (one [`offers`] gave) and keep it as a guide of the game.
pub fn download(
    conn: &Connection,
    to: &To,
    (system, game): (&str, &str),
    book: &str,
    cancel: &Cancel,
    step: &mut dyn FnMut(Step),
) -> Result<Guide, Error> {
    if !offers(system, game).iter().any(|o| o.book == book) {
        return Err(Error::Guide(format!(
            "“{book}” isn't a guide romforge offers for {game}"
        )));
    }
    let pages = chapters(book, &mut get_page, cancel, step)?;
    let mut wanted: Vec<String> = Vec::new();
    for (_, text) in &pages {
        for p in page::pictures(text) {
            if !wanted.contains(&p) {
                wanted.push(p);
            }
        }
    }
    let mut pictures = BTreeMap::new();
    let mut size = 0;
    for (i, url) in wanted.iter().enumerate() {
        cancel.check()?;
        step(Step::new(i as u64, wanted.len() as u64, "Pictures"));
        let bytes = match fetch::get_image(url) {
            Ok(Some(b)) => b,
            Err(e @ (Error::Unreachable(_) | Error::RateLimited(_))) => return Err(e),
            _ => continue,
        };
        let Some(kind) = crate::cheevos::guides::picture_kind(&bytes) else {
            continue;
        };
        if size + bytes.len() > MAX_PICTURES {
            continue;
        }
        size += bytes.len();
        let mime = if kind == "jpg" { "jpeg" } else { kind };
        let data = base64::engine::general_purpose::STANDARD.encode(&bytes);
        pictures.insert(url.clone(), format!("data:image/{mime};base64,{data}"));
    }
    keep(conn, to, (system, game), book, &bind(book, &pages, &pictures))
}

/// Keep `html` as the game's guide `book`, once it is checked.
pub fn keep(
    conn: &Connection,
    to: &To,
    (system, game): (&str, &str),
    book: &str,
    html: &str,
) -> Result<Guide, Error> {
    // A folder of its own, however many run at once: the guide takes its
    // name from the file's.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = to.staging.join(format!("guide-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(format!("{}.html", crate::organize::sanitize(&name(book))));
    let kept = crate::atomic::write(&file, html.as_bytes())
        .map_err(Error::from)
        .and_then(|()| match to.scan {
            true => crate::av::check_download(&file, "the guide from Wikibooks"),
            false => Ok(()),
        })
        .and_then(|()| super::add(conn, to.media, system, game, &file));
    let _ = std::fs::remove_dir_all(&dir);
    kept
}

/// A page's name as an address spells it: "Final_Fantasy_VI/Bosses".
fn named(path: &str) -> String {
    path.split('/')
        .map(decode_segment)
        .collect::<Vec<_>>()
        .join("/")
        .replace('_', " ")
}

#[cfg(test)]
mod tests;
