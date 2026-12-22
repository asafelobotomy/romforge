//! A library game's Achievements tab, from what is kept: its set and the
//! guides for it; the page then asks for the set itself
//! ([`super::sync::game`]).

use rusqlite::Connection;
use serde::Serialize;

use super::guides::{self, Guide};
use super::overview::AccountView;
use super::{GameDetail, account, link, options, store};
use crate::Error;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ForGame {
    pub account: Option<AccountView>,
    pub hide_locked: bool,
    /// The game on RetroAchievements, when it is known to have a set.
    pub linked: Option<link::Linked>,
    /// RetroAchievements has this platform.
    pub supported: bool,
    /// The platform's list of sets is kept (a sync fetches it): a game
    /// not linked then has none, rather than not being looked up yet.
    pub looked_up: bool,
    /// The kept set is older than the last time the game was played.
    pub stale: bool,
    pub local_seconds: u64,
    pub guides: Vec<Guide>,
    /// The guides wiki has been asked at least once.
    pub guides_known: bool,
}

pub fn for_game(conn: &Connection, row_id: &str, system: &str, title: &str) -> Result<ForGame, Error> {
    let console = crate::systems::by_key(system).and_then(|s| s.retroachievements);
    let linked = link::linked(conn)?.into_iter().find(|l| l.row_id == row_id);
    let guides = guides::index(conn)?;
    let mut out = ForGame {
        account: account(conn)?.map(|a| AccountView::of(&a)),
        hide_locked: options(conn)?.hide_locked,
        supported: console.is_some(),
        looked_up: match console {
            Some(c) => store::get::<Vec<link::Set>>(conn, &store::hashes_key(c))?.is_some(),
            None => false,
        },
        guides_known: guides.is_some(),
        ..ForGame::default()
    };
    // Play time, and when the last session ended.
    let (seconds, ended): (i64, i64) = conn.query_row(
        "SELECT coalesce(SUM(seconds), 0), coalesce(MAX(started_at + seconds), 0) FROM play_sessions
         WHERE system = ?1 AND game = ?2",
        [system, title],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    out.local_seconds = seconds as u64;
    if let Some(l) = &linked {
        let id = l.set.game_id;
        out.guides = guides.and_then(|(mut i, _)| i.remove(&id)).unwrap_or_default();
        let kept = store::get::<GameDetail>(conn, &store::game_key(id))?;
        out.stale = kept.is_some_and(|(_, at)| ended >= at);
    }
    out.linked = linked;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_with_no_set_and_no_account() {
        let conn = crate::db::open_in_memory().unwrap();
        let v = for_game(&conn, "g:2:Doom (USA)", "SNES", "Doom (USA)").unwrap();
        assert_eq!(
            v,
            ForGame {
                supported: true,
                ..ForGame::default()
            }
        );
        store::put(&conn, &store::hashes_key(3), &Vec::<link::Set>::new()).unwrap();
        assert!(
            for_game(&conn, "g:2:Doom (USA)", "SNES", "Doom (USA)")
                .unwrap()
                .looked_up
        );
        assert!(!for_game(&conn, "x", "ScummVM", "x").unwrap().supported);
    }

    #[test]
    fn a_linked_game_has_its_guides() {
        let conn = crate::db::open_in_memory().unwrap();
        conn.execute(
            "INSERT INTO game_meta (system_id, title, field, value, source)
             VALUES (2, 'Final Fantasy III (USA)', 'retroachievements_id', '341', 'wikidata')",
            [],
        )
        .unwrap();
        let mut i = guides::Index::new();
        i.insert(341, vec![Guide::default()]);
        store::put(&conn, store::GUIDES, &i).unwrap();
        let row = crate::view::game_id(Some(2), "Final Fantasy III (USA)");
        let v = for_game(&conn, &row, "SNES", "Final Fantasy III (USA)").unwrap();
        assert_eq!(v.linked.unwrap().set.game_id, 341);
        assert_eq!((v.guides.len(), v.guides_known, v.stale), (1, true, false));
    }
}
