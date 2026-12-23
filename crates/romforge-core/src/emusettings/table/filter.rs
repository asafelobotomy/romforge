//! The filter over the picture: applied by romforge whatever the emulator
//! (`crate::filters`), not written to its config.

use super::{Setting, choice};

pub(super) const FILTER: &[Setting] = &[Setting {
    default: "off",
    ..choice(
        "filter",
        "Screen filter",
        "romforge's own look over the picture, the same in every emulator. Automatic: a tube television for consoles that had one, the handheld's own screen for handhelds, nothing for newer systems. Menus and messages in the emulator get it too, and Sharp pixels makes those blocky.",
        &[
            ("off", "Off"),
            ("auto", "Automatic"),
            ("crt", "Tube television"),
            ("lcd", "Handheld screen"),
            ("scanlines", "Light scan lines"),
            ("sharp", "Sharp pixels"),
        ],
        &[],
    )
}];
