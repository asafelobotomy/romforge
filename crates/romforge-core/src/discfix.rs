//! Redump's extras for verified discs (metadata sources step 2, 2026-12-17).
//!
//! Besides its DATs, Redump serves one zip per system of small files named
//! exactly as the DAT's games (`<game>.<ext>`, flat, one per disc):
//! - `cues/<code>/`: cue sheets, byte for byte the DAT's own;
//! - `gdi/<code>/`: GDI sheets (Dreamcast and the Naomi family), naming the
//!   DAT's track files;
//! - `sbi/psx/`: LibCrypt subchannel data. A protected PlayStation game
//!   (mostly PAL) fails its check without `<image>.sbi` beside the image;
//! - `dkeys/ps3/`: each PS3 disc's key as 32 hex digits, which decrypting
//!   tools and loaders read from `<image>.dkey`.
//!
//! The zips are kept in the cache folder's `redump/` (a few MB in all) and
//! fetched again after [`MAX_AGE`]. redump.org gives no ETag or length and
//! is slow, so a download is checked by opening it as a zip.
//!
//! [`plan`] lists what a verified game lacks; [`apply`] writes it beside the
//! game, never over a file. A cue or GDI sheet names the tracks as they are
//! on disk, which may differ from the DAT's names.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::{Error, fetch};

mod find;
#[cfg(test)]
mod tests;
mod write;

pub use find::plan;
pub use write::apply;

/// Redump's packs are fetched again when older than this.
pub const MAX_AGE: Duration = Duration::from_secs(14 * 24 * 3600);

/// The folder under the cache folder that holds the packs.
pub const CACHE_DIR: &str = "redump";

/// Redump's system codes that have a cue pack (its downloads page,
/// 2026-12-17), less the Dreamcast family, which gets GDI sheets.
pub const CUE_CODES: &[&str] = &[
    "3do", "acd", "ajcd", "arch", "cd32", "cdi", "cdtv", "fmt", "mac", "mcd", "ngcd", "palm", "pc", "pc-88",
    "pc-98", "pc-fx", "pce", "pippin", "ppc", "ps2", "psx", "qis", "ss", "vflash", "vis", "x68k", "xbox",
    "xbox360",
];
/// The codes with a GDI pack.
pub const GDI_CODES: &[&str] = &["dc", "naomi", "naomi2", "trf", "chihiro"];

/// One kind of extra file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Extra {
    Cue,
    Gdi,
    Sbi,
    DiscKey,
}

impl Extra {
    pub const ALL: [Extra; 4] = [Extra::Cue, Extra::Gdi, Extra::Sbi, Extra::DiscKey];

    /// The folder on redump.org (`<folder>/<code>/`).
    pub fn folder(self) -> &'static str {
        match self {
            Extra::Cue => "cues",
            Extra::Gdi => "gdi",
            Extra::Sbi => "sbi",
            Extra::DiscKey => "dkeys",
        }
    }

    /// The extension of its files, in the pack and beside a game.
    pub fn ext(self) -> &'static str {
        match self {
            Extra::Cue => "cue",
            Extra::Gdi => "gdi",
            Extra::Sbi => "sbi",
            Extra::DiscKey => "dkey",
        }
    }

    /// Whether Redump has this kind of pack for system `code`.
    pub fn has(self, code: &str) -> bool {
        match self {
            Extra::Cue => CUE_CODES.contains(&code),
            Extra::Gdi => GDI_CODES.contains(&code),
            Extra::Sbi => code == "psx",
            Extra::DiscKey => code == "ps3",
        }
    }

    pub fn url(self, code: &str) -> String {
        format!("{}/{}/{code}/", fetch::REDUMP_BASE, self.folder())
    }
}

/// Where the pack of `extra` for `code` is kept.
pub fn pack_path(cache: &Path, extra: Extra, code: &str) -> PathBuf {
    cache
        .join(CACHE_DIR)
        .join(format!("{}-{code}.zip", extra.folder()))
}

/// The kept pack, fetched first when missing or older than [`MAX_AGE`] (or
/// always, with `refresh`). A failed download keeps an older copy in use.
pub fn ensure_pack(cache: &Path, extra: Extra, code: &str, refresh: bool) -> Result<PathBuf, Error> {
    let path = pack_path(cache, extra, code);
    let age = std::fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok());
    if !refresh && age.is_some_and(|a| a < MAX_AGE) {
        return Ok(path);
    }
    let got = fetch::get(&extra.url(code)).and_then(|body| {
        // No length or validator to go by: a pack is good when it opens.
        let zip = zip::ZipArchive::new(std::io::Cursor::new(&body))?;
        if zip.is_empty() {
            return Err(Error::Http(format!("{}: an empty pack", extra.url(code))));
        }
        crate::atomic::write(&path, &body)?;
        Ok(())
    });
    match got {
        Ok(()) => Ok(path),
        Err(_) if age.is_some() => Ok(path),
        Err(e) => Err(e),
    }
}

/// A kept pack, opened.
pub struct Pack {
    zip: zip::ZipArchive<std::fs::File>,
}

/// The most one extra file may be (the largest seen is a few KB).
const MAX_ENTRY: u64 = 1 << 20;

impl Pack {
    /// The kept pack of `extra` for `code`, if there is one (nothing is
    /// fetched).
    pub fn open(cache: &Path, extra: Extra, code: &str) -> Option<Pack> {
        let file = std::fs::File::open(pack_path(cache, extra, code)).ok()?;
        zip::ZipArchive::new(file).ok().map(|zip| Pack { zip })
    }

    /// `<game>.<ext>`'s bytes, by the DAT's game name.
    pub fn get(&mut self, game: &str, extra: Extra) -> Option<Vec<u8>> {
        let mut f = self.zip.by_name(&format!("{game}.{}", extra.ext())).ok()?;
        if f.size() > MAX_ENTRY {
            return None;
        }
        let mut out = Vec::new();
        f.by_ref().take(MAX_ENTRY).read_to_end(&mut out).ok()?;
        Some(out)
    }
}

/// Redump's cue sheet for `game` from the kept pack of `code`, when its
/// FILE lines name exactly `tracks` (the DAT's names, in order) with one
/// TRACK each: Convert's last resort for a game that came without one.
pub fn redump_cue(cache: &Path, code: &str, game: &str, tracks: &[&str]) -> Option<String> {
    let bytes = Pack::open(cache, Extra::Cue, code)?.get(game, Extra::Cue)?;
    let text = String::from_utf8(bytes).ok()?;
    let names: Vec<String> = crate::disc::parse_cue(&text)
        .into_iter()
        .map(|f| f.name)
        .collect();
    let track_lines = text
        .lines()
        .filter(|l| l.trim_start().to_ascii_uppercase().starts_with("TRACK "))
        .count();
    (names.iter().map(String::as_str).eq(tracks.iter().copied()) && track_lines == names.len())
        .then_some(text)
}

/// One file a verified game lacks.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Fix {
    pub system: &'static str,
    pub game: String,
    pub extra: Extra,
    /// Redump's system code the pack is for.
    pub code: &'static str,
    /// The file to write (it doesn't exist).
    pub path: PathBuf,
    /// A sheet's track names: the DAT's, then the file's name on disk.
    #[serde(skip)]
    pub renames: Vec<(String, String)>,
}

/// What [`apply`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Applied {
    /// The files written.
    pub written: Vec<PathBuf>,
    /// (game, why not).
    pub skipped: Vec<(String, String)>,
}

/// Fetch (or refresh) the packs for the systems with verified Redump games;
/// the errors, one line per pack that couldn't be had.
pub fn ensure_packs(conn: &rusqlite::Connection, cache: &Path, refresh: bool) -> Result<Vec<String>, Error> {
    let mut errors = Vec::new();
    for id in find::systems_with_games(conn)? {
        let Some(s) = crate::systems::by_id(id) else {
            continue;
        };
        for &code in s.redump {
            for extra in Extra::ALL.into_iter().filter(|e| e.has(code)) {
                if let Err(e) = ensure_pack(cache, extra, code, refresh) {
                    errors.push(format!("{}: {}: {e}", s.name, extra.url(code)));
                }
            }
        }
    }
    Ok(errors)
}
