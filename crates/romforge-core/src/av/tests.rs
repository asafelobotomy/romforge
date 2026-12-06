use std::path::{Path, PathBuf};

use super::clamav::read;
use super::{State, chunks, owner, without};

#[test]
fn clamav_found_lines_name_the_file_and_the_threat() {
    let out = "/roms/a b: c.zip: Win.Test.EICAR_HDB-1 FOUND\n/roms/x.nes: Unix.Trojan.Foo FOUND\n";
    let v = read(Some(1), out, "");
    assert_eq!(v.state, State::Threat);
    assert_eq!(v.findings.len(), 2);
    assert_eq!(v.findings[0].path, Path::new("/roms/a b: c.zip"));
    assert_eq!(v.findings[0].threat, "Win.Test.EICAR_HDB-1");
    assert_eq!(v.detail, "Win.Test.EICAR_HDB-1, Unix.Trojan.Foo");
}

#[test]
fn clamav_clean_only_on_exit_0_and_errors_say_why() {
    assert_eq!(read(Some(0), "", "").state, State::Clean);
    let v = read(Some(2), "", "ERROR: Could not connect to clamd on LocalSocket\n");
    assert_eq!(v.state, State::Error);
    assert!(v.detail.contains("clamd"), "{}", v.detail);
    assert_eq!(read(None, "", "").state, State::Error);
}

#[test]
fn a_finding_inside_an_archive_belongs_to_the_archive() {
    let a = Path::new("/r/game.zip");
    let b = Path::new("/r/game.zip.bak");
    let files = [a, b];
    assert_eq!(owner(Path::new("/r/game.zip"), &files), Some(a));
    assert_eq!(owner(Path::new("/r/game.zip/x.exe"), &files), Some(a));
    assert_eq!(owner(Path::new("/r/game.zip!x.exe"), &files), Some(a));
    assert_eq!(owner(Path::new("/r/game.zip.bak"), &files), Some(b));
    assert_eq!(owner(Path::new("/r/other.zip"), &files), None);
}

#[test]
fn a_drop_without_its_flagged_files_keeps_the_rest() {
    let d = tempfile::tempdir().unwrap();
    let drop = d.path().join("drop");
    std::fs::create_dir_all(drop.join("sub")).unwrap();
    for f in ["a.bin", "bad.bin", "sub/c.bin"] {
        std::fs::write(drop.join(f), f).unwrap();
    }
    let single = d.path().join("single.bin");
    std::fs::write(&single, "x").unwrap();
    let held = [drop.join("bad.bin")];
    let got = without(&[drop.clone(), single.clone()], &held);
    assert_eq!(got, vec![drop.join("a.bin"), drop.join("sub"), single.clone()]);
    // Nothing held: the drop as it was.
    assert_eq!(without(std::slice::from_ref(&drop), &[]), vec![drop.clone()]);
    let all: Vec<PathBuf> = super::files_under(std::slice::from_ref(&drop));
    assert_eq!(all.len(), 3);
}

#[test]
fn runs_hold_a_few_gigabytes_or_a_short_command_line_and_at_least_one() {
    // 128 bytes a path with its separator: 1024 paths to a run.
    let files: Vec<PathBuf> = (0..2500)
        .map(|i| PathBuf::from(format!("/r/{i:0>124}")))
        .collect();
    let small = chunks(&files, |_| 1);
    assert_eq!(
        small.iter().map(|c| c.len()).collect::<Vec<_>>(),
        [1024, 1024, 452]
    );
    let big = chunks(&files[..5], |_| 3 << 30);
    assert_eq!(big.iter().map(|c| c.len()).collect::<Vec<_>>(), [1, 1, 1, 1, 1]);
    let mixed = chunks(&files[..4], |p| if p == files[1] { 5 << 30 } else { 1 << 30 });
    assert_eq!(mixed.iter().map(|c| c.len()).collect::<Vec<_>>(), [1, 1, 2]);
    assert!(chunks(&[], |_| 1).is_empty());
}
