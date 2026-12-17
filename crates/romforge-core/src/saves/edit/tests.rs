use super::*;
use crate::home::Home;
use crate::saves::console::gc::tests::gci;
use crate::saves::console::ps1;
use crate::saves::console::ps1::tests::mcs;

struct Set {
    _t: tempfile::TempDir,
    home: Home,
    conn: rusqlite::Connection,
}

fn set() -> Set {
    let t = tempfile::tempdir().unwrap();
    let home = Home::create(&t.path().join("parent")).unwrap();
    Set {
        _t: t,
        home,
        conn: crate::db::open_in_memory().unwrap(),
    }
}

fn run(s: &Set, system: &str, a: &Action) -> i64 {
    let (change, says) = prepare(&s.home.saves(), a).unwrap();
    journal::apply(&s.conn, &s.home, system, &change, &says).unwrap()
}

#[test]
fn ps1_copy_delete_import_and_undo() {
    let s = set();
    let dir = s.home.saves().join("PlayStation");
    std::fs::create_dir_all(&dir).unwrap();
    let (a, _) = ps1::Card::blank().import(&mcs("BASLUS-00892FF7", 2)).unwrap();
    std::fs::write(dir.join("a.mcd"), &a.body).unwrap();
    std::fs::write(dir.join("b.mcd"), ps1::Card::blank().body).unwrap();
    let card = |n: &str| ps1::Card::read(&std::fs::read(dir.join(n)).unwrap()).unwrap();

    let copy = Action::Copy {
        from: dir.join("a.mcd"),
        id: "0".into(),
        to: dir.join("b.mcd"),
    };
    assert_eq!(plan(&s.home.saves(), &copy).problem, None);
    run(&s, "PlayStation", &copy);
    assert_eq!(card("b.mcd").saves()[0].name, "BASLUS-00892FF7");
    // The card it replaced is in the trash; nothing is left half-written.
    assert!(
        std::fs::read_dir(&dir)
            .unwrap()
            .all(|e| !e.unwrap().file_name().to_string_lossy().contains("part"))
    );
    // Copying again: the same name is there.
    assert!(
        plan(&s.home.saves(), &copy)
            .problem
            .unwrap()
            .contains("same name")
    );

    run(
        &s,
        "PlayStation",
        &Action::Delete {
            card: dir.join("a.mcd"),
            id: "0".into(),
        },
    );
    assert!(card("a.mcd").saves().is_empty());
    assert_eq!(
        journal::last(&s.conn, "playstation").as_deref(),
        Some("Delete the save from a.mcd")
    );
    journal::undo(&s.conn, &s.home, "PlayStation").unwrap();
    assert_eq!(card("a.mcd").saves().len(), 1);
    journal::undo(&s.conn, &s.home, "PlayStation").unwrap();
    assert!(card("b.mcd").saves().is_empty());
    assert!(journal::undo(&s.conn, &s.home, "PlayStation").is_err());

    // Export to a file, import it back.
    let out = s.home.root().join("out.mcs");
    export(&dir.join("a.mcd"), "0", &out).unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), mcs("BASLUS-00892FF7", 2));
    run(
        &s,
        "PlayStation",
        &Action::Import {
            file: out,
            card: dir.join("b.mcd"),
        },
    );
    assert_eq!(card("b.mcd").saves().len(), 1);
}

#[test]
fn gamecube_folders_take_gcis_and_delete_to_the_trash() {
    let s = set();
    let gc = s.home.saves().join("GameCube");
    for r in ["USA", "EUR"] {
        std::fs::create_dir_all(gc.join(r)).unwrap();
    }
    std::fs::write(gc.join("USA/01-GALE-x.gci"), gci(b"GALE", "x")).unwrap();
    let copy = Action::Copy {
        from: gc.join("USA"),
        id: "01-GALE-x.gci".into(),
        to: gc.join("EUR"),
    };
    run(&s, "GameCube", &copy);
    assert_eq!(
        std::fs::read(gc.join("EUR/01-GALE-x.gci")).unwrap(),
        gci(b"GALE", "x")
    );
    assert!(plan(&s.home.saves(), &copy).problem.unwrap().contains("already"));
    run(
        &s,
        "GameCube",
        &Action::Delete {
            card: gc.join("USA"),
            id: "01-GALE-x.gci".into(),
        },
    );
    assert!(!gc.join("USA/01-GALE-x.gci").exists());
    journal::undo(&s.conn, &s.home, "GameCube").unwrap();
    assert!(gc.join("USA/01-GALE-x.gci").exists());
    // A path for a name is refused.
    let sneaky = Action::Delete {
        card: gc.join("USA"),
        id: "../EUR/01-GALE-x.gci".into(),
    };
    assert!(plan(&s.home.saves(), &sneaky).problem.is_some());
}

#[test]
fn nothing_outside_saves_is_changed_and_folders_export_as_zips() {
    let s = set();
    let outside = s.home.root().join("elsewhere.mcd");
    std::fs::write(&outside, ps1::Card::blank().body).unwrap();
    let a = Action::Delete {
        card: outside,
        id: "0".into(),
    };
    assert!(
        plan(&s.home.saves(), &a)
            .problem
            .unwrap()
            .contains("Saves folder")
    );

    let psp = s.home.saves().join("PSP");
    std::fs::create_dir_all(psp.join("ULUS10041DATA00")).unwrap();
    std::fs::write(psp.join("ULUS10041DATA00/DATA.BIN"), b"data").unwrap();
    let zip = s.home.root().join("save.zip");
    export(&psp, "ULUS10041DATA00", &zip).unwrap();
    let mut z = zip::ZipArchive::new(std::fs::File::open(&zip).unwrap()).unwrap();
    assert_eq!(z.by_index(0).unwrap().name().unwrap(), "ULUS10041DATA00/DATA.BIN");
    run(
        &s,
        "PSP",
        &Action::Delete {
            card: psp.clone(),
            id: "ULUS10041DATA00".into(),
        },
    );
    assert!(!psp.join("ULUS10041DATA00").exists());
}

#[test]
fn ps2_cards_copy_delete_and_undo() {
    use crate::saves::console::ps2::{self, tests::card_bytes};
    let s = set();
    let dir = s.home.saves().join("PlayStation 2");
    std::fs::create_dir_all(&dir).unwrap();
    let full = card_bytes(true);
    let empty = ps2::Card::read(full.clone())
        .unwrap()
        .delete("BASLUS-20062GT4")
        .unwrap();
    std::fs::write(dir.join("a.ps2"), &full).unwrap();
    std::fs::write(dir.join("b.ps2"), empty.bytes()).unwrap();
    let names = |n: &str| -> Vec<String> {
        let card = ps2::Card::read(std::fs::read(dir.join(n)).unwrap()).unwrap();
        card.saves().into_iter().map(|s| s.folder.name).collect()
    };
    let copy = Action::Copy {
        from: dir.join("a.ps2"),
        id: "BASLUS-20062GT4".into(),
        to: dir.join("b.ps2"),
    };
    assert_eq!(plan(&s.home.saves(), &copy).problem, None);
    run(&s, "PlayStation 2", &copy);
    assert_eq!(names("b.ps2"), ["BASLUS-20062GT4"]);
    let a = ps2::Card::read(full).unwrap();
    let b = ps2::Card::read(std::fs::read(dir.join("b.ps2")).unwrap()).unwrap();
    assert_eq!(b.export_psu("BASLUS-20062GT4"), a.export_psu("BASLUS-20062GT4"));
    assert!(plan(&s.home.saves(), &copy).problem.is_some());

    let delete = Action::Delete {
        card: dir.join("a.ps2"),
        id: "BASLUS-20062GT4".into(),
    };
    run(&s, "PlayStation 2", &delete);
    assert!(names("a.ps2").is_empty());
    journal::undo(&s.conn, &s.home, "PlayStation 2").unwrap();
    assert_eq!(names("a.ps2"), ["BASLUS-20062GT4"]);
}

#[test]
fn raw_gamecube_cards_take_and_lose_saves() {
    use crate::saves::console::gc::{raw::Raw, write::blank};
    let s = set();
    let gc = s.home.saves().join("GameCube");
    std::fs::create_dir_all(gc.join("USA")).unwrap();
    std::fs::write(gc.join("USA/01-GALE-x.gci"), gci(b"GALE", "x")).unwrap();
    std::fs::write(gc.join("MemoryCardA.USA.raw"), blank(4)).unwrap();
    let saves = || {
        Raw::read(&std::fs::read(gc.join("MemoryCardA.USA.raw")).unwrap())
            .unwrap()
            .saves
            .len()
    };
    run(
        &s,
        "GameCube",
        &Action::Copy {
            from: gc.join("USA"),
            id: "01-GALE-x.gci".into(),
            to: gc.join("MemoryCardA.USA.raw"),
        },
    );
    assert_eq!(saves(), 1);
    // And back out into another folder, the same bytes.
    std::fs::create_dir_all(gc.join("EUR")).unwrap();
    run(
        &s,
        "GameCube",
        &Action::Copy {
            from: gc.join("MemoryCardA.USA.raw"),
            id: "0".into(),
            to: gc.join("EUR"),
        },
    );
    let out: Vec<_> = std::fs::read_dir(gc.join("EUR"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    // The same save; only the block it starts at (0x36) is the raw card's.
    let (back, made) = (std::fs::read(&out[0]).unwrap(), gci(b"GALE", "x"));
    assert_eq!((&back[..0x36], &back[0x38..]), (&made[..0x36], &made[0x38..]));
    run(
        &s,
        "GameCube",
        &Action::Delete {
            card: gc.join("MemoryCardA.USA.raw"),
            id: "0".into(),
        },
    );
    assert_eq!(saves(), 0);
    journal::undo(&s.conn, &s.home, "GameCube").unwrap();
    assert_eq!(saves(), 1);
}
