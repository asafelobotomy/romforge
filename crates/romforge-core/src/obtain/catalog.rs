//! The Emulators page's list of every emulator romforge knows, grouped by
//! the platforms each plays, with a line on what it is and its latest
//! release (`versions.rs`).

use crate::launch::{self, Env, KnownEmulator, RETROARCH};
use crate::systems;

/// One emulator in the list.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CatalogEntry {
    pub name: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    pub installed: bool,
    /// Its last release, when discontinued.
    pub discontinued: Option<&'static str>,
}

/// The emulators that play the same platforms. RetroArch's group has
/// none named: it plays many, through its cores.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CatalogGroup {
    pub platforms: Vec<&'static str>,
    pub emulators: Vec<CatalogEntry>,
}

/// Every emulator with settings of its own (MAME's machines are MAME),
/// grouped by the platforms it plays, in the systems table's order;
/// RetroArch first. Within a group by name.
pub fn catalog(env: &Env) -> Vec<CatalogGroup> {
    let mut groups: Vec<(usize, CatalogGroup)> = Vec::new();
    for e in crate::emusettings::with_settings() {
        let platforms: Vec<(usize, &'static str)> = if e.name == RETROARCH.name {
            Vec::new()
        } else {
            systems::SYSTEMS
                .iter()
                .enumerate()
                .filter(|(_, s)| !s.emulators.is_empty() && launch::runs(s, e.settings_name()))
                .map(|(i, s)| (i, s.name))
                .collect()
        };
        let first = platforms.first().map_or(0, |p| p.0 + 1);
        let platforms: Vec<&str> = platforms.into_iter().map(|p| p.1).collect();
        let entry = CatalogEntry {
            name: e.name,
            label: e.label,
            about: about(e),
            installed: env.find(e).is_some(),
            discontinued: e.discontinued,
        };
        match groups.iter_mut().find(|(_, g)| g.platforms == platforms) {
            Some((_, g)) => g.emulators.push(entry),
            None => groups.push((
                first,
                CatalogGroup {
                    platforms,
                    emulators: vec![entry],
                },
            )),
        }
    }
    groups.sort_by_key(|(i, _)| *i);
    groups
        .into_iter()
        .map(|(_, mut g)| {
            g.emulators.sort_by_key(|e| e.label.to_ascii_lowercase());
            g
        })
        .collect()
}

/// A line on what `e` is.
pub fn about(e: &KnownEmulator) -> &'static str {
    match e.name {
        "retroarch" => "The libretro frontend: one program that plays many platforms through its cores.",
        "duckstation" => {
            "Fast, accurate PlayStation emulator with upscaling and a game pad-friendly interface."
        }
        "pcsx2" => "The long-standing PlayStation 2 emulator, with upscaling and widescreen patches.",
        "dolphin" => "GameCube and Wii emulator, with HD rendering and netplay.",
        "ppsspp" => "PSP emulator that runs most games at full speed, with upscaling.",
        "flycast" => "Dreamcast, Naomi and Atomiswave emulator.",
        "mgba" => "Accurate Game Boy Advance emulator that also plays Game Boy and Game Boy Color.",
        "melonds" => "Nintendo DS emulator aiming for accuracy, with DSi and local wireless support.",
        "xemu" => "Original Xbox emulator, based on QEMU; needs the console's BIOS and hard disk image.",
        "rpcs3" => "PlayStation 3 emulator; needs Sony's firmware, which it installs itself.",
        "mednafen" => {
            "Multi-system emulator for the command line, known for accuracy (Saturn, PlayStation, PC Engine)."
        }
        "cemu" => "Wii U emulator.",
        "eden" => "Nintendo Switch emulator carried on from yuzu.",
        "citron" => "Nintendo Switch emulator carried on from yuzu.",
        "ryujinx" => "Nintendo Switch emulator written in C#, carried on by its community.",
        "yuzu" => "Nintendo Switch emulator, discontinued in 2024.",
        "azahar" => "Nintendo 3DS emulator, the successor of Citra and Lime3DS.",
        "lime3ds" => "Nintendo 3DS emulator carried on from Citra, merged into Azahar.",
        "citra" => "The original Nintendo 3DS emulator, discontinued in 2024.",
        "dosbox-staging" => "Modern DOSBox for MS-DOS games, with better sound and video.",
        "dosbox-x" => "DOSBox for MS-DOS and Windows 9x, with more hardware emulated.",
        "scummvm" => "Plays classic point-and-click adventure games by replacing their engines.",
        "mame" => "Arcade machines and many computers and consoles, aiming to document the hardware.",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouped_by_platform_retroarch_first_each_described() {
        let groups = catalog(&Env::default());
        assert!(groups[0].platforms.is_empty() && groups[0].emulators[0].name == "retroarch");
        let of = |name: &str| {
            groups
                .iter()
                .find(|g| g.emulators.iter().any(|e| e.name == name))
                .unwrap()
        };
        assert_eq!(of("dolphin").platforms, ["Nintendo GameCube", "Nintendo Wii"]);
        let switch: Vec<&str> = of("eden").emulators.iter().map(|e| e.label).collect();
        assert_eq!(switch, ["Citron", "Eden", "Ryujinx", "yuzu"]);
        assert!(
            groups
                .iter()
                .flat_map(|g| &g.emulators)
                .all(|e| !e.about.is_empty() && !e.installed)
        );
        assert!(
            groups
                .iter()
                .flat_map(|g| &g.emulators)
                .all(|e| e.name != "mame-fm7")
        );
    }
}
