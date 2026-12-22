//! A game started by the launcher provider gets a scope of its own in the
//! user's `app.slice`, as uQ's launcher gives its apps (`app-uq-<id>-<n>`):
//! without one it stays in the session bus's cgroup, the bus having started
//! the provider, so uQ's scheduler (scdr) and `systemd-cgls` see it as part
//! of `dbus.service`, and stopping the bus would take the game with it.
//! The scope is asked of systemd on the bus the provider already has
//! (`StartTransientUnit` with the game's pid), never with `systemd-run`.
//!
//! Its name follows the XDG convention uQ reads (`uqd`'s `cgroup_app_id`):
//! `app-romforge-<app id>-<pid>.scope`, the app id the emulator's Flatpak
//! id (reverse DNS, as its windows' are), else its name.

use crate::launch::{Playing, known};

/// The slice the scope goes in, as uQ's launcher's apps.
pub const SLICE: &str = "app.slice";

/// `app-romforge-<app id>-<pid>.scope` for the game `p`.
pub fn unit_name(p: &Playing) -> String {
    let id = known(&p.emulator).and_then(|e| e.flatpak).unwrap_or(&p.emulator);
    format!("app-romforge-{}-{}.scope", unit_part(id), p.pid)
}

/// What `systemctl --user status` says it is.
pub fn description(p: &Playing) -> String {
    format!("{} ({}), started by romforge", p.game, p.emulator)
}

/// Only what a unit name holds, and no `-`, which parts the name; at
/// most 64 characters (as uQ's own).
fn unit_part(s: &str) -> String {
    let out: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .take(64)
        .collect();
    if out.is_empty() { "game".into() } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(emulator: &str) -> Playing {
        Playing {
            pid: 4242,
            game: "Super Mario World".into(),
            system: "snes".into(),
            emulator: emulator.into(),
            started: 0,
            skipped: vec![],
            framegen: Default::default(),
            filter: Default::default(),
        }
    }

    #[test]
    fn named_by_the_emulators_app_id_and_the_pid() {
        assert_eq!(
            unit_name(&playing("retroarch")),
            "app-romforge-org.libretro.RetroArch-4242.scope"
        );
        assert_eq!(
            unit_name(&playing("RetroArch")),
            "app-romforge-org.libretro.RetroArch-4242.scope"
        );
        // Not in the table: its name, made safe for a unit.
        assert_eq!(
            unit_name(&playing("my-emu 2/x")),
            "app-romforge-my_emu_2_x-4242.scope"
        );
        assert_eq!(unit_name(&playing("")), "app-romforge-game-4242.scope");
        assert!(unit_name(&playing(&"x".repeat(500))).len() < 100);
    }

    #[test]
    fn says_the_game() {
        assert_eq!(
            description(&playing("retroarch")),
            "Super Mario World (retroarch), started by romforge"
        );
    }
}
