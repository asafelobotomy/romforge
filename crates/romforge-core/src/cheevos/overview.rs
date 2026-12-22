//! The Achievements page: everything kept, put together without the
//! network. A game's play time is the site's (what the emulators
//! reported) beside romforge's own (its play sessions), where the game is
//! in the library.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

use super::guides::{self, Guide};
use super::link::{self, Linked};
use super::{Account, Award, GameDetail, GameProgress, Options, Profile, Unlock, account, options, store};
use crate::Error;

/// The account as the page shows it: no secrets, only whether they are set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AccountView {
    pub user: String,
    /// Emulators can sign in (a connect token is kept).
    pub emulators: bool,
    /// The page can read progress (a Web API key is kept).
    pub web: bool,
}

impl AccountView {
    pub fn of(a: &Account) -> Self {
        AccountView {
            user: a.user.clone(),
            emulators: a.token.is_some(),
            web: a.web_key.is_some(),
        }
    }
}

/// A game played, with its play time and its library row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Played {
    #[serde(flatten)]
    pub progress: GameProgress,
    /// The site's, in seconds, once its set was asked for.
    pub playtime: Option<i64>,
    /// romforge's own, in seconds.
    pub local_seconds: u64,
    pub row_id: Option<String>,
    pub guides: Vec<Guide>,
}

/// A game of the library with a set, and how far the account is in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InLibrary {
    #[serde(flatten)]
    pub linked: Linked,
    pub earned: i64,
    pub local_seconds: u64,
    pub guides: Vec<Guide>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Totals {
    pub games: usize,
    pub mastered: usize,
    pub beaten: usize,
    pub earned: i64,
    pub earned_hardcore: i64,
    pub possible: i64,
    /// The site's, over the games whose set was asked for.
    pub playtime: i64,
    pub local_seconds: u64,
    /// Library games with a set, and the achievements left in them.
    pub library_sets: usize,
    pub library_left: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Overview {
    pub account: Option<AccountView>,
    pub options: Options,
    pub profile: Option<Profile>,
    pub games: Vec<Played>,
    pub unlocks: Vec<Unlock>,
    pub awards: Vec<Award>,
    pub library: Vec<InLibrary>,
    pub totals: Totals,
    pub synced_at: Option<i64>,
    /// The emulators (settings names) that track achievements.
    pub tracking: Vec<String>,
}

pub fn overview(conn: &Connection) -> Result<Overview, Error> {
    let account = account(conn)?.map(|a| AccountView::of(&a));
    let mut out = Overview {
        account,
        options: options(conn)?,
        tracking: super::emulators::TRACKING
            .iter()
            .map(|s| (*s).to_owned())
            .collect(),
        ..Overview::default()
    };
    if out.account.is_none() {
        return Ok(out);
    }
    out.profile = store::value(conn, store::PROFILE)?;
    out.unlocks = store::value(conn, store::UNLOCKS)?.unwrap_or_default();
    out.awards = store::value(conn, store::AWARDS)?.unwrap_or_default();
    out.synced_at = store::value(conn, store::SYNCED)?;

    let local: HashMap<(String, String), u64> = crate::launch::play_summary(conn)?
        .into_iter()
        .map(|p| ((p.system, p.title), p.seconds))
        .collect();
    let seconds = |l: &Linked| {
        local
            .get(&(l.system.clone(), l.title.clone()))
            .copied()
            .unwrap_or(0)
    };
    let linked = link::linked(conn)?;
    let mut rows: HashMap<i64, (Option<String>, u64)> = HashMap::new();
    for l in &linked {
        let r = rows.entry(l.set.game_id).or_insert((Some(l.row_id.clone()), 0));
        r.1 += seconds(l);
    }
    let details: HashMap<i64, GameDetail> = store::games_kept(conn)?
        .into_iter()
        .filter_map(|(b, _)| serde_json::from_str::<GameDetail>(&b).ok())
        .map(|d| (d.game_id, d))
        .collect();

    let guides = guides::index(conn)?.map(|(i, _)| i).unwrap_or_default();
    let guides_for = |id: i64| guides.get(&id).cloned().unwrap_or_default();

    let games: Vec<GameProgress> = store::value(conn, store::GAMES)?.unwrap_or_default();
    let earned: HashMap<i64, i64> = games.iter().map(|g| (g.game_id, g.earned)).collect();
    let t = &mut out.totals;
    t.games = games.len();
    for g in &games {
        t.earned += g.earned;
        t.earned_hardcore += g.earned_hardcore;
        t.possible += g.total;
        match g.award.as_deref() {
            Some("mastered" | "completed") => t.mastered += 1,
            Some(a) if a.starts_with("beaten") => t.beaten += 1,
            _ => {}
        }
    }
    out.games = games
        .into_iter()
        .map(|g| {
            let (row_id, local_seconds) = rows.get(&g.game_id).cloned().unwrap_or((None, 0));
            let playtime = details.get(&g.game_id).map(|d| d.playtime);
            Played {
                guides: guides_for(g.game_id),
                progress: g,
                playtime,
                local_seconds,
                row_id,
            }
        })
        .collect();
    out.totals.playtime = out.games.iter().filter_map(|g| g.playtime).sum();
    out.totals.local_seconds = out.games.iter().map(|g| g.local_seconds).sum();
    // Most recently played first; never played (only earned) after.
    out.games.sort_by(|a, b| {
        let at = |g: &Played| g.progress.last_played.clone().or(g.progress.last_unlock.clone());
        at(b).cmp(&at(a))
    });
    out.library = linked
        .into_iter()
        .map(|l| InLibrary {
            earned: earned.get(&l.set.game_id).copied().unwrap_or(0),
            local_seconds: seconds(&l),
            guides: guides_for(l.set.game_id),
            linked: l,
        })
        .collect();
    out.totals.library_sets = out.library.len();
    out.totals.library_left = out
        .library
        .iter()
        .map(|g| (g.linked.set.achievements - g.earned).max(0))
        .sum();
    Ok(out)
}
