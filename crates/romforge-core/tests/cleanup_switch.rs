//! Milestone 23, 2: Convert makes an NSZ of a Switch NSP with the user's
//! keys (in `Bios/switch/keys/`), reads it back in full, carries the name
//! you gave the game to it, and undo puts the NSP back. Without keys the
//! game stays and says what it needs. The keys and the game are made up
//! here, encrypted with romforge's own AES so the test needs no real ones.

use romforge_core::cleanup::Format;
use romforge_core::home::Home;
use romforge_core::nx::{crypto, nca, nsz, pfs};
use romforge_core::view::RowStatus;
use romforge_core::{Library, Scope};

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
    let files = [
        ("00112233445566778899aabbccddeeff.nca", h),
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

#[test]
fn convert_makes_an_nsz_with_your_keys() {
    let tmp = tempfile::tempdir().unwrap();
    let home = Home::create(tmp.path()).unwrap();
    let source = tmp.path().join("switch");
    std::fs::create_dir_all(&source).unwrap();
    let game = nsp(0x40_0000);
    std::fs::write(source.join("Game.nsp"), &game).unwrap();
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

    // No keys yet: it stays, and says which file it needs.
    let plan = lib.convert_plan(None).unwrap();
    assert!(plan.items.is_empty(), "{plan:?}");
    assert!(
        plan.skipped.iter().any(|(_, why)| why.contains("prod.keys")),
        "{:?}",
        plan.skipped
    );

    let keys = home.bios().join(romforge_core::layout::SWITCH_KEYS_DIR);
    std::fs::create_dir_all(&keys).unwrap();
    std::fs::write(keys.join("prod.keys"), prod_keys()).unwrap();
    let plan = lib.convert_plan(None).unwrap();
    assert_eq!(plan.items.len(), 1, "{plan:?}");
    assert_eq!(
        (plan.items[0].format, plan.items[0].target.clone()),
        (Format::Nsz, d.join("Game.nsz"))
    );
    let report = lib.convert_apply(None, |_, _| {}).unwrap();
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    let made = std::fs::read(d.join("Game.nsz")).unwrap();
    assert!(made.len() < game.len() / 4, "{}", made.len());
    assert!(!d.join("Game.nsp").exists());

    // Your name for it moved to the NSZ.
    lib.scan(&source, Scope::All).unwrap();
    let rows = lib.library_view().unwrap().rows;
    assert!(
        rows.iter()
            .any(|r| r.title == "A Game (World)" && r.status == RowStatus::ByYou),
        "{:?}",
        rows.iter().map(|r| (&r.title, r.status)).collect::<Vec<_>>()
    );
    assert!(lib.convert_plan(None).unwrap().items.is_empty(), "nothing more");

    lib.cleanup_undo(None).unwrap();
    assert_eq!(
        std::fs::read(d.join("Game.nsp")).unwrap(),
        game,
        "undo puts it back"
    );
    assert!(!d.join("Game.nsz").exists());
}
