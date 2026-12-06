use super::*;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

/// A stand-in `hauler`: saves its arguments, writes "ok" to the `--to` file,
/// runs `body` (shell), then exits with `code`.
fn fake(dir: &Path, body: &str, code: i32) -> String {
    let script = dir.join("hauler");
    let args = dir.join("args");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\nprintf ok > \"$4\"\n{body}\nexit {code}\n",
            args.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    script.to_string_lossy().into_owned()
}

#[test]
fn done_passes_headers_and_follows_progress() {
    let dir = tempfile::tempdir().unwrap();
    let prog = fake(
        dir.path(),
        r#"echo '{"event":"progress","received":2,"size":2,"speed":1}'"#,
        0,
    );
    let to = dir.path().join("core.so");
    let mut seen = vec![];
    let headers = [("Referer", "https://x/".to_string())];
    let out = fetch_with(prog, "https://h/core.so", &headers, &to, &mut |d, t| {
        seen.push((d, t));
        true
    });
    assert!(matches!(out, Some(Ok(()))));
    assert_eq!(seen, [(2, Some(2))]);
    let args = std::fs::read_to_string(dir.path().join("args")).unwrap();
    let args: Vec<&str> = args.lines().collect();
    assert_eq!(
        args[..],
        [
            "fetch",
            "https://h/core.so",
            "--to",
            to.to_str().unwrap(),
            "--from",
            "romforge",
            "--json",
            "--header",
            "Referer: https://x/"
        ]
    );
}

#[test]
fn exit_codes() {
    let dir = tempfile::tempdir().unwrap();
    let to = dir.path().join("f");
    let run = |body: &str, code| {
        fetch_with(
            fake(dir.path(), body, code),
            "https://h/f",
            &[],
            &to,
            &mut |_, _| true,
        )
    };
    assert!(run("", 2).is_none(), "not taken");
    assert!(matches!(run("", 3), Some(Err(Error::Cancelled))));
    match run(r#"echo '{"event":"failed","id":1,"error":"HTTP 404"}'"#, 1) {
        Some(Err(Error::Http(m))) => assert!(m.contains("HTTP 404"), "{m}"),
        other => panic!("{other:?}"),
    }
    assert!(
        fetch_with(
            "/definitely/not/hauler".into(),
            "https://h/f",
            &[],
            &to,
            &mut |_, _| true
        )
        .is_none()
    );
}

#[test]
fn stopping_ends_hauler_fetch() {
    let dir = tempfile::tempdir().unwrap();
    let prog = fake(
        dir.path(),
        r#"echo '{"event":"progress","received":1,"size":9,"speed":1}'; exec sleep 30"#,
        0,
    );
    let start = Instant::now();
    let out = fetch_with(prog, "https://h/f", &[], &dir.path().join("f"), &mut |_, _| false);
    assert!(matches!(out, Some(Err(Error::Cancelled))));
    assert!(start.elapsed() < Duration::from_secs(10));
}
