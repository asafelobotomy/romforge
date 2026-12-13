//! Recognising a folder's systems before it is scanned: names are read,
//! and only a file whose extension several systems share has its first
//! bytes read (at most [`ident::ID_PREFIX_LEN`]). Nothing is hashed or
//! written. Zip members are read like files; 7z and RAR members, which a
//! solid archive would have to decompress to reach, by name only.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use super::{Clues, Recognition, Tally};
use crate::job::Cancel;
use crate::scan::{ScanOptions, wanted, wanted_member};
use crate::{Error, headers, ident, systems};

/// What a file's first bytes say: its game ID's kind and its copier
/// header's kind.
pub fn sniff(prefix: &[u8], size: u64) -> (Option<&'static str>, Option<&'static str>) {
    let rule = headers::detect(prefix, size);
    let body = rule.map_or(prefix, |r| &prefix[r.len.min(prefix.len())..]);
    (ident::read(body).map(|i| i.kind), rule.map(|r| r.kind))
}

/// Whether the extension alone doesn't say the system, so the bytes are
/// worth reading.
fn shared(name: &str) -> bool {
    let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or_default();
    systems::by_extension(ext).is_none()
}

fn prefix_of(r: impl Read) -> std::io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    r.take(ident::ID_PREFIX_LEN as u64).read_to_end(&mut buf)?;
    Ok(buf)
}

/// The systems of the files under `root` (and in its zip, 7z and RAR
/// archives). `seen(n)` after each file; Stop ends it with
/// [`Error::Cancelled`](crate::Error).
pub fn folder(root: &Path, cancel: &Cancel, mut seen: impl FnMut(usize)) -> Result<Recognition, Error> {
    let opts = ScanOptions::default();
    let mut tally = Tally::default();
    let mut n = 0;
    let root_name = root.file_name().map(|n| n.to_string_lossy().into_owned());
    let walker = walkdir::WalkDir::new(root)
        .follow_links(false)
        .follow_root_links(true)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|e| !crate::layout::is_own_dir(e.file_name()));
    for item in walker {
        cancel.check()?;
        // A folder that can't be read holds nothing to count.
        let Ok(item) = item else { continue };
        if !item.file_type().is_file() {
            continue;
        }
        let path = item.path();
        let name = item.file_name().to_string_lossy().into_owned();
        // Nearest folder first, the chosen folder's own name last.
        let mut folders: Vec<String> = path
            .strip_prefix(root)
            .ok()
            .and_then(Path::parent)
            .map(|p| p.iter().rev().map(|c| c.to_string_lossy().into_owned()).collect())
            .unwrap_or_default();
        folders.extend(root_name.clone());
        let ext = name
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default();
        if crate::scan::is_archive(&ext) {
            if crate::rar::is_later_volume(path) {
                continue;
            }
            let stem = name.rsplit_once('.').map_or(name.as_str(), |(s, _)| s).to_owned();
            let mut inner = vec![stem];
            inner.extend(folders);
            // An archive that can't be opened is passed over, as a scan
            // reports it.
            let _ = members(path, &ext, &opts, &mut |member, id, header| {
                let folders = inner.iter().map(String::as_str).collect();
                tally.file(&Clues {
                    name: member,
                    id_kind: id,
                    header_kind: header,
                    folders,
                    scope: None,
                });
                n += 1;
                seen(n);
            });
            continue;
        }
        if !wanted(&name, &opts) {
            continue;
        }
        let (mut id, mut header) = (None, None);
        if shared(&name)
            && let Ok(f) = File::open(path)
        {
            let size = item.metadata().map(|m| m.len()).unwrap_or(0);
            let mut f = BufReader::new(f);
            if let Ok(p) = prefix_of(&mut f) {
                (id, header) = sniff(&p, size);
            }
            // A compressed disc image (RVZ, WIA, GCZ, CSO) says what it holds.
            if id.is_none() && std::io::Seek::rewind(&mut f).is_ok() {
                id = ident::read_container(&mut f).map(|i| i.kind);
            }
        }
        tally.file(&Clues {
            name: &name,
            id_kind: id,
            header_kind: header,
            folders: folders.iter().map(String::as_str).collect(),
            scope: None,
        });
        n += 1;
        seen(n);
    }
    Ok(tally.finish())
}

type Each<'e> = dyn FnMut(&str, Option<&'static str>, Option<&'static str>) + 'e;

/// Every wanted member of an archive, with what its bytes say (zip only).
fn members(path: &Path, ext: &str, opts: &ScanOptions, each: &mut Each) -> Result<(), Error> {
    match ext {
        "zip" => {
            let mut zip = zip::ZipArchive::new(BufReader::new(File::open(path)?))?;
            for i in 0..zip.len() {
                let Ok(mut m) = zip.by_index(i) else { continue };
                let Ok(name) = m.name().map(|n| n.into_owned()) else {
                    continue;
                };
                if m.is_dir() || !wanted_member(&name, opts) {
                    continue;
                }
                let size = m.size();
                let (id, header) = match shared(&name) {
                    true => prefix_of(&mut m).map(|p| sniff(&p, size)).unwrap_or_default(),
                    false => (None, None),
                };
                each(&name, id, header);
            }
        }
        "7z" => {
            let archive = sevenz_rust2::ArchiveReader::open(path, sevenz_rust2::Password::empty())?;
            for e in &archive.archive().files {
                if !e.is_directory() && wanted_member(e.name(), opts) {
                    each(e.name(), None, None);
                }
            }
        }
        _ => {
            for (name, _) in crate::rar::entries(path)? {
                if wanted_member(&name, opts) {
                    each(&name, None, None);
                }
            }
        }
    }
    Ok(())
}
