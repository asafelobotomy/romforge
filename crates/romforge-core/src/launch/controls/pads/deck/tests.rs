use super::*;
use crate::launch::owned::prepare;

fn filled(emulator: &str, dir: &Path) {
    let mut p = Prepare::default();
    deck(emulator, dir, &mut p);
    assert!(!p.fill.is_empty(), "{emulator}");
    prepare(&p).unwrap();
}

#[test]
fn a_deck_is_known_by_its_dmi() {
    assert!(is_deck("Valve\n", "Jupiter\n"));
    assert!(is_deck("Valve", "Galileo"));
    assert!(!is_deck("Valve", "Other"));
    assert!(!is_deck("LENOVO", "Jupiter"));
}

#[test]
fn dolphin_gets_the_deck_where_its_pad_is_the_keyboard() {
    let t = tempfile::tempdir().unwrap();
    let config = t.path().join("Config");
    std::fs::create_dir_all(&config).unwrap();
    // As Dolphin writes its keyboard default.
    std::fs::write(
        config.join("GCPadNew.ini"),
        "[GCPad1]\nDevice = XInput2/0/Virtual core pointer\nButtons/A = X\n",
    )
    .unwrap();
    filled("dolphin", t.path());
    let gc = std::fs::read_to_string(config.join("GCPadNew.ini")).unwrap();
    assert!(gc.contains("Device = SDL/0/Steam Deck Controller"), "{gc}");
    assert!(gc.contains("Buttons/A = `Button E`"), "{gc}");
    let wii = std::fs::read_to_string(config.join("WiimoteNew.ini")).unwrap();
    assert!(wii.contains("Extension = Nunchuk"), "{wii}");

    // A pad of the user's stays, bindings and all.
    let mine = "[GCPad1]\nDevice = SDL/0/My Pad\nButtons/A = `Button S`\n";
    std::fs::write(config.join("GCPadNew.ini"), mine).unwrap();
    filled("dolphin", t.path());
    assert_eq!(
        std::fs::read_to_string(config.join("GCPadNew.ini")).unwrap(),
        mine
    );
}

#[test]
fn rpcs3_cemu_and_eden_get_the_deck() {
    let t = tempfile::tempdir().unwrap();
    let yml = t.path().join("rpcs3/input_configs/global/Default.yml");
    std::fs::create_dir_all(yml.parent().unwrap()).unwrap();
    std::fs::write(&yml, "Player 1 Input:\n  Handler: Keyboard\n  Device: Keyboard\n").unwrap();
    filled("rpcs3", t.path());
    let text = std::fs::read_to_string(&yml).unwrap();
    assert!(
        text.contains("Handler: Evdev") && text.contains("Device: Microsoft X-Box 360 pad 0"),
        "{text}"
    );
    assert!(text.contains("Cross: A"), "{text}");
    // No file yet: written whole.
    std::fs::remove_file(&yml).unwrap();
    filled("rpcs3", t.path());
    let fresh = std::fs::read_to_string(&yml).unwrap();
    assert!(fresh.starts_with("Player 1 Input:\n  Handler: Evdev"), "{fresh}");
    assert!(
        fresh.contains("\n  Config:\n    ") && fresh.contains("Cross: A"),
        "{fresh}"
    );

    std::fs::create_dir_all(t.path().join("Cemu/controllerProfiles")).unwrap();
    filled("cemu", t.path());
    let xml = std::fs::read_to_string(t.path().join("Cemu/controllerProfiles/controller0.xml")).unwrap();
    assert!(
        xml.contains("<uuid>0_030079f6de280000ff11000001000000</uuid>"),
        "{xml}"
    );
    assert_eq!(xml.matches("<entry>").count(), 25);
    // Cemu's own file, once there, is left alone.
    std::fs::write(t.path().join("Cemu/controllerProfiles/controller0.xml"), "mine").unwrap();
    filled("cemu", t.path());
    assert_eq!(
        std::fs::read_to_string(t.path().join("Cemu/controllerProfiles/controller0.xml")).unwrap(),
        "mine"
    );

    std::fs::create_dir_all(t.path().join("eden")).unwrap();
    filled("eden", t.path());
    let ini = std::fs::read_to_string(t.path().join("eden/qt-config.ini")).unwrap();
    assert!(
        ini.contains(
            "player_0_button_a = \"engine:sdl,port:0,guid:03000000de280000ff11000001000000,button:1\""
        ),
        "{ini}"
    );
    assert!(ini.contains("player_0_connected = true"), "{ini}");
}

#[test]
fn ryujinx_s_player1_becomes_the_deck_once_ryujinx_wrote_its_config() {
    let t = tempfile::tempdir().unwrap();
    std::fs::write(
        t.path().join("Config.json"),
        r#"{"version":73,"input_config":[{"player_index":"Player1","backend":"WindowKeyboard"}]}"#,
    )
    .unwrap();
    filled("ryujinx", t.path());
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(t.path().join("Config.json")).unwrap()).unwrap();
    assert_eq!(
        v["input_config"][0]["id"],
        "0-00000003-28de-0000-ff11-000001000000"
    );
}
