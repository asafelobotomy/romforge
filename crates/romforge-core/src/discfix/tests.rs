use std::io::Write as _;

use super::write::renamed;
use super::*;

const CUE: &str = "FILE \"G (Europe) (Track 1).bin\" BINARY\r\n  TRACK 01 MODE2/2352\r\n    INDEX 01 00:00:00\r\nFILE \"G (Europe) (Track 2).bin\" BINARY\r\n  TRACK 02 AUDIO\r\n    INDEX 00 00:00:00\r\n    INDEX 01 00:02:00\r\n";

fn pack(cache: &Path, extra: Extra, code: &str, entries: &[(&str, &[u8])]) {
    let path = pack_path(cache, extra, code);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for (name, data) in entries {
        z.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(data).unwrap();
    }
    z.finish().unwrap();
}

#[test]
fn sheets_name_the_tracks_on_disk() {
    let r = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    let renames = [
        r("G (Europe) (Track 1).bin", "t1.bin"),
        r("G (Europe) (Track 2).bin", "t2.bin"),
    ];
    let out = renamed(CUE, &renames).unwrap();
    assert!(out.starts_with("FILE \"t1.bin\" BINARY\r\n"));
    assert!(out.contains("FILE \"t2.bin\" BINARY\r\n  TRACK 02 AUDIO"));
    // A track that isn't there: no sheet.
    assert_eq!(renamed(CUE, &renames[..1]), None);
    let gdi = "2\r\n1     0 4 2352 \"G (Europe) (Track 1).bin\" 0\r\n2   450 0 2352 \"G (Europe) (Track 2).bin\" 0\r\n";
    assert_eq!(
        renamed(gdi, &renames).unwrap(),
        "2\r\n1     0 4 2352 \"t1.bin\" 0\r\n2   450 0 2352 \"t2.bin\" 0\r\n"
    );
}

#[test]
fn redumps_cue_only_when_it_names_the_tracks() {
    let dir = tempfile::tempdir().unwrap();
    pack(
        dir.path(),
        Extra::Cue,
        "psx",
        &[("G (Europe).cue", CUE.as_bytes())],
    );
    let tracks = ["G (Europe) (Track 1).bin", "G (Europe) (Track 2).bin"];
    assert_eq!(
        redump_cue(dir.path(), "psx", "G (Europe)", &tracks).as_deref(),
        Some(CUE)
    );
    assert_eq!(redump_cue(dir.path(), "psx", "G (Europe)", &tracks[..1]), None);
    assert_eq!(redump_cue(dir.path(), "psx", "H (USA)", &tracks), None);
    assert_eq!(redump_cue(dir.path(), "ss", "G (Europe)", &tracks), None);
}

#[test]
fn kinds_and_urls() {
    assert_eq!(Extra::Sbi.url("psx"), "http://redump.org/sbi/psx/");
    assert_eq!(Extra::DiscKey.url("ps3"), "http://redump.org/dkeys/ps3/");
    assert!(Extra::Gdi.has("dc") && !Extra::Cue.has("dc"));
    assert!(Extra::Cue.has("qis") && !Extra::Sbi.has("ps2"));
    // Every code with a pack is one the systems table uses.
    for code in CUE_CODES.iter().chain(GDI_CODES) {
        assert!(
            crate::systems::SYSTEMS.iter().any(|s| s.redump.contains(code)),
            "{code}"
        );
    }
}

#[test]
fn a_fresh_pack_is_not_fetched_again() {
    let dir = tempfile::tempdir().unwrap();
    pack(dir.path(), Extra::Sbi, "psx", &[("G (Europe).sbi", b"SBI\0")]);
    // No network: a kept pack younger than MAX_AGE is used as it is.
    let p = ensure_pack(dir.path(), Extra::Sbi, "psx", false).unwrap();
    let mut pack = Pack::open(dir.path(), Extra::Sbi, "psx").unwrap();
    assert_eq!(pack.get("G (Europe)", Extra::Sbi).as_deref(), Some(&b"SBI\0"[..]));
    assert_eq!(p, pack_path(dir.path(), Extra::Sbi, "psx"));
}
