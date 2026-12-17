//! What the fullscreen mode shows of the game in focus: each detail can be
//! turned off, in Settings → Display or in the mode's Start → Details. One
//! set for every layout.

use rusqlite::Connection;

use crate::Error;

/// Every detail, in the order they are shown and listed, with its name
/// in Settings and Start → Details: the logo (else the title), the
/// platform, the release date, genre, players, game modes, developer,
/// publisher, age rating, community rating, region and edition, what a
/// hack or translation was made from, play time, where it is sold on PC
/// (Steam and GOG), the overview, and the fanart behind the home screen.
pub const FS_DETAILS: &[(&str, &str)] = &[
    ("logo", "Logo (else title)"),
    ("platform", "Platform"),
    ("released", "Release date"),
    ("genre", "Genre"),
    ("players", "Players"),
    ("modes", "Modes"),
    ("developer", "Developer"),
    ("publisher", "Publisher"),
    ("rating", "Age rating"),
    ("community", "Community rating"),
    ("edition", "Region and edition"),
    ("derived", "Hack or translation of"),
    ("played", "Play time"),
    ("stores", "Steam and GOG"),
    ("overview", "Overview"),
    ("backdrop", "Fanart backdrop"),
];

/// The ones shown until the user picks: the rest would make the screen
/// busier than it was before they existed.
const SHOWN: &[&str] = &[
    "logo",
    "platform",
    "released",
    "genre",
    "players",
    "developer",
    "community",
    "derived",
    "played",
    "stores",
    "overview",
];

/// Details added after rows were first kept: a row from before it names
/// only the shown ones, so these count as never seen there and show as
/// [`SHOWN`] says.
const ADDED_LATER: &[&str] = &["stores"];

/// The `settings` row they are kept in: the shown ones and, after a `-`,
/// the ones turned off, comma-separated ([`row_value`]); a detail it
/// names neither way (one added since) shows as [`SHOWN`] says; no row:
/// [`SHOWN`].
const KEY: &str = super::key::FS_DETAILS;

/// A choice as the app lists it: the value kept and its name.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Choice {
    pub value: &'static str,
    pub label: &'static str,
}

pub(super) fn choices(of: &[(&'static str, &'static str)]) -> Vec<Choice> {
    of.iter().map(|&(value, label)| Choice { value, label }).collect()
}

/// What the app needs to list the details: each one, and those shown
/// until the user picks.
#[derive(Debug, Clone, serde::Serialize)]
pub struct DetailsInfo {
    pub details: Vec<Choice>,
    pub shown: Vec<String>,
}

pub fn fs_details_info() -> DetailsInfo {
    DetailsInfo {
        details: choices(FS_DETAILS),
        shown: default_fs_details(),
    }
}

pub fn default_fs_details() -> Vec<String> {
    SHOWN.iter().map(|&d| d.to_owned()).collect()
}

/// `shown` as it is kept: known details only, each once, in
/// [`FS_DETAILS`]' order.
pub fn clean_fs_details<S: AsRef<str>>(shown: &[S]) -> Vec<String> {
    FS_DETAILS
        .iter()
        .filter(|(d, _)| shown.iter().any(|s| s.as_ref() == *d))
        .map(|&(d, _)| d.to_owned())
        .collect()
}

pub(super) fn load(conn: &Connection) -> Result<Vec<String>, Error> {
    let row: Option<String> = super::row::get(conn, KEY)?;
    Ok(match row {
        Some(v) => from_row(&v),
        None => default_fs_details(),
    })
}

/// The shown details a kept row says.
pub(super) fn from_row(row: &str) -> Vec<String> {
    let words: Vec<&str> = row.split(',').map(str::trim).filter(|w| !w.is_empty()).collect();
    let shown: Vec<&str> = words.iter().copied().filter(|w| !w.starts_with('-')).collect();
    let off: Vec<&str> = words.iter().filter_map(|w| w.strip_prefix('-')).collect();
    // A row from before `-` was kept names only the shown ones: every
    // other detail it knew of was off.
    let legacy = off.is_empty();
    FS_DETAILS
        .iter()
        .map(|&(d, _)| d)
        .filter(|d| {
            shown.contains(d)
                || (!off.contains(d) && (!legacy || ADDED_LATER.contains(d)) && SHOWN.contains(d))
        })
        .map(str::to_owned)
        .collect()
}

/// `shown` (cleaned) as its row keeps it: the shown ones, then `-` and
/// each one turned off.
pub(super) fn row_value<S: AsRef<str>>(shown: &[S]) -> String {
    let shown = clean_fs_details(shown);
    let off = FS_DETAILS
        .iter()
        .filter(|(d, _)| !shown.iter().any(|s| s == d))
        .map(|(d, _)| format!("-{d}"));
    shown.iter().cloned().chain(off).collect::<Vec<_>>().join(",")
}

/// Keep `shown` (cleaned) and return what was kept.
pub fn save_fs_details<S: AsRef<str>>(conn: &Connection, shown: &[S]) -> Result<Vec<String>, Error> {
    let shown = clean_fs_details(shown);
    super::row::set(conn, KEY, &row_value(&shown))?;
    Ok(shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute("CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT)", [])
            .unwrap();
        c
    }

    #[test]
    fn unset_shows_the_defaults_and_none_stays_none() {
        let c = conn();
        assert_eq!(load(&c).unwrap(), default_fs_details());
        assert!(!default_fs_details().contains(&"backdrop".to_owned()));
        assert!(
            default_fs_details()
                .iter()
                .all(|d| FS_DETAILS.iter().any(|(k, _)| k == d))
        );
        save_fs_details::<&str>(&c, &[]).unwrap();
        assert!(load(&c).unwrap().is_empty(), "all turned off stays off");
    }

    #[test]
    fn kept_in_order_without_unknowns_or_repeats() {
        let c = conn();
        let kept = save_fs_details(&c, &["overview", "wings", "logo", "logo"]).unwrap();
        assert_eq!(kept, ["logo", "overview"]);
        assert_eq!(load(&c).unwrap(), kept);
    }

    #[test]
    fn a_detail_added_later_shows_on_a_row_from_before() {
        // A row kept before "stores" existed: it shows by default there…
        let mut was = from_row("logo,overview");
        assert_eq!(was, ["logo", "stores", "overview"]);
        // …and an empty one only gains it.
        was = from_row("");
        assert_eq!(was, ["stores"]);
        // Turned off since, it stays off; turned on, on.
        let c = conn();
        save_fs_details(&c, &["logo"]).unwrap();
        assert_eq!(load(&c).unwrap(), ["logo"]);
        save_fs_details(&c, &["stores"]).unwrap();
        assert_eq!(load(&c).unwrap(), ["stores"]);
        // One unknown to a new row shows as the defaults say.
        assert_eq!(
            from_row("logo,-overview"),
            [
                "logo",
                "platform",
                "released",
                "genre",
                "players",
                "developer",
                "community",
                "derived",
                "played",
                "stores"
            ]
        );
    }
}
