//! The files of one disc, or of one multi-disc game, as one library row:
//! CloneCD (`.ccd` `.img` `.sub`), Alcohol (`.mds` `.mdf`), cdrdao `.toc`,
//! LibCrypt `.sbi`, `.m3u` playlists, and Redump's "(Disc N)" games
//! listed under their first disc.

use romforge_core::hash::hash_stream;
use romforge_core::view::{Category, GameRow, RowStatus};
use romforge_core::{Library, Scope};

mod common;
use common::launch::*;

fn titled<'a>(rows: &'a [GameRow], t: &str) -> &'a GameRow {
    rows.iter()
        .find(|r| r.title == t)
        .unwrap_or_else(|| panic!("no {t}: {rows:#?}"))
}

#[test]
fn unknown_disc_formats_are_one_row_each() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    // CloneCD: the sheet and subchannel go with the image.
    std::fs::write(p.join("Clone.img"), vec![1u8; 4704]).unwrap();
    std::fs::write(p.join("Clone.ccd"), "[CloneCD]\nVersion=3\n").unwrap();
    std::fs::write(p.join("Clone.sub"), vec![0u8; 192]).unwrap();
    // Alcohol 120%: the descriptor goes with the image.
    std::fs::write(p.join("Alcohol.mdf"), vec![2u8; 4704]).unwrap();
    std::fs::write(p.join("Alcohol.mds"), b"MEDIA DESCRIPTOR\x01\x05\0\0").unwrap();
    // cdrdao: a toc names its image (twice, one track each).
    std::fs::write(p.join("Dao.bin"), vec![3u8; 4704]).unwrap();
    std::fs::write(
        p.join("Dao.toc"),
        "CD_ROM\n\nTRACK MODE1_RAW\nDATAFILE \"Dao.bin\" 00:01:00\n\nTRACK AUDIO\nFILE \"Dao.bin\" 00:01:00 00:01:00\n",
    )
    .unwrap();
    // A subchannel file named after nothing stays its own row.
    std::fs::write(p.join("Stray.sub"), vec![0u8; 96]).unwrap();

    let mut lib = Library::open_in_memory().unwrap();
    lib.scan(p, Scope::All).unwrap();
    let rows = lib.library_view().unwrap().rows;
    assert_eq!(rows.len(), 4, "{rows:#?}");
    let files = |t: &str| titled(&rows, t).files;
    assert_eq!(files("Clone.img"), 3);
    assert_eq!(files("Alcohol.mdf"), 2);
    assert_eq!(files("Dao.toc"), 2);
    assert_eq!(files("Stray.sub"), 1);
}

#[test]
fn an_unknown_playlist_takes_its_discs() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    for n in 1..=2 {
        std::fs::write(p.join(format!("Saga (Disc {n}).bin")), vec![n as u8; 4704]).unwrap();
        std::fs::write(
            p.join(format!("Saga (Disc {n}).cue")),
            format!("FILE \"Saga (Disc {n}).bin\" BINARY\n  TRACK 01 MODE2/2352\n    INDEX 01 00:00:00\n"),
        )
        .unwrap();
    }
    std::fs::write(
        p.join("Saga.m3u"),
        "#EXTM3U\nSaga (Disc 1).cue\r\nSaga (Disc 2).cue\n",
    )
    .unwrap();

    let mut lib = Library::open_in_memory().unwrap();
    lib.scan(p, Scope::All).unwrap();
    let rows = lib.library_view().unwrap().rows;
    assert_eq!(rows.len(), 1, "{rows:#?}");
    assert_eq!((rows[0].title.as_str(), rows[0].files), ("Saga.m3u", 5));
}

/// Redump lists each disc as a game: the second is under its first as
/// "Other discs", not as another region; the playlist and LibCrypt file
/// beside them join the first disc, so Play starts the playlist.
#[test]
fn a_multi_disc_game_is_listed_under_its_first_disc() {
    let dir = tempfile::tempdir().unwrap();
    let roms = dir.path().join("roms");
    std::fs::create_dir(&roms).unwrap();
    let mut games = String::new();
    for (name, fill) in [
        ("Quest (USA) (Disc 1)", 1u8),
        ("Quest (USA) (Disc 2)", 2),
        ("Quest (Europe) (Disc 1)", 3),
    ] {
        let data = vec![fill; 4704];
        let d = hash_stream(&data[..], data.len() as u64).unwrap().raw;
        games += &format!(
            r#"<game name="{name}"><description>{name}</description><rom name="{name}.iso" size="{}" crc="{}" md5="{}" sha1="{}"/></game>"#,
            d.size, d.crc32, d.md5, d.sha1
        );
        std::fs::write(roms.join(format!("{name}.iso")), data).unwrap();
    }
    let dat = dir.path().join("ps.dat");
    std::fs::write(
        &dat,
        format!(r#"<?xml version="1.0"?><datafile><header><name>Sony - PlayStation</name></header>{games}</datafile>"#),
    )
    .unwrap();
    std::fs::write(
        roms.join("Quest (USA).m3u"),
        "Quest (USA) (Disc 1).iso\nQuest (USA) (Disc 2).iso\n",
    )
    .unwrap();
    std::fs::write(roms.join("Quest (USA) (Disc 1).sbi"), b"SBI\0").unwrap();

    let mut lib = Library::open_in_memory().unwrap();
    lib.import_dat(&dat, Some("PlayStation")).unwrap();
    lib.scan(&roms, Scope::All).unwrap();
    let rows = lib.library_view().unwrap().rows;
    let first = titled(&rows, "Quest (USA) (Disc 1)");
    assert!(first.main && first.status == RowStatus::Verified, "{first:#?}");
    assert_eq!(first.files, 3, "the disc, its playlist and its .sbi");
    assert_eq!(first.versions, 3);
    let of = |t: &str| {
        let r = titled(&rows, t);
        assert_eq!(r.group, first.group, "{t}");
        r.category
    };
    assert_eq!(of("Quest (USA) (Disc 2)"), Some(Category::Disc));
    assert_eq!(of("Quest (Europe) (Disc 1)"), Some(Category::Region));
    assert!(
        rows.iter().all(|r| r.status != RowStatus::Unknown),
        "nothing left unidentified: {rows:#?}"
    );
}

/// A CloneCD image that matched joins its `.ccd` and `.sub`, and still
/// starts from the image, never from a companion.
#[test]
fn a_disc_with_companions_starts_from_its_image() {
    let tmp = tempfile::tempdir().unwrap();
    let data = vec![5u8; 4704];
    let d = hash_stream(&data[..], data.len() as u64).unwrap().raw;
    let dat = tmp.path().join("psx.dat");
    std::fs::write(
        &dat,
        format!(
            r#"<datafile><header><name>Sony - PlayStation</name></header><game name="Disc (USA)"><rom name="Disc (USA).bin" size="{}" crc="{}" md5="{}" sha1="{}"/></game></datafile>"#,
            d.size, d.crc32, d.md5, d.sha1
        ),
    )
    .unwrap();
    let roms = tmp.path().join("roms");
    std::fs::create_dir(&roms).unwrap();
    std::fs::write(roms.join("Disc (USA).img"), &data).unwrap();
    std::fs::write(roms.join("Disc (USA).ccd"), "[CloneCD]\nVersion=3\n").unwrap();
    std::fs::write(roms.join("Disc (USA).sub"), vec![0u8; 192]).unwrap();
    let mut lib = Library::open_in_memory().unwrap();
    lib.import_dat(&dat, None).unwrap();
    lib.scan(&roms, Scope::All).unwrap();
    let rows = lib.library_view().unwrap().rows;
    assert_eq!(rows.len(), 1, "{rows:#?}");
    assert_eq!(titled(&rows, "Disc (USA)").files, 3);

    let f = fake();
    flatpak(&f, "org.duckstation.DuckStation");
    let spec = lib.launch_plan(&f.env, "Disc", None).unwrap();
    assert_eq!(
        spec.rom,
        std::fs::canonicalize(roms.join("Disc (USA).img")).unwrap()
    );
}
