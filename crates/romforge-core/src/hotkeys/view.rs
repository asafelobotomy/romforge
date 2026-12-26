//! The hotkeys as the app shows them: the Hotkeys tab, the radial ring
//! and the short hints, all from the one table ([`HOTKEYS`]).

use super::{Action, HOTKEYS, RADIAL, RADIAL_BUTTON, RADIAL_HOLD, RING_ONLY, label};
use crate::launch::controls::{self, Route};

/// What an emulator does of the hotkeys: Quit for every emulator
/// (romforge asks it to quit), the rest where `launch::controls` can make
/// it do them.
pub fn support(emulator: &str) -> Vec<Action> {
    let keys = controls::keys_here(emulator);
    HOTKEYS
        .iter()
        .map(|h| h.action)
        .filter(|a| controls::route(emulator, keys, *a) != Route::None)
        .collect()
}

/// What the radial ring can do in `emulator`: the actions romforge does
/// itself (a command, a key pressed, or a quit). One the emulator's own
/// binding does reacts to the chord on the pad, not to the ring, so it is
/// left out.
pub fn ring(emulator: &str) -> Vec<Action> {
    ring_with(emulator, controls::keys_here(emulator))
}

/// [`ring`], with romforge's virtual keyboard there (`keys`) or not.
pub(super) fn ring_with(emulator: &str, keys: bool) -> Vec<Action> {
    RADIAL
        .iter()
        .copied()
        .filter(|a| {
            matches!(
                controls::route(emulator, keys, *a),
                Route::Command | Route::Key | Route::Stop
            )
        })
        .collect()
}

/// What `emulator` gets in all, in words, from its chords (`actions`) and
/// its ring: "everything", "everything but Rewind and Mute", or the few
/// there are; and what the ring can't reach that a chord does.
fn gets(actions: &[Action], ring: &[Action]) -> String {
    let every = HOTKEYS
        .iter()
        .map(|h| h.action)
        .chain(RING_ONLY.iter().map(|(a, _)| *a));
    let (has, lacks): (Vec<Action>, Vec<Action>) =
        every.partition(|a| actions.contains(a) || ring.contains(a));
    let mut out = if lacks.is_empty() {
        "everything".to_owned()
    } else if lacks.len() < has.len() {
        format!("everything but {}", list(&lacks))
    } else {
        list(&has)
    };
    let unreached = has.iter().any(|a| RADIAL.contains(a) && !ring.contains(a));
    if unreached {
        out.push_str(&format!("; on the ring, only {}", list(ring)));
    }
    out
}

/// "Save state, Load state and Mute".
fn list(actions: &[Action]) -> String {
    let names: Vec<&str> = actions
        .iter()
        // "Fast forward (held)": how it is pressed isn't the point here.
        .map(|a| label(*a).split(" (").next().unwrap_or_default())
        .collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

/// The hotkeys for the Hotkeys tab: each chord as button labels, the
/// radial menu's ring, and what each of `emulators` gets.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct HotkeysView {
    pub hotkeys: Vec<HotkeyRow>,
    pub radial: Vec<RadialSlot>,
    pub radial_hold_secs: u64,
    /// The button held for the radial menu ("L3").
    pub radial_button: &'static str,
    /// Quit's chord, as one label ("Select+Start").
    pub quit_chord: String,
    /// A one-line reminder for while a game runs.
    pub hint: String,
    pub support: Vec<SupportRow>,
    /// RetroAchievements' hardcore mode is on: what that takes away
    /// ([`HotkeysView::hardcore`]).
    pub hardcore: Option<&'static str>,
}

/// What hardcore mode does to the hotkeys (its emulators refuse these
/// themselves; fast forward stays).
pub const HARDCORE_NOTE: &str = "RetroAchievements' hardcore mode is on (Achievements, Options): in emulators signed in to it, Save state, Load state and Rewind do nothing, nor does Resume where you left off.";

impl HotkeysView {
    /// With the note for hardcore mode when it is `on`.
    pub fn hardcore(mut self, on: bool) -> Self {
        self.hardcore = on.then_some(HARDCORE_NOTE);
        self
    }
}

/// A slot of the radial menu's ring.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RadialSlot {
    pub action: Action,
    pub label: &'static str,
}

/// What one emulator gets.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SupportRow {
    pub emulator: String,
    pub actions: Vec<Action>,
    /// What the radial ring can do in it ([`ring`]).
    pub ring: Vec<Action>,
    /// Both in words ([`gets`]).
    pub gets: String,
    pub note: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct HotkeyRow {
    pub action: Action,
    pub label: &'static str,
    pub chord: Vec<&'static str>,
    pub hold: bool,
}

/// `a`'s chord as one label ("Select+Start").
pub fn chord_label(a: Action) -> String {
    HOTKEYS
        .iter()
        .find(|h| h.action == a)
        .map(|h| h.chord.iter().map(|b| b.label()).collect::<Vec<_>>().join("+"))
        .unwrap_or_default()
}

pub fn view<'a>(emulators: impl IntoIterator<Item = &'a str>) -> HotkeysView {
    let quit_chord = chord_label(Action::Quit);
    HotkeysView {
        hotkeys: HOTKEYS
            .iter()
            .map(|h| HotkeyRow {
                action: h.action,
                // The ring's Quit is a pick; the chord's is held ([`QUIT_HOLD`]).
                label: if h.action == Action::Quit {
                    "Quit (held a moment)"
                } else {
                    h.label
                },
                chord: h.chord.iter().map(|b| b.label()).collect(),
                hold: h.hold,
            })
            .collect(),
        radial: RADIAL
            .iter()
            .map(|a| RadialSlot {
                action: *a,
                label: label(*a),
            })
            .collect(),
        radial_hold_secs: RADIAL_HOLD.as_secs(),
        radial_button: RADIAL_BUTTON.label(),
        hint: format!(
            "hold {quit_chord} to quit · hold {} for the menu",
            RADIAL_BUTTON.label()
        ),
        quit_chord,
        hardcore: None,
        support: emulators
            .into_iter()
            .map(|e| {
                let (actions, ring) = (support(e), ring(e));
                SupportRow {
                    emulator: e.to_owned(),
                    gets: gets(&actions, &ring),
                    actions,
                    ring,
                    note: controls::note(e),
                }
            })
            .collect(),
    }
}
