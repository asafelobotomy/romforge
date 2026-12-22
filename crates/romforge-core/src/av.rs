//! Looking for malware in what romforge brings in: oysterAV when it is
//! installed (`oyst-cli`, see [`crate::oysterav`]), else ClamAV directly
//! (`clamdscan`, falling back to `clamscan` when its daemon is not
//! running, see [`clamav`]); with neither, nothing is checked and the
//! caller says so.
//!
//! Where it looks: each file a scan sees for the first time (or changed
//! since it was found clean, see [`record`]), the files of a BIOS import,
//! and (Settings: `scan_downloads`) each emulator and core romforge
//! downloads. The scanners only look; a flagged file is held back from the
//! library until the user picks what to do with it ([`vault`]: quarantine,
//! restore, delete, or allow it in).

pub mod clamav;
pub mod record;
pub mod vault;

use std::path::{Path, PathBuf};

use crate::Error;
use crate::job::Cancel;
pub use crate::oysterav::{Finding, State, Verdict};

/// Bytes of paths handed to one scanner run, at most: keeps the command
/// line well under the system's limit while giving ClamAV's `clamscan`,
/// which loads its signatures again on every run (tens of seconds), as
/// few runs as it can (about a thousand files each).
const CHUNK_ARGS: usize = 128 << 10;
/// Bytes handed to one scanner run, at most (a run holds at least one
/// file): a library's first check is many runs of a few minutes each, so
/// a stop waits for little and what was checked is kept as it goes.
const CHUNK_BYTES: u64 = 4 << 30;

/// The scanner romforge found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Engine {
    OysterAv(PathBuf),
    ClamAv {
        /// `clamdscan`: fast, when `clamd` is running.
        daemon: Option<PathBuf>,
        /// `clamscan`: loads the signatures itself on each run.
        scanner: Option<PathBuf>,
    },
}

impl Engine {
    pub fn name(&self) -> &'static str {
        match self {
            Engine::OysterAv(_) => "oysterAV",
            Engine::ClamAv { .. } => "ClamAV",
        }
    }

    /// Look at these files (absolute paths): one verdict for all of them.
    pub fn scan(&self, files: &[&Path]) -> Verdict {
        self.scan_watched(files, &Cancel::default(), &mut |_| {})
    }

    /// [`Engine::scan`], telling `percent` how far it is (oysterAV says;
    /// ClamAV doesn't) and stopping once `cancel` is set (oysterAV stops at
    /// once; ClamAV finishes the run).
    pub fn scan_watched(&self, files: &[&Path], cancel: &Cancel, percent: &mut dyn FnMut(f64)) -> Verdict {
        match self {
            Engine::OysterAv(cli) => crate::oysterav::scan_watched(
                cli,
                files,
                std::time::Duration::from_secs(5),
                60,
                cancel,
                percent,
            ),
            Engine::ClamAv { daemon, scanner } => clamav::scan(daemon.as_deref(), scanner.as_deref(), files),
        }
    }
}

/// `var` when set (empty: there is none, for tests), else `name` on `PATH`.
fn tool(var: &str, name: &str) -> Option<PathBuf> {
    match std::env::var_os(var) {
        Some(v) if v.is_empty() => None,
        Some(v) => Some(PathBuf::from(v)).filter(|p| p.is_file()),
        None => crate::host::path_dirs()
            .into_iter()
            .map(|d| d.join(name))
            .find(|p| p.is_file()),
    }
}

/// oysterAV if `oyst-cli` is there, else ClamAV if either of its scanners
/// is, else none. `ROMFORGE_OYST_CLI`, `ROMFORGE_CLAMDSCAN` and
/// `ROMFORGE_CLAMSCAN` point elsewhere (empty: not installed).
pub fn detect() -> Option<Engine> {
    let oyst = crate::oysterav::oyst_cli();
    if oyst.is_file() {
        return Some(Engine::OysterAv(oyst));
    }
    let daemon = tool("ROMFORGE_CLAMDSCAN", "clamdscan");
    let scanner = tool("ROMFORGE_CLAMSCAN", "clamscan");
    (daemon.is_some() || scanner.is_some()).then_some(Engine::ClamAv { daemon, scanner })
}

/// The file in `files` a finding is about: the file itself, or the
/// archive it was found in (`game.zip/x.exe`, `game.zip!x.exe`).
pub fn owner<'a>(finding: &Path, files: &[&'a Path]) -> Option<&'a Path> {
    let f = finding.to_string_lossy();
    files
        .iter()
        .filter(|p| {
            let p = p.to_string_lossy();
            f == p
                || f.strip_prefix(p.as_ref())
                    .is_some_and(|rest| rest.starts_with(['/', '!', ':', '#']))
        })
        .max_by_key(|p| p.as_os_str().len())
        .copied()
}

/// Every file under `paths` (folders walked, links not followed), sorted.
pub fn files_under(paths: &[PathBuf]) -> Vec<PathBuf> {
    fn walk(p: &Path, out: &mut Vec<PathBuf>) {
        let Ok(meta) = std::fs::symlink_metadata(p) else {
            return;
        };
        if meta.is_dir() {
            if let Ok(rd) = std::fs::read_dir(p) {
                for e in rd.flatten() {
                    walk(&e.path(), out);
                }
            }
        } else if meta.is_file() || p.is_file() {
            out.push(p.to_path_buf());
        }
    }
    let mut out = Vec::new();
    for p in paths {
        walk(p, &mut out);
    }
    out.sort();
    out.dedup();
    out
}

/// `paths` without the files in `held`: a folder holding one is replaced
/// by what else is in it, so the rest of a drop goes ahead.
pub fn without(paths: &[PathBuf], held: &[PathBuf]) -> Vec<PathBuf> {
    fn add(p: &Path, held: &[PathBuf], out: &mut Vec<PathBuf>) {
        if held.iter().any(|h| h == p) {
            return;
        }
        let holds = held.iter().any(|h| h.starts_with(p));
        if !holds || !p.is_dir() {
            out.push(p.to_path_buf());
            return;
        }
        if let Ok(rd) = std::fs::read_dir(p) {
            let mut kids: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
            kids.sort();
            for k in kids {
                add(&k, held, out);
            }
        }
    }
    let mut out = Vec::new();
    for p in paths {
        add(p, held, &mut out);
    }
    out
}

/// `files` in the runs a scanner is given: [`CHUNK_ARGS`] of paths or
/// [`CHUNK_BYTES`] (by `size`) at most each, in order.
pub fn chunks(files: &[PathBuf], size: impl Fn(&Path) -> u64) -> Vec<&[PathBuf]> {
    let mut out = Vec::new();
    let (mut start, mut bytes, mut args) = (0, 0u64, 0usize);
    for (i, f) in files.iter().enumerate() {
        let s = size(f);
        let a = f.as_os_str().len() + 1;
        if i > start && (args + a > CHUNK_ARGS || bytes.saturating_add(s) > CHUNK_BYTES) {
            out.push(&files[start..i]);
            (start, bytes, args) = (i, 0, 0);
        }
        bytes = bytes.saturating_add(s);
        args += a;
    }
    if start < files.len() {
        out.push(&files[start..]);
    }
    out
}

/// Look at a file romforge has just downloaded, before it is put in
/// place: `Ok` only when the antivirus says it is clean. A threat, no
/// antivirus, or a scan that could not finish is an error that says so,
/// and the caller removes the file (its own half-finished download).
pub fn check_download(file: &Path, label: &str) -> Result<(), Error> {
    check_downloads(&[file], label)
}

/// [`check_download`] for a download of several files.
pub fn check_downloads(files: &[&Path], label: &str) -> Result<(), Error> {
    const HOW: &str = "Turn off \"Check downloads for malware\" to download without checking";
    let Some(engine) = detect() else {
        return Err(Error::Antivirus(format!(
            "{label} could not be checked (neither oysterAV nor ClamAV is installed); it was not kept. {HOW}"
        )));
    };
    let v = engine.scan(files);
    match v.state {
        State::Clean => Ok(()),
        State::Threat => Err(Error::Antivirus(format!(
            "{} found {} in {label}; it was not kept",
            engine.name(),
            v.detail
        ))),
        State::Error => Err(Error::Antivirus(format!(
            "{label} could not be checked ({}); it was not kept. {HOW}",
            v.detail
        ))),
    }
}

#[cfg(test)]
#[path = "av/tests.rs"]
mod tests;
