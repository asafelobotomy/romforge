//! Looking at what romforge downloads, and at what it keeps, with oysterAV
//! (`oyst-cli scan <paths> --ndjson`).
//!
//! The contract is oysterAV's (`docs/cli/gui-contract.md`, "Apps that save
//! files"): progress lines, then one `{"event":"result","clean":…,
//! "findings":[{"path","threat_name"}],"pack_errors":[{"error"}]}`; exit 0
//! clean, 1 threats found, 3 another oysterAV job is running (ask again
//! later), anything else a failure. oysterAV only looks: nothing here moves,
//! renames or deletes a file it flagged (a download that is refused is
//! romforge's own half-finished file, never one of yours).
//!
//! [`crate::av`] picks oysterAV when it is installed (else ClamAV) for
//! downloads and imports. `romforge-cli oysterav` looks at what is already
//! there, whatever the settings say. Only when the user picks Quarantine on
//! a flagged file does romforge ask oysterAV to move it
//! (`oyst-cli quarantine add`, [`crate::av::vault`]); a scan never does.
//! A scan the user stops is stopped in oysterAV too (`oyst-cli job
//! cancel`, [`run`]).

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::job::Cancel;
use crate::uq_handoff::{self, ScanAnswer};

mod run;

const DEFAULT_CLI: &str = uq_handoff::OYST_CLI;
/// oysterAV runs one job at a time; when it is busy, ask again this often,
/// this many times (about five minutes).
const BUSY_DELAY: Duration = Duration::from_secs(5);
const BUSY_TRIES: u32 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Clean,
    /// oysterAV found something; the detail names it.
    Threat,
    /// The scan could not run or finish; the detail says why.
    Error,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Clean => "clean",
            State::Threat => "threat",
            State::Error => "error",
        }
    }
}

/// One file oysterAV flagged.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Finding {
    pub path: PathBuf,
    pub threat: String,
}

/// What oysterAV said about a scan.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Verdict {
    pub state: State,
    /// The threat names, or why the scan failed; empty when clean.
    pub detail: String,
    pub findings: Vec<Finding>,
}

impl Verdict {
    pub(crate) fn error(why: impl Into<String>) -> Verdict {
        Verdict {
            state: State::Error,
            detail: why.into(),
            findings: Vec::new(),
        }
    }
}

/// `$ROMFORGE_OYST_CLI` (for tests and odd installs), else `/usr/bin/oyst-cli`.
pub fn oyst_cli() -> PathBuf {
    std::env::var_os("ROMFORGE_OYST_CLI")
        .map_or_else(|| crate::host::seen(Path::new(DEFAULT_CLI)), PathBuf::from)
}

enum Answer {
    Done(Verdict),
    /// Another oysterAV job is running.
    Busy,
}

/// Reads the result line and the exit code (uQ's uq-handoff kit).
fn read_answer(code: Option<i32>, stdout: &str, stderr: &str) -> Answer {
    let answer = uq_handoff::read_scan(code, stdout, stderr);
    let detail = answer.threat_names();
    Answer::Done(match answer {
        ScanAnswer::Busy => return Answer::Busy,
        ScanAnswer::Clean => Verdict {
            state: State::Clean,
            detail,
            findings: Vec::new(),
        },
        ScanAnswer::Threats(found) => Verdict {
            state: State::Threat,
            detail,
            findings: found
                .into_iter()
                .map(|f| Finding {
                    path: f.path.into(),
                    threat: f.threat,
                })
                .collect(),
        },
        ScanAnswer::Failed(why) => Verdict::error(why),
    })
}

/// Scan files or folders (absolute paths), waiting (up to about five
/// minutes) while oysterAV is busy with another job. This never fails: a
/// scan that could not run is the `Error` state.
pub fn scan(paths: &[&Path]) -> Verdict {
    scan_with(&oyst_cli(), paths, BUSY_DELAY, BUSY_TRIES)
}

pub fn scan_with(cli: &Path, paths: &[&Path], busy_delay: Duration, tries: u32) -> Verdict {
    scan_watched(cli, paths, busy_delay, tries, &Cancel::default(), &mut |_| {})
}

/// [`scan_with`], telling `percent` how far oysterAV is (0 to 100) as it
/// goes, and stopping the scan once `cancel` is set (then the verdict is
/// an error, and the caller sees the flag).
pub fn scan_watched(
    cli: &Path,
    paths: &[&Path],
    busy_delay: Duration,
    tries: u32,
    cancel: &Cancel,
    percent: &mut dyn FnMut(f64),
) -> Verdict {
    if paths.iter().any(|p| !p.is_absolute()) {
        return Verdict::error("the place to scan is not known");
    }
    if let Some(p) = paths.iter().find(|p| !p.exists()) {
        return Verdict::error(format!("{} is not there", p.display()));
    }
    if !cli.exists() {
        return Verdict::error(uq_handoff::OYST_MISSING);
    }
    let tries = tries.max(1);
    for attempt in 0..tries {
        let out = match run::scan(cli, paths, cancel, percent) {
            Ok(Some(o)) => o,
            Ok(None) => return Verdict::error("stopped"),
            Err(e) => return Verdict::error(format!("could not start oysterAV: {e}")),
        };
        match read_answer(out.code, &out.stdout, &out.stderr) {
            Answer::Done(v) => return v,
            Answer::Busy if attempt + 1 < tries => {
                if cancel.is_set() {
                    return Verdict::error("stopped");
                }
                std::thread::sleep(busy_delay)
            }
            Answer::Busy => {}
        }
    }
    Verdict::error("oysterAV stayed busy with another job")
}

/// The download check, with whichever antivirus is installed.
pub use crate::av::check_download;

#[cfg(test)]
#[path = "oysterav/tests.rs"]
mod tests;
