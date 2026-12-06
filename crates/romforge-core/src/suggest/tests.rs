#[test]
fn codes_are_whole_parts_of_serials() {
    use super::facts::code_in;
    assert!(code_in("AQ3J", "SHVC-AQ3J-JPN"));
    assert!(code_in("GALE", "DL-DOL-GALE-USA"));
    assert!(!code_in("CAQ3", "SHVC-AQ3J-JPN"), "across two parts");
    assert!(!code_in("AQ3J", "SHVCAQ3JJPN"), "no parts to tell");
}

/// The DAT names are read once between searches, and again once the DATs
/// change.
#[test]
fn dat_names_are_kept_until_the_dats_change() {
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/dats");
    let tmp = tempfile::tempdir().unwrap();
    let mut lib = crate::Library::open(tmp.path().join("library.db")).unwrap();
    lib.import_dat(fixtures.join("gb.dat"), None).unwrap();
    let first = super::names::names_for(&lib.conn, &[]).unwrap();
    let again = super::names::names_for(&lib.conn, &[]).unwrap();
    assert!(std::sync::Arc::ptr_eq(&first, &again), "kept");
    lib.import_dat(fixtures.join("nes.dat"), None).unwrap();
    let after = super::names::names_for(&lib.conn, &[]).unwrap();
    assert!(after.0.len() > first.0.len(), "read again with the new DAT");
}
