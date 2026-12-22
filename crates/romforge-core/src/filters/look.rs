//! The looks: the numbers `screen.fx` is filled in with for one system.

use crate::systems::{Screen, ScreenKind, System};

const BODY: &str = include_str!("screen.fx");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    Tube,
    Flat,
    Lines,
    Sharp,
}

/// The effect for `value` (a choice of `emusettings::FILTER`) on `system`.
/// `None`: nothing to draw; `Err`: why it can't be drawn.
pub(super) fn effect(system: &System, value: &str, aspect: Option<&str>) -> Result<Option<String>, String> {
    let screen = system.screen();
    let look = match (value, screen) {
        ("auto", Some(s)) if s.kind == ScreenKind::Tube => Look::Tube,
        ("auto", Some(_)) => Look::Flat,
        ("crt", _) => Look::Tube,
        ("lcd", _) => Look::Flat,
        ("scanlines", _) => Look::Lines,
        ("sharp", Some(_)) => Look::Sharp,
        ("sharp", None) => return Err(format!("romforge doesn't know {}'s own pixels", system.name)),
        _ => return Ok(None),
    };
    // A system of today asked to look like a television: 240 lines.
    let screen = screen.unwrap_or(Screen {
        kind: ScreenKind::Colour,
        width: 427,
        height: 240,
        shape: 0.0,
        colours: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    });
    Ok(Some(fill(look, system, &screen, aspect)))
}

fn fill(look: Look, system: &System, s: &Screen, aspect: Option<&str>) -> String {
    let shape = match aspect {
        Some("stretch") => 0.0,
        Some("4:3") if s.kind == ScreenKind::Tube => 4.0 / 3.0,
        Some("16:9") if s.kind == ScreenKind::Tube => 16.0 / 9.0,
        _ => s.shape,
    };
    let own_colours = match look {
        Look::Tube => s.kind == ScreenKind::Tube,
        Look::Flat => s.kind == ScreenKind::Colour,
        Look::Lines | Look::Sharp => false,
    };
    let plain = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let to = if own_colours { s.colours } else { plain };
    // An arcade cabinet's screen can stand on its side, which romforge
    // doesn't know: no rows, which would run the wrong way.
    let rows = |r: f32| if system.arcade { 0.0 } else { r };
    let grey = s.kind == ScreenKind::Grey;
    let stripes: [f32; 3] = if grey {
        [0.5; 3]
    } else {
        [1.0 / 6.0, 0.5, 5.0 / 6.0]
    };
    // (Rows, RowsBright, Columns, Mask, Beam, Gamma, Gain)
    let (r, bright, columns, mask, beam, gamma, gain) = match look {
        Look::Tube => (rows(0.8), 0.45, 0.0, 0.1, 0.3, 2.4, 0.9),
        Look::Flat => (0.3, 1.0, if grey { 0.3 } else { 0.35 }, 0.0, 0.0, 2.2, 0.9),
        Look::Lines => (rows(0.35), 0.6, 0.0, 0.0, 0.0, 2.2, 0.97),
        Look::Sharp => (0.0, 1.0, 0.0, 0.0, 0.0, 2.2, 1.0),
    };
    let numbers = [
        ("Shape", shape),
        ("Gamma", gamma),
        ("Rows", r),
        ("RowsBright", bright),
        ("Columns", columns),
        ("Mask", mask),
        ("Beam", beam),
        ("Sharp", if look == Look::Sharp { 1.0 } else { 0.0 }),
    ];
    let threes = [
        ("ToRed", to[0]),
        ("ToGreen", to[1]),
        ("ToBlue", to[2]),
        ("Stripes", stripes),
    ];
    let mut out = format!(
        "// Written by romforge (Emulator Settings, Screen filter): {} as {look:?}.\nstatic const float2 Native = float2({:.1}, {:.1});\n",
        system.key, s.width as f32, s.height as f32
    );
    for (name, v) in numbers {
        out.push_str(&format!("static const float {name} = {v:.4};\n"));
    }
    for (name, [a, b, c]) in threes {
        out.push_str(&format!(
            "static const float3 {name} = float3({a:.4}, {b:.4}, {c:.4});\n"
        ));
    }
    // gamescope makes a buffer for an effect's uniforms and checks no size,
    // so there has to be one.
    out + &format!("uniform float Gain = {gain:.4};\n") + BODY
}
