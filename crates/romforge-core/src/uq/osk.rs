//! uQ's on-screen keyboard, for typing in the fullscreen mode's search
//! with a controller or a touch screen. uQ draws the keyboard (its shell)
//! and types with it into the focused window through `uqpad`, its
//! controller service, without taking the focus: romforge's search gets
//! the keys as from a real keyboard.
//!
//! - **Is it there?** `uqpad`'s socket (`$XDG_RUNTIME_DIR/uq/uqpad.sock`)
//!   answers a `status` and `uqctl` is on `PATH`.
//! - **Show and hide** with `uqctl osk show|hide` (uQ's own command; the
//!   keyboard belongs to uQ's shell, which only `uqctl` reaches).
//! - **What it does now** from the same `status`: whether the keyboard is
//!   open, and whether uQ will drive it with the controller while romforge
//!   has the focus. romforge reads the pads itself, so uQ counts it as a
//!   game and leaves the controller alone; until uQ says it lends the
//!   controller to its keyboard over a game (`osk_in_games`), romforge
//!   keeps its own keyboard for the controller.
//!
//! One JSON line each way on the socket, as uQ's `uqpad/src/ipc.rs`
//! documents. Nothing here is needed without uQ.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

/// How long a question to `uqpad` may take.
const TIMEOUT: Duration = Duration::from_millis(400);
/// The longest status line read.
const MAX_LINE: u64 = 16 * 1024;

/// uQ's keyboard as found on this session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Osk {
    socket: PathBuf,
    uqctl: PathBuf,
}

/// What `uqpad` says of its keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize)]
pub struct State {
    /// The keyboard is on screen.
    pub open: bool,
    /// A controller is connected and uQ will move over the keyboard's keys
    /// with it while romforge has the focus.
    pub drives: bool,
}

/// `uqpad`'s socket: `$XDG_RUNTIME_DIR/uq/uqpad.sock`.
pub fn socket_path() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|d| d.join("uq").join("uqpad.sock"))
}

/// `ROMFORGE_UQCTL` when set (empty: there is none, for tests), else
/// `uqctl` on `PATH`.
fn uqctl() -> Option<PathBuf> {
    match std::env::var_os("ROMFORGE_UQCTL") {
        Some(v) if v.is_empty() => None,
        Some(v) => Some(PathBuf::from(v)).filter(|p| p.is_file()),
        None => std::env::var_os("PATH").and_then(|path| {
            std::env::split_paths(&path)
                .map(|d| d.join("uqctl"))
                .find(|p| p.is_file())
        }),
    }
}

/// uQ's keyboard, when this session has one.
pub fn find() -> Option<Osk> {
    let osk = Osk::at(socket_path()?, uqctl()?);
    osk.state().map(|_| osk)
}

impl Osk {
    pub fn at(socket: impl Into<PathBuf>, uqctl: impl Into<PathBuf>) -> Osk {
        Osk {
            socket: socket.into(),
            uqctl: uqctl.into(),
        }
    }

    /// The keyboard now, or none when `uqpad` doesn't answer.
    pub fn state(&self) -> Option<State> {
        read_status(&ask(&self.socket, r#"{"cmd":"status"}"#)?)
    }

    /// Show the keyboard (`true`) or hide it.
    pub fn show(&self, on: bool) -> Result<(), String> {
        let out = Command::new(&self.uqctl)
            .args(["osk", if on { "show" } else { "hide" }])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("couldn't run uqctl: {e}"))?;
        if out.status.success() {
            return Ok(());
        }
        let why = String::from_utf8_lossy(&out.stderr);
        let why = why.trim();
        Err(if why.is_empty() {
            "uQ's keyboard didn't answer".into()
        } else {
            why.chars().take(200).collect()
        })
    }
}

/// One request line to the socket at `path`, its one reply line.
fn ask(path: &Path, request: &str) -> Option<String> {
    let mut s = UnixStream::connect(path).ok()?;
    s.set_read_timeout(Some(TIMEOUT)).ok()?;
    s.set_write_timeout(Some(TIMEOUT)).ok()?;
    s.write_all(format!("{request}\n").as_bytes()).ok()?;
    let mut line = String::new();
    BufReader::new(s.take(MAX_LINE)).read_line(&mut line).ok()?;
    Some(line)
}

/// `uqpad`'s reply to `status`: `{"ok": true, "paused": .., "pads": [..],
/// "osk": .., ...}`. Anything else is none.
pub fn read_status(line: &str) -> Option<State> {
    let v: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
    if !v.get("ok")?.as_bool()? {
        return None;
    }
    let flag = |k: &str| v.get(k).and_then(serde_json::Value::as_bool);
    let pads = v
        .get("pads")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|p| !p.is_empty());
    let on = flag("enabled") != Some(false);
    // Running now (romforge isn't counted as a game), or uQ says the
    // controller goes to its keyboard over a game while it is open.
    let lends = flag("paused") == Some(false) || flag("osk_in_games") == Some(true);
    Some(State {
        open: flag("osk") == Some(true),
        drives: pads && on && lends,
    })
}

#[cfg(test)]
mod tests;
