use std::path::Path;

use super::*;
use crate::launch::owned::{Format, prepare};

fn with_file(path: &Path, format: Format) -> Prepare {
    Prepare {
        writes: vec![ConfigWrite {
            path: path.to_path_buf(),
            format,
            keys: Vec::new(),
            remove: Vec::new(),
        }],
        ..Default::default()
    }
}

#[test]
fn pcsx2_and_duckstation_get_a_pad_where_they_have_none() {
    let t = tempfile::tempdir().unwrap();
    let ini = t.path().join("PCSX2.ini");
    // The user's own Cross stays; the rest is filled in, once.
    std::fs::write(
        &ini,
        "[UI]\nSettingsVersion = 1\n\n[Pad1]\nCross = Keyboard/Return\n",
    )
    .unwrap();
    let mut p = with_file(&ini, Format::Ini);
    pad("pcsx2", t.path(), &mut p);
    prepare(&p).unwrap();
    let text = std::fs::read_to_string(&ini).unwrap();
    assert!(text.contains("Cross = Keyboard/Return"), "{text}");
    assert!(!text.contains("SDL-0/A"), "{text}");
    assert!(text.contains("Circle = SDL-0/B"), "{text}");
    assert!(text.contains("L2 = SDL-0/+LeftTrigger"), "{text}");
    assert!(text.contains("LUp = SDL-0/-LeftY"), "{text}");
    prepare(&p).unwrap();
    assert_eq!(std::fs::read_to_string(&ini).unwrap(), text, "filled only once");

    let mut other = with_file(&ini, Format::Ini);
    pad("dolphin", t.path(), &mut other);
    assert!(other.fill.is_empty());
}

#[test]
fn azahar_binds_any_pad_over_its_keyboard_defaults() {
    let t = tempfile::tempdir().unwrap();
    let qt = t.path().join("azahar-emu/qt-config.ini");
    std::fs::create_dir_all(qt.parent().unwrap()).unwrap();
    // As Azahar writes it after a first run: every binding its default.
    std::fs::write(
        &qt,
        "[Controls]\nprofile=0\nprofiles\\1\\button_a\\default=true\n\
         profiles\\1\\button_a=\"code:65,engine:keyboard\"\nprofiles\\size=1\n",
    )
    .unwrap();
    let mut p = with_file(&qt, Format::QtIni);
    pad("azahar", t.path(), &mut p);
    prepare(&p).unwrap();
    let text = std::fs::read_to_string(&qt).unwrap();
    let line = |k: &str| {
        text.lines()
            .find(|l| l.starts_with(&format!("profiles\\1\\{k} = ")))
            .unwrap_or_else(|| panic!("no {k} in {text}"))
            .to_owned()
    };
    assert!(line("button_a").contains("maptype:all") && line("button_a").ends_with("button:1\""));
    assert!(line("button_zl").contains("axis:4,direction:+"));
    assert!(line("circle_pad").contains("axis_x:0,axis_y:1"));
    assert!(text.contains("profiles\\1\\button_a\\default = false"), "{text}");
    assert!(!text.contains("engine:keyboard"), "{text}");

    let mut citra = with_file(&t.path().join("citra-emu/qt-config.ini"), Format::QtIni);
    pad("citra", t.path(), &mut citra);
    assert!(citra.fill.is_empty(), "Citra has no maptype:all");
}

#[test]
fn melonds_gets_an_xbox_layout_where_its_bindings_are_unset() {
    let t = tempfile::tempdir().unwrap();
    let toml = t.path().join("melonDS/melonDS.toml");
    std::fs::create_dir_all(toml.parent().unwrap()).unwrap();
    std::fs::write(&toml, "[Instance0.Joystick]\nA = -1\nStart = 9\n").unwrap();
    let mut p = with_file(&toml, Format::Toml);
    pad("melonds", t.path(), &mut p);
    prepare(&p).unwrap();
    let text = std::fs::read_to_string(&toml).unwrap();
    assert!(text.contains("A = 1"), "{text}");
    assert!(text.contains("Start = 9"), "the user's own stays: {text}");
    // Up: hat 0 up, or the left stick's Y axis negative.
    assert!(
        text.contains(&format!("Up = {}", 0x0110_0101u32 | 0x10000)),
        "{text}"
    );
}
