//! A game you have only translations or hacks of: the ROM you can play is
//! its main row, so Play starts it, or asks which when there are several.

use romforge_core::hash::hash_stream;
use romforge_core::view::{Derived, Relation, RowStatus};
use romforge_core::{Library, Scope};

/// A Game Boy DAT naming "Quest (Japan)" (not on disk) and the files in
/// `mods` (name, relation), each named a version of it.
fn library_of(mods: &[(&str, Relation)]) -> (tempfile::TempDir, Library) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("roms");
    std::fs::create_dir_all(&dir).unwrap();
    let data = vec![1u8; 2048];
    let h = hash_stream(&data[..], data.len() as u64).unwrap().raw;
    let dat = tmp.path().join("gb.dat");
    std::fs::write(
        &dat,
        format!(
            r#"<datafile><header><name>Nintendo - Game Boy</name></header>
            <game name="Quest (Japan)"><rom name="Quest (Japan).gb" size="{}" crc="{}" md5="{}" sha1="{}"/></game>
            </datafile>"#,
            h.size, h.crc32, h.md5, h.sha1
        ),
    )
    .unwrap();
    for (i, (name, _)) in mods.iter().enumerate() {
        std::fs::write(dir.join(format!("{name}.gb")), vec![50 + i as u8; 2048]).unwrap();
    }
    let mut lib = Library::open_in_memory().unwrap();
    lib.import_dat(&dat, None).unwrap();
    lib.scan(&dir, Scope::All).unwrap();
    for (name, relation) in mods {
        let id = lib
            .library_view()
            .unwrap()
            .rows
            .into_iter()
            .find(|r| r.title.starts_with(name))
            .unwrap_or_else(|| panic!("no {name}"))
            .id;
        let derived = Derived {
            relation: *relation,
            base: "Quest (Japan)".into(),
            tag: None,
        };
        lib.identify_derived(&id, "Game Boy", &derived).unwrap();
    }
    (tmp, lib)
}

#[test]
fn a_lone_translation_plays_as_the_game() {
    let (_tmp, lib) = library_of(&[("Quest (T-En)", Relation::Translation)]);
    let v = lib.library_view().unwrap();
    let mains: Vec<_> = v.rows.iter().filter(|r| r.main).collect();
    assert_eq!(mains.len(), 1, "{:#?}", v.rows);
    let main = mains[0];
    assert_eq!(main.status, RowStatus::Derivative, "{:#?}", v.rows);
    assert!(main.playable);
    assert!(v.rows.iter().all(|r| r.status != RowStatus::Missing));
    assert_eq!(
        lib.play_choice(&main.id).unwrap().run.as_deref(),
        Some(main.id.as_str())
    );
}

#[test]
fn several_versions_ask_until_one_is_kept() {
    let (_tmp, lib) = library_of(&[
        ("Quest (T-En)", Relation::Translation),
        ("Quest Hard Mode", Relation::Hack),
    ]);
    let v = lib.library_view().unwrap();
    let mains: Vec<_> = v.rows.iter().filter(|r| r.main).collect();
    assert_eq!(mains.len(), 1, "one game: {:#?}", v.rows);
    let main = mains[0];
    assert!(main.playable && main.status == RowStatus::Derivative);
    assert_eq!(main.versions, 2);
    assert!(v.rows.iter().all(|r| r.group == main.group));

    let c = lib.play_choice(&main.id).unwrap();
    assert_eq!(c.run, None, "asks which");
    assert_eq!(c.versions.len(), 2);
    assert_eq!(c.versions[0].id, main.id, "main version first");

    let hack = &c.versions[1].id;
    lib.set_always_run(&main.id, Some(hack)).unwrap();
    assert_eq!(lib.play_choice(&main.id).unwrap().run.as_ref(), Some(hack));
    lib.set_always_run(&main.id, None).unwrap();
    assert_eq!(lib.play_choice(&main.id).unwrap().run, None);
}
