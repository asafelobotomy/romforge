use super::*;
use crate::obtain::CoreRow;
use crate::systems::by_key;

fn program(dir: &std::path::Path, name: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// `flatpak` and `installed` on `PATH`, and a RomForge folder.
fn env(t: &std::path::Path, installed: &[&str]) -> Env {
    let bin = t.join("bin");
    program(&bin, "flatpak");
    for p in installed {
        program(&bin, p);
    }
    let home = crate::home::Home::create(&t.join("parent")).unwrap();
    Env {
        path: vec![bin],
        core_dirs: vec![t.join("cores")],
        home: Some(home),
        ..Env::default()
    }
}

fn step<'a>(plan: &'a InstallPlan, name: &str) -> Option<&'a InstallStep> {
    plan.steps.iter().find(|s| s.name == name)
}

fn why<'a>(plan: &'a InstallPlan, label: &str) -> Option<&'a str> {
    plan.left_out
        .iter()
        .find(|l| l.label == label)
        .map(|l| l.why.as_str())
}

fn games(keys: &[&str]) -> Vec<(&'static System, usize)> {
    keys.iter().map(|k| (by_key(k).unwrap(), 1)).collect()
}

fn no_list() -> CoreList {
    CoreList {
        checked: false,
        arch: None,
        cores: Vec::new(),
    }
}

#[test]
fn install_all_takes_each_emulators_own_source() {
    let t = tempfile::tempdir().unwrap();
    let plan = plan_all(&env(t.path(), &["retroarch"]));
    assert!(step(&plan, "retroarch").is_none(), "installed");
    let rpcs3 = step(&plan, "rpcs3").unwrap();
    assert_eq!((rpcs3.kind, rpcs3.official), (InstallKind::Appimage, true));
    let dolphin = step(&plan, "dolphin").unwrap();
    assert_eq!(
        (dolphin.kind, dolphin.source),
        (InstallKind::Flatpak, "its developers' own repository")
    );
    assert_eq!(step(&plan, "duckstation").unwrap().source, "Flathub");
    assert!(why(&plan, "yuzu").unwrap().starts_with("discontinued"));
    assert!(why(&plan, "Mednafen").unwrap().contains("distribution"));
    assert!(
        step(&plan, "mame-fm7").is_none(),
        "MAME's machines come with MAME"
    );
}

#[test]
fn without_flatpak_or_a_romforge_folder_they_are_said() {
    let t = tempfile::tempdir().unwrap();
    let env = Env {
        path: vec![t.path().to_path_buf()],
        ..Env::default()
    };
    let plan = plan_all(&env);
    assert!(plan.steps.is_empty());
    assert_eq!(
        why(&plan, "DuckStation"),
        Some("Flatpak isn't installed on this computer")
    );
}

#[test]
fn games_get_their_standalone_emulator_and_a_retroarch_core() {
    let t = tempfile::tempdir().unwrap();
    let env = env(t.path(), &["duckstation"]);
    let plan = plan_for_games(
        &env,
        &games(&["SNES", "NES", "PlayStation 2", "PlayStation", "PlayStation Vita"]),
        &[],
        &no_list(),
    );
    let names: Vec<&str> = plan.steps.iter().map(|s| s.name.as_str()).collect();
    // PS2: PCSX2's Flatpak and its core; PS1: DuckStation is installed,
    // and RetroArch gets a core for it too.
    assert_eq!(
        names,
        [
            "retroarch",
            "snes9x",
            "mesen",
            "pcsx2",
            "pcsx2",
            "mednafen_psx_hw"
        ]
    );
    assert_eq!(
        step(&plan, "retroarch").unwrap().systems,
        [
            "Super Nintendo Entertainment System",
            "Nintendo Entertainment System",
            "Sony PlayStation 2",
            "Sony PlayStation"
        ]
    );
    assert_eq!(plan.steps[3].kind, InstallKind::Flatpak);
    assert_eq!(plan.steps[4].kind, InstallKind::Core);
    assert_eq!(
        why(&plan, "Sony PlayStation Vita"),
        Some("no emulator romforge knows plays it")
    );
}

#[test]
fn what_is_installed_already_is_left_alone() {
    let t = tempfile::tempdir().unwrap();
    let env = env(t.path(), &["retroarch", "mysnes"]);
    program(&t.path().join("cores"), "mesen_libretro.so");
    let users = [UserEmulator {
        name: "mysnes".into(),
        system: "SNES".into(),
        program: "mysnes".into(),
        args: Vec::new(),
        archives: false,
    }];
    let list = CoreList {
        checked: true,
        arch: Some("x86_64"),
        cores: ["mupen64plus_next", "parallel_n64"]
            .iter()
            .map(|c| CoreRow {
                name: (*c).into(),
                display_name: format!("Core {c}"),
                license: "GPLv2".into(),
                non_commercial: false,
                experimental: false,
                systems: vec!["Nintendo 64"],
                installed: None,
                ours: None,
                available: (*c == "parallel_n64").then(|| "2026-12-01".into()),
                update: false,
            })
            .collect(),
    };
    let plan = plan_for_games(&env, &games(&["SNES", "NES", "N64"]), &users, &list);
    let names: Vec<&str> = plan.steps.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["parallel_n64"], "the first core the buildbot has");
    assert_eq!(plan.steps[0].label, "Core parallel_n64 core");
    // Your own SNES emulator plays it, but RetroArch still wants a core,
    // and this buildbot list has none of them.
    assert_eq!(
        why(&plan, "Super Nintendo Entertainment System"),
        Some("RetroArch core: the buildbot has none of its cores for this computer")
    );
}
