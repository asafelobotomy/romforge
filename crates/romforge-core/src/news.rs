//! The Dashboard's news card: headlines from a few retro gaming sites
//! chosen for being trusted, popular and still posting. Their RSS or Atom
//! feeds are read only when the Dashboard is opened (at most once an hour,
//! unless asked), kept in the cache, and only links and pictures on each
//! site's own domain are kept. Which feeds are on is the owner's setting
//! [`crate::settings::key::NEWS_FEEDS`]; none turns the card off.

use serde::{Deserialize, Serialize};

mod cache;
mod date;
mod parse;
#[cfg(test)]
mod tests;
mod text;

pub use cache::{dir, gather, read_kept};
pub use parse::parse;

/// One site's feed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Feed {
    /// Kept in the setting: never renamed.
    pub id: &'static str,
    pub name: &'static str,
    /// Its front page: relative links are read against it.
    pub site: &'static str,
    pub url: &'static str,
    /// Links and pictures must be on this domain (or a host under it).
    pub domain: &'static str,
    /// What it covers, for the feed picker.
    pub about: &'static str,
    /// On until the owner says otherwise.
    pub default: bool,
}

/// The feeds the card can show, checked 2026-12-17 (each posted that
/// week, but Retro Game Corps, which posts long guides a few times a year).
pub const FEEDS: &[Feed] = &[
    Feed {
        id: "time-extension",
        name: "Time Extension",
        site: "https://www.timeextension.com/",
        url: "https://www.timeextension.com/feeds/latest",
        domain: "timeextension.com",
        about: "Retro news, reviews and features, daily",
        default: true,
    },
    Feed {
        id: "retro-dodo",
        name: "Retro Dodo",
        site: "https://retrododo.com/",
        url: "https://retrododo.com/feed/",
        domain: "retrododo.com",
        about: "Handhelds, emulation, homebrew and fan games",
        default: true,
    },
    Feed {
        id: "retrorgb",
        name: "RetroRGB",
        site: "https://www.retrorgb.com/",
        url: "https://www.retrorgb.com/feed",
        domain: "retrorgb.com",
        about: "Scalers, video signals, mods and retro hardware",
        default: true,
    },
    Feed {
        id: "retronauts",
        name: "Retronauts",
        site: "https://retronauts.com/",
        url: "https://retronauts.com/feed",
        domain: "retronauts.com",
        about: "The retro podcast, re-release roundups and articles",
        default: true,
    },
    Feed {
        id: "vghf",
        name: "Video Game History Foundation",
        site: "https://gamehistory.org/",
        url: "https://gamehistory.org/feed/",
        domain: "gamehistory.org",
        about: "Game preservation and history",
        default: true,
    },
    Feed {
        id: "retro-game-corps",
        name: "Retro Game Corps",
        site: "https://retrogamecorps.com/",
        url: "https://retrogamecorps.com/feed/",
        domain: "retrogamecorps.com",
        about: "In-depth handheld and emulation guides (a few a year)",
        default: false,
    },
];

/// How many headlines the card keeps, all feeds together.
pub const MAX_ITEMS: usize = 30;
/// How many of one feed's newest headlines are kept.
pub const PER_FEED: usize = 10;
/// How many headlines get their picture downloaded.
pub const MAX_PICTURES: usize = 12;
/// How long fetched news is shown before the feeds are read again.
pub const FRESH_SECS: u64 = 60 * 60;

pub fn by_id(id: &str) -> Option<&'static Feed> {
    FEEDS.iter().find(|f| f.id == id)
}

/// The feeds turned on, from the setting's value (comma-separated ids;
/// `None`: never set, so the default ones; empty: none).
pub fn chosen(setting: Option<&str>) -> Vec<&'static Feed> {
    match setting {
        None => FEEDS.iter().filter(|f| f.default).collect(),
        Some(v) => FEEDS
            .iter()
            .filter(|f| v.split(',').any(|id| id.trim() == f.id))
            .collect(),
    }
}

/// One headline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    /// Its feed's id.
    pub feed: String,
    pub title: String,
    /// The article, on its site's domain.
    pub link: String,
    /// Seconds since 1970; 0 when the feed gives no date it can be read by.
    pub published: i64,
    /// The first words of its summary, as plain text.
    pub summary: String,
    /// Its picture's URL as the feed gives it (on the site's domain).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
    /// That picture downloaded into the cache, for the card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

/// What the card shows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct News {
    /// Newest first.
    pub items: Vec<Item>,
    /// When the feeds were read, in seconds since 1970 (0: never).
    pub fetched_at: u64,
    /// The feeds it was read from, by id.
    pub feeds: Vec<String>,
    /// Feeds that couldn't be read this time: (name, why).
    pub failed: Vec<(String, String)>,
}

impl News {
    /// Whether this is still good for the feeds `ids`, at `now`.
    pub fn fresh_for(&self, ids: &[&str], now: u64) -> bool {
        self.fetched_at > 0
            && now.saturating_sub(self.fetched_at) < FRESH_SECS
            && self.feeds.iter().map(String::as_str).eq(ids.iter().copied())
    }
}

/// The newest of each feed's items ([`PER_FEED`]), all together newest
/// first, at most [`MAX_ITEMS`]. The same link twice is kept once.
pub fn merge(per_feed: Vec<Vec<Item>>) -> Vec<Item> {
    let mut all: Vec<Item> = Vec::new();
    for mut items in per_feed {
        items.sort_by_key(|i| std::cmp::Reverse(i.published));
        all.extend(items.into_iter().take(PER_FEED));
    }
    all.sort_by(|a, b| b.published.cmp(&a.published).then_with(|| a.title.cmp(&b.title)));
    let mut seen = std::collections::HashSet::new();
    all.retain(|i| seen.insert(i.link.clone()));
    all.truncate(MAX_ITEMS);
    all
}
