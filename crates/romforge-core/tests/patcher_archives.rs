//! Patches packed together: a zip holding several patches offers each of
//! them, and a patch in a 7z is read like one in a zip. Always on copies
//! in temp folders.

use std::io::Write as _;
use std::path::Path;

use romforge_core::home::Home;
use romforge_core::{Library, Scope};

mod common;
use common::fixtures;
use common::patcher::*;

fn seven_z(path: &Path, files: &[(&str, Vec<u8>)]) {
    let mut sz = sevenz_rust2::ArchiveWriter::create(path).unwrap();
    sz.push_archive_entries(
        files
            .iter()
            .map(|(n, _)| sevenz_rust2::ArchiveEntry::new_file(n))
            .collect(),
        files
            .iter()
            .map(|(_, d)| sevenz_rust2::SourceReader::new(&d[..]))
            .collect(),
    )
    .unwrap();
    sz.finish().unwrap();
}

#[test]
fn every_patch_of_an_archive_is_offered() {
    let tmp = tempfile::tempdir().unwrap();
    let home = Home::create(tmp.path()).unwrap();
    let incoming = tmp.path().join("incoming");
    std::fs::create_dir_all(&incoming).unwrap();
    std::fs::copy(fixtures().join("roms/gb/Test GB.gb"), incoming.join("Test GB.gb")).unwrap();
    // Two patches and one readme naming the game.
    let mut z = zip::ZipWriter::new(std::fs::File::create(incoming.join("pack.zip")).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    z.start_file("easy.ips", o).unwrap();
    z.write_all(&ips(8, b"EASY")).unwrap();
    z.start_file("hard.ips", o).unwrap();
    z.write_all(&ips(8, b"HARD")).unwrap();
    z.start_file("readme.txt", o).unwrap();
    z.write_all(b"=====\n  Test GB  \n=====\nTwo difficulty hacks.\n")
        .unwrap();
    z.finish().unwrap();
    // One patch in a 7z, with its readme.
    seven_z(
        &incoming.join("turbo.7z"),
        &[
            ("turbo.ips", ips(8, b"FAST")),
            ("readme.txt", b"Test GB\nA speed hack.\n".to_vec()),
        ],
    );

    let mut lib = Library::open(home.db()).unwrap();
    lib.import_dat(fixtures().join("dats/gb.dat"), None).unwrap();
    lib.scan(&incoming, Scope::All).unwrap();
    let base = row_id(&lib, "Test GB");
    let d = lib.game_detail(&base).unwrap();
    let mut names: Vec<&str> = d.patches.iter().map(|p| p.name.as_str()).collect();
    names.sort();
    assert_eq!(names, ["easy.ips", "hard.ips", "turbo.ips"], "{:?}", d.patches);

    // Each of the zip's patches is its own: `pack.zip#hard.ips`.
    let hard = d.patches.iter().find(|p| p.name == "hard.ips").unwrap();
    assert!(
        hard.path.to_string_lossy().ends_with("pack.zip#hard.ips"),
        "{hard:?}"
    );
    let plan = lib.patch_plan(&base, &hard.path, None, None).unwrap();
    let done = lib.patch_apply(&plan).unwrap();
    let mut z = zip::ZipArchive::new(std::fs::File::open(&done.target).unwrap()).unwrap();
    let rom = z
        .file_names()
        .filter_map(|n| n.ok().map(|n| n.into_owned()))
        .find(|n| n.ends_with(".gb"))
        .unwrap();
    let mut out = Vec::new();
    std::io::Read::read_to_end(&mut z.by_name(&rom).unwrap(), &mut out).unwrap();
    assert_eq!(&out[8..12], b"HARD");

    let turbo = d.patches.iter().find(|p| p.name == "turbo.ips").unwrap();
    assert!(turbo.path.ends_with("turbo.7z"), "{turbo:?}");
    lib.patch_plan(&base, &turbo.path, None, None).unwrap();

    // The zip loses a patch: its row goes, the other stays.
    let mut z = zip::ZipWriter::new(std::fs::File::create(incoming.join("pack.zip")).unwrap());
    z.start_file("easy.ips", o).unwrap();
    z.write_all(&ips(8, b"EASY")).unwrap();
    z.start_file("readme.txt", o).unwrap();
    z.write_all(b"Test GB\n").unwrap();
    z.finish().unwrap();
    lib.scan(&incoming, Scope::All).unwrap();
    let d = lib.game_detail(&row_id(&lib, "Test GB")).unwrap();
    let names: Vec<&str> = d.patches.iter().map(|p| p.name.as_str()).collect();
    assert!(
        names.contains(&"easy.ips") && !names.contains(&"hard.ips"),
        "{names:?}"
    );
}
