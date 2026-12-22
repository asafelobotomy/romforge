//! Asking the Web API for the account's progress and keeping it
//! ([`super::store`]). A sync asks for the profile, awards and every game
//! played (a few requests), then for each game's set only where the
//! progress changed or the game was played since it was last asked; the
//! first sync of a long history takes a second per game, and a stopped
//! one keeps the games it finished.

use std::collections::HashMap;

use rusqlite::Connection;
use serde_json::Value;

use super::model::{
    GameDetail, GameProgress, Profile, awards_from, boards_from, int, items, some, unlocks_from_summary,
};
use super::{Account, Board, api, link, store};
use crate::Error;
use crate::job::{Cancel, Step};

/// How many recent unlocks the page shows.
const RECENT: usize = 50;

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct SyncReport {
    /// Games the account has played.
    pub games: usize,
    /// Games whose set was asked for again.
    pub fetched: usize,
    /// Consoles of the library whose hashes were asked for.
    pub consoles: usize,
    /// The guides wiki's lists were asked for.
    pub guides: bool,
}

/// The Web API key, or what to do without one.
pub fn web_key(a: &Account) -> Result<&str, Error> {
    a.web_key.as_deref().ok_or_else(|| {
        Error::Cheevos(
            "Add your Web API key (retroachievements.org, Settings, Authentication) to see your progress"
                .into(),
        )
    })
}

/// `2023-03-09 08:20:34` or `2023-10-27T02:52:34+00:00` (UTC) in seconds
/// since 1970; `None` for what doesn't read.
pub fn epoch(s: &str) -> Option<i64> {
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, m, d) = (n(0..4)?, n(5..7)?, n(8..10)?);
    let (hh, mm, ss) = (
        n(11..13).unwrap_or(0),
        n(14..16).unwrap_or(0),
        n(17..19).unwrap_or(0),
    );
    // Days from civil (Howard Hinnant's).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hh * 3600 + mm * 60 + ss)
}

/// Every game the account has played, with when it was last played.
fn played(key: &str, user: &str, cancel: &Cancel) -> Result<Vec<GameProgress>, Error> {
    let mut games = Vec::new();
    loop {
        cancel.check()?;
        let page = api::completion(key, user, games.len())?;
        let got: Vec<GameProgress> = items(&page["Results"])
            .into_iter()
            .map(GameProgress::from_completion)
            .collect();
        let total = usize::try_from(int(&page, "Total")).unwrap_or(0);
        let short = got.len() < api::PAGE;
        games.extend(got);
        if short || games.len() >= total {
            break;
        }
    }
    let recent = api::recently_played(key, user)?;
    let last: HashMap<i64, &Value> = items(&recent)
        .into_iter()
        .map(|g| (int(g, "GameID"), g))
        .collect();
    for g in &mut games {
        g.last_played = last.get(&g.game_id).and_then(|v| some(v, "LastPlayed"));
    }
    // Played, but not (yet) in the completion list.
    for (id, v) in &last {
        if !games.iter().any(|g| g.game_id == *id) {
            games.push(GameProgress {
                game_id: *id,
                title: super::model::text(v, "Title"),
                icon: super::model::text(v, "ImageIcon"),
                console_id: int(v, "ConsoleID"),
                console: super::model::text(v, "ConsoleName"),
                total: int(v, "AchievementsTotal"),
                earned: int(v, "NumAchieved"),
                earned_hardcore: int(v, "NumAchievedHardcore"),
                last_played: some(v, "LastPlayed"),
                ..GameProgress::default()
            });
        }
    }
    Ok(games)
}

/// Whether `g`'s kept set (`kept`, fetched at `at`) is out of date.
pub fn stale(g: &GameProgress, kept: Option<&(GameDetail, i64)>) -> bool {
    let Some((d, at)) = kept else { return true };
    d.earned != g.earned
        || d.earned_hardcore != g.earned_hardcore
        || d.award != g.award
        || g.last_played.as_deref().and_then(epoch).is_some_and(|p| p >= *at)
}

/// Sync `a`'s progress, and the hashes of the library's consoles
/// (`consoles`, RetroAchievements' ids). `step`: games done of all.
pub fn sync(
    conn: &Connection,
    a: &Account,
    consoles: &[u32],
    cancel: &Cancel,
    step: &mut dyn FnMut(Step),
) -> Result<SyncReport, Error> {
    let key = web_key(a)?;
    step(Step::new(0, 0, "Profile"));
    let summary = api::summary(key, &a.user, RECENT)?;
    store::put(conn, store::PROFILE, &Profile::from_summary(&summary))?;
    store::put(conn, store::UNLOCKS, &unlocks_from_summary(&summary))?;
    store::put(conn, store::AWARDS, &awards_from(&api::awards(key, &a.user)?))?;
    step(Step::new(0, 0, "Games played"));
    let games = played(key, &a.user, cancel)?;
    store::put(conn, store::GAMES, &games)?;

    let todo: Vec<&GameProgress> = games
        .iter()
        .filter(|g| {
            stale(
                g,
                store::get(conn, &store::game_key(g.game_id))
                    .ok()
                    .flatten()
                    .as_ref(),
            )
        })
        .collect();
    let mut report = SyncReport {
        games: games.len(),
        ..SyncReport::default()
    };
    for (i, g) in todo.iter().enumerate() {
        cancel.check()?;
        step(Step::new(i as u64, todo.len() as u64, g.title.clone()));
        if let Some(v) = api::game(key, &a.user, g.game_id)? {
            store::put(conn, &store::game_key(g.game_id), &GameDetail::from_info(&v))?;
            report.fetched += 1;
        }
    }
    report.consoles = link::refresh_hashes(conn, key, consoles, cancel)?;
    // The guides are another site's: the progress synced doesn't wait on it.
    match super::guides::refresh(conn, false, cancel) {
        Err(Error::Cancelled) => return Err(Error::Cancelled),
        r => report.guides = r.unwrap_or(false),
    }
    store::put(conn, store::SYNCED, &store::now())?;
    Ok(report)
}

/// A game's set and the account's leaderboard entries: kept ones, or
/// asked for when there are none or `fresh`.
pub fn game(
    conn: &Connection,
    a: &Account,
    id: i64,
    fresh: bool,
) -> Result<(Option<GameDetail>, Vec<Board>), Error> {
    let (gk, bk) = (store::game_key(id), store::boards_key(id));
    let kept: Option<GameDetail> = store::value(conn, &gk)?;
    let boards: Option<Vec<Board>> = store::value(conn, &bk)?;
    if !fresh && kept.is_some() && boards.is_some() {
        return Ok((kept, boards.unwrap_or_default()));
    }
    let key = web_key(a)?;
    let detail = match api::game(key, &a.user, id)? {
        Some(v) => {
            let d = GameDetail::from_info(&v);
            store::put(conn, &gk, &d)?;
            Some(d)
        }
        None => kept,
    };
    let boards = boards_from(&api::boards(key, &a.user, id)?);
    store::put(conn, &bk, &boards)?;
    Ok((detail, boards))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_staleness() {
        assert_eq!(epoch("1970-01-01 00:00:00"), Some(0));
        assert_eq!(epoch("2023-03-09 08:20:34"), Some(1_678_350_034));
        assert_eq!(epoch("2023-10-27T02:52:34+00:00"), Some(1_698_375_154));
        assert_eq!(epoch("soon"), None);

        let g = GameProgress {
            game_id: 1,
            earned: 2,
            last_played: Some("2023-03-09 08:20:34".into()),
            ..GameProgress::default()
        };
        let d = GameDetail {
            earned: 2,
            ..GameDetail::default()
        };
        assert!(stale(&g, None));
        assert!(
            !stale(&g, Some(&(d.clone(), 1_678_350_035))),
            "asked after it was played"
        );
        assert!(stale(&g, Some(&(d.clone(), 1_678_350_000))), "played since");
        let more = GameDetail { earned: 1, ..d };
        assert!(stale(&g, Some(&(more, i64::MAX))), "progress changed");
    }
}
