//! Where a cleanup takes games from and puts them.

use std::path::{Path, PathBuf};

use super::super::{Format, Source};
use crate::Error;
use crate::home::Home;
use crate::organize::sanitize;
use crate::settings::Settings;

/// The Source a cleanup reads (`from`, else the Source folder; with a
/// RomForge folder, everywhere outside it) and the folder it writes to.
/// `anywhere`: Convert and Unpack, which write beside what they take.
pub(super) fn source_and_dest(
    s: &Settings,
    home: Option<&Home>,
    from: Option<&Path>,
    anywhere: bool,
) -> Result<(Source, PathBuf), Error> {
    Ok(match home {
        // Convert takes discs wherever they are; Unpack, archives.
        _ if anywhere => (Source::Folder(PathBuf::from("/")), PathBuf::new()),
        Some(h) => {
            let source = match from {
                Some(f) if h.contains(f) => {
                    return Err(Error::Settings(format!(
                        "{} is inside the RomForge folder; nothing to import from it",
                        f.display()
                    )));
                }
                Some(f) => Source::Folder(f.to_owned()),
                None => Source::Outside(h.root().to_owned()),
            };
            (source, h.games())
        }
        None => {
            let source = s
                .source_dir
                .clone()
                .ok_or_else(|| Error::Settings("set a Source folder first (Settings)".into()))?;
            let dest = s.library_dir.clone().unwrap_or_else(|| source.clone());
            (Source::Folder(from.map_or(source, Path::to_owned)), dest)
        }
    })
}

/// A file stem without the ` (Track n)` a Redump track file ends in, so a
/// disc converted from it is named after the game. Unchanged when nothing
/// else would be left.
pub(super) fn without_track_suffix(stem: &str) -> &str {
    let Some(head) = stem.strip_suffix(')') else {
        return stem;
    };
    let Some((name, n)) = head.rsplit_once(" (Track ") else {
        return stem;
    };
    if name.trim().is_empty() || n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
        return stem;
    }
    name
}

/// Where Unpack puts a ScummVM game's archive: a folder beside it, named
/// as the archive without its extension.
pub(crate) fn beside_archive(archive: &Path) -> PathBuf {
    let stem = archive
        .file_stem()
        .map_or_else(|| "game".into(), |s| s.to_string_lossy());
    archive.with_file_name(crate::organize::sanitize(stem.trim()))
}

/// Where a game goes in `dir` as `name`, and its folder of art and details
/// (none for Convert, which writes the disc alone): a set's disk (`set`, the
/// set's name) in the set's folder under its own extension (`first` is its
/// file's name), a zip, a native format (`native_ext`), else a CHD.
pub(super) fn target(
    format: Format,
    set: Option<&str>,
    first: &str,
    dir: &Path,
    name: &str,
    native_ext: &str,
    convert: bool,
) -> (PathBuf, Option<PathBuf>) {
    let sidecar = (!convert).then(|| dir.join(name));
    match (format, set) {
        (Format::Loose, Some(base)) => {
            let ext = first
                .rsplit_once('.')
                .map_or(String::new(), |(_, e)| format!(".{}", e.to_ascii_lowercase()));
            (dir.join(sanitize(base)).join(format!("{name}{ext}")), None)
        }
        (Format::Zip, _) => (dir.join(format!("{name}.zip")), None),
        (Format::Rvz | Format::Z3ds | Format::Wua | Format::Nsp | Format::Xci, _) => {
            (dir.join(format!("{name}.{native_ext}")), sidecar)
        }
        _ => (dir.join(format!("{name}.chd")), sidecar),
    }
}

#[cfg(test)]
mod tests {
    use super::without_track_suffix as w;

    #[test]
    fn track_suffix_is_stripped_only_when_it_is_one() {
        assert_eq!(w("Game (USA) (Track 1)"), "Game (USA)");
        assert_eq!(w("Game (Track 12)"), "Game");
        assert_eq!(w("Game (USA)"), "Game (USA)");
        assert_eq!(w("(Track 1)"), "(Track 1)");
        assert_eq!(w("Game (Track x)"), "Game (Track x)");
    }
}
