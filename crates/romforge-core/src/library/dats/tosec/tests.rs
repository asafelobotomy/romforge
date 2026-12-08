use super::*;
use crate::job::{Cancel, watching};
use crate::systems;

const OLD: &str = "https://www.tosecdev.org/downloads/category/58?download=1";
const NEW: &str = "https://www.tosecdev.org/downloads/category/59?download=2";

fn dat(name: &str, game: &str, serial: &str) -> String {
    format!(
        r#"<datafile><header><name>{name}</name></header><game name="{game}"><serial>{serial}</serial><rom name="{game}.gb" size="1" crc="0000000{}"/></game></datafile>"#,
        game.len() % 10
    )
}

fn gb(kind: &str) -> fetch::DatBytes {
    fetch::DatBytes {
        member: Some(format!("TOSEC/Nintendo Game Boy - {kind} (TOSEC-v2).dat")),
        bytes: dat(&format!("Nintendo Game Boy - {kind}"), kind, "DMG-EEEE").into_bytes(),
    }
}

fn dat_count(lib: &Library) -> i64 {
    lib.conn
        .query_row("SELECT count(*) FROM dats", [], |r| r.get(0))
        .unwrap()
}

/// Once a TOSEC release is in, a DAT it no longer has goes (and its
/// serials); another system's TOSEC DATs stay.
#[test]
fn older_tosec_dats_go() {
    let mut lib = Library::open_in_memory().unwrap();
    let demos = lib
        .import_dat_bytes(
            dat("Nintendo Game Boy - Demos", "Demos", "DMG-EEEE").as_bytes(),
            &format!("{OLD}#TOSEC/Nintendo Game Boy - Demos (TOSEC-v1).dat"),
            Some("Game Boy"),
        )
        .unwrap();
    // A folder scoped to the DAT that goes.
    lib.conn
        .execute(
            "INSERT INTO scan_roots (path, dat_id, scanned_at) VALUES ('/demos', ?1, 'now')",
            [demos.dat_id],
        )
        .unwrap();
    lib.import_dat_bytes(
        &gb("Games").bytes,
        &format!("{NEW}#TOSEC/Nintendo Game Boy - Games (TOSEC-v2).dat"),
        Some("Game Boy"),
    )
    .unwrap();
    lib.import_dat_bytes(
        dat("Nintendo Game Boy Color - Games", "Color", "CGB-FFFF").as_bytes(),
        &format!("{OLD}#TOSEC/Nintendo Game Boy Color - Games (TOSEC-v1).dat"),
        Some("Game Boy Color"),
    )
    .unwrap();
    assert_eq!(
        forget_older_tosec(&mut lib.conn, NEW, "Nintendo Game Boy").unwrap(),
        1
    );
    let names: Vec<String> = lib.summary().unwrap().dats.into_iter().map(|d| d.name).collect();
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(!names.iter().any(|n| n.ends_with("Demos")), "{names:?}");
    let serials: Vec<String> = lib
        .conn
        .prepare("SELECT title FROM serials")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(!serials.iter().any(|t| t == "Demos"), "{serials:?}");
    // Its folder keeps the DAT's system as its scope, not all DATs.
    let scope: (Option<i64>, Option<i64>) = lib
        .conn
        .query_row(
            "SELECT system_id, dat_id FROM scan_roots WHERE path = '/demos'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(scope, (Some(systems::by_key("Game Boy").unwrap().id), None));
}

/// Stopped halfway, a release isn't taken as in: the next run goes on
/// from where it stopped, and only a finished run marks it.
#[test]
fn a_stopped_release_is_not_all_in_until_finished() {
    let mut lib = Library::open_in_memory().unwrap();
    let name = "Nintendo Game Boy";
    let dats = || vec![gb("Demos"), gb("Games"), gb("Homebrew")];
    let cancel = Cancel::new();
    let r = watching(&cancel, || {
        lib.import_tosec("Game Boy", name, NEW, dats(), &mut |i, _| {
            if i == 1 {
                cancel.cancel();
            }
        })
    });
    assert!(matches!(r, Err(Error::Cancelled)), "{r:?}");
    assert_eq!(dat_count(&lib), 1, "the DAT in before Stop stays");
    assert!(!all_in(&lib.conn, "Game Boy", name, NEW).unwrap(), "not all in");

    let mut seen = Vec::new();
    let done = lib
        .import_tosec("Game Boy", name, NEW, dats(), &mut |i, n| seen.push((i, n)))
        .unwrap();
    assert_eq!(done.len(), 2, "the first one passed over");
    assert_eq!(seen.last(), Some(&(3, 3)));
    assert_eq!(dat_count(&lib), 3);
    assert!(all_in(&lib.conn, "Game Boy", name, NEW).unwrap());
    assert!(
        !all_in(&lib.conn, "Game Boy", name, OLD).unwrap(),
        "another release"
    );
}

/// A library from before the marker: any DAT of the release in means
/// it is all in, as runs then couldn't stop halfway.
#[test]
fn without_a_marker_the_old_check_stands() {
    let mut lib = Library::open_in_memory().unwrap();
    let name = "Nintendo Game Boy";
    assert!(!all_in(&lib.conn, "Game Boy", name, NEW).unwrap());
    let d = gb("Games");
    lib.import_dat_bytes(
        &d.bytes,
        &format!("{NEW}#{}", d.member.unwrap()),
        Some("Game Boy"),
    )
    .unwrap();
    assert!(all_in(&lib.conn, "Game Boy", name, NEW).unwrap());
}
