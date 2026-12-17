//! The Switch's key files and firmware: told by their format, placed where
//! each emulator's launch links them in, one firmware version at a time.

use super::*;

/// A made-up `prod.keys`: key names the emulators read, values derived
/// from labels (no real key is in romforge).
fn prod_keys() -> String {
    ["header_key", "titlekek_00", "key_area_key_application_00"]
        .iter()
        .map(|n| {
            let v: [u8; 16] = crate::nx::crypto::made_up(n);
            let hex: String = v.iter().map(|b| format!("{b:02x}")).collect();
            format!("{n} = {hex}\n")
        })
        .collect()
}

#[test]
fn keys_and_firmware_are_placed_by_their_format() {
    let t = tempfile::tempdir().unwrap();
    let home = Home::create(t.path()).unwrap();
    let dir = t.path().join("db");
    std::fs::create_dir_all(&dir).unwrap();
    // RetroBIOS's paths aside: romforge places them where its launch links
    // them in. `<firmware>.zip` is what you install from: no file.
    let files = serde_json::json!([
        {"name": "prod.keys", "path": "keys/prod.keys", "required": true},
        {"name": "registered/", "type": "directory", "required": true},
        {"name": "<firmware>.zip", "required": false}
    ]);
    let doc = serde_json::json!({"items": [
        {"id": "eden", "profile": {"systems": ["nintendo-switch"], "files": files}},
        {"id": "ryujinx", "profile": {"systems": ["nintendo-switch"], "files": files}}
    ]});
    std::fs::write(dir.join(FILE), doc.to_string()).unwrap();
    let drop = t.path().join("drop");
    let fw = drop.join("Firmware 20.0.0");
    std::fs::create_dir_all(&fw).unwrap();
    // Renamed: told by its lines, not its name.
    std::fs::write(drop.join("my switch.txt"), prod_keys()).unwrap();
    let mut names = Vec::new();
    for i in 0..24 {
        let name = format!("{i:032x}{}.nca", if i == 3 { ".cnmt" } else { "" });
        std::fs::write(fw.join(&name), format!("nca {i}")).unwrap();
        names.push(name);
    }
    // Ryujinx's NAND holds another version: nothing goes in with it.
    let ryu = home.bios().join("ryujinx/bis/system/Contents/registered");
    std::fs::create_dir_all(ryu.join("ffffffffffffffffffffffffffffffff.nca")).unwrap();

    let p = plan(
        &dir,
        &home,
        &Env::default(),
        std::slice::from_ref(&drop),
        &mut |_, _, _| {},
    )
    .unwrap();
    let keys = p.files.iter().find(|f| f.name == "my switch.txt").unwrap();
    assert_eq!(keys.matched, Match::Format);
    let places: Vec<_> = keys.targets.iter().map(|t| t.place.clone()).collect();
    assert!(
        places.contains(&home.bios().join("eden/keys/prod.keys")),
        "{places:?}"
    );
    assert!(
        places.contains(&home.bios().join("ryujinx/system/prod.keys")),
        "{places:?}"
    );
    let nca = p.files.iter().find(|f| f.name == names[0]).unwrap();
    assert_eq!(nca.matched, Match::Format);
    let eden_fw = home.bios().join("eden/nand/system/Contents/registered");
    assert_eq!(
        nca.targets.iter().map(|t| &t.place).collect::<Vec<_>>(),
        [&eden_fw.join(&names[0])]
    );

    let conn = crate::db::open_in_memory().unwrap();
    let done = apply(
        &conn,
        &dir,
        &home,
        &Env::default(),
        &[drop],
        &[],
        false,
        &mut |_, _, _| {},
    )
    .unwrap();
    assert_eq!(done.written, 25, "{done:?}");
    assert_eq!(
        std::fs::read_to_string(home.bios().join("ryujinx/system/prod.keys")).unwrap(),
        prod_keys()
    );
    let r = report(&conn, &dir, &home, &Env::default()).unwrap();
    let switch = r.systems.iter().find(|s| s.key == "Nintendo Switch").unwrap();
    let eden = switch.emulators.iter().find(|e| e.name == "eden").unwrap();
    assert!(eden.ready, "{eden:?}");
    assert!(eden.files.iter().all(|f| !f.name.contains('<')));
    let fw_state = eden.files.iter().find(|f| f.name == "registered/").unwrap();
    assert_eq!((fw_state.state, &fw_state.place), (State::Present, &eden_fw));
}
