use super::*;

/// The screen a system was made for, for the filters that bring its look
/// back (`crate::filters`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub kind: ScreenKind,
    /// Its picture in its own pixels, as its first emulator shows it (a
    /// television's borders left out where that one leaves them out).
    pub width: u16,
    pub height: u16,
    /// Width over height as it was seen; 0: unknown, the whole window.
    pub shape: f32,
    /// Its red, green and blue (rows) on an sRGB display.
    pub colours: [[f32; 3]; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenKind {
    /// A television or monitor with a tube.
    Tube,
    /// A flat screen with red, green and blue stripes.
    Colour,
    /// A flat screen of one colour.
    Grey,
}
use ScreenKind::*;

const SRGB: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
/// A Sony Trinitron's phosphors (chromaticities R 0.621/0.340, G
/// 0.281/0.606, B 0.152/0.067, color.org's) at a D65 white.
const TUBE: [[f32; 3]; 3] = [[1.085, -0.085, 0.0], [0.028, 0.959, 0.013], [0.004, 0.013, 0.983]];
/// Measured by Pokefan531 for hunterk's LCD colour shaders (libretro's
/// slang-shaders, `handheld/shaders/color`, public domain): GBA SP
/// (AGS-101), DS and PSP-1000.
const GBA_SP: [[f32; 3]; 3] = [[0.96, 0.11, -0.07], [0.0325, 0.89, 0.0775], [0.001, -0.03, 1.029]];
const DS: [[f32; 3]; 3] = [
    [0.835, 0.27, -0.105],
    [0.10, 0.6375, 0.2625],
    [0.105, 0.175, 0.72],
];
const PSP: [[f32; 3]; 3] = [
    [0.965, 0.185, -0.15],
    [0.0425, 0.79, 0.1675],
    [0.0175, 0.01, 0.9725],
];

const fn screen(
    kind: ScreenKind,
    width: u16,
    height: u16,
    shape: f32,
    colours: [[f32; 3]; 3],
) -> Option<Screen> {
    Some(Screen {
        kind,
        width,
        height,
        shape,
        colours,
    })
}

/// A television or monitor, 4:3, showing this many pixels and lines.
const fn tube(width: u16, height: u16) -> Option<Screen> {
    screen(Tube, width, height, 4.0 / 3.0, TUBE)
}

/// A handheld's screen with square pixels.
const fn flat(kind: ScreenKind, width: u16, height: u16, colours: [[f32; 3]; 3]) -> Option<Screen> {
    screen(kind, width, height, width as f32 / height as f32, colours)
}

/// The one table of screens. A system not listed follows [`System::screen`]'s
/// rule. Lines as the first emulator listed for each shows them; computers'
/// include their borders.
const SCREENS: &[(&str, Option<Screen>)] = &[
    ("SNES", tube(256, 224)),
    ("NES", tube(256, 240)),
    ("FDS", tube(256, 240)),
    ("Genesis", tube(320, 224)),
    ("Sega CD", tube(320, 224)),
    ("Sega 32X", tube(320, 224)),
    ("Sega Pico", tube(320, 224)),
    ("Master System", tube(256, 192)),
    ("SG-1000", tube(256, 192)),
    ("ColecoVision", tube(256, 192)),
    ("TurboGrafx-16", tube(256, 240)),
    ("TurboGrafx-CD", tube(256, 240)),
    ("SuperGrafx", tube(256, 240)),
    ("Neo Geo", tube(320, 224)),
    ("Neo Geo CD", tube(320, 224)),
    ("Intellivision", tube(352, 224)),
    ("Commodore 64", tube(384, 272)),
    ("Amstrad CPC", tube(384, 272)),
    ("Amiga", tube(360, 288)),
    // Monitors with twice a television's lines.
    ("PC-98", tube(640, 400)),
    ("DOS", tube(640, 400)),
    ("ScummVM", tube(640, 400)),
    // 480 lines, half at a time.
    ("GameCube", tube(640, 480)),
    ("Wii", tube(640, 480)),
    ("Dreamcast", tube(640, 480)),
    ("Naomi", tube(640, 480)),
    ("Atomiswave", tube(640, 480)),
    ("PlayStation 2", tube(640, 480)),
    ("Xbox", tube(640, 480)),
    ("Triforce", tube(640, 480)),
    ("Chihiro", tube(640, 480)),
    // Lines drawn as lines, no rows.
    ("Vectrex", None),
    ("Game Boy", flat(Grey, 160, 144, SRGB)),
    // The colours of these are the emulator's: Gambatte corrects the Game
    // Boy Color's itself.
    ("Game Boy Color", flat(Colour, 160, 144, SRGB)),
    ("Game Boy Advance", flat(Colour, 240, 160, GBA_SP)),
    // Both screens, one above the other (melonDS's and Azahar's default).
    ("Nintendo DS", flat(Colour, 256, 384, DS)),
    ("Nintendo 3DS", flat(Colour, 400, 480, SRGB)),
    ("PSP", flat(Colour, 480, 272, PSP)),
    ("Game Gear", screen(Colour, 160, 144, 4.0 / 3.0, SRGB)),
    ("Lynx", flat(Colour, 160, 102, SRGB)),
    ("Neo Geo Pocket", flat(Colour, 160, 152, SRGB)),
    ("WonderSwan", flat(Colour, 224, 144, SRGB)),
    ("Virtual Boy", flat(Grey, 384, 224, SRGB)),
    ("Pokemon Mini", flat(Grey, 96, 64, SRGB)),
    ("Supervision", flat(Grey, 160, 160, SRGB)),
    ("Mega Duck", flat(Grey, 160, 144, SRGB)),
];

impl System {
    /// The screen it was made for; `None`: a flat television or a computer
    /// of today, or one romforge doesn't know. Not listed: a console or
    /// home computer from before flat televisions had a 4:3 tube with 240
    /// lines, which is right for most and near for the rest.
    pub fn screen(&self) -> Option<Screen> {
        if let Some((_, s)) = SCREENS.iter().find(|(k, _)| *k == self.key) {
            return *s;
        }
        let tube_era = self.release_year < 2005 && !matches!(self.key, "PC" | "Mac");
        (tube_era && !self.is_handheld).then(|| tube(320, 240)).flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_screen_is_a_system_s_and_white_stays_white() {
        for (key, screen) in SCREENS {
            assert!(by_key(key).is_some(), "{key}");
            for row in screen.iter().flat_map(|s| s.colours) {
                assert!((row.iter().sum::<f32>() - 1.0).abs() < 0.002, "{key}: {row:?}");
            }
        }
    }

    #[test]
    fn systems_not_listed_follow_the_rule() {
        let of = |k: &str| by_key(k).unwrap().screen();
        assert_eq!(of("PlayStation").map(|s| s.height), Some(240));
        for modern in ["PlayStation 3", "Nintendo Switch", "Wii U", "PC", "Palm OS"] {
            assert_eq!(of(modern), None, "{modern}");
        }
        assert_eq!(of("Game Boy Advance").map(|s| s.kind), Some(Colour));
    }
}
