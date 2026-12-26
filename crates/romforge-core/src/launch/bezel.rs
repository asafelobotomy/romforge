//! Frames around the picture (bezels): what fills the bars beside a 4:3
//! or handheld picture on a wide screen. romforge draws its own plain
//! frame (nothing downloaded, nothing of anyone else's), one PNG per
//! system shape and screen size, and RetroArch shows it as an overlay
//! stretched over the screen. RetroArch only: the standalone emulators
//! have no such layer.
//!
//! Read in RetroArch 1.22.2: `tasks/task_overlay.c` (the overlay file's
//! keys), `configuration.c` (`input_overlay*`, `aspect_ratio_index`) and
//! `gfx/video_defines.h` (4:3 is index 0). The frame's hole is where a
//! picture of the system's shape sits at full height, so the shape has
//! to be right: consoles are held at 4:3 while frames are on (cores
//! differ in what they report for them); handhelds keep their core's.

use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage};

/// The setting's key in `retroarch.cfg`.
pub const ENABLE: &str = "input_overlay_enable";
/// Narrower bars than this get no frame.
const MIN_BAR: u32 = 24;
/// In the frame's file name: a new look makes new files.
const LOOK: u32 = 1;

/// The picture's shape for a system RetroArch runs, width to height;
/// `None`: no frame (wide or changing pictures: arcade, DS, PSP, DOS).
pub fn shape(system: &str) -> Option<(u32, u32)> {
    Some(match system {
        "NES" | "SNES" | "N64" | "Genesis" | "Master System" | "Saturn" | "Dreamcast" | "PlayStation"
        | "Atari 2600" | "Atari 7800" | "TurboGrafx-16" | "TurboGrafx-CD" | "Neo Geo" | "Sega CD"
        | "Sega 32X" | "Atari Jaguar" => (4, 3),
        // Its pixels are wider than tall: 160 x 144 fill 4:3, as the
        // screen filters draw it (`systems/screens.rs`).
        "Game Gear" => (4, 3),
        "Game Boy" | "Game Boy Color" => (10, 9),
        "Game Boy Advance" => (3, 2),
        _ => return None,
    })
}

/// The screen's size: `ROMFORGE_SCREEN=1920x1080` when set, else the
/// first connected display's preferred mode (`/sys/class/drm`, turned
/// landscape: a Steam Deck's panel is 800x1280), else 1920x1080.
pub fn screen() -> (u32, u32) {
    screen_from(
        std::env::var("ROMFORGE_SCREEN").ok().as_deref(),
        Path::new("/sys/class/drm"),
    )
}

fn screen_from(var: Option<&str>, drm: &Path) -> (u32, u32) {
    let size = |s: &str| {
        let (w, h) = s.trim().split_once('x')?;
        let h: String = h.chars().take_while(char::is_ascii_digit).collect();
        Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)).filter(|(w, h)| *w >= 320 && *h >= 200)
    };
    if let Some(s) = var.and_then(size) {
        return s;
    }
    let mut cards: Vec<PathBuf> = std::fs::read_dir(drm)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    cards.sort();
    cards
        .iter()
        .filter(|c| std::fs::read_to_string(c.join("status")).is_ok_and(|s| s.trim() == "connected"))
        .find_map(|c| size(std::fs::read_to_string(c.join("modes")).ok()?.lines().next()?))
        .map_or((1920, 1080), |(w, h)| (w.max(h), w.min(h)))
}

/// Where the picture sits on `screen`: its left edge and width, at full
/// height. `None` when it leaves no bars worth a frame.
pub fn hole(screen: (u32, u32), shape: (u32, u32)) -> Option<(u32, u32)> {
    let w = (u64::from(screen.1) * u64::from(shape.0) / u64::from(shape.1)) as u32;
    let bar = screen.0.checked_sub(w)? / 2;
    (bar >= MIN_BAR).then_some((bar, w))
}

/// The frame for `screen`: dark bars with a soft shadow towards the
/// picture and a thin lit edge beside it; the picture's place clear.
pub fn draw(screen: (u32, u32), shape: (u32, u32)) -> Option<RgbaImage> {
    let (left, w) = hole(screen, shape)?;
    let right = left + w;
    let mut img = RgbaImage::new(screen.0, screen.1);
    let edge = (screen.1 / 270).max(2);
    for (x, y, px) in img.enumerate_pixels_mut() {
        if x >= left && x < right {
            continue;
        }
        // How far from the picture, in pixels.
        let d = if x < left { left - 1 - x } else { x - right };
        let down = y as f32 / screen.1 as f32;
        let mut v = 30.0 - 12.0 * down;
        // The shadow the frame casts towards the glass.
        v *= 0.55 + 0.45 * (d as f32 / (screen.1 as f32 / 9.0)).min(1.0);
        // A fine grain, the same on every run.
        let n = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)) >> 13 & 3;
        v += n as f32 - 1.5;
        if d >= edge && d < edge * 2 {
            v += 26.0 - 10.0 * down;
        }
        let v = v.clamp(0.0, 255.0) as u8;
        *px = Rgba([v, v, v.saturating_add(3), 255]);
    }
    Some(img)
}

/// An overlay of the user's own in RetroArch's config folder `dir`: one
/// set in `retroarch.cfg` (All settings) that isn't a frame of romforge's.
/// It is theirs to keep: romforge then names no frame over it.
fn own_overlay(dir: &Path) -> bool {
    let text = std::fs::read_to_string(dir.join(super::files::RETROARCH)).unwrap_or_default();
    super::read(super::Format::RetroArch, &text)
        .iter()
        .any(|(k, v)| k == "input_overlay" && !v.is_empty() && !Path::new(v).starts_with(dir.join("bezels")))
}

/// A frame to draw: its file, the screen's size and the picture's shape.
pub type Frame = (PathBuf, (u32, u32), (u32, u32));

/// One system's frame for RetroArch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bezel {
    /// For the system's own config file (`systems/<system>.cfg`).
    pub keys: Vec<(String, String)>,
    pub remove: Vec<String>,
    /// The overlay's file and its text.
    pub overlay: (PathBuf, String),
    /// The picture [`write`] makes: where, for which screen and shape.
    pub frame: Frame,
}

/// The frame of `system` in RetroArch's config folder `dir`; `on`: frames
/// are on for every game (one game's own setting can still turn its on).
/// Without a frame for it, or with an overlay of the user's own set for
/// RetroArch ([`own_overlay`]: the setting then turns theirs on), the keys
/// are taken out.
pub fn retroarch(dir: &Path, system: &str, on: bool, screen: (u32, u32)) -> Result<Bezel, Vec<String>> {
    let all = [
        "input_overlay",
        "input_overlay_opacity",
        "input_overlay_auto_scale",
        "input_overlay_hide_when_gamepad_connected",
        "aspect_ratio_index",
    ];
    let shape = shape(system).filter(|s| hole(screen, *s).is_some() && !own_overlay(dir));
    let Some(shape) = shape else {
        return Err(all.iter().map(|k| (*k).to_owned()).collect());
    };
    let folder = dir.join("bezels");
    let name = format!("{}x{}-{}x{}-v{LOOK}", shape.0, shape.1, screen.0, screen.1);
    let cfg = folder.join(format!("{name}.cfg"));
    let s = |k: &str, v: &str| (k.to_owned(), v.to_owned());
    let mut keys = vec![
        s("input_overlay", &cfg.to_string_lossy()),
        s("input_overlay_opacity", "1.000000"),
        s("input_overlay_auto_scale", "false"),
        s("input_overlay_hide_when_gamepad_connected", "false"),
    ];
    let mut remove = Vec::new();
    if on && shape == (4, 3) {
        keys.push(s("aspect_ratio_index", "0"));
    } else {
        remove.push("aspect_ratio_index".to_owned());
    }
    Ok(Bezel {
        keys,
        remove,
        overlay: (
            cfg,
            format!(
                "overlays = 1\noverlay0_overlay = \"{name}.png\"\noverlay0_full_screen = true\noverlay0_descs = 0\n"
            ),
        ),
        frame: (folder.join(format!("{name}.png")), screen, shape),
    })
}

/// Draw the frames that aren't there yet.
pub fn write(frames: &[Frame]) -> Result<(), crate::Error> {
    for (path, screen, shape) in frames {
        if path.is_file() {
            continue;
        }
        let Some(img) = draw(*screen, *shape) else {
            continue;
        };
        let mut png = std::io::Cursor::new(Vec::new());
        img.write_to(&mut png, image::ImageFormat::Png)
            .map_err(|e| crate::Error::Launch(format!("{}: {e}", path.display())))?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        crate::atomic::write(path, png.get_ref())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hole_is_the_pictures_place_at_full_height() {
        assert_eq!(hole((1920, 1080), (4, 3)), Some((240, 1440)));
        assert_eq!(hole((1280, 800), (4, 3)), Some((107, 1066)));
        assert_eq!(hole((1920, 1080), (10, 9)), Some((360, 1200)));
        assert_eq!(hole((1280, 800), (3, 2)), Some((40, 1200)));
        assert_eq!(hole((1024, 768), (4, 3)), None, "a 4:3 screen has no bars");
        assert_eq!(hole((1280, 1024), (3, 2)), None, "wider than the screen");
    }

    #[test]
    fn the_frame_is_clear_where_the_picture_is_and_solid_beside_it() {
        let img = draw((640, 360), (4, 3)).unwrap();
        assert_eq!(img.dimensions(), (640, 360));
        assert_eq!(img.get_pixel(320, 180).0[3], 0);
        assert_eq!((img.get_pixel(80, 0).0[3], img.get_pixel(559, 359).0[3]), (0, 0));
        assert_eq!(
            (img.get_pixel(79, 0).0[3], img.get_pixel(560, 359).0[3]),
            (255, 255)
        );
        assert_eq!(img, draw((640, 360), (4, 3)).unwrap(), "the same every time");
        assert!(draw((640, 480), (4, 3)).is_none());
    }

    #[test]
    fn the_screen_is_the_variable_then_the_first_connected_display() {
        let t = tempfile::tempdir().unwrap();
        let card = |name: &str, status: &str, modes: &str| {
            let d = t.path().join(name);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("status"), status).unwrap();
            std::fs::write(d.join("modes"), modes).unwrap();
        };
        assert_eq!(screen_from(None, t.path()), (1920, 1080));
        card("card0-DP-1", "disconnected\n", "3840x2160\n");
        card("card0-eDP-1", "connected\n", "800x1280\n800x600\n");
        assert_eq!(
            screen_from(None, t.path()),
            (1280, 800),
            "a Deck's panel, landscape"
        );
        assert_eq!(screen_from(Some("2560x1440"), t.path()), (2560, 1440));
        assert_eq!(screen_from(Some("big"), t.path()), (1280, 800));
    }

    #[test]
    fn retroarch_gets_the_overlay_and_consoles_are_held_at_four_to_three() {
        let dir = Path::new("/cfg");
        let b = retroarch(dir, "SNES", true, (1920, 1080)).unwrap();
        assert!(
            b.keys
                .contains(&("input_overlay".into(), "/cfg/bezels/4x3-1920x1080-v1.cfg".into()))
        );
        assert!(b.keys.contains(&("aspect_ratio_index".into(), "0".into())));
        assert!(
            b.overlay
                .1
                .contains("overlay0_overlay = \"4x3-1920x1080-v1.png\"")
        );
        assert_eq!(
            b.frame,
            (dir.join("bezels/4x3-1920x1080-v1.png"), (1920, 1080), (4, 3))
        );
        // Off for every game: the overlay is still named, for one game's own
        // setting; the shape is the core's again.
        let off = retroarch(dir, "SNES", false, (1920, 1080)).unwrap();
        assert_eq!(off.remove, ["aspect_ratio_index"]);
        let gb = retroarch(dir, "Game Boy", true, (1920, 1080)).unwrap();
        assert_eq!(
            gb.remove,
            ["aspect_ratio_index"],
            "a handheld keeps its core's shape"
        );
        // No frame: its keys go.
        assert!(
            retroarch(dir, "PSP", true, (1920, 1080))
                .unwrap_err()
                .contains(&"input_overlay".to_owned())
        );
        assert!(retroarch(dir, "SNES", true, (1024, 768)).is_err());
        // The same shape as the screen filters draw to, for every system.
        for s in crate::systems::SYSTEMS {
            if let (Some((w, h)), Some(screen)) = (shape(s.key), s.screen()) {
                assert!((w as f32 / h as f32 - screen.shape).abs() < 0.01, "{}", s.key);
            }
        }

        // An overlay of the user's own (All settings) is kept: no frame of
        // romforge's is named over it; one of romforge's frames isn't theirs.
        let t = tempfile::tempdir().unwrap();
        let cfg = t.path().join("retroarch.cfg");
        std::fs::write(&cfg, "input_overlay = \"/home/me/packs/snes.cfg\"\n").unwrap();
        let theirs = retroarch(t.path(), "SNES", true, (1920, 1080)).unwrap_err();
        assert!(
            theirs.contains(&"input_overlay".to_owned()) && theirs.contains(&"aspect_ratio_index".to_owned())
        );
        let ours = t.path().join("bezels/4x3-1920x1080-v1.cfg");
        std::fs::write(&cfg, format!("input_overlay = \"{}\"\n", ours.display())).unwrap();
        assert!(retroarch(t.path(), "SNES", true, (1920, 1080)).is_ok());
        std::fs::write(&cfg, "input_overlay = \"\"\n").unwrap();
        assert!(retroarch(t.path(), "SNES", true, (1920, 1080)).is_ok());

        let frame = (t.path().join("b/f.png"), (320, 200), (4, 3));
        write(std::slice::from_ref(&frame)).unwrap();
        assert_eq!(
            image::open(&frame.0).unwrap().to_rgba8(),
            draw((320, 200), (4, 3)).unwrap()
        );
    }
}
