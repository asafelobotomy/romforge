use std::io::Read;
use std::path::{Path, PathBuf};

use crate::Error;
use crate::cleanup::{self};
use crate::patch::{self, Kind};

/// The most a patch inside an archive may unpack to (an xdelta for a disc
/// can be large).
const MAX_MEMBER: u64 = 512 << 20;

/// A patch read from disk: the patch itself, or one patch in a zip or 7z
/// (with the archive's readme, kept with the result).
#[derive(Debug, Clone)]
pub struct PatchFile {
    pub name: String,
    pub kind: Kind,
    pub data: Vec<u8>,
    pub sha1: String,
    pub readme: Option<(String, Vec<u8>)>,
}

fn is_readme(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    [".txt", ".nfo", ".diz", ".md"].iter().any(|e| n.ends_with(e))
}

fn is_archive(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| crate::scan::is_archive(&e.to_string_lossy().to_ascii_lowercase()))
}

/// `archive.zip#member.ips` as the archive and the member; a path that is
/// a file on disk (or names no archive) as itself.
pub(crate) fn split_member(path: &Path) -> (PathBuf, Option<String>) {
    if path.is_file() {
        return (path.to_owned(), None);
    }
    let s = path.to_string_lossy();
    for (i, _) in s.match_indices('#') {
        let archive = Path::new(&s[..i]);
        if is_archive(archive) && archive.is_file() {
            return (archive.to_owned(), Some(s[i + 1..].to_owned()));
        }
    }
    (path.to_owned(), None)
}

/// The files in a zip, 7z or RAR (folders left out).
fn listing(archive: &Path) -> Result<Vec<String>, Error> {
    let ext = archive.extension().unwrap_or_default().to_ascii_lowercase();
    if ext == "rar" {
        return Ok(crate::rar::entries(archive)?
            .into_iter()
            .map(|(n, _)| n)
            .collect());
    }
    if ext == "7z" {
        let a = sevenz_rust2::ArchiveReader::open(archive, sevenz_rust2::Password::empty())
            .map_err(|e| Error::Dat(format!("patch: {}: {e}", archive.display())))?;
        return Ok(a
            .archive()
            .files
            .iter()
            .filter(|e| !e.is_directory())
            .map(|e| e.name().to_owned())
            .collect());
    }
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(archive)?))?;
    Ok((0..z.len())
        .filter_map(|i| {
            z.by_index_raw(i)
                .ok()
                .and_then(|m| m.name().ok().map(|n| n.into_owned()))
        })
        .filter(|n| !n.ends_with('/'))
        .collect())
}

/// One member of a zip, 7z or RAR, at most `cap` bytes.
fn member(archive: &Path, name: &str, cap: u64) -> Result<Vec<u8>, Error> {
    let too_big = || Error::Dat(format!("patch: {name} is too big to be a patch"));
    let ext = archive.extension().unwrap_or_default().to_ascii_lowercase();
    if ext == "rar" {
        return crate::rar::read_member(archive, name, cap)?.ok_or_else(too_big);
    }
    if ext == "7z" {
        let mut a = sevenz_rust2::ArchiveReader::open(archive, sevenz_rust2::Password::empty())
            .map_err(|e| Error::Dat(format!("patch: {}: {e}", archive.display())))?;
        let size = a
            .archive()
            .files
            .iter()
            .find(|e| e.name() == name)
            .map_or(0, |e| e.size());
        if size > cap {
            return Err(too_big());
        }
        return a
            .read_file(name)
            .map_err(|e| Error::Dat(format!("patch: {name}: {e}")));
    }
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(archive)?))?;
    let mut d = Vec::new();
    z.by_name(name)?.take(cap + 1).read_to_end(&mut d)?;
    if d.len() as u64 > cap {
        return Err(too_big());
    }
    Ok(d)
}

/// The patches in a zip or 7z, by member name (none for a plain file).
pub(crate) fn patch_members(path: &Path) -> Vec<String> {
    if !is_archive(path) {
        return Vec::new();
    }
    listing(path)
        .map(|names| names.into_iter().filter(|n| patch::is_patch_name(n)).collect())
        .unwrap_or_default()
}

/// Read a patch file, an archive holding exactly one, or one member of an
/// archive (`archive.zip#member.ips`, as a scan records each patch of an
/// archive holding several).
pub fn read_patch(path: &Path) -> Result<PatchFile, Error> {
    let bad = |m: String| Error::Dat(format!("patch: {m}"));
    let (path, wanted) = split_member(path);
    let file_name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let (name, data, readme) = if is_archive(&path) {
        let names = listing(&path)?;
        let one = match wanted {
            Some(w) if names.contains(&w) => w,
            Some(w) => return Err(bad(format!("{file_name} holds no {w}"))),
            None => {
                let patches: Vec<&String> = names.iter().filter(|n| patch::is_patch_name(n)).collect();
                match patches.as_slice() {
                    [one] => (*one).clone(),
                    [] => return Err(bad(format!("{file_name} holds no patch romforge reads"))),
                    many => {
                        return Err(bad(format!(
                            "{file_name} holds {} patches ({}); pick one of them",
                            many.len(),
                            many.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
                        )));
                    }
                }
            }
        };
        let data = member(&path, &one, MAX_MEMBER)?;
        let readme = names
            .iter()
            .filter(|n| is_readme(n))
            .min_by_key(|n| !n.to_ascii_lowercase().contains("readme"))
            .and_then(|n| {
                let d = member(&path, n, 1 << 20).ok()?;
                Some((n.rsplit('/').next().unwrap_or(n).to_owned(), d))
            });
        (one.rsplit('/').next().unwrap_or(&one).to_owned(), data, readme)
    } else {
        (file_name, std::fs::read(&path)?, None)
    };
    let kind = patch::info(&data)
        .ok_or_else(|| {
            bad(format!(
                "{name} isn't a patch romforge reads (IPS, BPS, UPS, PPF, xdelta)"
            ))
        })?
        .kind;
    let sha1 = cleanup::sha1_of(&data[..])?;
    Ok(PatchFile {
        name,
        kind,
        data,
        sha1,
        readme,
    })
}
