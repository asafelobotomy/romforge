use super::testdisk::{self, Guest, Node};
use super::*;
use std::path::PathBuf;

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// A save bigger than one FATX cluster, so it is a chain.
fn big() -> Vec<u8> {
    (0..50_000u32).map(|i| (i * 7 % 251) as u8).collect()
}

fn disk() -> Guest {
    let mut g = Guest::default();
    testdisk::format(
        &mut g,
        DATA,
        vec![
            Node::Dir("TDATA", vec![]),
            Node::Dir(
                "UDATA",
                vec![Node::Dir(
                    "4d530004",
                    vec![
                        Node::File("TitleMeta.xbx", utf16("\u{feff}TitleName=Halo\r\n")),
                        Node::Dir(
                            "A1B2C3D4E5F6",
                            vec![
                                Node::File("SaveMeta.xbx", utf16("Name=Campaign\r\n")),
                                Node::File("save.bin", big()),
                            ],
                        ),
                        Node::File("empty.dat", Vec::new()),
                    ],
                )],
            ),
        ],
    );
    testdisk::format(&mut g, SYSTEM, vec![Node::File("xboxdash.xbe", b"dash".to_vec())]);
    g
}

fn read(fs: &Fatx, path: &str) -> Vec<u8> {
    let e = fs.find(Path::new(path)).unwrap().unwrap();
    let mut out = Vec::new();
    fs.read_file(&e, &mut out).unwrap();
    out
}

#[test]
fn saves_read_out_of_a_qcow2_image_and_a_raw_one() {
    let t = tempfile::tempdir().unwrap();
    let g = disk();
    let (q, r) = (t.path().join("xbox_hdd.qcow2"), t.path().join("xbox_hdd.img"));
    testdisk::qcow2(&g, &q);
    testdisk::raw(&g, &r);
    assert!(qcow2::is_qcow2(&q) && !qcow2::is_qcow2(&r));
    for image in [&q, &r] {
        let fs = data_partition(image).unwrap();
        let names: Vec<String> = fs.root().unwrap().into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["TDATA", "UDATA"], "the deleted entry is skipped");
        assert_eq!(read(&fs, "udata/4D530004/A1B2C3D4E5F6/save.bin"), big());
        let title = fs.find(Path::new("UDATA/4d530004")).unwrap().unwrap();
        let files: Vec<_> = fs
            .files(&title)
            .unwrap()
            .into_iter()
            .map(|(p, e)| (p, e.size))
            .collect();
        assert_eq!(
            files,
            [
                (PathBuf::from("TitleMeta.xbx"), 34),
                (PathBuf::from("A1B2C3D4E5F6/SaveMeta.xbx"), 30),
                (PathBuf::from("A1B2C3D4E5F6/save.bin"), 50_000),
                (PathBuf::from("empty.dat"), 0),
            ]
        );
        assert_eq!(
            title_name(&read(&fs, "UDATA/4d530004/TitleMeta.xbx")).as_deref(),
            Some("Halo")
        );
        assert_eq!(fs.find(Path::new("UDATA/nothing")).unwrap(), None);
        // The system partition has a 16-bit FAT.
        let c = Fatx::open(Disk::open(image).unwrap(), SYSTEM).unwrap();
        assert_eq!(read(&c, "xboxdash.xbe"), b"dash");
    }
}

#[test]
fn what_isnt_an_xbox_disk_is_refused() {
    let t = tempfile::tempdir().unwrap();
    let small = t.path().join("small.img");
    std::fs::write(&small, vec![0u8; 4096]).unwrap();
    assert!(data_partition(&small).is_err(), "smaller than the partition");
    let blank = t.path().join("blank.qcow2");
    testdisk::qcow2(&Guest::default(), &blank);
    assert!(data_partition(&blank).is_err(), "no FATX superblock");
    let mut q = std::fs::read(&blank).unwrap();
    q[15] = 1; // a backing file
    std::fs::write(&blank, &q).unwrap();
    assert!(Disk::open(&blank).is_err());
}

#[test]
fn a_title_name_comes_from_its_meta_file() {
    assert_eq!(
        title_name(&utf16("TitleName=Tony Hawk's Pro Skater 2x\r\nx=y")).as_deref(),
        Some("Tony Hawk's Pro Skater 2x")
    );
    assert_eq!(title_name(&utf16("TitleName=\r\n")), None);
    assert_eq!(title_name(b"\x01"), None);
}
