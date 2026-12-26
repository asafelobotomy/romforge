use super::*;
use crate::launch::owned::{prepare, read};

fn bound(emulator: &str, dir: &Path) {
    let mut p = Prepare::default();
    bind(emulator, dir, &mut p);
    prepare(&p).unwrap();
}

fn text(dir: &Path, file: &str) -> String {
    std::fs::read_to_string(dir.join(file)).unwrap()
}

/// What `file` has for `key` now.
fn value(dir: &Path, file: &str, key: &str) -> Option<String> {
    let found: Vec<String> = read(Format::Ini, &text(dir, file))
        .into_iter()
        .filter(|(k, _)| k == key)
        .map(|(_, v)| v)
        .collect();
    assert!(found.len() < 2, "{key} twice in {file}");
    found.into_iter().next()
}

#[test]
fn dolphin_starts_with_its_defaults_and_the_two_it_lacks() {
    let t = tempfile::tempdir().unwrap();
    let get = |k: &str| value(t.path(), files::DOLPHIN_HOTKEYS, &format!("[Hotkeys]{k}"));
    bound("dolphin", t.path());
    assert_eq!(get("General/Reset").as_deref(), Some("Insert"));
    assert_eq!(get("Volume/Volume Toggle Mute").as_deref(), Some("Delete"));
    assert_eq!(get("General/Stop").as_deref(), Some("Escape"));
    assert_eq!(get("Load State/Load State Slot 8").as_deref(), Some("F8"));
    assert_eq!(
        get("Save State/Save State Slot 1").as_deref(),
        Some("@(Shift+F1)")
    );
    // Yours: what romforge presses is put back, the rest is left alone.
    std::fs::write(
        t.path().join(files::DOLPHIN_HOTKEYS),
        "[Hotkeys]\nGeneral/Toggle Pause = P\nStepping/Step Into = F3\n",
    )
    .unwrap();
    bound("dolphin", t.path());
    assert_eq!(get("General/Toggle Pause").as_deref(), Some("F10"));
    assert_eq!(get("Stepping/Step Into").as_deref(), Some("F3"));
    assert_eq!(get("General/Stop"), None);
}

#[test]
fn ppsspps_menu_is_off_l2_and_its_shoulders_work() {
    let t = tempfile::tempdir().unwrap();
    let get = |k: &str| value(t.path(), files::PPSSPP_CONTROLS, &format!("[ControlMapping]{k}"));
    bound("ppsspp", t.path());
    assert_eq!(get("Cross").as_deref(), Some("1-54,10-189"));
    assert_eq!(get("L").as_deref(), Some("1-45,10-193"));
    assert_eq!(get("Pause").as_deref(), Some("1-113:1-139,1-111"));
    // The file as PPSSPP writes it: a byte order mark, its own defaults.
    std::fs::write(
        t.path().join(files::PPSSPP_CONTROLS),
        "\u{feff}[ControlMapping]\nCircle = 1-52,10-189\nL = 1-45,10-194\nR = 1-51,10-7\n\
         Pause = 1-111,10-109,10-104,10-4034\nRewind = 1-67\n",
    )
    .unwrap();
    bound("ppsspp", t.path());
    assert_eq!(get("Circle").as_deref(), Some("1-52,10-189"));
    assert_eq!(get("L").as_deref(), Some("1-45,10-193"));
    assert_eq!(get("R").as_deref(), Some("1-51,10-7"), "the user's own");
    assert_eq!(get("Pause").as_deref(), Some("1-113:1-139,1-111"));
    let now = text(t.path(), files::PPSSPP_CONTROLS);
    assert_eq!(now.matches("[ControlMapping]").count(), 1);
}

#[test]
fn melonds_mgba_and_flycast_get_the_keys_they_lack() {
    let t = tempfile::tempdir().unwrap();
    bound("melonds", t.path());
    let melon = text(t.path(), files::MELONDS);
    assert!(melon.contains("[Instance0.Keyboard]\nHK_FastForward = 16777273\n"));
    bound("mgba", t.path());
    assert!(text(t.path(), files::MGBA_QT).contains("[shortcutKey]\nmute = Ctrl+Shift+M\n"));
    bound("flycast", t.path());
    let keys = text(t.path(), "flycast/mappings/SDL_Keyboard.cfg");
    assert!(keys.contains(":btn_menu\n") && keys.contains(" = 59:btn_quick_save\n"));
    assert!(keys.starts_with("[digital]\nbind0 = ") && keys.contains("version = 3\n"));
}

#[test]
fn flycasts_back_button_is_its_menu_unless_a_pad_map_says_otherwise() {
    let t = tempfile::tempdir().unwrap();
    bound("flycast", t.path());
    assert!(flycast_back_is_menu(t.path()), "the keyboard's map isn't a pad's");
    let pad = t
        .path()
        .join(FLYCAST_MAPPINGS)
        .join("SDL_Xbox 360 Controller.cfg");
    std::fs::write(&pad, "[digital]\nbind0 = 0:btn_a\n").unwrap();
    assert!(!flycast_back_is_menu(t.path()));
    std::fs::write(&pad, "[digital]\nbind0 = 4:btn_menu\n").unwrap();
    assert!(flycast_back_is_menu(t.path()));
}
