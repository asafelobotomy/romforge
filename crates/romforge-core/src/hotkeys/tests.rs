use super::*;

fn start(a: Action) -> HotkeyEvent {
    HotkeyEvent::Start { action: a }
}

#[test]
fn a_chord_fires_once_when_its_last_button_goes_down() {
    let t = Instant::now();
    let mut c = Chords::new();
    assert!(c.press(0, Back, t).is_empty(), "Select alone does nothing");
    assert_eq!(c.press(0, RightShoulder, t), [start(Action::SaveState)]);
    assert!(
        c.release(0, RightShoulder).is_empty(),
        "a one-shot has nothing to stop"
    );
    assert_eq!(
        c.press(0, RightShoulder, t),
        [start(Action::SaveState)],
        "again while Select is held"
    );
    c.release(0, RightShoulder);
    c.release(0, Back);
    assert!(c.press(0, RightShoulder, t).is_empty(), "R1 alone does nothing");
    // Select pressed second completes the chord too.
    assert_eq!(c.press(0, Back, t), [start(Action::SaveState)]);
}

#[test]
fn quit_needs_its_chord_held_a_moment() {
    let t = Instant::now();
    let long = t + QUIT_HOLD;
    let mut c = Chords::new();
    c.press(0, Back, t);
    assert!(c.press(0, Start, t).is_empty(), "not at once");
    assert!(c.tick(t + QUIT_HOLD / 2).is_empty(), "nor too soon");
    assert_eq!(c.tick(long), [start(Action::Quit)]);
    assert!(c.tick(long + QUIT_HOLD).is_empty(), "once");
    // Let go in time (a slip, or the game's own use of the two): nothing.
    c.release(0, Start);
    c.press(0, Start, t);
    c.release(0, Back);
    assert!(c.tick(long).is_empty());
    // A pad that goes away takes its hold with it.
    c.press(0, Back, t);
    c.disconnect(0);
    assert!(c.tick(long).is_empty());
}

#[test]
fn held_hotkeys_last_until_their_chord_is_let_go() {
    let t = Instant::now();
    let mut c = Chords::new();
    c.press(0, Back, t);
    assert_eq!(c.press(0, RightTrigger, t), [start(Action::FastForward)]);
    assert!(c.press(0, RightTrigger, t).is_empty(), "not twice while running");
    assert_eq!(
        c.release(0, Back),
        [HotkeyEvent::Stop {
            action: Action::FastForward
        }],
        "letting go of either button stops it"
    );
    assert!(c.release(0, RightTrigger).is_empty());
    c.press(0, Back, t);
    c.press(0, LeftTrigger, t);
    assert_eq!(
        c.release(0, LeftTrigger),
        [HotkeyEvent::Stop {
            action: Action::Rewind
        }]
    );
}

#[test]
fn both_sticks_open_the_emulator_menu_without_the_radial() {
    let t = Instant::now();
    let mut c = Chords::new();
    c.press(0, LeftStick, t);
    assert_eq!(c.press(0, RightStick, t), [start(Action::Menu)]);
    assert!(c.tick(t + RADIAL_HOLD * 2).is_empty(), "L3 isn't alone");
}

#[test]
fn holding_l3_opens_the_radial_and_the_right_stick_picks() {
    let t = Instant::now();
    let mut c = Chords::new();
    c.press(0, LeftStick, t);
    assert!(c.tick(t + Duration::from_millis(500)).is_empty());
    assert_eq!(c.tick(t + RADIAL_HOLD), [HotkeyEvent::RadialOpen]);
    assert!(c.radial_open());
    assert!(c.tick(t + RADIAL_HOLD * 2).is_empty(), "opens once");
    // Up is the first slot (Quit); right a quarter of the way round.
    let quarter = RADIAL.len() / 4;
    assert_eq!(RADIAL[0], Action::Quit);
    assert_eq!(c.stick(0, 0.0, 1.0), [HotkeyEvent::RadialSlot { slot: Some(0) }]);
    assert!(c.stick(0, 0.05, 0.95).is_empty(), "still the same slot");
    assert_eq!(
        c.stick(0, 1.0, 0.0),
        [HotkeyEvent::RadialSlot { slot: Some(quarter) }]
    );
    // Letting go of L3 does what it points at.
    assert_eq!(
        c.release(0, LeftStick),
        [HotkeyEvent::RadialClose, start(RADIAL[quarter])]
    );
    assert!(!c.radial_open());
}

#[test]
fn the_radial_cancels_in_the_middle_or_with_b() {
    let t = Instant::now();
    let mut c = Chords::new();
    c.press(0, LeftStick, t);
    c.tick(t + RADIAL_HOLD);
    c.stick(0, 0.0, 1.0);
    assert_eq!(c.stick(0, 0.1, 0.1), [HotkeyEvent::RadialSlot { slot: None }]);
    assert_eq!(
        c.release(0, LeftStick),
        [HotkeyEvent::RadialClose],
        "nothing chosen"
    );
    c.press(0, LeftStick, t);
    c.tick(t + RADIAL_HOLD);
    c.stick(0, 0.0, 1.0);
    assert_eq!(c.press(0, East, t), [HotkeyEvent::RadialClose], "B cancels");
    // A chooses as letting go of L3 does.
    c.release(0, East);
    c.release(0, LeftStick);
    c.press(0, LeftStick, t);
    c.tick(t + RADIAL_HOLD);
    c.stick(0, 0.0, -1.0);
    assert_eq!(
        c.press(0, South, t),
        [HotkeyEvent::RadialClose, start(RADIAL[RADIAL.len() / 2])]
    );
}

#[test]
fn every_hotkey_is_in_the_table_once_and_gilrs_names_map() {
    for (i, h) in HOTKEYS.iter().enumerate() {
        assert!(h.chord.len() >= 2, "{h:?}");
        assert!(!HOTKEYS[i + 1..].iter().any(|o| o.action == h.action), "{h:?}");
    }
    for a in RADIAL {
        // Named by the table, or the ring's own list; never held.
        assert!(!label(*a).is_empty(), "{a:?}");
        let h = HOTKEYS.iter().find(|h| h.action == *a);
        assert!(h.is_none_or(|h| !h.hold), "{a:?}: the ring can't stop a held one");
        assert!(RADIAL.iter().filter(|r| *r == a).count() == 1, "{a:?} once");
    }
    // What has no chord is in the ring's list, and what has one isn't.
    for (a, _) in RING_ONLY {
        assert!(
            RADIAL.contains(a) && !HOTKEYS.iter().any(|h| h.action == *a),
            "{a:?}"
        );
    }
    assert_eq!(PadButton::from_gilrs("Select"), Some(Back));
    assert_eq!(PadButton::from_gilrs("LeftTrigger2"), Some(LeftTrigger));
    assert_eq!(PadButton::from_gilrs("LeftThumb"), Some(LeftStick));
    assert_eq!(PadButton::from_gilrs("Mode"), None);
}

#[test]
fn a_chord_is_on_one_pad_and_a_pad_going_lets_go_of_its_buttons() {
    let t = Instant::now();
    let mut c = Chords::new();
    c.press(0, Back, t);
    assert!(
        c.press(1, Start, t).is_empty(),
        "Select on one pad, Start on another"
    );
    // Pad 0 goes while Select and R2 are held: fast forward stops, and
    // Start alone (pad 0 back again) doesn't quit.
    assert_eq!(c.press(0, RightTrigger, t), [start(Action::FastForward)]);
    assert_eq!(
        c.disconnect(0),
        [HotkeyEvent::Stop {
            action: Action::FastForward
        }]
    );
    assert!(c.press(0, Start, t).is_empty());
    // A radial menu its pad took away closes without choosing.
    let mut c = Chords::new();
    c.press(1, LeftStick, t);
    c.tick(t + RADIAL_HOLD);
    assert!(c.stick(0, 0.0, 1.0).is_empty(), "only its own pad points");
    c.stick(1, 0.0, 1.0);
    assert_eq!(c.disconnect(1), [HotkeyEvent::RadialClose]);
    assert!(!c.radial_open());
}

#[test]
fn the_ring_offers_only_what_romforge_does_itself() {
    assert_eq!(ring("retroarch:mgba"), RADIAL);
    // Whatever this computer has: without the virtual keyboard.
    assert_eq!(
        ring_with("duckstation", false),
        [Action::Quit],
        "its own bindings react to chords only"
    );
    assert_eq!(ring_with("scummvm", false), [Action::Quit]);
    assert_eq!(ring_with("pcsx2", false), [Action::Quit]);
    let v = view(["pcsx2"]);
    assert_eq!(v.support[0].ring, ring("pcsx2"));
    assert_eq!(v.quit_chord, "Select+Start");
    // The ring's extras have no chord, so they aren't among the chords.
    assert!(
        !v.hotkeys
            .iter()
            .any(|h| RING_ONLY.iter().any(|(a, _)| *a == h.action))
    );
    let ra = view(["retroarch:mgba"]);
    assert_eq!(ra.radial.len(), RADIAL.len());
    // What each gets, in words: chords and ring together.
    assert_eq!(ra.support[0].gets, "everything");
    assert_eq!(
        v.support[0].gets,
        "Quit, Save state, Load state, Emulator menu and Fast forward; on the ring, only Quit"
    );
    assert_eq!(view(["ryujinx"]).support[0].gets, "Quit");
    assert_eq!(v.hint, "hold Select+Start to quit · hold L3 for the menu");
    assert_eq!(v.radial_button, "L3");
}
