use std::path::{Path, PathBuf};

use super::*;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rar")
        .join(name)
}

/// The fixtures' `Pattern.bin` (made once with RARLAB's `rar`).
fn pattern() -> Vec<u8> {
    (0..8192u32)
        .map(|i| (((i * 31) ^ (i >> 7)) % 251) as u8)
        .collect()
}

fn notes() -> Vec<u8> {
    (0..150)
        .map(|i| format!("line {i} of the romforge fixture text\n"))
        .collect::<String>()
        .into_bytes()
}

fn all(path: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    for_each(
        path,
        |_, _| true,
        |name, _, r| {
            let mut d = Vec::new();
            r.read_to_end(&mut d)?;
            out.push((name.to_owned(), d));
            Ok(true)
        },
    )
    .unwrap();
    out
}

#[test]
fn rar4_and_rar5_members_read_as_they_went_in() {
    let gb = std::fs::read(fixture("../roms/gb/Test GB.gb")).unwrap();
    for f in ["rar5.rar", "rar4.rar"] {
        let got = all(&fixture(f));
        assert_eq!(
            got,
            [
                ("Test GB.gb".into(), gb.clone()),
                ("Pattern.bin".into(), pattern())
            ],
            "{f}"
        );
    }
}

/// A solid archive is one stream: a member left out is still decoded for
/// the ones after it. RAR 4's text member is PPMd.
#[test]
fn solid_archives_hand_on_only_the_wanted_members() {
    for f in ["solid5.rar", "solid4.rar"] {
        let mut got = Vec::new();
        for_each(
            &fixture(f),
            |n, _| n == "Notes.txt",
            |n, _, r| {
                let mut d = Vec::new();
                r.read_to_end(&mut d)?;
                got.push((n.to_owned(), d));
                Ok(true)
            },
        )
        .unwrap();
        assert_eq!(got, [("Notes.txt".to_owned(), notes())], "{f}");
    }
}

#[test]
fn a_volume_set_reads_from_its_first_volume() {
    for f in ["vol5.part1.rar", "vol4.rar"] {
        assert_eq!(all(&fixture(f)), [("Pattern.bin".into(), pattern())], "{f}");
    }
    for later in ["vol5.part2.rar", "vol4.r00", "x.part02.rar", "x.s01"] {
        assert!(is_later_volume(Path::new(later)), "{later}");
    }
    for first in [
        "vol5.part1.rar",
        "vol5.part001.rar",
        "vol4.rar",
        "Game.rar",
        "Game.part.rar",
    ] {
        assert!(!is_later_volume(Path::new(first)), "{first}");
    }
}

#[test]
fn an_encrypted_archive_is_an_error_saying_so() {
    let e = entries(&fixture("encrypted.rar")).unwrap_err().to_string();
    assert!(e.contains("password"), "{e}");
}

#[test]
fn one_member_is_read_up_to_a_cap() {
    let p = fixture("patches.rar");
    assert_eq!(
        entries(&p).unwrap(),
        [("djw.xdelta".to_owned(), 665), ("fgk.xdelta".to_owned(), 328)]
    );
    let djw = std::fs::read(fixture("../patches/djw.xdelta")).unwrap();
    assert_eq!(read_member(&p, "djw.xdelta", 1 << 20).unwrap(), Some(djw));
    assert_eq!(read_member(&p, "djw.xdelta", 100).unwrap(), None);
    assert_eq!(read_member(&p, "nope", 1 << 20).unwrap(), None);
}

/// Stopping part-way (`got` says no more) ends the decoding cleanly.
#[test]
fn stopping_after_one_member_is_no_error() {
    let mut seen = 0;
    for_each(
        &fixture("solid5.rar"),
        |_, _| true,
        |_, _, _| {
            seen += 1;
            Ok(false)
        },
    )
    .unwrap();
    assert_eq!(seen, 1);
}

/// A damaged member is an error, never a short member that would hash as
/// something else.
#[test]
fn a_damaged_archive_is_an_error() {
    let t = tempfile::tempdir().unwrap();
    let mut d = std::fs::read(fixture("rar5.rar")).unwrap();
    let n = d.len();
    d[n - 200] ^= 0x55;
    let p = t.path().join("bad.rar");
    std::fs::write(&p, d).unwrap();
    let mut whole = Vec::new();
    let r = for_each(
        &p,
        |n, _| n == "Pattern.bin",
        |_, _, r| {
            let mut d = Vec::new();
            if r.read_to_end(&mut d).is_ok() {
                whole.push(d);
            }
            Ok(true)
        },
    );
    assert!(r.is_err() || whole.iter().all(|d| *d == pattern()), "{r:?}");
}

#[test]
fn a_set_s_volumes_are_found_by_their_names() {
    assert_eq!(
        volumes(&fixture("vol5.part1.rar")),
        [fixture("vol5.part1.rar"), fixture("vol5.part2.rar")]
    );
    assert_eq!(
        volumes(&fixture("vol4.rar")),
        [fixture("vol4.rar"), fixture("vol4.r00")]
    );
    assert_eq!(volumes(&fixture("rar5.rar")), [fixture("rar5.rar")]);
    let t = tempfile::tempdir().unwrap();
    let names = ["G.RAR", "G.R00", "G.R01", "G.R03"];
    for n in names {
        std::fs::write(t.path().join(n), b"").unwrap();
    }
    let found: Vec<_> = volumes(&t.path().join("G.RAR"))
        .into_iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(found, names[..3], "up to the first missing one");
}
