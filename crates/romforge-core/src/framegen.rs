//! Frame generation for games through lsfg-vk 2 (lsfg-vk.dev), the Vulkan
//! layer that runs Lossless Scaling's frame generation on Linux and that the
//! Decky plugin "Decky LSFG-VK" installs on a Steam Deck.
//!
//! romforge ships neither lsfg-vk (CC BY-NC-ND) nor Lossless Scaling (sold
//! on Steam): it finds what is installed ([`Status`]) and turns it on for an
//! emulator it starts ([`add`]), from a config of romforge's own
//! (`$XDG_CONFIG_HOME/romforge/lsfg-vk/<emulator>.toml`), so the user's and
//! the Decky plugin's stay as they are. lsfg-vk reads that file again when it
//! changes, so the settings apply to a game that is running ([`refresh`]).
//!
//! The settings are three of Emulator Settings' (`emusettings::FRAMEGEN`):
//! for every emulator, one, or one game. Unset, lsfg-vk decides itself, as
//! before. romforge's own windows never load the layer ([`keep_out`]).
//! Names read in lsfg-vk's documentation and the plugin's source (0.14,
//! lsfg-vk 2.0 and 2.1), December 2026.

use std::path::{Path, PathBuf};

use rusqlite::Connection;

use crate::Error;
use crate::emusettings::{self, Values};
use crate::launch::{self, Env, LaunchSpec, Playing};

pub(crate) mod find;
mod own;
pub use find::{FlatpakLayer, Status, install_layers, status};
pub(crate) use own::give_back;
pub use own::keep_out;

/// The profile's name in romforge's config, asked for by name.
const PROFILE: &str = "romforge";
/// Emulators that draw with OpenGL or in software only: no Vulkan to add
/// frames to.
const NO_VULKAN: &[&str] = &[
    "melonds",
    "mgba",
    "mednafen",
    "dosbox-staging",
    "dosbox-x",
    "scummvm",
];

/// Whether lsfg-vk can do anything for the emulator `name`.
pub(crate) fn can(name: &str) -> bool {
    !NO_VULKAN.contains(&name)
}

/// What frame generation does for a game being started.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Use {
    /// It runs with romforge's config, so changes reach it as it runs.
    pub live: bool,
    /// It is turned on but can't work here: why.
    pub note: Option<String>,
}

/// The settings as they are for one game in one emulator.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Wanted {
    /// `None`: not set (lsfg-vk decides); 1: off.
    multiplier: Option<u8>,
    flow: String,
    fast: bool,
}

/// The game's own value, else the emulator's, else the global one.
fn wanted(conn: &Connection, system: &str, game: &str, emulator: &str) -> Result<Wanted, Error> {
    let all = emusettings::load(conn)?;
    let own = emusettings::game_settings(conn, system, game)?;
    let none = Values::new();
    let its = all.emulators.get(emulator).unwrap_or(&none);
    let get = |k: &str| own.get(k).or_else(|| its.get(k)).or_else(|| all.global.get(k));
    Ok(Wanted {
        multiplier: get("framegen").map(|v| v.parse().unwrap_or(1)),
        flow: get("framegen_flow").cloned().unwrap_or_else(|| "1.0".into()),
        fast: get("framegen_fast").is_some_and(|v| v == "true"),
    })
}

/// The emulator's name in Emulator Settings (`retroarch:snes9x` is
/// RetroArch); one the user added keeps its own.
pub(crate) fn settings_name(emulator: &str) -> &str {
    let name = emulator.split(':').next().unwrap_or(emulator);
    launch::known(name).map_or(emulator, |e| e.settings_name())
}

/// `emulator`'s config file. The name is made a plain file name: a user's
/// own emulator can be called anything.
fn config_file(env: &Env, emulator: &str) -> Option<PathBuf> {
    let name: String = emulator
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' })
        .collect();
    let dir = env.user.as_ref()?.xdg.config.join(crate::layout::APP_DIR);
    Some(dir.join("lsfg-vk").join(format!("{name}.toml")))
}

/// lsfg-vk 2's config (`version = 2`): one profile.
fn config(w: &Wanted, dll: &Path, fp16: bool) -> String {
    format!(
        "# Written by romforge (Emulator Settings, Frame generation).\nversion = 2\n\n[global]\ndll = {}\nallow_fp16 = {fp16}\n\n[[profile]]\nname = \"{PROFILE}\"\nmultiplier = {}\nflow_scale = {}\nperformance_mode = {}\n",
        find::toml_string(&dll.to_string_lossy()),
        w.multiplier.unwrap_or(1),
        w.flow,
        w.fast,
    )
}

/// Turn frame generation on or off in `spec`, as set for its game.
pub(crate) fn add(conn: &Connection, env: &Env, spec: &mut LaunchSpec) -> Result<(), Error> {
    let name = settings_name(&spec.emulator).to_owned();
    let w = wanted(conn, &spec.system, &spec.game, &name)?;
    let Some(multiplier) = w.multiplier else {
        return Ok(());
    };
    if multiplier < 2 {
        put(spec, "DISABLE_LSFGVK", "1");
        put(spec, "DISABLE_LSFG", "1");
        return Ok(());
    }
    if let Err(why) = turn_on(env, spec, &name, &w) {
        // Never half on: a layer without its shaders is what crashes.
        put(spec, "DISABLE_LSFGVK", "1");
        put(spec, "DISABLE_LSFG", "1");
        spec.framegen.note = Some(format!("No frame generation: {why}."));
    }
    Ok(())
}

fn turn_on(env: &Env, spec: &mut LaunchSpec, name: &str, w: &Wanted) -> Result<(), String> {
    let label = launch::known(name).map_or(name, |e| e.label);
    if !can(name) {
        return Err(format!("{label} doesn't draw with Vulkan"));
    }
    let file = config_file(env, name).ok_or("no home folder")?;
    let flatpak = find::flatpak_id(spec).map(str::to_owned);
    let layer = match &flatpak {
        Some(id) => {
            let branch = find::branch_of(env, id)
                .ok_or_else(|| format!("{label}'s Flatpak runtime isn't one lsfg-vk is made for"))?;
            if !find::has_layer(env, branch) {
                return Err(format!(
                    "lsfg-vk isn't installed for Flatpaks ({branch}): Emulator Settings installs it"
                ));
            }
            None
        }
        None => Some(find::layer(env).ok_or("lsfg-vk 2 isn't installed")?),
    };
    let theirs = find::users_config(env);
    let dll = find::dll(env, &theirs)
        .ok_or("Lossless Scaling's lsfg-vk.dll isn't there (its \"lsfg-vk\" branch in Steam)")?;
    use_vulkan(spec, name).map_err(|()| format!("{label} is set to draw without Vulkan"))?;

    let dir = file.parent().ok_or("no folder for its config")?.to_path_buf();
    put(spec, "LSFGVK_CONFIG", &file.to_string_lossy());
    put(spec, "LSFGVK_PROFILE", PROFILE);
    // The old lsfg-vk 1, should it still be there, would add its own.
    put(spec, "DISABLE_LSFG", "1");
    // Its frame pacing needs gamescope's own layer out of the way
    // (lsfg-vk's troubleshooting page; the plugin's default too).
    if crate::gamescope::session(|k| std::env::var(k).ok()) {
        put(spec, "ENABLE_GAMESCOPE_WSI", "0");
    }
    if flatpak.is_some() {
        for d in [Some(dir.as_path()), dll.parent()].into_iter().flatten() {
            if !d.to_string_lossy().contains(':') {
                spec.args.insert(1, format!("--filesystem={}:ro", d.display()));
            }
        }
    }
    if let Some(layer) = layer {
        keep_layer_in_sight(env, spec, &layer);
    }
    spec.prepare.whole.push((file, config(w, &dll, theirs.fp16)));
    spec.framegen.live = true;
    Ok(())
}

/// Set `k` for the emulator: in the process, or inside its Flatpak.
pub(crate) fn put(spec: &mut LaunchSpec, k: &str, v: &str) {
    if find::flatpak_id(spec).is_some() {
        spec.args.insert(1, format!("--env={k}={v}"));
    } else {
        spec.env.retain(|(n, _)| n != k);
        spec.env.push((k.to_owned(), v.to_owned()));
    }
}

/// The Vulkan loader looks for the user's layers in `$XDG_DATA_HOME`, which
/// romforge points at its own folder for some emulators: the layer's data
/// folder then goes last in `$XDG_DATA_DIRS`.
pub(crate) fn keep_layer_in_sight(env: &Env, spec: &mut LaunchSpec, layer: &Path) {
    let Some(data) = env.user.as_ref().map(|u| &u.xdg.data) else {
        return;
    };
    let moved = spec
        .env
        .iter()
        .any(|(k, v)| k == "XDG_DATA_HOME" && Path::new(v) != data);
    if !moved || !layer.starts_with(data) {
        return;
    }
    let dirs = crate::host::child_var("XDG_DATA_DIRS")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    put(spec, "XDG_DATA_DIRS", &format!("{dirs}:{}", data.display()));
}

/// Have the emulator draw with Vulkan where the user left its renderer
/// unset; `Err` when they picked another.
pub(crate) fn use_vulkan(spec: &mut LaunchSpec, name: &str) -> Result<(), ()> {
    for (k, vulkan) in emusettings::vulkan_keys(name) {
        for w in spec
            .prepare
            .writes
            .iter_mut()
            .filter(|w| w.path.ends_with(k.file))
        {
            if let Some(i) = w.remove.iter().position(|r| r == k.key) {
                w.remove.remove(i);
                w.keys.push((k.key.to_owned(), vulkan.clone()));
            } else if w
                .keys
                .iter()
                .any(|(n, v)| n == k.key && *v != vulkan && k.words.of("auto").as_ref() != Some(v))
            {
                return Err(());
            }
        }
    }
    Ok(())
}

/// Write the settings as they are now for the game `p`, when it runs with
/// romforge's config: lsfg-vk takes them up at once (unset or off: no frames
/// added). Returns whether they reached it.
pub fn refresh(conn: &Connection, env: &Env, p: &Playing) -> Result<bool, Error> {
    if !p.framegen.live {
        return Ok(false);
    }
    let name = settings_name(&p.emulator);
    let theirs = find::users_config(env);
    let (Some(file), Some(dll)) = (config_file(env, name), find::dll(env, &theirs)) else {
        return Ok(false);
    };
    let w = wanted(conn, &p.system, &p.game, name)?;
    crate::atomic::write(&file, config(&w, &dll, theirs.fp16).as_bytes())?;
    Ok(true)
}

#[cfg(test)]
mod tests;
