//! Play's "Unpack to cache": a ScummVM game still in its zip, 7z or RAR
//! unpacked into romforge's cache (`<cache>/scummvm/<key>/`), where Play
//! finds it while the archive stays the game, untouched. A copy is used
//! only while its archive keeps the size and time it was unpacked from.

use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::Source;
use super::items::folder_item;
use super::write::copy_folder;
use crate::view::LibraryView;
use crate::{Error, systems};

/// Written last in a finished copy: its archive's size and time.
const MARK: &str = ".romforge-unpacked";

/// Where the copies are.
pub fn cache_root() -> PathBuf {
    crate::enrich::default_cache_dir().join("scummvm")
}

fn stamp(archive: &Path) -> Option<String> {
    let m = archive.metadata().ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(format!("{} {}", m.len(), t.as_nanos()))
}

/// The copy's folder: the archive's name, and a hash of its path so two
/// archives of one name don't share one.
fn copy_dir(root: &Path, archive: &Path) -> PathBuf {
    let hash = archive
        .to_string_lossy()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
    let stem = archive
        .file_stem()
        .map_or_else(|| "game".into(), |s| s.to_string_lossy());
    root.join(format!("{}-{hash:016x}", crate::organize::sanitize(stem.trim())))
}

/// The finished copy of `archive` in `root`, if there is one and the
/// archive hasn't changed since.
pub fn cached_copy_in(root: &Path, archive: &Path) -> Option<PathBuf> {
    let dir = copy_dir(root, archive);
    let mark = std::fs::read_to_string(dir.join(MARK)).ok()?;
    (Some(mark) == stamp(archive)).then_some(dir)
}

/// [`cached_copy_in`] romforge's cache.
pub fn cached_copy(archive: &Path) -> Option<PathBuf> {
    cached_copy_in(&cache_root(), archive)
}

/// Unpack library row `row_id` (a ScummVM game in an archive) into `root`,
/// unless a copy is there already; returns its folder. Each file is
/// streamed out and read back (as cleanup unpacks); a copy cut short is
/// never used, and is replaced next time.
pub fn unpack_cached(
    conn: &Connection,
    view: &LibraryView,
    row_id: &str,
    root: &Path,
) -> Result<PathBuf, Error> {
    let row = view
        .rows
        .iter()
        .find(|r| r.id == row_id)
        .ok_or_else(|| Error::Launch(format!("no library row {row_id:?}")))?;
    let (Some(place), true) = (row.folder.as_deref().map(Path::new), row.packed) else {
        return Err(Error::Launch(format!(
            "{} isn't a ScummVM game in an archive",
            row.title
        )));
    };
    if let Some(dir) = cached_copy_in(root, place) {
        return Ok(dir);
    }
    let system = row
        .system
        .as_deref()
        .and_then(systems::by_key)
        .ok_or_else(|| Error::Launch(format!("{} has no platform", row.title)))?;
    let any = Source::Folder(PathBuf::from("/"));
    let item = match folder_item(conn, row, system, place, Path::new(""), &any, None, true)? {
        Ok(Some(it)) => it,
        Ok(None) => return Err(Error::Launch(format!("{}: nothing to unpack", row.title))),
        Err(why) => return Err(Error::Launch(format!("{}: {why}", row.title))),
    };
    let dir = copy_dir(root, place);
    let part = dir.with_file_name(format!(
        "{}.part",
        dir.file_name().unwrap_or_default().to_string_lossy()
    ));
    for d in [&dir, &part] {
        if d.exists() {
            std::fs::remove_dir_all(d)?;
        }
    }
    std::fs::create_dir_all(root)?;
    let done = copy_folder(&item, &[], &part)
        .and_then(|()| Ok(std::fs::write(part.join(MARK), stamp(place).unwrap_or_default())?))
        .and_then(|()| Ok(std::fs::rename(&part, &dir)?));
    if let Err(e) = done {
        let _ = std::fs::remove_dir_all(&part);
        return Err(e);
    }
    Ok(dir)
}
