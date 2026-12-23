//! Chosen games as Steam entries of their own (`steam::games`): which
//! games, with what art, and the row a `--play=` start runs.

use std::path::PathBuf;

use crate::steam::games::SteamGame;
use crate::{Error, Library};

/// "Legend of Zelda, The - A Link to the Past" as a library shows it:
/// "The Legend of Zelda - A Link to the Past".
fn article_first(title: &str) -> String {
    let (head, rest) = match title.split_once(" - ") {
        Some((h, r)) => (h, Some(r)),
        None => (title, None),
    };
    let head = [", The", ", A", ", An"]
        .iter()
        .find_map(|a| Some(format!("{} {}", &a[2..], head.strip_suffix(a)?)))
        .unwrap_or_else(|| head.to_owned());
    match rest {
        Some(r) => format!("{head} - {r}"),
        None => head,
    }
}

impl Library {
    /// Mark a game to have a Steam entry of its own, or not (Steam's list
    /// changes at the next sync).
    pub fn set_in_steam(&self, system: &str, title: &str, on: bool) -> Result<(), Error> {
        crate::user_games::set_in_steam(&self.conn, system, title, on)
    }

    /// The games marked for Steam that are in the library, each with its
    /// art. Two with one title on different platforms get the platform in
    /// their Steam name.
    pub fn steam_games(&self) -> Result<Vec<SteamGame>, Error> {
        let marked = self.marks()?.steam;
        let view = self.cached_view()?;
        let mut out: Vec<SteamGame> = Vec::new();
        for (system, title) in marked {
            let Some(row) = view
                .rows
                .iter()
                .filter(|r| r.system.as_deref() == Some(system.as_str()) && r.title == title)
                .max_by_key(|r| r.main)
            else {
                continue;
            };
            let picture = |kind: &str| row.pictures.get(kind).map(PathBuf::from).filter(|p| p.is_file());
            let shown = row
                .label
                .clone()
                .unwrap_or_else(|| article_first(&row.name.title));
            out.push(SteamGame {
                name: if shown.is_empty() { title.clone() } else { shown },
                boxart: picture("boxart"),
                hero: picture("hero"),
                logo: picture("logo"),
                system,
                title,
            });
        }
        let names: Vec<String> = out.iter().map(|g| g.name.clone()).collect();
        for g in &mut out {
            if names.iter().filter(|n| **n == g.name).count() > 1 {
                g.name = format!("{} ({})", g.name, g.system.to_uppercase());
            }
        }
        Ok(out)
    }

    /// The row a Steam entry's `--play=<system>:<title>` starts: the
    /// version kept with "Always run", else the game's main one.
    pub fn row_to_play(&self, system: &str, title: &str) -> Result<String, Error> {
        let view = self.cached_view()?;
        let row = view
            .rows
            .iter()
            .filter(|r| r.system.as_deref() == Some(system) && r.title == title)
            .max_by_key(|r| (r.can_play, r.main))
            .ok_or_else(|| Error::Search(format!("{title} ({system}) isn't in the library any more")))?;
        let choice = self.play_choice(&row.id)?;
        Ok(choice
            .run
            .or_else(|| choice.versions.first().map(|v| v.id.clone()))
            .unwrap_or_else(|| row.id.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_steam_name_puts_the_article_first() {
        assert_eq!(
            article_first("Legend of Zelda, The - A Link to the Past"),
            "The Legend of Zelda - A Link to the Past"
        );
        assert_eq!(article_first("Chrono Trigger"), "Chrono Trigger");
        assert_eq!(article_first("Bug's Life, A"), "A Bug's Life");
    }

    #[test]
    fn games_marked_for_steam_are_listed_and_unmarked() {
        let lib = Library::open_in_memory().unwrap();
        lib.set_in_steam("snes", "Chrono Trigger", true).unwrap();
        assert_eq!(
            lib.marks().unwrap().steam,
            [("snes".to_owned(), "Chrono Trigger".to_owned())]
        );
        // Not in the library: no entry for it, and nothing to start.
        assert!(lib.steam_games().unwrap().is_empty());
        assert!(lib.row_to_play("snes", "Chrono Trigger").is_err());
        lib.set_in_steam("snes", "Chrono Trigger", false).unwrap();
        assert!(lib.marks().unwrap().steam.is_empty());
    }
}
