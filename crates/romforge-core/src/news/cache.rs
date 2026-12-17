//! Reading the chosen feeds, at most once an hour, into romforge's cache
//! folder (`news/`): the headlines as `news.json`, and the pictures of the
//! newest beside it, named by their URL's hash. Pictures no headline uses
//! any more go.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{Feed, MAX_PICTURES, News, merge, parse};
use crate::Error;

const FILE: &str = "news.json";
/// The most a feed may be: the busiest are a few hundred KB.
const MAX_FEED: u64 = 8 << 20;
const FEED_TIMEOUT: Duration = Duration::from_secs(30);

/// Where the news is kept.
pub fn dir() -> PathBuf {
    crate::enrich::default_cache_dir().join(crate::layout::NEWS_DIR)
}

/// The news kept in `dir`, whatever its age.
pub fn read_kept(dir: &Path) -> Option<News> {
    serde_json::from_slice(&std::fs::read(dir.join(FILE)).ok()?).ok()
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn get_feed(url: &str) -> Result<Vec<u8>, Error> {
    let req = crate::fetch::Request {
        max_body: Some(MAX_FEED),
        timeout: Some(FEED_TIMEOUT),
        headers: vec![(
            "Accept",
            "application/rss+xml, application/atom+xml, application/xml;q=0.9, */*;q=0.5".into(),
        )],
        ..crate::fetch::Request::get(url)
    };
    crate::fetch::request(&req)?.ok_or_else(|| Error::Http(format!("{url}: HTTP 404")))
}

/// The news for `feeds`: what `dir` keeps while it is fresh (and not
/// `refresh`), else read again from the sites. A feed that fails keeps its
/// last headlines and is named in `failed`.
pub fn gather(dir: &Path, feeds: &[&Feed], refresh: bool) -> News {
    gather_with(dir, feeds, refresh, now(), &get_feed, &crate::fetch::get_image)
}

type Get<'a> = &'a dyn Fn(&str) -> Result<Vec<u8>, Error>;
type GetImage<'a> = &'a dyn Fn(&str) -> Result<Option<Vec<u8>>, Error>;

pub(super) fn gather_with(
    dir: &Path,
    feeds: &[&Feed],
    refresh: bool,
    now: u64,
    get: Get,
    get_image: GetImage,
) -> News {
    let ids: Vec<&str> = feeds.iter().map(|f| f.id).collect();
    let kept = read_kept(dir).unwrap_or_default();
    if feeds.is_empty() {
        return News::default();
    }
    if !refresh && kept.fresh_for(&ids, now) {
        return kept;
    }
    let mut failed = Vec::new();
    let mut per_feed = Vec::new();
    for f in feeds {
        match get(f.url).and_then(|b| parse(f, &b)) {
            Ok(items) => per_feed.push(items),
            Err(e) => {
                failed.push((f.name.to_owned(), e.to_string()));
                per_feed.push(kept.items.iter().filter(|i| i.feed == f.id).cloned().collect());
            }
        }
    }
    let mut items = merge(per_feed);
    let _ = std::fs::create_dir_all(dir);
    for i in items.iter_mut().take(MAX_PICTURES) {
        i.image = i.image_url.as_deref().and_then(|u| picture(dir, u, get_image));
    }
    prune(dir, &items);
    let news = News {
        items,
        fetched_at: now,
        feeds: ids.iter().map(|s| (*s).to_owned()).collect(),
        failed,
    };
    if let Ok(json) = serde_json::to_vec(&news) {
        let _ = crate::atomic::write(&dir.join(FILE), &json);
    }
    news
}

/// `url`'s picture in `dir`, downloaded unless it is there already.
fn picture(dir: &Path, url: &str, get_image: GetImage) -> Option<String> {
    let name = format!(
        "{}.img",
        crate::hash::hex(&<sha1::Sha1 as sha1::Digest>::digest(url.as_bytes()))
    );
    let path = dir.join(name);
    if !path.exists() {
        let bytes = get_image(url).ok()??;
        // Only a picture the image library can read is kept.
        image::guess_format(&bytes).ok()?;
        crate::atomic::write(&path, &bytes).ok()?;
    }
    Some(path.to_string_lossy().into_owned())
}

/// Remove the pictures in `dir` that no headline of `items` uses.
fn prune(dir: &Path, items: &[super::Item]) {
    let used: std::collections::HashSet<&str> = items.iter().filter_map(|i| i.image.as_deref()).collect();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "img") && !used.contains(p.to_string_lossy().as_ref()) {
            let _ = std::fs::remove_file(&p);
        }
    }
}
