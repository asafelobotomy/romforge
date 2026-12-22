//! RetroAchievements' guides: the pages of its public wiki
//! (github.com/RetroAchievements/guides/wiki), found by the site's game
//! ID and read in romforge. The wiki states no licence, so its pages are
//! treated like rule 10's unlicensed data: each is fetched for the user
//! who opens it, with its authors' credits as written, and never shipped.
//!
//! The wiki's Home page lists a page per console, whose table gives each
//! game's guide and its game ID ([`refresh`], kept a week in
//! `cheevos_cache`). A guide's Markdown and pictures are kept under the
//! cache folder's `retroachievements/guides/`, which its pruning leaves,
//! so what was read (or saved with [`save`]) opens offline. Anyone may
//! edit the wiki, so pictures come only from the few hosts below, and the
//! page shows its text sanitized.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha1::{Digest as _, Sha1};

use super::{pictures, store};
use crate::fetch::{self, encode_segment, has_userinfo, host_name, on_domain};
use crate::job::{Cancel, Step};
use crate::{Error, atomic};

/// The wiki as a reader sees it, and as plain Markdown.
pub const WIKI: &str = "https://github.com/RetroAchievements/guides/wiki/";
const RAW: &str = "https://raw.githubusercontent.com/wiki/RetroAchievements/guides/";

/// How long the list, and a page once read, are kept before asking again.
const DAYS: u64 = 7;
/// The longest guide is about 1 MB.
const MAX_PAGE: u64 = 8 << 20;

/// Where the guides' pictures may come from: the site's own hosts,
/// GitHub's and Imgur; and its old bucket ([`BUCKET`]).
const HOSTS: &[&str] = &[
    "retroachievements.org",
    "github.com",
    "githubusercontent.com",
    "imgur.com",
];
const BUCKET: &str = "https://s3-eu-west-1.amazonaws.com/i.retroachievements.org/";

/// A guide the wiki lists for a game.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Guide {
    /// The wiki's page name.
    pub page: String,
    /// What it covers, in the list's words ("Full guide").
    pub label: String,
}

/// The guides by game ID.
pub type Index = BTreeMap<i64, Vec<Guide>>;

/// The links (label, target) in a piece of Markdown; brackets in a label
/// and parentheses in a target may nest, as the wiki's page names do.
fn links(md: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    for (i, _) in md.match_indices("](") {
        let mut depth = 0;
        let open = md[..i].char_indices().rev().find_map(|(at, c)| match c {
            ']' => {
                depth += 1;
                None
            }
            '[' if depth == 0 => Some(at + 1),
            '[' => {
                depth -= 1;
                None
            }
            _ => None,
        });
        let rest = &md[i + 2..];
        let mut depth = 0;
        let close = rest.char_indices().find_map(|(at, c)| match c {
            '(' => {
                depth += 1;
                None
            }
            ')' if depth == 0 => Some(at),
            ')' => {
                depth -= 1;
                None
            }
            _ => None,
        });
        if let (Some(open), Some(close)) = (open, close) {
            out.push((&md[open..i], rest[..close].trim()));
        }
    }
    out
}

/// Whether `page` can be a page's name on the wiki.
fn page_name(page: &str) -> bool {
    !page.is_empty() && page.len() <= 200 && !page.contains(['/', '\\']) && !page.contains(char::is_control)
}

/// The wiki page a link goes to: a bare page name or its full address.
fn page_of(target: &str) -> Option<String> {
    let target = target.split('#').next()?;
    let name = match target.get(..WIKI.len()) {
        Some(start) if start.eq_ignore_ascii_case(WIKI) => &target[WIKI.len()..],
        _ if target.contains("://") => return None,
        _ => target,
    };
    let name = fetch::decode_segment(name);
    page_name(&name).then_some(name)
}

/// The list's label in words.
fn label(s: &str) -> String {
    match s.trim().to_ascii_lowercase().as_str() {
        "full" => "Full guide".into(),
        "partial" => "Partial guide".into(),
        "[m]" => "Missable achievements".into(),
        "wip" | "heavy wip" => "Unfinished guide".into(),
        "" => "Guide".into(),
        _ => s.trim().to_owned(),
    }
}

/// The consoles' pages the wiki's Home lists under its Directory.
fn directory(home: &str) -> Vec<String> {
    let from = home.find("## Directory").unwrap_or(0);
    home[from..]
        .lines()
        .filter(|l| l.trim_start().starts_with(['*', '-']))
        .flat_map(links)
        .filter_map(|(_, t)| page_of(t))
        .collect()
}

/// Add a console page's table to `index`: `|Game|Guide|RA Page|`, a row
/// for each guide; one guide may be for several games.
fn read_table(md: &str, index: &mut Index) {
    const GAME: &str = "retroachievements.org/game/";
    for line in md.lines().filter(|l| l.starts_with('|')) {
        let all = links(line);
        let ids = all.iter().filter_map(|(_, t)| {
            let id = &t[t.find(GAME)? + GAME.len()..];
            let end = id.find(|c: char| !c.is_ascii_digit()).unwrap_or(id.len());
            id[..end].parse::<i64>().ok()
        });
        for id in ids {
            for (l, t) in &all {
                let Some(page) = page_of(t) else { continue };
                let list = index.entry(id).or_default();
                if !list.iter().any(|g| g.page == page) {
                    list.push(Guide {
                        page,
                        label: label(l),
                    });
                }
            }
        }
    }
}

fn fetch_page(page: &str) -> Result<Option<String>, Error> {
    let url = format!("{RAW}{}.md", encode_segment(page));
    let body = fetch::request(&fetch::Request {
        max_body: Some(MAX_PAGE),
        timeout: Some(Duration::from_secs(60)),
        ..fetch::Request::get(&url)
    })?;
    Ok(body.map(|b| String::from_utf8_lossy(&b).into_owned()))
}

/// The guides kept, and when they were asked for.
pub fn index(conn: &Connection) -> Result<Option<(Index, i64)>, Error> {
    store::get(conn, store::GUIDES)
}

/// Ask the wiki for its lists, unless they were asked for this week (and
/// not `force`). Returns whether it was asked. All or nothing: a list cut
/// short would look like games without guides.
pub fn refresh(conn: &Connection, force: bool, cancel: &Cancel) -> Result<bool, Error> {
    let fresh = |at: i64| store::now() - at < DAYS as i64 * 86_400;
    if !force && index(conn)?.is_some_and(|(_, at)| fresh(at)) {
        return Ok(false);
    }
    let home = fetch_page("Home")?.unwrap_or_default();
    let mut out = Index::new();
    for page in directory(&home) {
        cancel.check()?;
        if let Some(md) = fetch_page(&page)? {
            read_table(&md, &mut out);
        }
    }
    if out.is_empty() {
        return Err(Error::Cheevos(
            "RetroAchievements' guides wiki has no list romforge can read".into(),
        ));
    }
    store::put(conn, store::GUIDES, &out)?;
    Ok(true)
}

fn dir(cache: &Path) -> PathBuf {
    cache.join(pictures::DIR).join("guides")
}

fn named(s: &str) -> String {
    Sha1::digest(s.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn page_file(cache: &Path, page: &str) -> PathBuf {
    dir(cache).join(format!("{}.md", named(page)))
}

/// Says a guide's pictures were all asked for ([`save`]).
fn saved_file(cache: &Path, page: &str) -> PathBuf {
    page_file(cache, page).with_extension("saved")
}

/// A guide's page as kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Page {
    pub page: String,
    /// Its Markdown.
    pub text: String,
    /// Where it is on the site.
    pub url: String,
    /// Kept with its pictures for reading offline.
    pub saved: bool,
    /// The copy is an older one: the wiki couldn't be reached.
    pub offline: bool,
}

/// A page of the wiki: the kept copy when it is of this week (and not
/// `fresh`), else asked for; the kept copy again when that fails.
pub fn page(cache: &Path, page: &str, fresh: bool) -> Result<Page, Error> {
    if !page_name(page) {
        return Err(Error::Cheevos(format!("not a page of the guides wiki: {page}")));
    }
    let file = page_file(cache, page);
    let kept = std::fs::read_to_string(&file).ok();
    let recent = std::fs::metadata(&file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < Duration::from_secs(DAYS * 86_400));
    let (text, offline) = match kept {
        Some(t) if recent && !fresh => (t, false),
        kept => match (fetch_page(page), kept) {
            (Ok(Some(t)), _) => {
                std::fs::create_dir_all(dir(cache))?;
                atomic::write(&file, t.as_bytes())?;
                (t, false)
            }
            (_, Some(t)) => (t, true),
            (Ok(None), None) => {
                return Err(Error::Cheevos(format!(
                    "RetroAchievements' guides wiki has no page “{page}”"
                )));
            }
            (Err(e), None) => return Err(e),
        },
    };
    Ok(Page {
        page: page.to_owned(),
        text,
        url: format!("{WIKI}{}", encode_segment(page)),
        saved: saved_file(cache, page).is_file(),
        offline,
    })
}

/// Whether a guide's picture at `url` may be fetched.
fn allowed(url: &str) -> bool {
    url.starts_with("https://")
        && !has_userinfo(url)
        && (HOSTS.iter().any(|h| on_domain(host_name(url), h)) || url.starts_with(BUCKET))
}

/// The extension of a picture, by its first bytes.
pub(crate) fn picture_kind(b: &[u8]) -> Option<&'static str> {
    match b {
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xff, 0xd8, 0xff, ..] => Some("jpg"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        _ => None,
    }
}

/// A guide's picture on disk, fetched first if it isn't yet; `None` for
/// one from elsewhere, gone, or not a picture.
pub fn picture(cache: &Path, url: &str) -> Result<Option<PathBuf>, Error> {
    // http:// links to these hosts work as https.
    let url = &url
        .strip_prefix("http://")
        .map_or_else(|| url.to_owned(), |r| format!("https://{r}"));
    if !allowed(url) {
        return Ok(None);
    }
    let base = dir(cache).join(named(url));
    for ext in ["png", "jpg", "gif", "webp"] {
        let f = base.with_extension(ext);
        if f.is_file() {
            return Ok(Some(f));
        }
    }
    let Some(bytes) = fetch::get_image(url)? else {
        return Ok(None);
    };
    let Some(ext) = picture_kind(&bytes) else {
        return Ok(None);
    };
    std::fs::create_dir_all(dir(cache))?;
    let file = base.with_extension(ext);
    atomic::write(&file, &bytes)?;
    Ok(Some(file))
}

/// What [`save`] kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Saved {
    pub pictures: usize,
    /// Pictures that couldn't be had (gone, or on another host).
    pub missing: usize,
}

/// Keep a guide for reading offline: its text now, and each of
/// `pictures` (as the page read them from the text). With `scan`, only
/// when the antivirus finds them all clean; else its files are removed.
pub fn save(
    cache: &Path,
    name: &str,
    pictures: &[String],
    scan: bool,
    cancel: &Cancel,
    step: &mut dyn FnMut(Step),
) -> Result<Saved, Error> {
    page(cache, name, false)?;
    let mut files = vec![page_file(cache, name)];
    let mut out = Saved::default();
    for (i, url) in pictures.iter().enumerate() {
        cancel.check()?;
        step(Step::new(i as u64, pictures.len() as u64, "Pictures"));
        match picture(cache, url) {
            Ok(Some(f)) => {
                out.pictures += 1;
                files.push(f);
            }
            // The network gone: not saved, and said so.
            Err(e @ (Error::Unreachable(_) | Error::RateLimited(_))) => return Err(e),
            _ => out.missing += 1,
        }
    }
    if scan {
        step(Step::new(
            pictures.len() as u64,
            pictures.len() as u64,
            "Checking for malware",
        ));
        let all: Vec<&Path> = files.iter().map(PathBuf::as_path).collect();
        if let Err(e) = crate::av::check_downloads(&all, "the guide") {
            for f in &files {
                let _ = std::fs::remove_file(f);
            }
            let _ = std::fs::remove_file(saved_file(cache, name));
            return Err(e);
        }
    }
    atomic::write(&saved_file(cache, name), b"")?;
    Ok(out)
}

#[cfg(test)]
mod tests;
