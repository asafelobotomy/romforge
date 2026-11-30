//! Files a scan sees for the first time go past the antivirus; a flagged
//! one is held out of the library until the user picks what to do. A fake
//! `clamscan` stands in for ClamAV (own test binary: it sets environment
//! variables).

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use romforge_core::{Library, Scope};

fn fixtures() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// A `clamscan` that flags every file with `evil` in its name and notes
/// each file it is asked about in `log`.
fn fake_clamscan(dir: &Path, log: &Path) -> std::path::PathBuf {
    let p = dir.join("clamscan");
    let body = format!(
        "#!/bin/sh\ncode=0\nfor a in \"$@\"; do\n  case \"$a\" in --*) continue;; esac\n  \
         echo \"$a\" >> '{}'\n  case \"$a\" in *evil*) echo \"$a: Unix.Test.Evil FOUND\"; code=1;; esac\ndone\nexit $code\n",
        log.display()
    );
    std::fs::write(&p, body).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

fn library_paths(lib: &Library, root: &Path) -> Vec<String> {
    lib.files_under(root)
        .unwrap()
        .iter()
        .map(|f| f.display_path())
        .collect()
}

fn lines(log: &Path) -> usize {
    std::fs::read_to_string(log).map_or(0, |s| s.lines().count())
}

#[test]
fn a_flagged_file_is_held_quarantined_restored_and_allowed() {
    let d = tempfile::tempdir().unwrap();
    let log = d.path().join("asked.log");
    let cli = fake_clamscan(d.path(), &log);
    // SAFETY: the only test in this binary, so no other thread reads the environment.
    unsafe {
        std::env::set_var("ROMFORGE_OYST_CLI", d.path().join("no-oyst-cli"));
        std::env::set_var("ROMFORGE_CLAMDSCAN", "");
        std::env::set_var("ROMFORGE_CLAMSCAN", &cli);
    }
    let roms = d.path().join("roms");
    std::fs::create_dir(&roms).unwrap();
    let good = roms.join("Test NES (iNES).nes");
    std::fs::copy(fixtures().join("roms/nes/Test NES (iNES).nes"), &good).unwrap();
    let evil = roms.join("evil.nes");
    std::fs::write(&evil, b"NES\x1a not really").unwrap();

    let mut lib = Library::open(d.path().join("romforge.db")).unwrap();
    lib.import_dat(fixtures().join("dats/nes.dat"), None).unwrap();
    let report = lib.scan(&roms, Scope::All).unwrap();
    let av = report.antivirus.expect("the antivirus looked");
    assert_eq!(av.engine.as_deref(), Some("ClamAV"));
    assert_eq!(av.checked, 2);
    assert_eq!(av.threats.len(), 1);
    assert_eq!(av.threats[0].path, evil);
    assert_eq!(av.threats[0].threat, "Unix.Test.Evil");
    assert_eq!(av.threats[0].state, "held");
    let kept = library_paths(&lib, &roms);
    assert!(kept.iter().any(|p| p.ends_with("(iNES).nes")), "{kept:?}");
    assert!(!kept.iter().any(|p| p.contains("evil")), "held out: {kept:?}");

    // Known now: the next scan asks the antivirus about nothing.
    let asked = lines(&log);
    let report = lib.scan(&roms, Scope::All).unwrap();
    assert_eq!(lines(&log), asked);
    let av = report.antivirus.expect("the held file is still named");
    assert_eq!((av.checked, av.threats.len()), (0, 1));
    assert!(!library_paths(&lib, &roms).iter().any(|p| p.contains("evil")));

    // Quarantine moves it into the RomForge-less library's own folder.
    let id = av.threats[0].id;
    let t = lib.threat_action(id, "quarantine").unwrap();
    assert_eq!(t.state, "quarantined");
    assert!(!evil.exists());
    let vault = std::path::PathBuf::from(t.vault.clone().unwrap());
    assert!(
        vault.starts_with(d.path().join(".romforge-quarantine")),
        "{vault:?}"
    );
    assert_eq!(lib.threats(false).unwrap().len(), 1);
    assert!(
        lib.threat_action(id, "allow").is_err(),
        "quarantined, not waiting"
    );

    // Restore puts it back, held again; allow lets the next scan add it.
    let t = lib.threat_action(id, "restore").unwrap();
    assert_eq!(t.state, "held");
    assert!(evil.exists() && !vault.exists());
    lib.threat_action(id, "allow").unwrap();
    lib.scan(&roms, Scope::All).unwrap();
    assert!(library_paths(&lib, &roms).iter().any(|p| p.contains("evil")));
    assert!(lib.threats(false).unwrap().is_empty());

    // Delete only from quarantine.
    assert!(lib.threat_action(id, "delete").is_err());

    // Warn: a flagged file is let in, and named.
    let mut s = lib.settings().unwrap();
    s.scan_imports = "warn".into();
    lib.save_settings(&s).unwrap();
    let evil2 = roms.join("evil2.nes");
    std::fs::write(&evil2, b"NES\x1a also not").unwrap();
    let av = lib.scan(&roms, Scope::All).unwrap().antivirus.unwrap();
    assert_eq!(av.threats.len(), 1);
    assert_eq!(av.threats[0].state, "warned");
    assert!(library_paths(&lib, &roms).iter().any(|p| p.contains("evil2")));

    // Off: nothing is asked.
    s.scan_imports = "off".into();
    lib.save_settings(&s).unwrap();
    std::fs::write(roms.join("evil3.nes"), b"NES\x1a third").unwrap();
    let asked = lines(&log);
    assert!(lib.scan(&roms, Scope::All).unwrap().antivirus.is_none());
    assert_eq!(lines(&log), asked);
}
