//! Which systems your files are for, without DATs: so only those systems'
//! DATs need downloading. The one place a file's system is told from what
//! it looks like; it uses the systems table, the copier headers
//! (`headers.rs`) and the game ID readers (`ident.rs`), never a list of
//! its own (house rule 4).
//!
//! The evidence, strongest first:
//! - a game header (`ident.rs`: a checksum, a magic or a boot file that
//!   can't occur by chance) or a copier header told by its magic;
//! - an extension only one system uses (`.sfc`, `.gba`);
//! - for an extension several use (`.bin`, `.iso`, `.cue`): a size-only
//!   copier header, a folder named after one of them (`PS1/`, `Saturn/`),
//!   or the system the folder was scanned for.
//!
//! A file none of these single out is left unrecognised: it is never given
//! a default system. A recognised system says only which DATs to fetch;
//! it never makes a match (house rule 8).

use std::collections::{BTreeMap, BTreeSet};

use crate::systems::{self, SYSTEMS, System};
use crate::{fetch, headers};

mod library;
pub(crate) use library::scanned;
mod walk;
pub use walk::*;
#[cfg(test)]
mod tests;

/// What singled a file's system out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// Matched to a DAT game, or named by you.
    Identified,
    /// The game's own header (`ident.rs`).
    GameHeader,
    /// A copier header (`headers.rs`).
    CopierHeader,
    /// An extension only this system uses.
    Extension,
    /// A folder named after the system.
    FolderName,
    /// The folder was scanned for this system.
    FolderScope,
}

/// What is known of one file.
#[derive(Debug, Clone, Default)]
pub struct Clues<'a> {
    /// The file's (or archive member's) name; only its extension counts.
    pub name: &'a str,
    /// What `ident::read` (or `read_container`) said it is.
    pub id_kind: Option<&'a str>,
    /// Which copier header `headers::detect` found.
    pub header_kind: Option<&'a str>,
    /// The names of the folders holding it, nearest first (an archive's
    /// own name counts as one).
    pub folders: Vec<&'a str>,
    /// The system the folder was scanned for (`scan_roots.system_id`).
    pub scope: Option<i64>,
}

fn ext_of(name: &str) -> String {
    // `Game.bin.ecm` holds a `.bin`.
    crate::plain::inner_name(name)
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Letters and digits only, lower case: `Sony - PlayStation` and
/// `sony-playstation` meet.
fn squash(s: &str) -> String {
    s.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Whether a folder is named after `s`: its key, name, DAT names, Redump
/// codes, LaunchBox platforms or BIOS folder ids.
fn folder_names(s: &System, folder: &str) -> bool {
    let f = squash(folder);
    if f.len() < 2 {
        return false;
    }
    [s.key, s.name]
        .iter()
        .chain(s.dat_names)
        .chain(s.nointro)
        .chain(s.redump)
        .chain(s.launchbox)
        .chain(s.retrobios)
        .any(|n| squash(n) == f)
}

fn one(c: &[&'static System]) -> Option<&'static System> {
    (c.len() == 1).then(|| c[0])
}

fn both(a: &[&'static System], b: &[&'static System]) -> Vec<&'static System> {
    a.iter()
        .filter(|s| b.iter().any(|t| t.id == s.id))
        .copied()
        .collect()
}

/// The one system a file is for, and what said so; `None` when nothing
/// singles one out.
pub fn system_of(c: &Clues) -> Option<(&'static System, How)> {
    let ext = ext_of(c.name);
    let by_ext: Vec<&'static System> = SYSTEMS
        .iter()
        .filter(|s| !ext.is_empty() && s.extensions.contains(&ext.as_str()))
        .collect();
    let rule = c.header_kind.and_then(headers::by_kind);
    let in_rule = |r: &headers::HeaderRule| -> Vec<&'static System> {
        r.systems.iter().filter_map(|k| systems::by_key(k)).collect()
    };
    // Sure evidence first: the game's own header, a copier header's magic.
    let sure: Option<(Vec<&'static System>, How)> = match (c.id_kind, rule) {
        (Some(kind), _) => Some((systems::by_ident(kind).collect(), How::GameHeader)),
        (None, Some(r)) if r.magic => Some((in_rule(r), How::CopierHeader)),
        _ => None,
    };
    let mut candidates = by_ext.clone();
    let mut how = How::Extension;
    if let Some((sure, h)) = sure.filter(|(s, _)| !s.is_empty()) {
        // The extension tells apart systems sharing a header (`gb` is Game
        // Boy and Game Boy Color's); it never overrules one.
        let narrowed = both(&sure, &by_ext);
        candidates = if narrowed.is_empty() { sure } else { narrowed };
        how = h;
    }
    if let Some(s) = one(&candidates) {
        return Some((s, how));
    }
    // Several (or none): what else is known may single one out.
    if let Some(r) = rule.filter(|r| !r.magic)
        && let Some(s) = one(&both(&candidates, &in_rule(r)))
    {
        return Some((s, How::CopierHeader));
    }
    for folder in &c.folders {
        let named: Vec<_> = candidates
            .iter()
            .filter(|s| folder_names(s, folder))
            .copied()
            .collect();
        if let Some(s) = one(&named) {
            return Some((s, How::FolderName));
        }
    }
    let scope = c.scope.and_then(systems::by_id)?;
    candidates
        .iter()
        .any(|s| s.id == scope.id)
        .then_some((scope, How::FolderScope))
}

/// One recognised system.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Recognised {
    pub key: &'static str,
    pub name: &'static str,
    /// Files (or archive members) recognised as this system's.
    pub files: usize,
    /// What recognised them, each kind once.
    pub by: Vec<How>,
    /// Whether romforge can download DATs for it ([`fetch::sources`];
    /// Arcade's list comes from the installed MAME instead).
    pub downloadable: bool,
}

/// What a folder (or the library) holds, by system.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Recognition {
    /// Most files first.
    pub systems: Vec<Recognised>,
    /// Files looked at: ones with a ROM or archive member's extension.
    pub files: usize,
    /// Of them, the ones no system was singled out for.
    pub unrecognised: usize,
    /// Their extensions and how many, most first (`bin`, `iso`, `chd`).
    pub unrecognised_exts: Vec<(String, usize)>,
}

impl Recognition {
    /// The recognised systems' keys that have a DAT source.
    pub fn downloadable(&self) -> Vec<&'static str> {
        self.systems
            .iter()
            .filter(|s| s.downloadable)
            .map(|s| s.key)
            .collect()
    }
}

/// Adds files up into a [`Recognition`].
#[derive(Default)]
pub struct Tally {
    found: BTreeMap<i64, (usize, BTreeSet<How>)>,
    files: usize,
    unknown: BTreeMap<String, usize>,
}

impl Tally {
    /// Count one file by its clues.
    pub fn file(&mut self, c: &Clues) {
        match system_of(c) {
            Some((s, how)) => self.add(s, how, 1),
            None => {
                self.files += 1;
                let ext = ext_of(c.name);
                *self
                    .unknown
                    .entry(if ext.is_empty() { "(none)".into() } else { ext })
                    .or_default() += 1;
            }
        }
    }

    /// Count `n` files of `s`, recognised by `how`.
    pub fn add(&mut self, s: &'static System, how: How, n: usize) {
        self.files += n;
        let e = self.found.entry(s.id).or_default();
        e.0 += n;
        e.1.insert(how);
    }

    pub fn finish(self) -> Recognition {
        let mut systems: Vec<Recognised> = self
            .found
            .into_iter()
            .filter_map(|(id, (files, by))| {
                let s = systems::by_id(id)?;
                Some(Recognised {
                    key: s.key,
                    name: s.name,
                    files,
                    by: by.into_iter().collect(),
                    downloadable: !fetch::sources(s, false).is_empty(),
                })
            })
            .collect();
        systems.sort_by(|a, b| b.files.cmp(&a.files).then(a.name.cmp(b.name)));
        let unrecognised = self.unknown.values().sum();
        let mut unrecognised_exts: Vec<(String, usize)> = self.unknown.into_iter().collect();
        unrecognised_exts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        Recognition {
            systems,
            files: self.files,
            unrecognised,
            unrecognised_exts,
        }
    }
}
