//! A clone in a merged arcade set has no zip of its own: RetroArch's core
//! is given one named after the clone, beside its parent's, and finds the
//! ROMs there.
#![cfg(unix)]

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use romforge_core::launch::Env;
use romforge_core::{Library, Scope};

fn rom(name: &str, d: &[u8]) -> String {
    let x = romforge_core::hash::hash_stream(d, d.len() as u64).unwrap().raw;
    format!(
        "<rom name=\"{name}\" size=\"{}\" crc=\"{}\" sha1=\"{}\"/>",
        d.len(),
        x.crc32,
        x.sha1
    )
}

fn zip(path: &Path, members: &[(&str, &[u8])]) {
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, data) in members {
        z.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap();
}

#[test]
fn a_merged_clone_starts_in_retroarch_by_its_own_name() {
    let tmp = tempfile::tempdir().unwrap();
    let p1: Vec<u8> = (0..4096u32).map(|i| (i % 253) as u8).collect();
    let s1 = vec![7u8; 2048];
    let clone_p1: Vec<u8> = (0..4096u32).map(|i| (i % 241) as u8).collect();
    let dat = format!(
        r#"<?xml version="1.0"?>
<mame build="0.289 (mame0289)">
<machine name="mslug"><description>Metal Slug</description>{}{}</machine>
<machine name="mslugj" cloneof="mslug" romof="mslug"><description>Metal Slug (Japan)</description>{}</machine>
</mame>
"#,
        rom("201-p1.p1", &p1),
        rom("201-s1.s1", &s1),
        rom("201-p1j.p1", &clone_p1),
    );
    let dir = tmp.path().join("arcade");
    std::fs::create_dir_all(&dir).unwrap();
    // Merged: the clone's own ROM is in its parent's zip.
    zip(
        &dir.join("mslug.zip"),
        &[("201-p1.p1", &p1), ("201-s1.s1", &s1), ("201-p1j.p1", &clone_p1)],
    );
    let mut lib = Library::open_in_memory().unwrap();
    lib.import_dat_bytes(dat.as_bytes(), "mame -listxml (0.289)", Some("Arcade"))
        .unwrap();
    lib.scan(&dir, Scope::All).unwrap();
    let rows = lib.library_view().unwrap().rows;
    let row = |set: &str| {
        rows.iter()
            .find(|r| r.title == set)
            .unwrap_or_else(|| panic!("{set}: {rows:?}"))
    };

    let (bin, cores) = (tmp.path().join("bin"), tmp.path().join("cores"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&cores).unwrap();
    std::fs::write(bin.join("retroarch"), "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(bin.join("retroarch"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let core = cores.join(format!("mame_libretro.{}", std::env::consts::DLL_EXTENSION));
    std::fs::write(&core, b"").unwrap();
    let env = Env {
        path: vec![bin],
        core_dirs: vec![cores],
        flatpak_dirs: vec![],
        ..Default::default()
    };
    let dir = std::fs::canonicalize(&dir).unwrap();
    let spec = lib
        .launch_row(&env, &row("mslugj").id, Some("retroarch:mame"))
        .unwrap();
    assert_eq!(
        spec.args.last().unwrap(),
        &dir.join("mslugj.zip").display().to_string()
    );
    assert_eq!(spec.rom, dir.join("mslug.zip"), "the file that holds it");
    let spec = lib
        .launch_row(&env, &row("mslug").id, Some("retroarch:mame"))
        .unwrap();
    assert_eq!(
        spec.args.last().unwrap(),
        &dir.join("mslug.zip").display().to_string()
    );
}
