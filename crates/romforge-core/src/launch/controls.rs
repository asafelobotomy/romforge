//! Stage 2, step 3: how romforge's hotkeys ([`crate::hotkeys`]) reach the
//! emulator running a game. Read in each emulator's source first:
//!
//! - RetroArch 1.22.2: plain-text UDP commands (`command.c`), on when
//!   `network_cmd_enable` is set. It listens on every interface and asks
//!   for no password, so while a game runs any machine on the network can
//!   send it commands; romforge picks a free port for each game and sets
//!   `network_cmd_bind_address` to `127.0.0.1`, which only RetroArch's
//!   master reads (1.22.2 ignores it) and which then keeps it to this
//!   machine. Fast forward and rewind held last one frame per
//!   command, so romforge sends them again and again while held. `QUIT`
//!   asks to confirm (`confirm_quit`), so it is sent twice. RetroArch's
//!   own pad hotkeys are unbound (`"nul"`) so a chord never does two
//!   things.
//! - DuckStation and PCSX2 have no command channel for these (PCSX2's PINE
//!   saves and loads states only), so romforge writes their own
//!   `[Hotkeys]` bindings for exactly romforge's chords and they do the
//!   action themselves. Their default hotkeys are keyboard only, so there
//!   are no pad hotkeys to take out. A chord is `&`-joined parts; a
//!   trigger is the axis half `+LeftTrigger` (`SDLInputSource.cpp`).
//!   PCSX2 has no rewind; DuckStation's needs Rewind on in its settings.
//! - Quit, for every other emulator: romforge asks it to quit (SIGTERM, as
//!   the bar's Stop does).
//! - Where romforge can make a virtual keyboard ([`uinput`]), it presses
//!   the emulator's own keyboard hotkeys instead ([`keys`]): the chords and
//!   the radial menu then reach DuckStation and PCSX2 (whose `[Hotkeys]`
//!   get keys instead of chords) and most other emulators too.
//!
//! With the hotkeys off, every key here is taken out of romforge's copy of
//! the config, so the emulator's own defaults apply (the keyboard keys
//! [`keys`] gives actions that had none stay: only a keyboard presses them).
//!
//! The first pad's own bindings, for emulators whose default is the
//! keyboard, are in [`pads`].

use std::net::UdpSocket;
use std::time::Duration;

use super::owned::ConfigWrite;
use crate::hotkeys::{Action, HOTKEYS, PadButton};

/// How romforge reaches a running emulator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Channel {
    /// RetroArch's UDP command port, on this machine.
    RetroArch { port: u16 },
    /// romforge's virtual keyboard, pressing the emulator's own hotkeys.
    Keys {
        /// The pad's Back button opens the emulator's own menu (Flycast's
        /// default pad map), so a chord with Back closes that first.
        back_menu: bool,
    },
}

/// How an action reaches the emulator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// romforge sends it over the emulator's [`Channel`].
    Command,
    /// romforge presses the emulator's own key for it ([`keys`]).
    Key,
    /// The emulator's own binding for romforge's chord does it.
    Bound,
    /// romforge asks the emulator to quit (SIGTERM).
    Stop,
    /// Not for this emulator.
    None,
}

/// How `a` reaches `emulator` (its settings name, or `retroarch:<core>`),
/// with romforge's virtual keyboard pressing its keys (`keys`) or not.
pub fn route(emulator: &str, keys: bool, a: Action) -> Route {
    let f = family(emulator);
    match (f, a) {
        ("retroarch", _) => Route::Command,
        (_, Action::Quit) => Route::Stop,
        _ if keys && keys::press(f, a).is_some() => Route::Key,
        _ if keys => Route::None,
        ("duckstation", _) => Route::Bound,
        ("pcsx2", Action::Rewind) => Route::None,
        ("pcsx2", _) => Route::Bound,
        _ => Route::None,
    }
}

/// Whether a game of `emulator` started now would have its keys pressed
/// by romforge's virtual keyboard.
pub fn keys_here(emulator: &str) -> bool {
    keys::has_keys(family(emulator)) && uinput::ready()
}

/// What the Hotkeys tab says of `emulator`'s hotkeys, beyond the list.
pub fn note(emulator: &str) -> Option<&'static str> {
    let keys = keys_here(emulator);
    Some(match family(emulator) {
        "retroarch" => {
            "Rewind works once Rewind is on in Emulator Settings. The game also sees the chord's buttons."
        }
        "duckstation" => "Rewind works once Rewind is on in DuckStation's settings.",
        "pcsx2" => "PCSX2 has no rewind.",
        "rpcs3" if keys => "RPCS3's save state ends the game, so romforge leaves it out.",
        "mgba" if keys => "Rewind works once Rewind is on in mGBA's settings.",
        "xemu" if keys => "States are xemu snapshots named romforge, on its hard disk image.",
        "ppsspp" if keys => {
            "Rewind goes back one step a press, once Rewind Snapshot Interval is set in PPSSPP's settings."
        }
        "mednafen" if keys => "Rewind works once Mednafen's state rewinding is on (Alt+S while playing).",
        "scummvm" if keys => "ScummVM saves and loads from its own menu, which the ring opens.",
        "mame" if keys => "States use MAME's slot 1.",
        f if !keys && keys::has_keys(f) => {
            "romforge can do more here with its virtual keyboard, which needs access to /dev/uinput: romforge's own package or Steam gives it; with the AppImage or Flatpak, see GUIDE.md's Hotkeys."
        }
        _ => return None,
    })
}

/// How long a quit sent over the command channel gets before romforge
/// asks the usual way (SIGTERM) too.
const QUIT_HEARD: Duration = Duration::from_secs(3);

/// Do a hotkey's action (a [`crate::hotkeys::HotkeyEvent::Start`]) in the
/// game `s` runs, by its [`route`]: a command over `remote` (its channel,
/// if it has one), a key pressed, a quit, or nothing (the emulator's own
/// binding does it). A quit the emulator didn't hear (or is still asking
/// about) is then asked the usual way, and stopped hard after `grace`:
/// this blocks for a quit, so call it on a thread of its own. `chord`: the
/// pad's chord asked, not the ring.
pub fn act(s: &super::Session, remote: Option<&Remote>, action: Action, chord: bool, grace: Duration) {
    let keys = matches!(s.control, Some(Channel::Keys { .. }));
    match route(&s.playing.emulator, keys, action) {
        Route::Command | Route::Key => match remote {
            Some(r) => {
                if chord && !r.back_pressed(action) {
                    return;
                }
                let sent = r.start(action).is_ok();
                if action == Action::Quit {
                    if sent {
                        std::thread::sleep(QUIT_HEARD);
                    }
                    let _ = s.stop(grace);
                }
            }
            // No channel (no RomForge folder): quit still works.
            None if action == Action::Quit => {
                let _ = s.stop(grace);
            }
            None => {}
        },
        Route::Stop => {
            let _ = s.stop(grace);
        }
        Route::Bound | Route::None => {}
    }
}

fn family(emulator: &str) -> &str {
    emulator.split(':').next().unwrap_or(emulator)
}

/// RetroArch's own pad hotkeys, unbound while romforge's are on.
const RETROARCH_UNBIND: &[&str] = &[
    "input_enable_hotkey_btn",
    "input_exit_emulator_btn",
    "input_menu_toggle_btn",
    "input_save_state_btn",
    "input_load_state_btn",
    "input_toggle_fast_forward_btn",
    "input_hold_fast_forward_btn",
    "input_rewind_btn",
];
const RETROARCH_COMBOS: &[&str] = &["input_menu_toggle_gamepad_combo", "input_quit_gamepad_combo"];

/// RetroArch's keys for the hotkeys, the ones to take out, and the port
/// (none when the hotkeys are off, or no port was free).
pub(super) fn retroarch(on: bool) -> (Vec<(String, String)>, Vec<String>, Option<Channel>) {
    let port = on.then(free_port).flatten();
    let all = || {
        RETROARCH_UNBIND
            .iter()
            .chain(RETROARCH_COMBOS)
            .chain(&[
                "network_cmd_enable",
                "network_cmd_port",
                "network_cmd_bind_address",
            ])
            .map(|k| (*k).to_owned())
    };
    let Some(port) = port else {
        return (Vec::new(), all().collect(), None);
    };
    let mut keys: Vec<(String, String)> = RETROARCH_UNBIND
        .iter()
        .map(|k| ((*k).to_owned(), "nul".to_owned()))
        .collect();
    keys.extend(RETROARCH_COMBOS.iter().map(|k| ((*k).to_owned(), "0".to_owned())));
    keys.push(("network_cmd_enable".into(), "true".into()));
    keys.push(("network_cmd_port".into(), port.to_string()));
    keys.push(("network_cmd_bind_address".into(), "127.0.0.1".into()));
    (keys, Vec::new(), Some(Channel::RetroArch { port }))
}

/// A UDP port free on this machine right now.
fn free_port() -> Option<u16> {
    UdpSocket::bind(("127.0.0.1", 0))
        .and_then(|s| s.local_addr())
        .ok()
        .map(|a| a.port())
}

/// The emulator's own hotkey names for romforge's actions.
fn bound_names(emulator: &str) -> &'static [(Action, &'static str)] {
    match emulator {
        "duckstation" => &[
            (Action::Menu, "OpenPauseMenu"),
            (Action::SaveState, "SaveSelectedSaveState"),
            (Action::LoadState, "LoadSelectedSaveState"),
            (Action::FastForward, "FastForward"),
            (Action::Rewind, "Rewind"),
        ],
        "pcsx2" => &[
            (Action::Menu, "OpenPauseMenu"),
            (Action::SaveState, "SaveStateToSlot"),
            (Action::LoadState, "LoadStateFromSlot"),
            (Action::FastForward, "HoldTurbo"),
        ],
        _ => &[],
    }
}

/// romforge's chord for `a`, as DuckStation and PCSX2 bind it.
fn sdl_chord(a: Action) -> Option<String> {
    let h = HOTKEYS.iter().find(|h| h.action == a)?;
    let part = |b: &PadButton| match b {
        PadButton::LeftTrigger => "SDL-0/+LeftTrigger".to_owned(),
        PadButton::RightTrigger => "SDL-0/+RightTrigger".to_owned(),
        b => format!("SDL-0/{}", sdl_name(*b)),
    };
    Some(h.chord.iter().map(part).collect::<Vec<_>>().join(" & "))
}

fn sdl_name(b: PadButton) -> &'static str {
    use PadButton::*;
    match b {
        South => "A",
        East => "B",
        North => "Y",
        West => "X",
        Back => "Back",
        Start => "Start",
        LeftShoulder => "LeftShoulder",
        RightShoulder => "RightShoulder",
        LeftTrigger => "LeftTrigger",
        RightTrigger => "RightTrigger",
        LeftStick => "LeftStick",
        RightStick => "RightStick",
        DPadUp => "DPadUp",
        DPadDown => "DPadDown",
        DPadLeft => "DPadLeft",
        DPadRight => "DPadRight",
    }
}

/// Write `emulator`'s own `[Hotkeys]` bindings for romforge's chords into
/// its settings file in `writes`, or, with romforge's virtual keyboard
/// (`keys`), the keys it presses ([`keys::bindings`]); all taken out when
/// the hotkeys are off.
pub(super) fn bind(emulator: &str, on: bool, keys: bool, writes: &mut [ConfigWrite]) {
    let names = bound_names(emulator);
    let Some(w) = writes.first_mut().filter(|_| !names.is_empty()) else {
        return;
    };
    if on && keys {
        for (name, binding) in keys::bindings(emulator) {
            w.keys.push((format!("[Hotkeys]{name}"), binding.to_owned()));
        }
        return;
    }
    for (a, name) in names {
        let key = format!("[Hotkeys]{name}");
        match sdl_chord(*a).filter(|_| on) {
            Some(chord) => w.keys.push((key, chord)),
            None => w.remove.push(key),
        }
    }
    if !on {
        for (name, _) in keys::bindings(emulator) {
            let key = format!("[Hotkeys]{name}");
            if !w.remove.contains(&key) {
                w.remove.push(key);
            }
        }
    }
}

pub mod keys;
pub(super) mod pads;
mod remote;
pub mod uinput;
pub use remote::Remote;

#[cfg(test)]
mod tests;
