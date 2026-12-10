//! Tells GameMode a game is running, so uQ's scheduler (scdr) gives the
//! emulator, and everything it starts, its game priority and can switch to
//! its gaming scheduler; GameMode applies its own settings too. Only when
//! GameMode is installed, and not from inside romforge's own Flatpak, whose
//! process ids aren't the host's. `ROMFORGE_GAMEMODE=0` turns it off.

use std::process::{Command, Stdio};

const CALL: [&str; 5] = [
    "--user",
    "call",
    "com.feralinteractive.GameMode",
    "/com/feralinteractive/GameMode",
    "com.feralinteractive.GameMode",
];

/// Whether games are registered here: GameMode installed, romforge on the host.
fn wanted() -> bool {
    std::env::var_os("ROMFORGE_GAMEMODE").is_none_or(|v| v != "0")
        && !crate::host::sandboxed()
        && crate::host::path_dirs()
            .iter()
            .any(|d| d.join("gamemoded").is_file())
}

/// The `busctl` call that registers (or unregisters) `pid`.
fn call(method: &str, pid: u32) -> Command {
    let mut cmd = Command::new("busctl");
    cmd.args(CALL).args([method, "i", &pid.to_string()]);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

/// Registers the game whose process (or wrapper) is `pid`. True when asked;
/// a GameMode that refuses only costs the boost.
pub fn register(pid: u32) -> bool {
    wanted() && call("RegisterGame", pid).status().is_ok_and(|s| s.success())
}

/// The game ended. GameMode also forgets games whose process is gone.
pub fn unregister(pid: u32) {
    let _ = call("UnregisterGame", pid).status();
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_call_names_gamemode_and_the_pid() {
        let cmd = super::call("RegisterGame", 4242);
        let argv: Vec<_> = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(cmd.get_program(), "busctl");
        assert_eq!(argv[..2], ["--user", "call"]);
        assert_eq!(argv[5..], ["RegisterGame", "i", "4242"]);
    }
}
