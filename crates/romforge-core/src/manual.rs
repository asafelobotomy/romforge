//! Milestone 26: a game's manual, as a PDF read in romforge.
//!
//! Manuals are copyrighted scans, so they are treated like rule 10's
//! unlicensed data: added or fetched by the user, never shipped. Kept as
//! `<Media>/<System>/manual/<Title>.pdf` (the RomForge folder's `Media/`,
//! else the art cache), by system key and title like play time.
//!
//! Where one comes from, in order:
//! 1. the user's own PDF;
//! 2. the Vimm's Lair Manual Project, found through Hasheous by the game's
//!    SHA1 (`api/v1/Lookup/ByHash/sha1/<sha1>`, no key or account; the
//!    attribute `VIMMManualId`; by hash, so house rule 8 holds), and
//!    downloaded only when the user clicks for it, one at a time, never
//!    crawled (`dl.vimm.net`'s robots.txt disallows every robot; vimm.net's
//!    allows all). The request deliberately uses a browser User-Agent,
//!    matching their own download form (`manual/vimm.rs` says why).

use std::io::Read;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};

use crate::Error;

const HASHEOUS: &str = "https://hasheous.org/api/v1/Lookup/ByHash/sha1/";
/// Where Vimm's Lair serves a manual's PDF (its manual page's own form).
const VIMM_PDF: &str = "https://dl.vimm.net/";
/// The page a manual has on Vimm's Lair.
pub const VIMM_PAGE: &str = "https://vimm.net/manual/";

/// What romforge knows of a game's manual.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct ManualInfo {
    pub path: Option<PathBuf>,
    /// "added by you", "Vimm's Lair, downloaded by you"…
    pub source: Option<String>,
    /// Its Vimm's Lair manual id, when Hasheous knows one.
    pub vimm_id: Option<String>,
    /// Hasheous has been asked.
    pub checked: bool,
    /// The page last read (from 1).
    pub last_page: u32,
}

/// Where a game's manual goes under `media`.
pub fn manual_path(media: &Path, system: &str, game: &str) -> PathBuf {
    media
        .join(crate::organize::sanitize(system))
        .join("manual")
        .join(format!("{}.pdf", crate::organize::sanitize(game)))
}

pub fn manual(conn: &Connection, system: &str, game: &str) -> Result<ManualInfo, Error> {
    let row = conn
        .query_row(
            "SELECT path, source, vimm_id, checked_at IS NOT NULL, last_page FROM manuals WHERE system = ?1 AND game = ?2",
            params![system, game],
            |r| {
                Ok(ManualInfo {
                    path: r.get::<_, Option<String>>(0)?.map(PathBuf::from),
                    source: r.get(1)?,
                    vimm_id: r.get(2)?,
                    checked: r.get(3)?,
                    last_page: r.get::<_, i64>(4)?.max(1) as u32,
                })
            },
        )
        .optional()?;
    let mut info = row.unwrap_or(ManualInfo {
        last_page: 1,
        ..ManualInfo::default()
    });
    // A file removed by hand is no manual.
    if info.path.as_ref().is_some_and(|p| !p.is_file()) {
        info.path = None;
    }
    Ok(info)
}

/// Whether `bytes` start like a PDF.
fn is_pdf(bytes: &[u8]) -> bool {
    bytes.starts_with(b"%PDF")
}

/// Keep `pdf` as the game's manual (a copy; romforge's earlier copy is
/// replaced). Returns where it is.
pub fn add_manual(
    conn: &Connection,
    media: &Path,
    system: &str,
    game: &str,
    pdf: &Path,
    source: &str,
) -> Result<PathBuf, Error> {
    let mut head = [0u8; 4];
    std::fs::File::open(pdf)?.read_exact(&mut head).ok();
    if !is_pdf(&head) {
        return Err(Error::Manual(format!("{} isn't a PDF", pdf.display())));
    }
    let dest = manual_dest(conn, media, system, game)?;
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if dest != pdf {
        crate::atomic::write_new(&dest, |mut f| {
            std::io::copy(&mut std::fs::File::open(pdf)?, &mut f)?;
            Ok(())
        })?;
    }
    clear_ocr(conn, system, game)?;
    conn.execute(
        "INSERT INTO manuals (system, game, path, source) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(system, game) DO UPDATE SET path = excluded.path, source = excluded.source, last_page = 1",
        params![system, game, dest.to_string_lossy(), source],
    )?;
    Ok(dest)
}

/// Where `game`'s manual is kept: where it already is, else its
/// [`manual_path`], else (when another game's manual has that name, as
/// "A: B" and "A- B" do) the same with " (2)", " (3)"… added.
fn manual_dest(conn: &Connection, media: &Path, system: &str, game: &str) -> Result<PathBuf, Error> {
    if let Some(p) = manual(conn, system, game)?.path.filter(|p| p.starts_with(media)) {
        return Ok(p);
    }
    let base = manual_path(media, system, game);
    let taken = |p: &Path| -> Result<bool, Error> {
        Ok(conn
            .query_row(
                "SELECT 1 FROM manuals WHERE path = ?1 AND NOT (system = ?2 AND game = ?3)",
                params![p.to_string_lossy(), system, game],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    };
    let mut dest = base.clone();
    let mut n = 2;
    while taken(&dest)? {
        let stem = base.file_stem().map(|s| s.to_string_lossy()).unwrap_or_default();
        dest = base.with_file_name(format!("{stem} ({n}).pdf"));
        n += 1;
    }
    Ok(dest)
}

/// A file in `staging` for one download, its own however many run at once.
fn staging_pdf(staging: &Path) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    staging.join(format!("manual-{}-{n}.pdf", std::process::id()))
}

/// Forget the game's manual and delete romforge's copy of it.
pub fn remove_manual(conn: &Connection, media: &Path, system: &str, game: &str) -> Result<(), Error> {
    let info = manual(conn, system, game)?;
    if let Some(p) = info.path.filter(|p| p.starts_with(media)) {
        std::fs::remove_file(p)?;
    }
    clear_ocr(conn, system, game)?;
    conn.execute(
        "UPDATE manuals SET path = NULL, source = NULL, last_page = 1 WHERE system = ?1 AND game = ?2",
        params![system, game],
    )?;
    Ok(())
}

pub fn set_page(conn: &Connection, system: &str, game: &str, page: u32) -> Result<(), Error> {
    conn.execute(
        "INSERT INTO manuals (system, game, last_page) VALUES (?1, ?2, ?3)
         ON CONFLICT(system, game) DO UPDATE SET last_page = excluded.last_page",
        params![system, game, page.max(1)],
    )?;
    Ok(())
}

/// The `VIMMManualId` in a Hasheous lookup's answer.
fn vimm_id_in(json: &[u8]) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(json).ok()?;
    v.get("attributes")?.as_array()?.iter().find_map(|a| {
        (a.get("attributeName")?.as_str()? == "VIMMManualId")
            .then(|| a.get("value")?.as_str().map(str::to_owned))
            .flatten()
            // It goes into a URL and a file name: digits only.
            .filter(|id| !id.is_empty() && id.len() <= 12 && id.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// Ask Hasheous for the game's Vimm's Lair manual id by each of `sha1s`
/// (its files'), once: the answer, even none, is kept.
pub fn lookup_vimm(
    conn: &Connection,
    system: &str,
    game: &str,
    sha1s: &[String],
) -> Result<Option<String>, Error> {
    let mut found = None;
    for sha1 in sha1s {
        if let Some(body) = crate::fetch::get_small_optional(&format!("{HASHEOUS}{sha1}"))?
            && let Some(id) = vimm_id_in(&body)
        {
            found = Some(id);
            break;
        }
    }
    conn.execute(
        concat!(
            "INSERT INTO manuals (system, game, vimm_id, checked_at) VALUES (?1, ?2, ?3, ",
            crate::db::now!(),
            ") ON CONFLICT(system, game) DO UPDATE SET vimm_id = excluded.vimm_id, checked_at = excluded.checked_at"
        ),
        params![system, game, found],
    )?;
    Ok(found)
}

/// Download the game's manual from Vimm's Lair at `dpi` (one, on the
/// user's click) into `staging`, and keep it if it is a PDF and, with
/// `scan`, the antivirus finds it clean.
#[allow(clippy::too_many_arguments)]
pub fn download_vimm(
    conn: &Connection,
    media: &Path,
    staging: &Path,
    system: &str,
    game: &str,
    dpi: u32,
    scan: bool,
) -> Result<PathBuf, Error> {
    let id = manual(conn, system, game)?
        .vimm_id
        .ok_or_else(|| Error::Manual(format!("no Vimm's Lair manual is known for {game}")))?;
    let bytes = vimm::fetch_pdf(&id, dpi)?;
    let to = Kept { media, staging, scan };
    to.keep(conn, system, game, &bytes, "Vimm's Lair")
}

/// Where a downloaded manual goes, and whether the antivirus looks at it
/// first (Settings' "Check downloads for malware").
pub struct Kept<'a> {
    pub media: &'a Path,
    pub staging: &'a Path,
    pub scan: bool,
}

impl Kept<'_> {
    /// Keep `bytes`, a PDF `from` a site, as the game's manual.
    pub fn keep(
        &self,
        conn: &Connection,
        system: &str,
        game: &str,
        bytes: &[u8],
        from: &str,
    ) -> Result<PathBuf, Error> {
        std::fs::create_dir_all(self.staging)?;
        let tmp = staging_pdf(self.staging);
        crate::atomic::write(&tmp, bytes)?;
        let checked = match self.scan {
            true => crate::av::check_download(&tmp, &format!("the manual from {from}")),
            false => Ok(()),
        };
        let source = format!("{from}, downloaded by you");
        let kept = checked.and_then(|()| add_manual(conn, self.media, system, game, &tmp, &source));
        let _ = std::fs::remove_file(&tmp);
        kept
    }
}

mod marks;
pub use marks::*;
mod ocr;
pub use ocr::*;
mod sources;
pub use sources::*;
mod vimm;

#[cfg(test)]
mod tests;
