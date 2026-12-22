use super::*;
use crate::emusettings::EmulatorSettings;
use crate::launch::existing::{UserDirs, Xdg};
use crate::launch::{ConfigWrite, Format};

/// A home folder with what frame generation needs: lsfg-vk 2's layer and
/// Lossless Scaling's shaders in Steam's library.
fn ready(home: &Path) -> Env {
    let layers = home.join(".local/share/vulkan/implicit_layer.d");
    std::fs::create_dir_all(&layers).unwrap();
    std::fs::write(layers.join("VkLayer_LSFGVK_frame_generation.json"), "{}").unwrap();
    let steam = home.join(".local/share/Steam");
    std::fs::create_dir_all(steam.join("userdata")).unwrap();
    let ls = steam.join("steamapps/common/Lossless Scaling");
    std::fs::create_dir_all(&ls).unwrap();
    std::fs::write(ls.join("lsfg-vk.dll"), "MZ").unwrap();
    bare(home)
}

fn bare(home: &Path) -> Env {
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

fn set(conn: &mut Connection, scope: &str, key: &str, value: &str) {
    let mut s = emusettings::load(conn).unwrap();
    s.set(scope, key, Some(value.into()));
    emusettings::save(conn, &s).unwrap();
}

fn var<'a>(s: &'a LaunchSpec, k: &str) -> Option<&'a str> {
    s.env.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
}

#[test]
fn nothing_set_leaves_a_game_alone_and_off_keeps_the_layer_out() {
    let t = tempfile::tempdir().unwrap();
    let env = ready(t.path());
    let mut conn = crate::db::open_in_memory().unwrap();
    let mut s = spec("duckstation", "PlayStation");
    add(&conn, &env, &mut s).unwrap();
    assert_eq!(s, spec("duckstation", "PlayStation"));

    set(&mut conn, "global", "framegen", "off");
    add(&conn, &env, &mut s).unwrap();
    assert_eq!(var(&s, "DISABLE_LSFGVK"), Some("1"));
    assert!(!s.framegen.live && s.framegen.note.is_none() && s.prepare.whole.is_empty());
}

#[test]
fn a_game_s_own_value_wins_and_a_running_game_takes_up_changes() {
    let t = tempfile::tempdir().unwrap();
    let env = ready(t.path());
    let mut conn = crate::db::open_in_memory().unwrap();
    set(&mut conn, "global", "framegen", "2");
    set(&mut conn, "global", "framegen_flow", "0.8");
    set(&mut conn, "duckstation", "framegen", "3");
    let mut s = spec("duckstation", "PlayStation");
    add(&conn, &env, &mut s).unwrap();
    let file = t.path().join(".config/romforge/lsfg-vk/duckstation.toml");
    assert_eq!(var(&s, "LSFGVK_CONFIG"), file.to_str());
    assert_eq!(var(&s, "LSFGVK_PROFILE"), Some("romforge"));
    assert_eq!(var(&s, "DISABLE_LSFGVK"), None);
    launch::prepare(&s.prepare).unwrap();
    let text = || std::fs::read_to_string(&file).unwrap();
    assert!(text().contains("version = 2\n") && text().contains("multiplier = 3\n"));
    assert!(text().contains("flow_scale = 0.8\n") && text().contains("performance_mode = false\n"));
    assert!(text().contains("Lossless Scaling/lsfg-vk.dll\"\n"));

    let mut playing = Playing {
        pid: 1,
        game: "Game".into(),
        system: "PlayStation".into(),
        emulator: "duckstation".into(),
        started: 0,
        skipped: Vec::new(),
        framegen: s.framegen.clone(),
        filter: Default::default(),
    };
    let own = |v: &str| Values::from([("framegen".to_owned(), v.to_owned())]);
    emusettings::set_game_settings(&conn, "PlayStation", "Game", &own("4")).unwrap();
    assert!(refresh(&conn, &env, &playing).unwrap());
    assert!(text().contains("multiplier = 4\n"));
    emusettings::set_game_settings(&conn, "PlayStation", "Game", &own("off")).unwrap();
    assert!(refresh(&conn, &env, &playing).unwrap());
    assert!(text().contains("multiplier = 1\n"), "off while it runs");
    playing.framegen.live = false;
    assert!(!refresh(&conn, &env, &playing).unwrap());
}

/// Turned on with something missing: said, and the layer kept out.
#[test]
fn what_is_missing_is_said_and_never_half_on() {
    let t = tempfile::tempdir().unwrap();
    let mut conn = crate::db::open_in_memory().unwrap();
    set(&mut conn, "global", "framegen", "2");
    let note = |env: &Env, emulator: &str, system: &str| {
        let mut s = spec(emulator, system);
        add(&conn, env, &mut s).unwrap();
        assert_eq!(var(&s, "DISABLE_LSFGVK"), Some("1"));
        assert_eq!(var(&s, "LSFGVK_CONFIG"), None);
        assert!(!s.framegen.live && s.prepare.whole.is_empty());
        s.framegen.note.unwrap()
    };
    let nothing = bare(t.path());
    assert!(note(&nothing, "pcsx2", "PlayStation 2").contains("lsfg-vk 2 isn't installed"));
    let env = ready(t.path());
    assert!(note(&env, "melonds", "Nintendo DS").contains("melonDS doesn't draw with Vulkan"));
    std::fs::remove_dir_all(t.path().join(".local/share/Steam/steamapps")).unwrap();
    assert!(note(&env, "pcsx2", "PlayStation 2").contains("lsfg-vk.dll"));
    let st = status(&env);
    assert!(!st.ready && st.missing.iter().any(|m| m.contains("Lossless Scaling")));
}

#[test]
fn the_renderer_left_alone_becomes_vulkan_and_a_picked_one_is_kept() {
    let t = tempfile::tempdir().unwrap();
    let env = ready(t.path());
    let mut conn = crate::db::open_in_memory().unwrap();
    set(&mut conn, "global", "framegen", "2");
    let run = |renderer: Option<&str>| {
        let mut all = EmulatorSettings::default();
        all.set("global", "renderer", renderer.map(str::to_owned));
        let mut e = Env::default();
        emusettings::apply(&all, &mut e);
        let mut s = spec("pcsx2", "PlayStation 2");
        s.prepare.writes = e.options["pcsx2"]
            .config
            .iter()
            .map(|w| ConfigWrite {
                path: Path::new("/cfg/pcsx2").join(&w.path),
                ..w.clone()
            })
            .collect();
        add(&conn, &env, &mut s).unwrap();
        let is = |k: &(String, String)| k.0 == "[EmuCore/GS]Renderer";
        let w = s.prepare.writes.iter().find(|w| w.keys.iter().any(is));
        let v = w.map(|w| w.keys.iter().find(|k| is(k)).unwrap().1.clone());
        assert!(!s.prepare.writes.iter().any(|w| {
            assert_eq!(w.format, Format::Ini);
            w.remove.iter().any(|r| r == "[EmuCore/GS]Renderer")
        }));
        (v, s.framegen.live)
    };
    assert_eq!(run(None), (Some("14".into()), true));
    assert_eq!(run(Some("vulkan")), (Some("14".into()), true));
    assert_eq!(run(Some("auto")), (Some("-1".into()), true));
    assert_eq!(run(Some("opengl")), (Some("12".into()), false));
}

/// An emulator whose data folder romforge moves still finds the layer.
#[test]
fn the_user_s_layer_stays_in_sight() {
    let t = tempfile::tempdir().unwrap();
    let env = ready(t.path());
    let mut conn = crate::db::open_in_memory().unwrap();
    set(&mut conn, "global", "framegen", "2");
    let mut s = spec("dolphin", "GameCube");
    s.env = vec![("XDG_DATA_HOME".into(), "/rf/data".into())];
    add(&conn, &env, &mut s).unwrap();
    let dirs = var(&s, "XDG_DATA_DIRS").unwrap();
    assert!(dirs.ends_with(&format!(":{}", t.path().join(".local/share").display())));
}

#[test]
fn a_flatpak_needs_the_layer_for_its_runtime() {
    let t = tempfile::tempdir().unwrap();
    let mut env = ready(t.path());
    let inst = t.path().join("flatpak");
    env.flatpak_dirs = vec![inst.join("app")];
    let write = |p: &str, text: &str| {
        let p = inst.join(p);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    write(
        "app/net.pcsx2.PCSX2/current/active/metadata",
        "[Application]\nname=net.pcsx2.PCSX2\nruntime=org.kde.Platform/x86_64/6.10\ncommand=pcsx2-qt\n",
    );
    write(
        "runtime/org.kde.Platform/x86_64/6.10/active/metadata",
        "[Runtime]\nname=org.kde.Platform\n\n[Extension org.freedesktop.Platform.GL]\nversions=25.08;25.08-extra;1.4\n",
    );
    let mut conn = crate::db::open_in_memory().unwrap();
    set(&mut conn, "global", "framegen", "2");
    let run = || {
        let mut s = spec("pcsx2", "PlayStation 2");
        s.program = "flatpak".into();
        s.args = ["run", "--filesystem=/g", "net.pcsx2.PCSX2", "/g/game"]
            .map(String::from)
            .into();
        add(&conn, &env, &mut s).unwrap();
        s
    };
    let without = run();
    assert!(without.framegen.note.as_ref().unwrap().contains("25.08"));
    assert!(without.args.contains(&"--env=DISABLE_LSFGVK=1".to_owned()));
    let arch = std::env::consts::ARCH;
    write(
        &format!("runtime/org.freedesktop.Platform.VulkanLayer.lsfgvk/{arch}/25.08/active/metadata"),
        "",
    );
    let s = run();
    assert!(s.framegen.live, "{:?}", s.framegen);
    let id = s.args.iter().position(|a| a == "net.pcsx2.PCSX2").unwrap();
    let before = &s.args[1..id];
    let config = t.path().join(".config/romforge/lsfg-vk");
    assert!(before.contains(&format!("--filesystem={}:ro", config.display())));
    assert!(before.contains(&format!("--env=LSFGVK_CONFIG={}/pcsx2.toml", config.display())));
    assert!(before.contains(&"--env=LSFGVK_PROFILE=romforge".to_owned()));
    assert!(s.env.is_empty());
}

#[test]
fn the_user_s_own_config_names_the_shaders() {
    let t = tempfile::tempdir().unwrap();
    let env = bare(t.path());
    let dll = t.path().join("my \"dll\"");
    std::fs::write(&dll, "MZ").unwrap();
    let conf = t.path().join(".config/lsfg-vk");
    std::fs::create_dir_all(&conf).unwrap();
    let quoted = find::toml_string(&dll.to_string_lossy());
    let text =
        format!("version = 2\n\n[global]\ndll = {quoted}\nallow_fp16 = false\n\n[[profile]]\ndll = 3\n");
    std::fs::write(conf.join("conf.toml"), text).unwrap();
    let theirs = find::users_config(&env);
    assert_eq!(find::dll(&env, &theirs), Some(dll));
    assert!(!theirs.fp16);
}
