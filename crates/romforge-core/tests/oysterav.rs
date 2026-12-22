//! A download is looked at before it is put in place (own test binary: it sets an environment variable).

use std::os::unix::fs::PermissionsExt;

use romforge_core::cheevos::guides;
use romforge_core::job::Cancel;
use romforge_core::manual::Kept;
use romforge_core::oysterav::check_download;

#[test]
fn a_download_is_kept_only_when_oysterav_says_clean() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("core.so");
    std::fs::write(&file, "x").unwrap();
    let cli = d.path().join("oyst");
    let set = |body: &str| {
        std::fs::write(&cli, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    // SAFETY: the only test in this binary, so no other thread reads the environment.
    unsafe { std::env::set_var("ROMFORGE_OYST_CLI", &cli) };

    set(r#"echo '{"event":"result","clean":true,"findings":[],"pack_errors":[]}'"#);
    assert!(check_download(&file, "core.so").is_ok());

    set(
        r#"echo '{"event":"result","clean":false,"findings":[{"path":"x","threat_name":"Bad.One"}],"pack_errors":[]}'; exit 1"#,
    );
    let e = check_download(&file, "core.so").unwrap_err().to_string();
    assert!(e.contains("Bad.One") && e.contains("not kept"), "{e}");

    // A manual: neither it nor its half-finished download stays.
    let (media, staging) = (d.path().join("Media"), d.path().join("staging"));
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    let to = Kept {
        media: &media,
        staging: &staging,
        scan: true,
    };
    let e = to.keep(&conn, "SNES", "G", b"%PDF-1.4", "Site").unwrap_err();
    assert!(e.to_string().contains("Bad.One"), "{e}");
    assert!(!media.exists());
    assert_eq!(std::fs::read_dir(&staging).unwrap().count(), 0);

    // A RetroAchievements guide saved for offline (its file: SHA1 of "Doom").
    let page = d
        .path()
        .join("retroachievements/guides")
        .join("b3e6719cf85f260b553ad7c1ff26e477f7df0797.md");
    std::fs::create_dir_all(page.parent().unwrap()).unwrap();
    std::fs::write(&page, "# Doom").unwrap();
    let save = |scan| guides::save(d.path(), "Doom", &[], scan, &Cancel::default(), &mut |_| {});
    assert!(save(false).is_ok());
    assert!(save(true).unwrap_err().to_string().contains("Bad.One"));
    assert!(!page.exists());

    set("echo broken >&2; exit 2");
    let e = check_download(&file, "core.so").unwrap_err().to_string();
    assert!(e.contains("could not be checked") && e.contains("broken"), "{e}");
}
