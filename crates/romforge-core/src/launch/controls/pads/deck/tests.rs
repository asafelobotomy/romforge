use super::*;
use crate::launch::owned::prepare;

const DECK: Seen = Seen {
    deck: true,
    steam_pad: true,
    steam_pad_0: true,
    sdl_name: None,
};

fn filled(emulator: &str, dir: &Path) {
    filled_as(emulator, dir, &DECK);
}

fn filled_as(emulator: &str, dir: &Path, seen: &Seen) {
    let mut p = Prepare::default();
    deck(emulator, dir, seen, &mut p);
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

#[test]
fn steam_inputs_pad_is_found_in_proc() {
    let devices = "I: Bus=0003 Vendor=045e Product=028e Version=0110\nN: Name=\"Xbox pad\"\n\n\
                   I: Bus=0003 Vendor=28de Product=11ff Version=0001\nN: Name=\"Microsoft X-Box 360 pad 0\"\n";
    assert!(steam_pad(devices));
    assert!(!steam_pad("I: Bus=0003 Vendor=054c Product=0ce6 Version=8111\n"));
}

#[test]
fn sdl_name_is_slot_0_of_steams_file() {
    let info = "[slot 1]\nname=Other\n[slot 0]\nVID=0x054c\nPID=0x0ce6\nname=PS5 Controller\ntype=PS5\n";
    assert_eq!(slot0_name(info).as_deref(), Some("PS5 Controller"));
    assert_eq!(slot0_name("[slot 0]\nname=\n"), None);
    // As SDL reads it: "[Slot 0]" is no header, so its name stays slot 1's.
    assert_eq!(slot0_name("[slot 1]\n[Slot 0]\nname=X\n"), None);
    assert_eq!(
        slot0_name("[slot0]\r\nname=Steam Deck\r\n").as_deref(),
        Some("Steam Deck")
    );
    assert_eq!(
        slot0_name("[slot 0]\nname=A\nname=B\n[slot 1]\nname=C\n").as_deref(),
        Some("B")
    );
    assert_eq!(slot0_name(""), None);
}

#[test]
fn steams_first_pad_is_known_by_version_and_name() {
    let pad = |version: &str, name: &str| {
        format!(
            "I: Bus=0003 Vendor=045e Product=028e Version=0110\nN: Name=\"Xbox pad\"\n\n\
             I: Bus=0003 Vendor=28de Product=11ff Version={version}\nN: Name=\"{name}\"\nH: Handlers=event9 js0\n"
        )
    };
    assert!(steam_pad_0(&pad("0001", "Microsoft X-Box 360 pad 0")));
    assert!(!steam_pad_0(&pad("0002", "Microsoft X-Box 360 pad 0")));
    assert!(!steam_pad_0(&pad("0001", "Microsoft X-Box 360 pad 1")));
}

#[test]
fn the_guids_are_steams_virtual_pads() {
    // SDL's CRC-16 (as SDL_crc16) of the evdev name, in Cemu's GUID.
    let crc = b"Microsoft X-Box 360 pad 0".iter().fold(0u16, |mut crc, &b| {
        crc ^= u16::from(b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xA001
            } else {
                crc >> 1
            };
        }
        crc
    });
    let guid = |crc: u16| {
        let mut g = [0u8; 16];
        g[0] = 3; // USB
        g[2..4].copy_from_slice(&crc.to_le_bytes());
        g[4..6].copy_from_slice(&0x28deu16.to_le_bytes());
        g[8..10].copy_from_slice(&0x11ffu16.to_le_bytes());
        g[12..14].copy_from_slice(&1u16.to_le_bytes());
        g.iter().map(|b| format!("{b:02x}")).collect::<String>()
    };
    assert!(cemu().contains(&format!("<uuid>0_{}</uuid>", guid(crc))));
    assert!(
        data::YUZU
            .iter()
            .all(|(_, v)| !v.contains("guid:") || v.contains(&guid(0)))
    );
    assert!(RYUJINX.contains("\"id\": \"0-00000003-28de-0000-ff11-000001000000\""));
}

#[test]
fn another_handheld_under_steam_gets_the_guids_only_from_steams_first_pad() {
    let ally = Seen {
        deck: false,
        steam_pad: true,
        steam_pad_0: false,
        sdl_name: Some("PS5 Controller".into()),
    };
    let t = tempfile::tempdir().unwrap();
    filled_as("dolphin", t.path(), &ally);
    let gc = std::fs::read_to_string(t.path().join("Config/GCPadNew.ini")).unwrap();
    assert!(gc.contains("Device = SDL/0/PS5 Controller"), "{gc}");
    let wii = std::fs::read_to_string(t.path().join("Config/WiimoteNew.ini")).unwrap();
    assert!(wii.contains("Device = SDL/0/PS5 Controller"), "{wii}");
    filled_as("rpcs3", t.path(), &ally);
    for emulator in ["cemu", "eden", "ryujinx"] {
        let mut p = Prepare::default();
        deck(emulator, t.path(), &ally, &mut p);
        assert!(p.fill.is_empty(), "{emulator}");
    }
    // Steam's first pad as the GUIDs were taken: all five.
    let ally = Seen {
        steam_pad_0: true,
        ..ally
    };
    for emulator in ["cemu", "eden", "ryujinx"] {
        let mut p = Prepare::default();
        deck(emulator, t.path(), &ally, &mut p);
        assert!(!p.fill.is_empty(), "{emulator}");
    }
    assert!(ryujinx(&ally).contains("\"name\": \"PS5 Controller (0)\""));
    // Steam's pad but no name from Steam: Dolphin's SDL name is unknown.
    let mut p = Prepare::default();
    let unnamed = Seen {
        sdl_name: None,
        ..ally
    };
    deck("dolphin", t.path(), &unnamed, &mut p);
    assert!(p.fill.is_empty());
}
