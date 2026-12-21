use std::time::Instant;

use super::super::owned::Format;
use super::*;

#[test]
fn each_emulator_gets_its_routes() {
    assert_eq!(route("retroarch:snes9x", false, Action::Rewind), Route::Command);
    assert_eq!(route("retroarch:snes9x", true, Action::Quit), Route::Command);
    assert_eq!(route("duckstation", false, Action::Quit), Route::Stop);
    assert_eq!(route("duckstation", false, Action::Rewind), Route::Bound);
    assert_eq!(route("pcsx2", false, Action::FastForward), Route::Bound);
    assert_eq!(route("pcsx2", false, Action::Rewind), Route::None);
    assert_eq!(route("scummvm", false, Action::Quit), Route::Stop);
    assert_eq!(route("scummvm", false, Action::SaveState), Route::None);
    assert_eq!(route("dolphin", false, Action::SaveState), Route::None);
    // With the virtual keyboard: the emulator's own keys, quit still asked.
    assert_eq!(route("duckstation", true, Action::Reset), Route::Key);
    assert_eq!(route("duckstation", true, Action::Quit), Route::Stop);
    assert_eq!(route("pcsx2", true, Action::Rewind), Route::None);
    assert_eq!(route("dolphin", true, Action::SaveState), Route::Key);
    assert_eq!(route("dolphin", true, Action::Reset), Route::None);
    assert_eq!(route("rpcs3", true, Action::SaveState), Route::None);
    assert_eq!(route("lime3ds", true, Action::Pause), Route::Key);
    assert_eq!(crate::hotkeys::support("scummvm"), [Action::Quit]);
    assert_eq!(crate::hotkeys::support("retroarch:mgba").len(), HOTKEYS.len());
    assert!(!crate::hotkeys::support("pcsx2").contains(&Action::Rewind));
}

#[test]
fn retroarch_gets_a_port_and_its_own_pad_hotkeys_unbound() {
    let (keys, remove, channel) = retroarch(true);
    assert!(remove.is_empty());
    let get = |k: &str| keys.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    let Some(Channel::RetroArch { port }) = channel else {
        panic!("no port")
    };
    assert_ne!(port, 0);
    assert_eq!(get("network_cmd_port"), Some(port.to_string().as_str()));
    assert_eq!(get("network_cmd_enable"), Some("true"));
    assert_eq!(get("network_cmd_bind_address"), Some("127.0.0.1"));
    assert_eq!(get("input_enable_hotkey_btn"), Some("nul"));
    assert_eq!(get("input_quit_gamepad_combo"), Some("0"));

    // Off: all of it taken out, nothing set.
    let (keys, remove, channel) = retroarch(false);
    assert!(keys.is_empty() && channel.is_none());
    assert!(remove.iter().any(|k| k == "network_cmd_enable"));
    assert!(remove.iter().any(|k| k == "input_rewind_btn"));
}

#[test]
fn duckstation_and_pcsx2_bind_romforges_chords() {
    let write = || ConfigWrite {
        path: "settings.ini".into(),
        format: Format::Ini,
        keys: Vec::new(),
        remove: Vec::new(),
    };
    let mut w = [write()];
    bind("duckstation", true, false, &mut w);
    let get = |w: &ConfigWrite, k: &str| w.keys.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    assert_eq!(
        get(&w[0], "[Hotkeys]SaveSelectedSaveState").as_deref(),
        Some("SDL-0/Back & SDL-0/RightShoulder")
    );
    assert_eq!(
        get(&w[0], "[Hotkeys]Rewind").as_deref(),
        Some("SDL-0/Back & SDL-0/+LeftTrigger")
    );
    assert_eq!(
        get(&w[0], "[Hotkeys]OpenPauseMenu").as_deref(),
        Some("SDL-0/LeftStick & SDL-0/RightStick")
    );

    let mut w = [write()];
    bind("pcsx2", true, false, &mut w);
    assert_eq!(
        get(&w[0], "[Hotkeys]HoldTurbo").as_deref(),
        Some("SDL-0/Back & SDL-0/+RightTrigger")
    );
    assert!(get(&w[0], "[Hotkeys]Rewind").is_none());

    // Off: taken out again.
    let mut w = [write()];
    bind("pcsx2", false, false, &mut w);
    assert!(w[0].keys.is_empty());
    assert!(w[0].remove.contains(&"[Hotkeys]OpenPauseMenu".to_owned()));
    assert!(w[0].remove.contains(&"[Hotkeys]ResetVM".to_owned()));

    // With the virtual keyboard: keys, not chords.
    let mut w = [write()];
    bind("duckstation", true, true, &mut w);
    assert_eq!(get(&w[0], "[Hotkeys]Reset").as_deref(), Some("Keyboard/F6"));
    assert_eq!(
        get(&w[0], "[Hotkeys]FastForward").as_deref(),
        Some("Keyboard/Tab")
    );
    assert!(w[0].remove.is_empty());
    let mut w = [write()];
    bind("pcsx2", true, true, &mut w);
    assert_eq!(
        get(&w[0], "[Hotkeys]Mute").as_deref(),
        Some("Keyboard/Control & Keyboard/M")
    );

    let mut w = [write()];
    bind("mgba", true, true, &mut w);
    assert!(w[0].keys.is_empty() && w[0].remove.is_empty());
}

/// A socket standing in for RetroArch, and what it heard within `wait`.
fn heard(sock: &UdpSocket, wait: Duration) -> Vec<String> {
    sock.set_read_timeout(Some(Duration::from_millis(20))).unwrap();
    let until = Instant::now() + wait;
    let mut out = Vec::new();
    let mut buf = [0u8; 64];
    while Instant::now() < until {
        if let Ok(n) = sock.recv(&mut buf) {
            out.push(String::from_utf8_lossy(&buf[..n]).into_owned());
        }
    }
    out
}

#[test]
fn retroarch_hears_commands_and_held_ones_until_let_go() {
    let sock = UdpSocket::bind(("127.0.0.1", 0)).unwrap();
    let port = sock.local_addr().unwrap().port();
    let r = Remote::new(Channel::RetroArch { port }, "retroarch:snes9x");

    r.start(Action::SaveState).unwrap();
    r.start(Action::Quit).unwrap();
    assert_eq!(
        heard(&sock, Duration::from_millis(100)),
        ["SAVE_STATE", "QUIT", "QUIT"]
    );

    for a in [Action::Pause, Action::Reset, Action::Screenshot, Action::Mute] {
        r.start(a).unwrap();
    }
    assert_eq!(
        heard(&sock, Duration::from_millis(100)),
        ["PAUSE_TOGGLE", "RESET", "SCREENSHOT", "MUTE"]
    );

    r.start(Action::FastForward).unwrap();
    r.start(Action::FastForward).unwrap();
    let held = heard(&sock, Duration::from_millis(200));
    assert!(held.len() >= 5, "{held:?}");
    assert!(held.iter().all(|c| c == "FAST_FORWARD_HOLD"));
    r.stop(Action::FastForward);
    std::thread::sleep(Duration::from_millis(50));
    heard(&sock, Duration::from_millis(30));
    assert!(heard(&sock, Duration::from_millis(100)).is_empty(), "stopped");

    // A game ending while rewind is held stops it too.
    r.start(Action::Rewind).unwrap();
    assert!(!heard(&sock, Duration::from_millis(60)).is_empty());
    drop(r);
    std::thread::sleep(Duration::from_millis(50));
    heard(&sock, Duration::from_millis(30));
    assert!(heard(&sock, Duration::from_millis(100)).is_empty(), "dropped");
}

#[test]
fn every_key_pressed_is_on_the_virtual_keyboard() {
    for p in keys::all_presses() {
        let (a, b): (&[u16], &[u16]) = match p {
            keys::Press::Tap(k) | keys::Press::Hold(k) | keys::Press::Toggle(k) => (k, &[]),
            keys::Press::Then(a, b) => (a, b),
        };
        for k in a.iter().chain(b) {
            assert!(uinput::key::ALL.contains(k), "{k} in {p:?}");
        }
    }
}

#[test]
fn the_virtual_keyboard_taps_holds_and_toggles() {
    use uinput::key::*;
    let take = || std::mem::take(&mut *uinput::PRESSED.lock().unwrap());
    let ofs = |codes: &[u16], all: &[(u16, i32)]| -> Vec<(u16, i32)> {
        all.iter().filter(|(c, _)| codes.contains(c)).copied().collect()
    };
    // Tests run at once and share the recorder: look only at these keys.
    take();
    let r = Remote::new(Channel::Keys, "azahar");
    r.start(Action::Mute).unwrap();
    let got = take();
    assert_eq!(
        ofs(&[LEFTCTRL, M], &got),
        [(LEFTCTRL, 1), (M, 1), (M, 0), (LEFTCTRL, 0)]
    );

    let r = Remote::new(Channel::Keys, "mgba");
    r.start(Action::Rewind).unwrap();
    r.start(Action::Rewind).unwrap();
    assert_eq!(ofs(&[GRAVE], &take()), [(GRAVE, 1)]);
    r.stop(Action::Rewind);
    assert_eq!(ofs(&[GRAVE], &take()), [(GRAVE, 0)]);

    let r = Remote::new(Channel::Keys, "flycast");
    r.start(Action::FastForward).unwrap();
    r.stop(Action::FastForward);
    assert_eq!(
        ofs(&[SPACE], &take()),
        [(SPACE, 1), (SPACE, 0), (SPACE, 1), (SPACE, 0)]
    );

    // A key still held when the game ends is let go.
    let r = Remote::new(Channel::Keys, "mame");
    r.start(Action::FastForward).unwrap();
    drop(r);
    assert_eq!(ofs(&[INSERT], &take()), [(INSERT, 1), (INSERT, 0)]);
}
