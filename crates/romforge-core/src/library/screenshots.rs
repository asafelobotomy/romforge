//! The screenshots you took of a game, for its page. RetroArch, pointed
//! at `Screenshots/<system>/`, names each after the game's file:
//! `<file name>-<date>-<time>.png`. A game's are the pictures there whose
//! name starts with one of its files' names (or its title) and a hyphen.

use std::path::{Path, PathBuf};

use crate::{Error, Library};

/// The most listed for one game.
const MOST: usize = 60;

impl Library {
    /// The screenshots of one library row's game, newest first (none
    /// without a RomForge folder or a platform).
    pub fn game_screenshots(&self, id: &str) -> Result<Vec<PathBuf>, Error> {
        let Some(home) = self.home.as_ref() else {
            return Ok(Vec::new());
        };
        let d = self.game_detail(id)?;
        let Some(system) = d.row.system.as_deref() else {
            return Ok(Vec::new());
        };
        let mut names = vec![d.row.title.clone()];
        for f in &d.files {
            // An archive's member: RetroArch names by either.
            names.extend(f.path.split('#').filter_map(stem));
        }
        Ok(of_game(&home.screenshots().join(system), &names))
    }
}

fn stem(path: &str) -> Option<String> {
    Some(Path::new(path).file_stem()?.to_string_lossy().into_owned())
}

/// The pictures in `dir` named after one of `names`, newest first.
fn of_game(dir: &Path, names: &[String]) -> Vec<PathBuf> {
    let mut found: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|f| f.ok())
        .filter(|f| {
            let name = f.file_name();
            let name = name.to_string_lossy();
            let picture = ["png", "jpg", "jpeg", "webp"]
                .iter()
                .any(|e| name.to_ascii_lowercase().ends_with(&format!(".{e}")));
            picture
                && names.iter().any(|n| {
                    !n.is_empty()
                        && name
                            .strip_prefix(n.as_str())
                            .is_some_and(|rest| rest.starts_with('-'))
                })
        })
        .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path())))
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    found.into_iter().take(MOST).map(|(_, p)| p).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_games_screenshots_are_the_ones_named_after_its_files() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        for name in [
            "Chrono Trigger (USA)-261201-101500.png",
            "Chrono Trigger (USA)-261202-090000.png",
            "Chrono Trigger (USA) (Rev 1)-261202-090000.png",
            "Chrono Trigger (USA)-notes.txt",
            "EarthBound (USA)-261201-101500.png",
        ] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        let got = of_game(dir, &["Chrono Trigger".into(), "Chrono Trigger (USA)".into()]);
        let mut names: Vec<String> = got
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "Chrono Trigger (USA)-261201-101500.png",
                "Chrono Trigger (USA)-261202-090000.png"
            ]
        );
        assert!(of_game(&dir.join("none"), &["x".into()]).is_empty());
        assert!(of_game(dir, &[String::new()]).is_empty());
    }
}
