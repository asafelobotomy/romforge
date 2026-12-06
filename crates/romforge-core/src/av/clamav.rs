//! ClamAV, when oysterAV is not installed: `clamdscan --fdpass
//! --multiscan` (the daemon, signatures already loaded, several files at
//! once on its threads), else `clamscan` (loads them each run, one file
//! at a time). Both print `<path>: <signature> FOUND` for each threat with
//! `--infected --no-summary`, and exit 0 clean, 1 threats found, 2 error.
//! Files over ClamAV's own size limits are passed over by it, as ClamAV
//! does everywhere.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::{Finding, State, Verdict};

/// Run one scanner over `files`: `None` when it could not be started.
fn run(cli: &Path, extra: &[&str], files: &[&Path]) -> Option<(Option<i32>, String, String)> {
    let out = crate::host::wrap(Command::new(cli))
        .args(["--no-summary", "--infected"])
        .args(extra)
        .args(files)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    Some((
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    ))
}

/// The `FOUND` lines: (path, signature).
fn findings(stdout: &str) -> Vec<Finding> {
    stdout
        .lines()
        .filter_map(|l| l.trim_end().strip_suffix(" FOUND"))
        .filter_map(|l| l.rsplit_once(": "))
        .map(|(path, sig)| Finding {
            path: PathBuf::from(path),
            threat: sig.trim().to_owned(),
        })
        .collect()
}

/// What one run said.
pub fn read(code: Option<i32>, stdout: &str, stderr: &str) -> Verdict {
    let found = findings(stdout);
    if !found.is_empty() {
        let mut names: Vec<&str> = Vec::new();
        for f in &found {
            if !names.contains(&f.threat.as_str()) {
                names.push(&f.threat);
            }
        }
        return Verdict {
            state: State::Threat,
            detail: names.join(", "),
            findings: found,
        };
    }
    if code == Some(0) {
        return Verdict {
            state: State::Clean,
            detail: String::new(),
            findings: Vec::new(),
        };
    }
    let why = stdout
        .lines()
        .chain(stderr.lines())
        .map(str::trim)
        .find(|l| l.ends_with(" ERROR") || l.starts_with("ERROR") || l.contains("WARNING"))
        .or_else(|| stderr.lines().map(str::trim).find(|l| !l.is_empty()))
        .unwrap_or("ClamAV could not finish the scan");
    Verdict::error(why.chars().take(300).collect::<String>())
}

/// Scan with the daemon if it answers, else with `clamscan`.
pub fn scan(daemon: Option<&Path>, scanner: Option<&Path>, files: &[&Path]) -> Verdict {
    if files.iter().any(|p| !p.is_absolute()) {
        return Verdict::error("the place to scan is not known");
    }
    let mut last = Verdict::error("ClamAV is not installed (clamscan not found)");
    if let Some(d) = daemon {
        match run(d, &["--fdpass", "--multiscan"], files) {
            Some((code, out, err)) => {
                let v = read(code, &out, &err);
                if v.state != State::Error {
                    return v;
                }
                last = v; // the daemon is not running, most likely
            }
            None => last = Verdict::error("could not start clamdscan"),
        }
    }
    if let Some(s) = scanner {
        return match run(s, &[], files) {
            Some((code, out, err)) => read(code, &out, &err),
            None => Verdict::error("could not start clamscan"),
        };
    }
    last
}
