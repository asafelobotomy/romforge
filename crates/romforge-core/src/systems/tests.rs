use super::*;

#[test]
fn ids_and_keys_are_unique() {
    for (i, a) in SYSTEMS.iter().enumerate() {
        for b in &SYSTEMS[i + 1..] {
            assert_ne!(a.id, b.id);
            assert!(!a.key.eq_ignore_ascii_case(b.key), "{}", a.key);
        }
    }
}

#[test]
fn dat_names_resolve() {
    let nes = from_dat_name("Nintendo - Nintendo Entertainment System (Headered) (Parent-Clone)");
    assert_eq!(nes.map(|s| s.key), Some("NES"));
    assert_eq!(
        from_dat_name("Nintendo - Game Boy").map(|s| s.key),
        Some("Game Boy")
    );
    assert_eq!(
        from_dat_name("Nintendo - Game Boy Color (20240101)").map(|s| s.key),
        Some("Game Boy Color")
    );
    assert_eq!(
        from_dat_name("Atari - Atari Lynx (LYX)").map(|s| s.key),
        Some("Lynx")
    );
    assert_eq!(from_dat_name("Something Else"), None);
}

#[test]
fn extensions_are_lowercase_and_not_archives() {
    for s in SYSTEMS {
        for e in s.extensions {
            assert_eq!(*e, e.to_ascii_lowercase(), "{}", s.key);
            assert!(!e.starts_with('.') && *e != "zip" && *e != "7z", "{}", s.key);
        }
    }
    assert!(is_rom_extension("SFC"));
    assert!(!is_rom_extension("mkv"));
    assert!(!is_rom_extension("url"));
    assert!(!is_rom_extension("nfo"));
}

#[test]
fn by_key_is_case_insensitive() {
    assert_eq!(by_key("snes").map(|s| s.id), Some(2));
    assert!(by_key("nope").is_none());
}

#[test]
fn icon_and_logo_names_are_plain_file_names() {
    for s in SYSTEMS {
        assert!(!s.icon.contains('/') && !s.icon.ends_with(".png"), "{}", s.key);
        let l = s.logo.to_ascii_lowercase();
        assert!(
            s.logo.is_empty()
                || (!l.contains('/') && [".svg", ".png", ".jpg", ".gif"].iter().any(|e| l.ends_with(e))),
            "{}: {}",
            s.key,
            s.logo
        );
        for q in s.wikidata {
            assert!(
                q.starts_with('Q') && q[1..].bytes().all(|b| b.is_ascii_digit()),
                "{}: {q}",
                s.key
            );
        }
    }
}

#[test]
fn own_icons_are_for_real_platforms() {
    for key in crate::enrich::own_icon_keys() {
        assert!(by_key(key).is_some(), "{key}");
    }
}

#[test]
fn sub_systems_are_among_the_retrobios_ids() {
    for s in SYSTEMS {
        for (id, label) in s.sub_systems {
            assert!(s.retrobios.contains(id), "{}: {id}", s.key);
            assert!(!label.is_empty());
        }
    }
}

#[test]
fn own_glyphs_and_marks_are_for_real_platforms() {
    for key in crate::enrich::own_glyph_keys() {
        assert!(by_key(key).is_some(), "{key}");
    }
    for s in SYSTEMS {
        let (slug, colour) = s.mark;
        assert!(
            slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()),
            "{}",
            s.key
        );
        assert!(
            slug.is_empty() || (colour.len() == 6 && colour.bytes().all(|b| b.is_ascii_hexdigit())),
            "{}",
            s.key
        );
    }
}

/// Every platform's colour carries white text (WCAG AA, 4.5:1): the
/// badges and the fullscreen mode's spines write on it.
#[test]
fn every_accent_is_dark_enough_for_white_text() {
    let lum = |hex: &str| {
        let v = |i: usize| {
            let c = f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap()) / 255.0;
            if c <= 0.039_28 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * v(1) + 0.7152 * v(3) + 0.0722 * v(5)
    };
    for s in SYSTEMS {
        let ratio = 1.05 / (lum(s.accent()) + 0.05);
        assert!(ratio >= 4.5, "{} ({}): {ratio:.2}", s.key, s.accent());
    }
}

/// Redump's and libretro's No-Intro lists added on 2026-12-17: Playdia and
/// PC-88 had no game list before; the new mobile and Pippin rows each have one.
#[test]
fn new_dat_sources_are_listed() {
    let src = |k: &str| by_key(k).unwrap().dat_sources();
    assert!(src("Playdia").contains(&"redump"));
    assert!(src("PC-88").contains(&"redump"));
    assert!(by_key("Naomi").unwrap().redump.contains(&"naomi2"));
    assert!(
        by_key("Wii")
            .unwrap()
            .nointro
            .contains(&"Nintendo - Wii (Digital)")
    );
    for k in ["Arduboy", "J2ME", "Pocket PC", "Pippin"] {
        let s = by_key(k).unwrap();
        assert!(!s.dat_sources().is_empty() || !s.dat_names.is_empty(), "{k}");
    }
    assert_eq!(
        from_dat_name("Apple-Bandai - Pippin (Floppies)").map(|s| s.key),
        Some("Pippin")
    );
}

/// MAME's software lists: every system's for Enrich, and a DAT only where
/// there is no other (Microvision).
#[test]
fn software_lists_are_a_dat_only_where_nothing_else_is() {
    let mv = by_key("Microvision").unwrap();
    assert_eq!(mv.softlist_dat(), ["microvision"]);
    assert!(mv.dat_sources().contains(&"mame-softlist"));
    let gba = by_key("Game Boy Advance").unwrap();
    assert_eq!(gba.softlists, ["gba"]);
    assert!(gba.softlist_dat().is_empty());
    assert!(crate::fetch::sources(mv, false).contains(&crate::fetch::Source::SoftList("microvision")));
}
