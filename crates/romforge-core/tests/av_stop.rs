//! A library's first malware check is long: Stop stops it, and what it
//! already looked at is kept, so the next scan asks only about the rest.
//! A fake `oyst-cli` stands in for oysterAV (own test binary: it sets
//! environment variables).

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use romforge_core::job::Cancel;
use romforge_core::{Error, Library, ScanOptions, Scope};

/// An `oyst-cli` that finds everything clean, noting how many files each
/// scan is given in `log`.
fn fake_oyst(dir: &Path, log: &Path) -> std::path::PathBuf {
    let p = dir.join("oyst-cli");
    let body = format!(
        "#!/bin/sh\nif [ \"$1\" = job ]; then exit 0; fi\nshift 2\necho $# >> '{}'\n\
         echo '{{\"event\":\"progress\",\"stage\":\"clamav\",\"percent\":50}}'\n\
         echo '{{\"event\":\"result\",\"clean\":true,\"findings\":[],\"pack_errors\":[]}}'\n",
        log.display()
    );
    std::fs::write(&p, body).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

#[test]
fn a_stopped_check_keeps_what_it_looked_at() {
    let d = tempfile::tempdir().unwrap();
    let log = d.path().join("asked.log");
    // SAFETY: the only test in this binary, so no other thread reads the environment.
    unsafe { std::env::set_var("ROMFORGE_OYST_CLI", fake_oyst(d.path(), &log)) };
    let roms = d.path().join("roms");
    std::fs::create_dir(&roms).unwrap();
    // A run takes at most 128 KiB of paths on the command line: long
    // names, all of one length, so one more file than fits makes two runs.
    let name = |i: usize| format!("game {i:0>240}.nes");
    let per = (128 << 10) / (roms.join(name(0)).as_os_str().len() + 1);
    for i in 0..=per {
        std::fs::write(roms.join(name(i)), format!("NES\x1a{i}")).unwrap();
    }
    let mut lib = Library::open(d.path().join("romforge.db")).unwrap();
    let cancel = Cancel::new();
    let opts = ScanOptions {
        cancel: cancel.clone(),
        ..ScanOptions::default()
    };
    let mut steps = Vec::new();
    let stopped = lib.scan_with(&roms, Scope::All, &opts, |p| {
        if p.av_total > 0 {
            steps.push(p.av_done);
            if p.av_done >= per {
                cancel.cancel();
            }
        }
    });
    assert!(matches!(stopped, Err(Error::Cancelled)), "{stopped:?}");
    // Halfway through the first run (oysterAV said 50%), then its end.
    assert_eq!(&steps[..2], [per / 2, per]);

    let again = lib.scan(&roms, Scope::All).unwrap();
    let asked: Vec<String> = std::fs::read_to_string(&log)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(asked.first(), Some(&per.to_string()));
    assert_eq!(
        asked.last().map(String::as_str),
        Some("1"),
        "only the file not looked at: {asked:?}"
    );
    assert_eq!(again.antivirus.map(|a| a.checked), Some(1));
}
