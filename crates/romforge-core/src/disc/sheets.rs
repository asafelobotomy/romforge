//! Disc sheets (cue, GDI, cdrdao TOC) and the files that go with a disc
//! image beside it.

use std::path::{Path, PathBuf};

/// Files that belong to the disc image of the same name beside them:
/// CloneCD's sheet and subchannel (`.ccd`, `.sub` with `.img`), Alcohol
/// 120%'s descriptor (`.mds` with `.mdf`), and LibCrypt subchannel data
/// (`.sbi`, `.lsd`) that PlayStation emulators load beside a disc.
pub const COMPANIONS: &[&str] = &["ccd", "sub", "mds", "sbi", "lsd"];

/// Parts of a disc no platform lists as its ROM extension, scanned all
/// the same so a disc's files are seen together: a cdrdao `.toc` sheet,
/// an `.mdf` image, a playlist of discs, and [`COMPANIONS`].
pub const DISC_PARTS: &[&str] = &["toc", "mdf", "m3u", "ccd", "sub", "mds", "sbi", "lsd"];

/// Whether a file (or archive member) name is one of [`COMPANIONS`].
pub fn is_companion(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, e)| COMPANIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// One `FILE` of a cue sheet, or one track line of a GDI sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetFile {
    pub name: String,
}

/// The files a `.cue` sheet refers to, in order.
pub fn parse_cue(text: &str) -> Vec<SheetFile> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        // `FILE` in any case, then any whitespace (a tab too).
        let Some((keyword, rest)) = line.split_once(char::is_whitespace) else {
            continue;
        };
        if !keyword.eq_ignore_ascii_case("FILE") {
            continue;
        }
        let rest = rest.trim();
        let name = if let Some(q) = rest.strip_prefix('"') {
            q.split('"').next().unwrap_or_default().to_owned()
        } else {
            // Unquoted: the name runs up to the file type (last word).
            match rest.rsplit_once(char::is_whitespace) {
                Some((n, _)) => n.trim().to_owned(),
                None => rest.to_owned(),
            }
        };
        if !name.is_empty() {
            out.push(SheetFile { name });
        }
    }
    out
}

/// The files a cdrdao `.toc` sheet refers to (`FILE "x.bin" ...` or
/// `DATAFILE "x.bin" ...`, quoted), in order, each once (tracks of one
/// image name it again with an offset).
pub fn parse_toc(text: &str) -> Vec<SheetFile> {
    let mut out: Vec<SheetFile> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let Some((keyword, rest)) = line.split_once(char::is_whitespace) else {
            continue;
        };
        if !keyword.eq_ignore_ascii_case("FILE") && !keyword.eq_ignore_ascii_case("DATAFILE") {
            continue;
        }
        let Some(q) = rest.trim().strip_prefix('"') else {
            continue;
        };
        let name = q.split('"').next().unwrap_or_default();
        if !name.is_empty() && !out.iter().any(|f| f.name == name) {
            out.push(SheetFile {
                name: name.to_owned(),
            });
        }
    }
    out
}

/// Whether a sheet's text is a cdrdao `.toc` (its disc type line, or a
/// `DATAFILE`) rather than a cue sheet.
pub fn is_toc(text: &str) -> bool {
    text.lines().map(str::trim).any(|l| {
        matches!(l, "CD_DA" | "CD_ROM" | "CD_ROM_XA" | "CD_I")
            || l.split_whitespace()
                .next()
                .is_some_and(|w| w.eq_ignore_ascii_case("DATAFILE"))
    })
}

/// The track files a `.gdi` sheet refers to (`n lba type size file offset`,
/// the file name possibly quoted).
pub fn parse_gdi(text: &str) -> Vec<SheetFile> {
    let mut out = Vec::new();
    for line in text.lines().skip(1) {
        let mut rest = line.trim();
        for _ in 0..4 {
            rest = rest.trim_start();
            match rest.find(char::is_whitespace) {
                Some(i) => rest = &rest[i..],
                None => {
                    rest = "";
                    break;
                }
            }
        }
        let rest = rest.trim();
        let name = if let Some(q) = rest.strip_prefix('"') {
            q.split('"').next().unwrap_or_default()
        } else {
            rest.split_whitespace().next().unwrap_or_default()
        };
        if !name.is_empty() {
            out.push(SheetFile {
                name: name.to_owned(),
            });
        }
    }
    out
}

/// The files a sheet next to `path` refers to, resolved in its folder.
/// `None` when `path` is not a `.cue`, `.gdi` or `.toc`.
pub fn sheet_files(path: &Path) -> Option<std::io::Result<Vec<PathBuf>>> {
    let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
    let parse = match ext.as_str() {
        "cue" => parse_cue,
        "gdi" => parse_gdi,
        "toc" => parse_toc,
        _ => return None,
    };
    let dir = path.parent().unwrap_or(Path::new("."));
    Some(std::fs::read(path).map(|bytes| {
        parse(&String::from_utf8_lossy(&bytes))
            .into_iter()
            .map(|f| dir.join(f.name))
            .collect()
    }))
}
