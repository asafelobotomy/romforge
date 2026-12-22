//! The pad while a game runs (stage 2, step 3): romforge reads the hotkey
//! chords itself ([`romforge_core::hotkeys`]) and makes the game do them
//! ([`romforge_core::hotkeys::Watcher`]: a command to RetroArch, the
//! emulator's own binding, or a quit). The radial menu shows in the
//! overlay (`overlay.rs`). For a game uQ's launcher provider started, the
//! provider does the same and this app runs as its overlay (`companion.rs`).

use std::sync::atomic::{AtomicBool, Ordering};

use romforge_core::controller::PadEvent;
use romforge_core::hotkeys::HotkeyEvent;
use tauri::{AppHandle, Emitter, Manager};

use crate::play::{GRACE, Now};

/// The chords' state, and whether the hotkeys are on for the game running
/// (read when it started).
#[derive(Default)]
pub struct Watcher(romforge_core::hotkeys::Watcher, AtomicBool);

/// The hotkeys on or off for the game starting now (Emulator Settings).
pub fn set_on(app: &AppHandle, on: bool) {
    app.state::<Watcher>().1.store(on, Ordering::Relaxed);
}

/// Listens to the game pads for as long as romforge runs: raw buttons, the
/// stick and time are for the hotkeys, the page gets the actions and pads
/// coming and going.
pub fn listen_to_pads(app: AppHandle) {
    let listening = romforge_core::controller::listen(move |e| match e {
        PadEvent::Button { .. } | PadEvent::Stick { .. } | PadEvent::Tick => pad(&app, &e),
        // A pad going lets go of what it held, then the page hears.
        PadEvent::Disconnected { .. } => {
            pad(&app, &e);
            let _ = app.emit("pad", &e);
        }
        _ => {
            let _ = app.emit("pad", &e);
        }
    });
    if let Err(e) = listening {
        eprintln!("romforge: [ROMFORGE-003] {e}");
    }
}

/// What the pad did, for the hotkeys. Only while a game runs; otherwise
/// the chords start again from nothing.
pub fn pad(app: &AppHandle, e: &PadEvent) {
    let watcher = app.state::<Watcher>();
    let game = now(app)
        .filter(|s| s.is_running())
        .filter(|_| watcher.1.load(Ordering::Relaxed));
    for ev in watcher.0.pad(game.as_ref(), e, GRACE) {
        radial(app, &ev);
    }
}

/// The ring's window shown or hidden, and the ring told.
pub fn radial(app: &AppHandle, ev: &HotkeyEvent) {
    match ev {
        HotkeyEvent::RadialOpen => crate::overlay::show(app, true),
        HotkeyEvent::RadialClose => crate::overlay::show(app, false),
        _ => {}
    }
    let _ = app.emit("radial", ev);
}

fn now(app: &AppHandle) -> Option<std::sync::Arc<romforge_core::launch::Session>> {
    let now = app.state::<Now>();
    let guard = now.0.lock().unwrap_or_else(|e| e.into_inner());
    guard.clone()
}

/// The Hotkeys tab: the table, the radial ring, and what each of these
/// emulators gets.
#[tauri::command]
pub async fn hotkeys_view(
    db: tauri::State<'_, crate::db::Db>,
    emulators: Vec<String>,
) -> Result<romforge_core::hotkeys::HotkeysView, String> {
    crate::db::read(&db, move |lib| {
        let view = romforge_core::hotkeys::view(emulators.iter().map(String::as_str));
        Ok(view.hardcore(lib.cheevos_options()?.hardcore))
    })
    .await
}
