//! Handing a file download to Hauler, uQ's download manager, when it is
//! installed and takes app downloads.
//!
//! `hauler fetch <url> --to FILE --from romforge --json` downloads in Hauler
//! (shown in its list as from romforge, with its segments, resume and speed
//! limits) and moves the file to FILE when done. Exit 2, which a Hauler older
//! than 0.3 also answers, means "not taken": romforge downloads it itself.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::Error;

/// The `hauler` program: `ROMFORGE_HAULER` (empty turns hand-off off), else
/// `hauler` on PATH. Never in unit tests, which use their own servers.
fn program() -> Option<String> {
    if cfg!(test) {
        return None;
    }
    match std::env::var("ROMFORGE_HAULER") {
        Ok(p) if p.is_empty() => None,
        Ok(p) => Some(p),
        Err(_) => Some("hauler".into()),
    }
}

/// Offer a GET of `url` (with `headers`) to Hauler, saved at `to`.
/// `progress` follows Hauler's progress and returns false to stop: the
/// download is then removed from Hauler. `None`: not taken.
pub(super) fn fetch(
    url: &str,
    headers: &[(&str, String)],
    to: &Path,
    progress: &mut dyn FnMut(u64, Option<u64>) -> bool,
) -> Option<Result<(), Error>> {
    fetch_with(program()?, url, headers, to, progress)
}

pub(super) fn fetch_with(
    program: String,
    url: &str,
    headers: &[(&str, String)],
    to: &Path,
    progress: &mut dyn FnMut(u64, Option<u64>) -> bool,
) -> Option<Result<(), Error>> {
    let mut cmd = Command::new(program);
    cmd.arg("fetch").arg(url).arg("--to").arg(to);
    cmd.args(["--from", "romforge", "--json"]);
    for (k, v) in headers {
        cmd.arg("--header").arg(format!("{k}: {v}"));
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = spawn(&mut cmd).ok()?; // not installed
    let mut error = None;
    let mut stopped = false;
    if let Some(out) = child.stdout.take() {
        for line in BufReader::new(out).lines().map_while(|l| l.ok()) {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else {
                continue;
            };
            match v["event"].as_str() {
                Some("progress") if !stopped => {
                    let go_on = progress(v["received"].as_u64().unwrap_or(0), v["size"].as_u64());
                    if !go_on {
                        stopped = true;
                        stop(&mut child);
                    }
                }
                Some("failed") => error = v["error"].as_str().map(str::to_owned),
                _ => {}
            }
        }
    }
    let code = child.wait().ok().and_then(|s| s.code());
    if stopped {
        return Some(Err(Error::Cancelled));
    }
    match code {
        Some(0) => Some(Ok(())),
        Some(3) => Some(Err(Error::Cancelled)),
        Some(1) => Some(Err(Error::Http(format!(
            "Hauler couldn't download {}: {}",
            super::short(url),
            error.unwrap_or_else(|| "it failed".into())
        )))),
        _ => None,
    }
}

/// SIGTERM, so `hauler fetch` removes the download from Hauler as it stops.
fn stop(child: &mut std::process::Child) {
    #[cfg(unix)]
    // SAFETY: kill(2) on the pid of our own child, which has not been waited for.
    unsafe {
        libc::kill(child.id() as libc::pid_t, libc::SIGTERM);
    }
    #[cfg(not(unix))]
    let _ = child.kill();
}

#[cfg(test)]
mod tests;

/// Spawn `cmd`, retrying while the program is still open for writing
/// somewhere (ETXTBSY: a just-written script, while another thread forks).
fn spawn(cmd: &mut Command) -> std::io::Result<std::process::Child> {
    let mut tries = 0;
    loop {
        match cmd.spawn() {
            Err(e) if e.raw_os_error() == Some(26) && tries < 20 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            other => return other,
        }
    }
}
