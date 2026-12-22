//! vkBasalt (zlib licence), the Vulkan layer that draws ReShade effects in
//! a program's own picture: the filters outside gamescope. romforge doesn't
//! ship it; distributions package it, and Flathub has it for Flatpaks. Each
//! emulator gets a config of romforge's own
//! (`$XDG_CONFIG_HOME/romforge/filters/`), so the user's stays as it is.
//! Checked with vkBasalt 0.3.2.10, December 2026. It doesn't read its config
//! again while it runs.

use std::path::{Path, PathBuf};

use crate::Error;
use crate::framegen::find::{self, FlatpakLayer};
use crate::framegen::{can as has_vulkan, keep_layer_in_sight, put, use_vulkan};
use crate::launch::{self, Env, LaunchSpec};

const LAYER: &str = "vkBasalt.json";
const EXTENSION: &str = "org.freedesktop.Platform.VulkanLayer.vkBasalt";

/// What the filters need, and what is there.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Status {
    /// In gamescope, which draws them itself.
    pub gamescope: bool,
    /// vkBasalt for programs outside Flatpak.
    pub layer: Option<PathBuf>,
    pub flatpaks: Vec<FlatpakLayer>,
    /// Nothing is missing for any installed emulator.
    pub ready: bool,
    /// What is missing, each with what to do about it.
    pub missing: Vec<String>,
    /// romforge can install vkBasalt for Flatpaks.
    pub can_install: bool,
}

/// What is there and what is missing for the installed emulators.
pub fn status(env: &Env) -> Status {
    status_in(env, super::in_gamescope())
}

pub(super) fn status_in(env: &Env, gamescope: bool) -> Status {
    let reach = find::reach(env, EXTENSION, |_| true);
    let layer = find::layer_named(env, LAYER);
    let mut missing = Vec::new();
    if !gamescope {
        if layer.is_none() && (reach.programs || reach.flatpaks.is_empty()) {
            missing.push(
                "vkBasalt isn't installed: most distributions have it as the package \"vkbasalt\". Steam's Game Mode doesn't need it."
                    .to_owned(),
            );
        }
        for f in reach.flatpaks.iter().filter(|f| !f.installed) {
            missing.push(format!(
                "vkBasalt for Flatpaks ({}) isn't installed, for {}.",
                f.branch,
                f.emulators.join(", ")
            ));
        }
        for e in &reach.unknown {
            missing.push(format!(
                "{e}'s Flatpak uses a runtime vkBasalt isn't made for: update it."
            ));
        }
    }
    let lacking = !gamescope && reach.flatpaks.iter().any(|f| !f.installed);
    Status {
        gamescope,
        layer,
        ready: missing.is_empty(),
        missing,
        can_install: lacking && crate::obtain::flatpak_tool(env).is_some(),
        flatpaks: reach.flatpaks,
    }
}

/// Install vkBasalt from Flathub for the runtimes the installed emulators
/// use and lack it for. Returns those runtimes.
pub fn install_layers(env: &Env) -> Result<Vec<&'static str>, Error> {
    find::install_extension(env, EXTENSION, &status_in(env, false).flatpaks)
}

/// Start `spec`'s emulator with `effect` drawn by vkBasalt.
pub(super) fn turn_on(env: &Env, spec: &mut LaunchSpec, name: &str, effect: String) -> Result<(), String> {
    let nvidia = crate::host::seen(Path::new("/proc/driver/nvidia/version")).exists();
    turn_on_with(env, spec, name, effect, nvidia)
}

pub(super) fn turn_on_with(
    env: &Env,
    spec: &mut LaunchSpec,
    name: &str,
    effect: String,
    nvidia: bool,
) -> Result<(), String> {
    let label = launch::known(name).map_or(name, |e| e.label);
    let config = &env.user.as_ref().ok_or("no home folder")?.xdg.config;
    let dir = config.join(crate::layout::APP_DIR).join("filters");
    let layer = match find::flatpak_id(spec).map(str::to_owned) {
        Some(id) => {
            let branch = find::branch_of(env, &id)
                .ok_or_else(|| format!("{label}'s Flatpak runtime isn't one vkBasalt is made for"))?;
            if !find::has_extension(env, EXTENSION, branch) {
                return Err(format!(
                    "vkBasalt isn't installed for Flatpaks ({branch}): Emulator Settings installs it"
                ));
            }
            None
        }
        None => Some(
            find::layer_named(env, LAYER)
                .ok_or("vkBasalt isn't installed (most distributions have it as \"vkbasalt\")")?,
        ),
    };
    let vulkan = has_vulkan(name) && use_vulkan(spec, name).is_ok();
    // RetroArch goes back to OpenGL for a core that needs it.
    if !vulkan || name == "retroarch" {
        if !nvidia {
            put(spec, "MESA_LOADER_DRIVER_OVERRIDE", "zink");
            put(spec, "GALLIUM_DRIVER", "zink");
        } else if !vulkan {
            return Err(format!(
                "{label} draws with OpenGL, which NVIDIA's driver keeps from vkBasalt"
            ));
        }
    }
    // A plain file name: a user's own emulator can be called anything.
    let plain: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' })
        .collect();
    let (conf, fx) = (dir.join(format!("{plain}.conf")), dir.join(format!("{plain}.fx")));
    put(spec, "ENABLE_VKBASALT", "1");
    put(spec, "VKBASALT_CONFIG_FILE", &conf.to_string_lossy());
    match layer {
        Some(layer) => keep_layer_in_sight(env, spec, &layer),
        None => {
            if !dir.to_string_lossy().contains(':') {
                spec.args.insert(1, format!("--filesystem={}:ro", dir.display()));
            }
        }
    }
    spec.prepare.whole.push((conf, config_text(&dir, &fx)));
    spec.prepare.whole.push((fx, effect));
    Ok(())
}

fn config_text(dir: &Path, fx: &Path) -> String {
    // Quoted, spaces and `#` are kept; it has no escapes.
    let quoted = |p: &Path| format!("\"{}\"", p.display());
    format!(
        "# Written by romforge (Emulator Settings, Screen filter).\neffects = romforge\nromforge = {}\nreshadeTexturePath = {}\nreshadeIncludePath = {}\n",
        quoted(fx),
        quoted(dir),
        quoted(dir)
    )
}
