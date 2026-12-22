//! A game's guides: the owner's own files (a PDF, plain text, Markdown or
//! a saved web page), read in romforge.
//!
//! Like manuals, they are never shipped: added by the user, kept as
//! copies in `<Media>/<System>/guide/<Title> - <name>.<ext>` (the
//! RomForge folder's `Media/`, else the art cache), by system key and
//! title. A game may have several, Wikibooks' among them ([`wikibooks`]).
//! RetroAchievements' guides are elsewhere ([`crate::cheevos::guides`]).

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};

use crate::Error;

pub mod wikibooks;

/// The most a text guide may be: the longest walkthroughs are a few MB,
/// and the page draws it whole.
const MAX_TEXT: u64 = 16 << 20;

/// How a guide is read, by its file's extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Pdf,
    Text,
    Markdown,
    Html,
}

/// The extensions a guide may have.
pub const EXTENSIONS: &[&str] = &["pdf", "txt", "md", "markdown", "html", "htm"];

impl Kind {
    pub fn of(path: &Path) -> Option<Kind> {
        Some(match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "pdf" => Kind::Pdf,
            "txt" => Kind::Text,
            "md" | "markdown" => Kind::Markdown,
            "html" | "htm" => Kind::Html,
            _ => return None,
        })
    }
}

/// One guide of a game.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Guide {
    pub id: i64,
    /// The added file's name, without its extension.
    pub name: String,
    pub path: PathBuf,
    pub kind: Kind,
    /// Where reading stopped: a PDF's page (from 1), else how far down
    /// the text (0 to 1).
    pub place: f64,
}

fn read(r: &rusqlite::Row<'_>) -> rusqlite::Result<Option<Guide>> {
    let path = PathBuf::from(r.get::<_, String>(2)?);
    Ok(Kind::of(&path).map(|kind| Guide {
        id: r.get(0).unwrap_or_default(),
        name: r.get(1).unwrap_or_default(),
        kind,
        place: r.get(3).unwrap_or_default(),
        path,
    }))
}

/// The game's guides, oldest first; one whose file was removed by hand is
/// left out.
pub fn guides(conn: &Connection, system: &str, game: &str) -> Result<Vec<Guide>, Error> {
    let mut stmt = conn.prepare_cached(
        "SELECT guide_id, name, path, place FROM guides WHERE system = ?1 AND game = ?2 ORDER BY guide_id",
    )?;
    let rows = stmt.query_map([system, game], read)?;
    let all: Vec<Option<Guide>> = rows.collect::<Result<_, _>>()?;
    Ok(all.into_iter().flatten().filter(|g| g.path.is_file()).collect())
}

/// Keep a copy of `file` as a guide of the game; the user's file stays.
pub fn add(conn: &Connection, media: &Path, system: &str, game: &str, file: &Path) -> Result<Guide, Error> {
    let bad = |why: &str| Error::Guide(format!("{} {why}", file.display()));
    let kind = Kind::of(file)
        .ok_or_else(|| bad("can't be read as a guide: add a PDF, text, Markdown or HTML file"))?;
    let size = std::fs::metadata(file)?.len();
    if size == 0 {
        return Err(bad("is empty"));
    }
    if kind == Kind::Pdf {
        let mut head = [0u8; 4];
        std::io::Read::read_exact(&mut std::fs::File::open(file)?, &mut head).ok();
        if &head != b"%PDF" {
            return Err(bad("isn't a PDF"));
        }
    } else if size > MAX_TEXT {
        return Err(bad("is too big for a text guide (16 MB at most)"));
    }
    let part = |s: Option<&std::ffi::OsStr>| s.map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let (name, ext) = (
        part(file.file_stem()),
        part(file.extension()).to_ascii_lowercase(),
    );
    let dir = media.join(crate::organize::sanitize(system)).join("guide");
    std::fs::create_dir_all(&dir)?;
    // Room for " (2)" and the extension in a file name's 255 bytes.
    let mut stem = crate::organize::sanitize(&format!("{game} - {name}"));
    while stem.len() > 230 {
        stem.pop();
    }
    let mut dest = dir.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while dest.exists() {
        dest = dir.join(format!("{stem} ({n}).{ext}"));
        n += 1;
    }
    crate::atomic::write_new(&dest, |mut f| {
        std::io::copy(&mut std::fs::File::open(file)?, &mut f)?;
        Ok(())
    })?;
    conn.execute(
        concat!(
            "INSERT INTO guides (system, game, name, path, added_at) VALUES (?1, ?2, ?3, ?4, ",
            crate::db::now!(),
            ")"
        ),
        params![system, game, name, dest.to_string_lossy()],
    )?;
    Ok(Guide {
        id: conn.last_insert_rowid(),
        name,
        path: dest,
        kind,
        place: 0.0,
    })
}

/// Forget a guide and delete romforge's copy of it.
pub fn remove(conn: &Connection, media: &Path, id: i64) -> Result<(), Error> {
    let path: Option<String> = conn
        .query_row("SELECT path FROM guides WHERE guide_id = ?1", [id], |r| r.get(0))
        .optional()?;
    if let Some(p) = path.map(PathBuf::from)
        && p.starts_with(media)
        && p.is_file()
    {
        std::fs::remove_file(p)?;
    }
    conn.execute("DELETE FROM guides WHERE guide_id = ?1", [id])?;
    Ok(())
}

/// Remember where reading stopped.
pub fn set_place(conn: &Connection, id: i64, place: f64) -> Result<(), Error> {
    let place = if place.is_finite() { place.max(0.0) } else { 0.0 };
    conn.execute(
        "UPDATE guides SET place = ?2 WHERE guide_id = ?1",
        params![id, place],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guides_are_kept_by_game() {
        let t = tempfile::tempdir().unwrap();
        let media = t.path().join("Media");
        let conn = crate::db::open_in_memory().unwrap();
        let (sys, game) = ("SNES", "Who: Me? (USA)");
        let file = |name: &str, body: &[u8]| {
            let p = t.path().join(name);
            std::fs::write(&p, body).unwrap();
            p
        };
        let txt = file("Walkthrough.TXT", b"Go right.");
        let a = add(&conn, &media, sys, game, &txt).unwrap();
        assert_eq!(a.path, media.join("SNES/guide/Who- Me- (USA) - Walkthrough.txt"));
        assert_eq!((a.kind, a.name.as_str()), (Kind::Text, "Walkthrough"));
        assert!(txt.exists(), "a copy: the user's file stays");
        let b = add(&conn, &media, sys, game, &txt).unwrap();
        assert_ne!(a.path, b.path, "the same name again is a guide of its own");
        add(&conn, &media, sys, game, &file("map.pdf", b"%PDF-1.4 map")).unwrap();

        for (name, body) in [("x.pdf", &b"no"[..]), ("x.exe", b"MZ"), ("x.md", b"")] {
            assert!(
                add(&conn, &media, sys, game, &file(name, body)).is_err(),
                "{name}"
            );
        }
        set_place(&conn, a.id, 0.25).unwrap();
        set_place(&conn, b.id, f64::NAN).unwrap();
        let all = guides(&conn, sys, game).unwrap();
        assert_eq!(all.iter().map(|g| g.place).collect::<Vec<_>>(), [0.25, 0.0, 0.0]);
        assert_eq!(guides(&conn, sys, "Another").unwrap(), []);

        remove(&conn, &media, a.id).unwrap();
        assert!(!a.path.exists());
        std::fs::remove_file(&b.path).unwrap();
        let left = guides(&conn, sys, game).unwrap();
        assert_eq!(left.len(), 1, "one deleted by hand isn't listed");
        assert_eq!(left[0].kind, Kind::Pdf);
        // One already gone from disk can still be forgotten.
        remove(&conn, &media, b.id).unwrap();
    }
}
