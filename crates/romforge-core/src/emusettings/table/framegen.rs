//! Frame generation through lsfg-vk: applied at a game's start and while
//! it runs (`crate::framegen`), not written to an emulator's config.

use super::{Setting, choice, config};

pub(super) const FRAMEGEN: &[Setting] = &[
    choice(
        "framegen",
        "Frame generation",
        "Smoother motion from frames made between the game's own, by lsfg-vk with Lossless Scaling (sold on Steam). It adds some input lag, and draws with Vulkan where the renderer is left to the emulator. Not set: lsfg-vk decides itself, as the Decky plugin or its own app has it.",
        &[("off", "Off"), ("2", "2×"), ("3", "3×"), ("4", "4×")],
        &[],
    ),
    choice(
        "framegen_flow",
        "Frame generation: motion detail",
        "How finely motion is followed. Lower is lighter on the graphics card (80% or less suits a handheld), higher is cleaner. Not set: 100%.",
        &[
            ("1.0", "100%"),
            ("0.8", "80%"),
            ("0.6", "60%"),
            ("0.5", "50%"),
            ("0.25", "25%"),
        ],
        &[],
    ),
    config(
        "framegen_fast",
        "Frame generation: performance mode",
        "A much lighter model, for a small loss in quality.",
        &[],
    ),
];
