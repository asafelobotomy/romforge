//! Install into Azahar (milestone 24): a 3DS CIA from the library, by
//! row or by name or file, installed with romforge's Azahar setup.

use std::path::{Path, PathBuf};

use crate::{Error, Library, launch, view};

impl Library {
    /// Install the CIA of one library row into Azahar.
    pub fn install_cia_row(&self, row_id: &str) -> Result<launch::CiaInstalled, Error> {
        let view = self.cached_view()?;
        let row = view
            .rows
            .iter()
            .find(|r| r.id == row_id)
            .ok_or_else(|| Error::Launch(format!("no library row {row_id:?}")))?;
        let cia = self.row_cia(row)?;
        launch::install_cia(&self.env()?, &cia)
    }

    /// Install a CIA into Azahar: a file, or a game in the library by its
    /// name (the one of that name, else the only one whose name holds it).
    pub fn install_cia(&self, query: &str) -> Result<launch::CiaInstalled, Error> {
        if Path::new(query).is_file() {
            return launch::install_cia(&self.env()?, Path::new(query));
        }
        let view = self.cached_view()?;
        let q = query.to_lowercase();
        let found: Vec<&view::GameRow> = view
            .rows
            .iter()
            .filter(|r| r.playable && r.title.to_lowercase().contains(&q))
            .collect();
        let row = match found.iter().find(|r| r.title == query) {
            Some(r) => *r,
            None => match found.as_slice() {
                [one] => *one,
                [] => return Err(Error::Launch(format!("no game or file {query:?}"))),
                many => {
                    let some: Vec<&str> = many.iter().take(5).map(|r| r.title.as_str()).collect();
                    return Err(Error::Launch(format!(
                        "{query:?} matches several games: {}",
                        some.join(" | ")
                    )));
                }
            },
        };
        launch::install_cia(&self.env()?, &self.row_cia(row)?)
    }

    /// The row's CIA file, or why there is none to install.
    fn row_cia(&self, row: &view::GameRow) -> Result<PathBuf, Error> {
        let mut stmt = self
            .conn
            .prepare_cached("SELECT path, member FROM files WHERE file_id = ?1")?;
        let mut files = Vec::new();
        for id in row.file_ids() {
            let (path, member): (String, String) = stmt.query_row([id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            files.push((PathBuf::from(path), member));
        }
        launch::cia_of(&files)?
            .ok_or_else(|| Error::Launch(format!("{} has no CIA file to install", row.title)))
    }
}
