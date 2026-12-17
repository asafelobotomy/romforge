use super::*;

const PCSX2_YAML: &str = r#"# ---
# PCSX2 Game Database!
SLPM-65001:
  name: "決戦"
  name-sort: "けっせん"
  name-en: "Kessen"
  region: "NTSC-J"
  compat: 5
SLUS-20062:
  name: "Grand Theft Auto III"
  region: "NTSC-U"
  compat: 6
SLUS-20063:
  name: "Midnight Club - Street Racing"
  region: "NTSC-U"
  memcardFilters: # Reads Smuggler's Run for bonus unlockable.
    - "SLUS-20063"
    - "SLUS-20065"
  gsHWFixes:
    mipmap: 1
"#;

const DUCK_YAML: &str = r#"SLPS-01204:
  name: "'98 Koushien - Koukou Yakyuu Simulation"
  localizedName: "高校野球シミュレーション　’９８"
  compatibility:
    rating: NoIssues
    versionTested: "0.1-1308-g622e50fa"
  controllers:
    - DigitalController
    - AnalogController # Works.
  settings:
    - DisablePGXP # 2D, PGXP is not beneficial.
  codes:
    - SLPS-01204
    - SLPS-01205
    - HASH-100C572E7CFFDE73
  metadata:
    publisher: "Magical Company"
    developer: "Matrix Software \\Contrail"
    releaseDate: "1998-06-18"
    genre: "Baseball / Strategy"
    languages:
      - Japanese
    minPlayers: 1
    maxPlayers: 2
    vibration: true
SLPM-80238:
  name: "'98 Koushien (Demo)"
  metadata:
    genre: "** DEMO **"
"#;

#[test]
fn pcsx2_gives_native_titles_and_compatibility() {
    let e = parse_pcsx2(PCSX2_YAML);
    assert_eq!(e.len(), 2, "{e:?}");
    assert_eq!(e[0].serials, ["SLPM-65001"]);
    assert_eq!(e[0].native.as_deref(), Some("決戦"));
    assert_eq!(e[0].compat.as_deref(), Some("PCSX2: Playable"));
    assert_eq!(e[1].native, None);
    assert_eq!(e[1].compat.as_deref(), Some("PCSX2: Perfect"));
}

#[test]
fn duckstation_gives_the_metadata_block() {
    let e = parse_duckstation(DUCK_YAML);
    assert_eq!(e.len(), 2);
    let k = &e[0];
    assert_eq!(k.serials, ["SLPS-01204", "SLPS-01205"]);
    assert_eq!(k.developer.as_deref(), Some("Matrix Software \\Contrail"));
    assert_eq!(k.genre.as_deref(), Some("Baseball, Strategy"));
    assert_eq!(k.players, Some(2));
    assert!(k.analog && k.rumble);
    assert_eq!(k.compat.as_deref(), Some("DuckStation: No issues"));
    let f = k.fields();
    assert!(f.contains(&("releaseyear", "1998".into())), "{f:?}");
    assert!(f.contains(&("releaseday", "18".into())), "{f:?}");
    assert!(f.contains(&("original_title", "高校野球シミュレーション　’９８".into())));
    // A demo's "genre" is no genre.
    assert_eq!(e[1].genre, None);
}

#[test]
fn an_entry_is_found_by_any_of_its_serials() {
    let dir = tempfile::tempdir().unwrap();
    let mut index = create(&dir.path().join("x.sqlite")).unwrap();
    assert_eq!(store(&mut index, &parse_duckstation(DUCK_YAML)).unwrap(), 3);
    let found = lookup(&index, &["SLUS00001".into(), "SLPS01205".into()])
        .unwrap()
        .unwrap();
    assert_eq!(found.publisher.as_deref(), Some("Magical Company"));
    assert_eq!(lookup(&index, &["SLUS00001".into()]).unwrap(), None);
}
