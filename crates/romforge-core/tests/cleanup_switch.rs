//! Milestone 22: no Switch emulator reads NSZ, so Convert unpacks an NSZ
//! back to its NSP (no keys needed), reads it back in full, carries the
//! name you gave the game to it, and undo puts the NSZ back. An NSP stays.
//! The game is made up here, and made an NSZ with made-up keys encrypted
//! with romforge's own AES, so the test needs no real ones.

use romforge_core::cleanup::Format;
use romforge_core::home::Home;
use romforge_core::nx::{crypto, nca, nsz, pfs};
use romforge_core::view::RowStatus;
use romforge_core::{Library, Scope};
use sha2::Digest;

/// A made-up key from a label: no key is written in the code.
fn made_up<const N: usize>(label: &str) -> [u8; N] {
    use sha2::Digest;
    let mut seed = label.as_bytes().to_vec();
    let mut bytes = Vec::with_capacity(N + 32);
    while bytes.len() < N {
        seed = sha2::Sha256::digest(&seed).to_vec();
        bytes.extend_from_slice(&seed);
    }
    bytes.truncate(N);
    bytes.try_into().unwrap_or_else(|_| unreachable!())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn prod_keys() -> String {
    format!(
        "header_key = {}\nkey_area_key_application_00 = {}\n",
        hex(&made_up::<32>("header")),
        hex(&made_up::<16>("kaek"))
    )
}

/// An NSP of one program NCA (one CTR section of `len` bytes at 0x4000)
/// and a cnmt.xml.
fn nsp(len: u64) -> Vec<u8> {
    let (header_key, kaek, ctr_key): ([u8; 32], [u8; 16], [u8; 16]) =
        (made_up("header"), made_up("kaek"), made_up("content"));
    let mut h = vec![0u8; nca::HEADER_LEN];
    h[0x200..0x204].copy_from_slice(b"NCA3");
    h[0x208..0x210].copy_from_slice(&(0x4000 + len).to_le_bytes());
    h[0x210..0x218].copy_from_slice(&0x0100_0000_0000_2000u64.to_le_bytes());
    h[0x240..0x244].copy_from_slice(&0x20u32.to_le_bytes());
    h[0x244..0x248].copy_from_slice(&((0x4000 + len as u32) / 0x200).to_le_bytes());
    h[0x320..0x330].copy_from_slice(&crypto::ecb_encrypt(&kaek, &ctr_key));
    h[0x404] = 3;
    h[0x540..0x548].copy_from_slice(&7u64.to_le_bytes());
    crypto::xts_encrypt(&header_key, &mut h, 0x200, 0);
    h.resize(0x4000, 0);
    let mut body: Vec<u8> = (0..len).map(|i| (i / 4096) as u8).collect();
    crypto::ctr(&ctr_key, &7u64.to_be_bytes(), 0x4000, &mut body);
    h.extend_from_slice(&body);
    // An NCA is named by its content ID: the first half of its SHA-256.
    let name = format!("{}.nca", hex(&sha2::Sha256::digest(&h)[..16]));
    let files = [
        (name.as_str(), h),
        (
            "00112233445566778899aabbccddeeff.cnmt.xml",
            b"<ContentMeta/>".to_vec(),
        ),
    ];
    let entries: Vec<pfs::NewEntry> = files
        .iter()
        .map(|(n, d)| pfs::NewEntry {
            name: (*n).into(),
            size: d.len() as u64,
            hashed: 0,
            sha256: [0; 32],
        })
        .collect();
    let mut out = pfs::header(pfs::Kind::Pfs0, &entries, nsz::PFS0_ALIGN);
    for (_, d) in files {
        out.extend_from_slice(&d);
    }
    out
}

/// The NSP made an NSZ with the made-up keys.
fn nsz_of(game: &[u8]) -> Vec<u8> {
    let mut keys = romforge_core::nx::keys::Keys::default();
    keys.add(&prod_keys());
    let mut out = std::io::Cursor::new(Vec::new());
    nsz::write(&mut std::io::Cursor::new(game), &keys, 1, &mut out).unwrap();
    out.into_inner()
}

#[test]
fn convert_unpacks_an_nsz_and_leaves_an_nsp() {
    let tmp = tempfile::tempdir().unwrap();
    let home = Home::create(tmp.path()).unwrap();
    let source = tmp.path().join("switch");
    std::fs::create_dir_all(&source).unwrap();
    let game = nsp(0x40_0000);
    let packed = nsz_of(&game);
    std::fs::write(source.join("Game.nsz"), &packed).unwrap();
    let mut lib = Library::open(home.db()).unwrap();
    lib.scan(&source, Scope::All).unwrap();
    let row = lib
        .library_view()
        .unwrap()
        .rows
        .into_iter()
        .find(|r| r.title.contains("Game"))
        .unwrap();
    lib.identify_as(&row.id, "Nintendo Switch", "A Game (World)")
        .unwrap();
    let d = source.canonicalize().unwrap();

    let plan = lib.convert_plan(None).unwrap();
    assert_eq!(plan.items.len(), 1, "{plan:?}");
    assert_eq!(
        (plan.items[0].format, plan.items[0].target.clone()),
        (Format::Nsp, d.join("Game.nsp"))
    );
    let report = lib.convert_apply(None, |_, _| {}).unwrap();
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    assert!(
        std::fs::read(d.join("Game.nsp")).unwrap() == game,
        "the NSP, byte for byte"
    );
    assert!(!d.join("Game.nsz").exists());

    // Your name for it moved to the NSP, and an NSP stays as it is.
    lib.scan(&source, Scope::All).unwrap();
    let rows = lib.library_view().unwrap().rows;
    assert!(
        rows.iter()
            .any(|r| r.title == "A Game (World)" && r.status == RowStatus::ByYou),
        "{:?}",
        rows.iter().map(|r| (&r.title, r.status)).collect::<Vec<_>>()
    );
    let plan = lib.convert_plan(None).unwrap();
    assert!(plan.items.is_empty(), "nothing more");
    assert!(
        plan.skipped
            .iter()
            .any(|(_, why)| why.contains("no Switch emulator reads")),
        "{:?}",
        plan.skipped
    );

    lib.cleanup_undo(None).unwrap();
    assert!(
        std::fs::read(d.join("Game.nsz")).unwrap() == packed,
        "undo puts it back"
    );
    assert!(!d.join("Game.nsp").exists());
}
