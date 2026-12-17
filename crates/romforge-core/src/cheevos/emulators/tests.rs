use super::*;
use crate::cheevos::Options;
use crate::launch::prepare;

fn signin(position: Position) -> Signin {
    Signin {
        user: "Player".into(),
        token: "Tok123".into(),
        options: Options {
            hardcore: true,
            position,
            sounds: false,
            ..Options::default()
        },
    }
}

fn written(name: &str, dir: &Path, s: Option<&Signin>) {
    prepare(&crate::launch::Prepare {
        writes: writes(name, dir, s, b"machine\n"),
        ..crate::launch::Prepare::default()
    })
    .unwrap();
}

#[test]
fn each_emulator_signs_in_where_it_reads() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let read = |p: &str| std::fs::read_to_string(d.join(p)).unwrap();
    let s = signin(Position::TopRight);
    for name in TRACKING {
        written(name, d, Some(&s));
    }
    let ra = read("retroarch.cfg");
    for line in [
        "cheevos_enable = \"true\"",
        "cheevos_username = \"Player\"",
        "cheevos_token = \"Tok123\"",
        "cheevos_password = \"\"",
        "cheevos_hardcore_mode_enable = \"true\"",
        "cheevos_unlock_sound_enable = \"false\"",
        "cheevos_appearance_anchor = \"2\"",
    ] {
        assert!(ra.contains(line), "{line}\n{ra}");
    }
    let ds = read("duckstation/settings.ini");
    let enc = token::duckstation("Tok123", "Player", b"machine\n");
    assert!(ds.contains(&format!("Token = {enc}")), "{ds}");
    assert!(
        ds.contains("NotificationLocation = TopRight") && ds.contains("ChallengeMode = true"),
        "{ds}"
    );
    let p2 = read("PCSX2/inis/PCSX2.ini");
    assert!(
        p2.contains("NotificationPosition = 2") && !p2.contains("Tok123"),
        "{p2}"
    );
    assert!(read("PCSX2/inis/secrets.ini").contains("[Achievements]\nToken = Tok123"));
    let pp = read("ppsspp/PSP/SYSTEM/ppsspp.ini");
    assert!(
        pp.contains("AchievementsEnable = True") && pp.contains("AchievementsUnlockedPos = 5"),
        "{pp}"
    );
    assert_eq!(read("ppsspp/PSP/SYSTEM/ppsspp_retroachievements.dat"), "Tok123");
    let dol = read("Config/RetroAchievements.ini");
    assert!(
        dol.contains("ApiToken = Tok123") && dol.contains("HardcoreEnabled = True"),
        "{dol}"
    );
    let fly = read("flycast/emu.cfg");
    assert!(
        fly.contains("[achievements]")
            && fly.contains("Token = Tok123")
            && fly.contains("HardcoreMode = yes"),
        "{fly}"
    );

    // Signed out: every token goes and tracking is off.
    for name in TRACKING {
        written(name, d, None);
    }
    for f in [
        "retroarch.cfg",
        "duckstation/settings.ini",
        "PCSX2/inis/secrets.ini",
        "ppsspp/PSP/SYSTEM/ppsspp_retroachievements.dat",
        "Config/RetroAchievements.ini",
        "flycast/emu.cfg",
    ] {
        let text = read(f);
        assert!(!text.contains("Tok123") && !text.contains(&enc), "{f}: {text}");
    }
    assert!(read("retroarch.cfg").contains("cheevos_enable = \"false\""));
    assert!(read("duckstation/settings.ini").contains("Enabled = false"));
    assert!(writes("mgba", d, Some(&s), b"").is_empty() && !tracks("mgba"));
}

#[test]
fn positions_in_each_emulators_numbers() {
    let all = [
        Position::TopLeft,
        Position::TopCenter,
        Position::TopRight,
        Position::BottomLeft,
        Position::BottomCenter,
        Position::BottomRight,
    ];
    assert_eq!(all.map(Position::retroarch), [0, 1, 2, 3, 4, 5]);
    assert_eq!(all.map(Position::pcsx2), [0, 1, 2, 6, 7, 8]);
    assert_eq!(all.map(Position::ppsspp), [3, 4, 5, 0, 1, 2]);
}

/// A game's start writes the sign-in into romforge's copy of the
/// emulator's config, beside its own keys.
#[test]
fn a_launch_carries_the_signin() {
    let t = tempfile::tempdir().unwrap();
    let home = crate::home::Home::create(t.path()).unwrap();
    let options = crate::launch::LaunchOptions {
        cheevos: Some(signin(Position::BottomLeft)),
        ..Default::default()
    };
    let e = crate::launch::known("duckstation").unwrap();
    let (_, p) = crate::launch::managed(e, &home, &options, None).unwrap();
    let w = p
        .writes
        .iter()
        .find(|w| w.path.ends_with("duckstation/settings.ini"))
        .unwrap();
    assert!(w.keys.iter().any(|(k, _)| k == "[BIOS]SearchDirectory"));
    assert!(
        w.keys
            .iter()
            .any(|(k, v)| k == "[Cheevos]NotificationLocation" && v == "BottomLeft")
    );
    let e = crate::launch::known("mgba").unwrap();
    let (_, p) = crate::launch::managed(e, &home, &options, None).unwrap();
    assert!(
        !p.writes
            .iter()
            .any(|w| w.keys.iter().any(|(k, _)| k.contains("Cheevos")))
    );
}
