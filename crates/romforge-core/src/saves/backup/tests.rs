use super::*;

fn put(p: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

#[test]
fn times_name_the_copies() {
    assert_eq!(stamp(0), "1970-01-01T00-00-00Z");
    assert_eq!(stamp(1_761_404_400), "2025-10-25T15-00-00Z");
    assert_eq!(stamp(951_782_400), "2000-02-29T00-00-00Z");
}

#[test]
fn a_changed_save_gets_a_copy_and_old_ones_go() {
    let t = tempfile::tempdir().unwrap();
    let home = Home::create(&t.path().join("parent")).unwrap();
    let wii = home.emulator_config("dolphin").join("Wii");
    let save = Path::new("title/00010000/524d4745/data");
    put(&wii.join(save).join("banner.bin"), b"banner");
    put(&wii.join(save).join("rmg/save.dat"), b"one");
    put(
        &wii.join("title/00010000/48414141/content/00000000.app"),
        b"a channel, no save",
    );

    let done = run(&home, "dolphin", None, 100, KEEP).unwrap();
    assert_eq!((done.copied, done.same), (1, 0));
    let copies = home.saves().join("Wii/backup/dolphin").join(save);
    assert_eq!(
        std::fs::read(copies.join(stamp(100)).join("rmg/save.dat")).unwrap(),
        b"one"
    );

    // Unchanged: no new copy. Changed: one; past KEEP, the oldest go.
    assert_eq!(run(&home, "dolphin", None, 200, KEEP).unwrap().same, 1);
    for (i, now) in (300..300 + KEEP as u64 + 1).enumerate() {
        put(&wii.join(save).join("rmg/save.dat"), format!("v{i}").as_bytes());
        run(&home, "dolphin", None, now, KEEP).unwrap();
    }
    let v = versions(&copies);
    assert_eq!(v.len(), KEEP);
    assert_eq!(v[0], stamp(300 + KEEP as u64));
    assert!(!copies.join(stamp(100)).exists());

    let listed = list(&home, "dolphin", None).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].save, save);
    assert_eq!(listed[0].versions, v);
    assert!(run(&home, "duckstation", None, 1, KEEP).unwrap() == BackedUp::default());
}

#[test]
fn a_save_comes_back_from_its_copy_and_the_restore_undoes() {
    let t = tempfile::tempdir().unwrap();
    let home = Home::create(&t.path().join("parent")).unwrap();
    let conn = crate::db::open_in_memory().unwrap();
    let wii = home.emulator_config("dolphin").join("Wii");
    let save = Path::new("title/00010000/524d4745/data");
    put(&wii.join(save).join("save.dat"), b"good");
    run(&home, "dolphin", None, 100, KEEP).unwrap();
    put(&wii.join(save).join("save.dat"), b"broken");
    put(&wii.join(save).join("extra.dat"), b"new file");

    let p = restore::plan(&home, "dolphin", None, save, None);
    assert_eq!(p.problem, None);
    assert_eq!(p.version, stamp(100));
    assert!(p.replaces);
    assert!(
        restore::plan(&home, "dolphin", None, Path::new("../x"), None)
            .problem
            .is_some()
    );
    assert!(
        restore::plan(&home, "dolphin", None, save, Some("1999-01-01T00-00-00Z"))
            .problem
            .is_some()
    );

    restore::apply(&conn, &home, "dolphin", None, save, None).unwrap();
    assert_eq!(std::fs::read(wii.join(save).join("save.dat")).unwrap(), b"good");
    assert!(!wii.join(save).join("extra.dat").exists());

    let back = restore::undo(&conn, &home, "dolphin").unwrap();
    assert_eq!(back, wii.join(save));
    assert_eq!(std::fs::read(wii.join(save).join("save.dat")).unwrap(), b"broken");
    assert_eq!(
        std::fs::read(wii.join(save).join("extra.dat")).unwrap(),
        b"new file"
    );
    assert!(restore::undo(&conn, &home, "dolphin").is_err());
}

#[cfg(unix)]
#[test]
fn a_failed_restore_leaves_nothing_for_undo_to_take() {
    use std::os::unix::fs::PermissionsExt;
    let t = tempfile::tempdir().unwrap();
    let home = Home::create(&t.path().join("parent")).unwrap();
    let conn = crate::db::open_in_memory().unwrap();
    let wii = home.emulator_config("dolphin").join("Wii");
    let save = Path::new("title/00010000/524d4745/data");
    put(&wii.join(save).join("save.dat"), b"good");
    run(&home, "dolphin", None, 100, KEEP).unwrap();
    put(&wii.join(save).join("save.dat"), b"live");
    // The copy can't be read, so the restore fails part way.
    let copy = home
        .saves()
        .join("Wii/backup/dolphin")
        .join(save)
        .join(stamp(100))
        .join("save.dat");
    std::fs::set_permissions(&copy, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::File::open(&copy).is_ok() {
        return; // root reads anything: nothing to test
    }

    assert!(restore::apply(&conn, &home, "dolphin", None, save, None).is_err());
    assert_eq!(std::fs::read(wii.join(save).join("save.dat")).unwrap(), b"live");
    assert!(
        !wii.join(save)
            .with_file_name("data.romforge-restore.part")
            .exists()
    );
    assert!(restore::undo(&conn, &home, "dolphin").is_err(), "nothing to undo");
    assert_eq!(std::fs::read(wii.join(save).join("save.dat")).unwrap(), b"live");
}

#[test]
fn half_written_copies_of_stopped_runs_are_swept() {
    let t = tempfile::tempdir().unwrap();
    let home = Home::create(&t.path().join("parent")).unwrap();
    let wii = home.emulator_config("dolphin").join("Wii");
    let save = Path::new("title/00010000/524d4745/data");
    put(&wii.join(save).join("save.dat"), b"one");
    let copies = home.saves().join("Wii/backup/dolphin").join(save);
    put(
        &copies.join(format!("{}.part", stamp(50))).join("save.dat"),
        b"half",
    );

    run(&home, "dolphin", None, 100, KEEP).unwrap();
    assert!(!copies.join(format!("{}.part", stamp(50))).exists());
    assert_eq!(versions(&copies), vec![stamp(100)]);
}

#[test]
fn xemus_saves_are_copied_out_of_its_disk_image() {
    use crate::xboxhdd::testdisk::{self, Guest, Node};
    let t = tempfile::tempdir().unwrap();
    let home = Home::create(&t.path().join("parent")).unwrap();
    let image = home.bios().join("xemu/xbox_hdd.qcow2");
    std::fs::create_dir_all(image.parent().unwrap()).unwrap();
    let meta: Vec<u8> = "TitleName=Halo\r\n"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let write = |save: &[u8]| {
        let mut g = Guest::default();
        let title = vec![
            Node::File("TitleMeta.xbx", meta.clone()),
            Node::Dir("A1B2C3D4E5F6", vec![Node::File("save.bin", save.to_vec())]),
        ];
        let udata = vec![
            Node::Dir("4d530004", title),
            Node::File("stray.bin", b"not a game".to_vec()),
        ];
        testdisk::format(&mut g, crate::xboxhdd::DATA, vec![Node::Dir("UDATA", udata)]);
        testdisk::qcow2(&g, &image);
    };
    assert_eq!(
        run(&home, "xemu", None, 100, KEEP).unwrap(),
        BackedUp::default(),
        "no disk yet"
    );
    write(b"level 1");

    let done = run(&home, "xemu", None, 100, KEEP).unwrap();
    assert_eq!((done.copied, done.same), (1, 0));
    let save = Path::new("UDATA/4d530004");
    let copies = home.saves().join("Xbox/backup/xemu").join(save);
    let copied = copies.join(stamp(100));
    assert_eq!(
        std::fs::read(copied.join("A1B2C3D4E5F6/save.bin")).unwrap(),
        b"level 1"
    );
    assert_eq!(std::fs::read(copied.join("TitleMeta.xbx")).unwrap(), meta);
    assert_eq!(run(&home, "xemu", None, 200, KEEP).unwrap().same, 1);
    write(b"level 2");
    assert_eq!(run(&home, "xemu", None, 300, KEEP).unwrap().copied, 1);

    let listed = list(&home, "xemu", None).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].save, save);
    assert_eq!(listed[0].title.as_deref(), Some("Halo"));
    assert!(!listed[0].restorable);
    assert_eq!(listed[0].source.as_deref(), Some(image.as_path()));
    assert_eq!(listed[0].versions, [stamp(300), stamp(100)]);

    let p = restore::plan(&home, "xemu", None, save, None);
    assert!(p.problem.unwrap().contains("isn't done yet"));

    // A disk that can't be read is an error, not "no saves".
    std::fs::write(&image, b"QFI\xfbbroken").unwrap();
    assert!(run(&home, "xemu", None, 400, KEEP).is_err());
    assert!(list(&home, "xemu", None).is_err());
}
