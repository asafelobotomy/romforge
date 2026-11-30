use super::*;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;

#[test]
fn status_lines_as_uqpad_sends_them() {
    // uqpad today: romforge holds the pad, so it is a game and uqpad stands back.
    let game = r#"{"ok":true,"paused":true,"why":"game","game":"romforge","pads":["Xbox"],"enabled":true,"osk":false}"#;
    assert_eq!(
        read_status(game),
        Some(State {
            open: false,
            drives: false
        })
    );
    // A uQ that lends the controller to its keyboard over a game.
    let lends = r#"{"ok":true,"paused":true,"why":"game","pads":["Xbox"],"enabled":true,"osk":true,"osk_in_games":true}"#;
    assert_eq!(
        read_status(lends),
        Some(State {
            open: true,
            drives: true
        })
    );
    // Driving the desktop now.
    let running = r#"{"ok":true,"paused":false,"why":null,"pads":["Xbox"],"enabled":true,"osk":false}"#;
    assert_eq!(
        read_status(running),
        Some(State {
            open: false,
            drives: true
        })
    );
}

#[test]
fn no_pad_or_switched_off_never_drives() {
    let none = r#"{"ok":true,"paused":false,"pads":[],"enabled":true,"osk":true}"#;
    assert_eq!(
        read_status(none),
        Some(State {
            open: true,
            drives: false
        })
    );
    let off = r#"{"ok":true,"paused":true,"why":"off","pads":["Xbox"],"enabled":false,"osk_in_games":true}"#;
    assert_eq!(
        read_status(off),
        Some(State {
            open: false,
            drives: false
        })
    );
}

#[test]
fn errors_and_junk_are_no_answer() {
    for line in [
        "",
        "not json",
        "[]",
        r#"{"ok":false,"error":"no"}"#,
        r#"{"paused":false}"#,
        r#"{"ok":"yes"}"#,
    ] {
        assert_eq!(read_status(line), None, "{line}");
    }
}

/// A stand-in `uqpad` answering every line with `reply`, and the lines it got.
fn fake_uqpad(dir: &Path, reply: &'static str) -> (PathBuf, std::thread::JoinHandle<Vec<String>>) {
    let path = dir.join("uqpad.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let seen = std::thread::spawn(move || {
        let mut got = Vec::new();
        for _ in 0..2 {
            let (s, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&s).read_line(&mut line).unwrap();
            got.push(line.trim().to_string());
            (&s).write_all(format!("{reply}\n").as_bytes()).unwrap();
        }
        got
    });
    (path, seen)
}

/// A stand-in `uqctl` that writes its arguments to `args` and exits `code`.
fn fake_uqctl(dir: &Path, code: i32) -> PathBuf {
    let path = dir.join("uqctl");
    let log = dir.join("args");
    std::fs::write(
        &path,
        format!(
            "#!/bin/sh\necho \"$@\" >> '{}'\necho 'shell gone' >&2\nexit {code}\n",
            log.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[test]
fn asks_the_socket_and_runs_uqctl() {
    let dir = tempfile::tempdir().unwrap();
    let (sock, seen) = fake_uqpad(
        dir.path(),
        r#"{"ok":true,"paused":true,"pads":["Pad"],"enabled":true,"osk":true,"osk_in_games":true}"#,
    );
    let osk = Osk::at(&sock, fake_uqctl(dir.path(), 0));
    assert_eq!(
        osk.state(),
        Some(State {
            open: true,
            drives: true
        })
    );
    assert_eq!(osk.state().map(|s| s.open), Some(true));
    assert_eq!(seen.join().unwrap(), vec![r#"{"cmd":"status"}"#; 2]);
    osk.show(true).unwrap();
    osk.show(false).unwrap();
    let mut args = String::new();
    std::fs::File::open(dir.path().join("args"))
        .unwrap()
        .read_to_string(&mut args)
        .unwrap();
    assert_eq!(args, "osk show\nosk hide\n");
}

#[test]
fn a_failing_uqctl_says_why_and_a_missing_socket_is_none() {
    let dir = tempfile::tempdir().unwrap();
    let osk = Osk::at(dir.path().join("none.sock"), fake_uqctl(dir.path(), 1));
    assert_eq!(osk.state(), None);
    assert_eq!(osk.show(true), Err("shell gone".into()));
    let gone = Osk::at(dir.path().join("none.sock"), dir.path().join("no-uqctl"));
    assert!(gone.show(true).unwrap_err().starts_with("couldn't run uqctl"));
}
