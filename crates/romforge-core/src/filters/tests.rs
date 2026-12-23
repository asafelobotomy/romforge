use std::path::Path;

use super::*;
use crate::launch::existing::{UserDirs, Xdg};
use crate::systems::by_key;

fn env(home: &Path, layer: bool) -> Env {
    if layer {
        let layers = home.join(".local/share/vulkan/implicit_layer.d");
        std::fs::create_dir_all(&layers).unwrap();
        std::fs::write(layers.join("vkBasalt.json"), "{}").unwrap();
    }
    Env {
        user: Some(UserDirs {
            home: home.to_path_buf(),
            xdg: Xdg {
                config: home.join(".config"),
                data: home.join(".local/share"),
            },
        }),
        ..Env::default()
    }
}

fn spec(emulator: &str, system: &str) -> LaunchSpec {
    LaunchSpec {
        game: "Game".into(),
        system: system.into(),
        emulator: emulator.into(),
        rom: "/g/game".into(),
        program: "/usr/bin/emu".into(),
        args: vec!["/g/game".into()],
        env: Vec::new(),
        prepare: Default::default(),
        skipped: Vec::new(),
        framegen: Default::default(),
        filter: Default::default(),
    }
}

fn set(conn: &mut Connection, scope: &str, value: &str) {
    let mut s = emusettings::load(conn).unwrap();
    s.set(scope, "filter", Some(value.into()));
    emusettings::save(conn, &s).unwrap();
}

fn var<'a>(s: &'a LaunchSpec, k: &str) -> Option<&'a str> {
    s.env.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
}

fn effect(system: &str, value: &str) -> Option<String> {
    look::effect(by_key(system).unwrap(), value, None).unwrap()
}

#[test]
fn off_until_set_and_nothing_automatic_for_systems_of_today() {
    let t = tempfile::tempdir().unwrap();
    let env = env(t.path(), true);
    let mut conn = crate::db::open_in_memory().unwrap();
    let mut s = spec("duckstation", "PlayStation");
    add_in(&conn, &env, &mut s, false).unwrap();
    assert_eq!(s, spec("duckstation", "PlayStation"));
    set(&mut conn, "global", "auto");
    let mut switch = spec("eden", "Nintendo Switch");
    add_in(&conn, &env, &mut switch, false).unwrap();
    assert_eq!(switch, spec("eden", "Nintendo Switch"));
    set(&mut conn, "duckstation", "off");
    add_in(&conn, &env, &mut s, false).unwrap();
    assert_eq!(
        s,
        spec("duckstation", "PlayStation"),
        "the emulator's own Off wins"
    );
}

#[test]
fn vkbasalt_gets_a_config_of_romforge_s_and_opengl_goes_through_zink() {
    let t = tempfile::tempdir().unwrap();
    let env = env(t.path(), true);
    let mut conn = crate::db::open_in_memory().unwrap();
    set(&mut conn, "global", "auto");
    let mut ps1 = spec("duckstation", "PlayStation");
    add_in(&conn, &env, &mut ps1, false).unwrap();
    let dir = t.path().join(".config/romforge/filters");
    assert_eq!(var(&ps1, "ENABLE_VKBASALT"), Some("1"));
    assert_eq!(
        var(&ps1, "VKBASALT_CONFIG_FILE"),
        dir.join("duckstation.conf").to_str()
    );
    assert_eq!(var(&ps1, "GALLIUM_DRIVER"), None, "it draws with Vulkan");
    crate::launch::prepare(&ps1.prepare).unwrap();
    let conf = std::fs::read_to_string(dir.join("duckstation.conf")).unwrap();
    let fx = dir.join("duckstation.fx");
    assert!(conf.contains(&format!("romforge = \"{}\"\n", fx.display())));
    assert!(
        std::fs::read_to_string(fx)
            .unwrap()
            .contains("PlayStation as Tube")
    );

    let mut gba = spec("mgba", "Game Boy Advance");
    vkbasalt::turn_on_with(&env, &mut gba, "mgba", String::new(), false).unwrap();
    assert_eq!(var(&gba, "MESA_LOADER_DRIVER_OVERRIDE"), Some("zink"));
    let nvidia = vkbasalt::turn_on_with(&env, &mut spec("mgba", "GBA"), "mgba", String::new(), true);
    assert!(nvidia.unwrap_err().contains("NVIDIA"));
}

#[test]
fn what_is_missing_is_said_and_the_game_starts_as_it_was() {
    let t = tempfile::tempdir().unwrap();
    let env = env(t.path(), false);
    if crate::framegen::find::layer_named(&env, "vkBasalt.json").is_some() {
        return; // This computer has it.
    }
    let mut conn = crate::db::open_in_memory().unwrap();
    set(&mut conn, "global", "crt");
    let mut s = spec("duckstation", "PlayStation");
    add_in(&conn, &env, &mut s, false).unwrap();
    assert!(s.filter.note.take().unwrap().contains("vkBasalt isn't installed"));
    assert_eq!(s, spec("duckstation", "PlayStation"));
    let status = vkbasalt::status_in(&env, false);
    assert!(!status.ready && status.missing.len() == 1 && !status.can_install);
    assert!(vkbasalt::status_in(&env, true).ready, "gamescope needs nothing");
}

/// gamescope keeps an effect by its name, so another look has another.
#[test]
fn gamescope_gets_a_file_named_after_what_is_in_it() {
    let t = tempfile::tempdir().unwrap();
    let env = env(t.path(), false);
    let mut conn = crate::db::open_in_memory().unwrap();
    let mut names = Vec::new();
    for value in ["crt", "scanlines"] {
        set(&mut conn, "global", value);
        let mut s = spec("mgba", "SNES");
        add_in(&conn, &env, &mut s, true).unwrap();
        assert!(s.env.is_empty(), "the emulator itself is left alone");
        let name = s.filter.gamescope.clone().unwrap();
        crate::launch::prepare(&s.prepare).unwrap();
        let shaders = t.path().join(".local/share/gamescope/reshade/Shaders");
        assert!(shaders.join(&name).is_file());
        names.push(name);
    }
    assert_ne!(names[0], names[1]);
}

#[test]
fn each_system_gets_its_own_screen() {
    let gba = effect("Game Boy Advance", "auto").unwrap();
    assert!(gba.contains("Native = float2(240.0, 160.0)") && gba.contains("Shape = 1.5000"));
    assert!(gba.contains("uniform float Gain"), "gamescope needs one");
    let snes = effect("SNES", "auto").unwrap();
    assert!(snes.contains("Native = float2(256.0, 224.0)") && snes.contains("Rows = 0.8000"));
    assert!(
        effect("Arcade", "auto").unwrap().contains("Rows = 0.0000"),
        "a cabinet's screen may stand on its side"
    );
    let stretched = look::effect(by_key("SNES").unwrap(), "crt", Some("stretch")).unwrap();
    assert!(stretched.unwrap().contains("Shape = 0.0000"));
    assert_eq!(effect("PlayStation 3", "auto"), None);
    assert!(effect("PlayStation 3", "crt").is_some());
    assert!(look::effect(by_key("PlayStation 3").unwrap(), "sharp", None).is_err());
}
