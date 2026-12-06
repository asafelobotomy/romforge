//! One `oyst-cli scan` run, read as it goes: its progress lines reach the
//! caller while it works (a library's first check can take many minutes),
//! and a job asked to stop asks oysterAV to stop the scan
//! (`oyst-cli job cancel`) instead of waiting for it to finish.

use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::job::Cancel;

/// How often a run looks at the stop flag while oysterAV is quiet.
const POLL: Duration = Duration::from_millis(250);
/// How long a run asked to stop waits for oysterAV to wind down before it
/// is ended.
const GRACE: Duration = Duration::from_secs(20);

/// What a run that finished left: its exit code and output.
pub(super) struct Output {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// The percent of a `{"event":"progress","percent":…}` line.
pub(super) fn percent_of(line: &str) -> Option<f64> {
    let v: Value = serde_json::from_str(line).ok()?;
    (v.get("event")?.as_str()? == "progress")
        .then(|| v.get("percent")?.as_f64())
        .flatten()
        .map(|p| p.clamp(0.0, 100.0))
}

/// Run `oyst-cli scan --ndjson <paths>`, telling `percent` how far it is.
/// `Ok(None)`: `cancel` was set and the run was stopped.
pub(super) fn scan(
    cli: &Path,
    paths: &[&Path],
    cancel: &Cancel,
    percent: &mut dyn FnMut(f64),
) -> std::io::Result<Option<Output>> {
    let mut child = crate::host::wrap(Command::new(cli))
        .args(["scan", "--ndjson"])
        .args(paths)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let stderr = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(mut e) = err {
            let _ = e.read_to_string(&mut s);
        }
        s
    });
    let (send, lines) = channel::<String>();
    std::thread::spawn(move || {
        let Some(out) = out else { return };
        for line in BufReader::new(out).lines() {
            let Ok(line) = line else { break };
            if send.send(line).is_err() {
                break;
            }
        }
    });
    let mut stdout = String::new();
    let mut asked: Option<Instant> = None;
    loop {
        match lines.recv_timeout(POLL) {
            Ok(line) => {
                if let Some(p) = percent_of(&line) {
                    percent(p);
                }
                stdout.push_str(&line);
                stdout.push('\n');
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if !cancel.is_set() {
            continue;
        }
        match asked {
            None => {
                // oysterAV stops the scan between files and frees its job.
                let _ = crate::host::wrap(Command::new(cli))
                    .args(["job", "cancel"])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                asked = Some(Instant::now());
            }
            Some(at) if at.elapsed() >= GRACE => break,
            Some(_) => {}
        }
    }
    if asked.is_some() {
        let _ = child.kill();
        let _ = child.wait();
        return Ok(None);
    }
    let status = child.wait()?;
    Ok(Some(Output {
        code: status.code(),
        stdout,
        stderr: stderr.join().unwrap_or_default(),
    }))
}
