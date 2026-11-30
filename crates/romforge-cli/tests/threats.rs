//! `scan` names what the antivirus flagged; `threats` lists it and deals
//! with it. A fake `clamscan` stands in for ClamAV (no oysterAV).

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_romforge-cli"))
        .env("ROMFORGE_DB", dir.join("r.db"))
        .env("ROMFORGE_OYST_CLI", dir.join("no-oyst-cli"))
        .env("ROMFORGE_CLAMDSCAN", "")
        .env("ROMFORGE_CLAMSCAN", dir.join("clamscan"))
        .args(args)
        .output()
        .unwrap()
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn a_flagged_file_is_named_after_the_scan_and_can_be_quarantined() {
    let d = tempfile::tempdir().unwrap();
    let scanner = d.path().join("clamscan");
    std::fs::write(
        &scanner,
        "#!/bin/sh\ncode=0\nfor a in \"$@\"; do case \"$a\" in *evil*) echo \"$a: Unix.Test.Evil FOUND\"; code=1;; esac; done\nexit $code\n",
    )
    .unwrap();
    std::fs::set_permissions(&scanner, std::fs::Permissions::from_mode(0o755)).unwrap();
    let roms = d.path().join("roms");
    std::fs::create_dir(&roms).unwrap();
    std::fs::write(roms.join("fine.nes"), b"NES\x1a fine").unwrap();
    let evil = roms.join("evil.nes");
    std::fs::write(&evil, b"NES\x1a evil").unwrap();

    let out = run(d.path(), &["scan", "--quiet", roms.to_str().unwrap()]);
    assert!(out.status.success(), "{}", text(&out));
    let t = text(&out);
    assert!(t.contains("THREATS: 1 file(s) flagged, held out"), "{t}");
    assert!(t.contains("Unix.Test.Evil") && t.contains("evil.nes"), "{t}");

    let out = run(d.path(), &["threats", "--json"]);
    let list: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(list[0]["state"], "held");
    let id = list[0]["id"].to_string();

    let out = run(d.path(), &["threats", "quarantine", &id]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("quarantined"), "{}", text(&out));
    assert!(!evil.exists());
    assert!(d.path().join(".romforge-quarantine").is_dir());
}
