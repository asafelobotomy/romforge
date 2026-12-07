//! ScummVM games its list and --detect leave unnamed: a folder you name by
//! hand (identified by you, never detected), and an SCI game still in its
//! zip, named by ScummVM's --detect on its resource files alone, with a
//! stand-in ScummVM.

use std::io::Write as _;
use std::path::Path;

use romforge_core::home::Home;
use romforge_core::launch::Env;
use romforge_core::scan::ScanOptions;
use romforge_core::settings::Settings;
use romforge_core::view::RowStatus;
use romforge_core::{Library, Scope};

#[test]
fn a_folder_named_by_hand_is_one_game_of_yours() {
    let tmp = tempfile::tempdir().unwrap();
    let home = Home::create(tmp.path()).unwrap();
    let game = tmp.path().join("roms/Quest Five");
    std::fs::create_dir_all(&game).unwrap();
    std::fs::write(game.join("RESOURCE.MAP"), [1u8; 40]).unwrap();
    std::fs::write(game.join("DATA.001"), [2u8; 900]).unwrap();
    let mut lib = Library::open(home.db()).unwrap();
    lib.scan(tmp.path().join("roms"), Scope::All).unwrap();
    assert!(
        lib.library_view().unwrap().rows.is_empty(),
        "data files, not ROMs"
    );

    let title = lib.scummvm_name(&game, "KQ5", Some("King's Quest V")).unwrap();
    assert_eq!(title, "King's Quest V");
    let rows = lib.library_view().unwrap().rows;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].title, "King's Quest V");
    assert_eq!(rows[0].status, RowStatus::ByYou, "yours, never detected");
    assert_eq!(rows[0].files, 2);

    // A rescan keeps it, its files passed over.
    let report = lib.scan(tmp.path().join("roms"), Scope::All).unwrap();
    assert_eq!(report.in_games, 2, "{report:?}");
    assert_eq!(lib.library_view().unwrap().rows.len(), 1);

    // Forget: the game goes.
    lib.forget_identity(&rows[0].id).unwrap();
    let rows = lib.library_view().unwrap().rows;
    assert!(rows.is_empty(), "{rows:?}");

    assert!(lib.scummvm_name(&game, "no spaces", None).is_err());
}

/// A file you named by hand, in a folder that later turns out to be an
/// SCI game (its files aren't rows then): your name goes to the game.
#[test]
fn a_name_given_inside_a_scummvm_game_is_kept() {
    let tmp = tempfile::tempdir().unwrap();
    let home = Home::create(tmp.path()).unwrap();
    let roms = tmp.path().join("roms");
    let game = roms.join("KQ5");
    std::fs::create_dir_all(&game).unwrap();
    std::fs::write(game.join("SIERRA.EXE"), b"MZ sierra").unwrap();
    let mut lib = Library::open(home.db()).unwrap();
    lib.scan(&roms, Scope::All).unwrap();
    let row = lib.library_view().unwrap().rows[0].id.clone();
    lib.identify_as(&row, "DOS", "King's Quest V").unwrap();

    std::fs::write(game.join("RESOURCE.MAP"), [1u8; 40]).unwrap();
    std::fs::write(game.join("RESOURCE.000"), [2u8; 900]).unwrap();
    lib.scan(&roms, Scope::All).unwrap();
    let rows = lib.library_view().unwrap().rows;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].title, "King's Quest V");
    assert_eq!(rows[0].status, RowStatus::ByYou);
    assert_eq!(rows[0].system_name.as_deref(), Some("ScummVM"), "{rows:?}");
}

fn program(bin: &Path, name: &str, log: &Path, body: &str) {
    std::fs::create_dir_all(bin).unwrap();
    let p = bin.join(name);
    std::fs::write(
        &p,
        format!("#!/bin/sh\necho \"$*\" >> '{}'\n{body}\n", log.display()),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn an_sci_game_in_a_zip_is_named_by_scummvm_once() {
    let tmp = tempfile::tempdir().unwrap();
    let home = Home::create(tmp.path()).unwrap();
    let roms = tmp.path().join("roms");
    std::fs::create_dir_all(&roms).unwrap();
    let mut z = zip::ZipWriter::new(std::fs::File::create(roms.join("kq5.zip")).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    for (name, len) in [
        ("KQ5/RESOURCE.MAP", 60),
        ("KQ5/RESOURCE.000", 3000),
        ("KQ5/SPEECH.AUD", 5000),
    ] {
        z.start_file(name, o).unwrap();
        z.write_all(&vec![7u8; len]).unwrap();
    }
    z.finish().unwrap();
    let list = tmp.path().join("list.dat");
    std::fs::write(
        &list,
        "scummvm (\n\tversion \"2.9.0\"\n)\n\ngame (\n\tname \"other\"\n\ttitle \"Other\"\n\trom ( name \"other.dat\" size 5 md5-5000 00000000000000000000000000000000 )\n)\n",
    )
    .unwrap();
    let (bin, log, seen) = (
        tmp.path().join("bin"),
        tmp.path().join("calls"),
        tmp.path().join("seen"),
    );
    program(
        &bin,
        "scummvm",
        &log,
        &format!(
            "case \"$1\" in\n--version) echo 'ScummVM 2.9.0' ;;\n--dump-all-detection-entries) cat '{}' ;;\n\
             --detect) p=\"${{3#--path=}}\"; ls -R \"$p\" >> '{}'; \
             if [ -f \"$p/KQ5/RESOURCE.MAP\" ]; then echo \"sci:kq5   King's Quest V (DOS/English)   $p/KQ5\"; fi ;;\nesac",
            list.display(),
            seen.display()
        ),
    );
    let env = Env {
        path: vec![bin.clone()],
        core_dirs: vec![],
        flatpak_dirs: vec![],
        ..Default::default()
    };
    let mut lib = Library::open(home.db()).unwrap();
    lib.save_settings(&Settings {
        staging_dir: Some(tmp.path().join("staging")),
        ..Settings::default()
    })
    .unwrap();
    let scan = lib
        .scan_folder_with_scummvm(&roms, None, &ScanOptions::default(), Some(&env), |_| {})
        .unwrap();
    let rows = lib.library_view().unwrap().rows;
    assert_eq!(rows.len(), 1, "{rows:?} {:?}", scan.lists);
    assert!(rows[0].title.starts_with("King's Quest V"), "{rows:?}");
    assert_eq!(rows[0].status, RowStatus::Detected);
    let seen = std::fs::read_to_string(&seen).unwrap();
    assert!(seen.contains("RESOURCE.000"), "{seen}");
    assert!(!seen.contains("SPEECH.AUD"), "only the engine's files: {seen}");
    let scratch: Vec<_> = std::fs::read_dir(tmp.path().join("staging"))
        .map(|d| d.flatten().collect())
        .unwrap_or_default();
    assert!(scratch.is_empty(), "the scratch folder goes: {scratch:?}");

    // Asked once.
    let detects = |log: &Path| {
        std::fs::read_to_string(log)
            .unwrap()
            .lines()
            .filter(|l| l.starts_with("--detect"))
            .count()
    };
    let before = detects(&log);
    lib.scan_folder_with_scummvm(&roms, None, &ScanOptions::default(), Some(&env), |_| {})
        .unwrap();
    assert_eq!(detects(&log), before, "not asked again");
    assert_eq!(lib.library_view().unwrap().rows.len(), 1);
}
