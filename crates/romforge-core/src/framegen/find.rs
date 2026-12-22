//! What of lsfg-vk is on this computer: its layer for programs, its layer
//! for Flatpaks (a runtime extension, one per Freedesktop runtime), and
//! Lossless Scaling's shaders (`lsfg-vk.dll`, in its "lsfg-vk" branch on
//! Steam).

use std::path::{Path, PathBuf};

use crate::Error;
use crate::launch::{Env, LaunchSpec, Runner};

/// lsfg-vk 2's layer, and lsfg-vk 1's.
const LAYER: &str = "VkLayer_LSFGVK_frame_generation.json";
const OLD_LAYER: &str = "VkLayer_LS_frame_generation.json";
const LAYERS_DIR: &str = "vulkan/implicit_layer.d";
/// The layer for Flatpaks, on Flathub for these runtimes.
const EXTENSION: &str = "org.freedesktop.Platform.VulkanLayer.lsfgvk";
const BRANCHES: [&str; 3] = ["24.08", "25.08", "26.08"];
const DLL: &str = "steamapps/common/Lossless Scaling/lsfg-vk.dll";

/// One Flatpak runtime the installed emulators need the layer for.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct FlatpakLayer {
    pub branch: &'static str,
    pub installed: bool,
    pub emulators: Vec<&'static str>,
}

/// What frame generation needs, and what is there.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Status {
    /// lsfg-vk 2's layer for programs outside Flatpak.
    pub layer: Option<PathBuf>,
    pub dll: Option<PathBuf>,
    pub flatpaks: Vec<FlatpakLayer>,
    /// Nothing is missing for any installed emulator that can use it.
    pub ready: bool,
    /// What is missing, each with what to do about it.
    pub missing: Vec<String>,
    /// romforge can install the layer for Flatpaks.
    pub can_install: bool,
}

/// The Vulkan layer whose manifest is called `name`, where the loader looks.
pub(crate) fn layer_named(env: &Env, name: &str) -> Option<PathBuf> {
    let own = env.user.iter().map(|u| u.xdg.data.clone());
    let system = ["/usr/local/share", "/usr/share", "/etc"].map(|d| crate::host::seen(Path::new(d)));
    own.chain(system)
        .map(|d| d.join(LAYERS_DIR).join(name))
        .find(|p| p.is_file())
}

pub(super) fn layer(env: &Env) -> Option<PathBuf> {
    layer_named(env, LAYER)
}

/// What romforge takes over from the user's own lsfg-vk config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Theirs {
    pub dll: Option<PathBuf>,
    pub fp16: bool,
}

pub(super) fn users_config(env: &Env) -> Theirs {
    let text = env
        .user
        .as_ref()
        .and_then(|u| std::fs::read_to_string(u.xdg.config.join("lsfg-vk/conf.toml")).ok())
        .unwrap_or_default();
    let get = |key: &str| {
        text.lines()
            .map(str::trim)
            .skip_while(|l| *l != "[global]")
            .skip(1)
            .take_while(|l| !l.starts_with('['))
            .find_map(|l| l.strip_prefix(key)?.trim_start().strip_prefix('=').map(str::trim))
    };
    Theirs {
        dll: get("dll").and_then(from_toml).map(PathBuf::from),
        fp16: get("allow_fp16").is_none_or(|v| !v.starts_with("false")),
    }
}

/// A TOML string's text (`"…"` with `\"` and `\\`, or `'…'`).
fn from_toml(v: &str) -> Option<String> {
    if let Some(v) = v.strip_prefix('\'') {
        return Some(v.split_once('\'')?.0.to_owned());
    }
    let mut out = String::new();
    let mut chars = v.strip_prefix('"')?.chars();
    loop {
        match chars.next()? {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                c @ ('"' | '\\') => out.push(c),
                _ => return None,
            },
            c => out.push(c),
        }
    }
}

/// `s` as a TOML string.
pub(super) fn toml_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Lossless Scaling's shaders: where the user's lsfg-vk config says, else
/// in any Steam library.
pub(super) fn dll(env: &Env, theirs: &Theirs) -> Option<PathBuf> {
    let home = &env.user.as_ref()?.home;
    let set = theirs.dll.clone().filter(|p| p.is_file());
    set.or_else(|| {
        crate::steam::roots_in(home)
            .iter()
            .flat_map(|r| crate::steam::apps::libraries(r))
            .map(|l| l.join(DLL))
            .find(|p| p.is_file())
    })
}

/// The Flatpak `spec` starts, if it is one (`flatpak run … <id> …`).
pub(crate) fn flatpak_id(spec: &LaunchSpec) -> Option<&str> {
    let mut args = spec.args.iter();
    (spec.program == Path::new("flatpak") && args.next()? == "run")
        .then(|| args.find(|a| !a.starts_with("--")).map(String::as_str))?
}

/// `runtime/` of each Flatpak installation, beside its `app/`.
fn runtimes(env: &Env) -> impl Iterator<Item = PathBuf> + '_ {
    env.flatpak_dirs
        .iter()
        .filter_map(|d| d.parent())
        .map(|d| d.join("runtime"))
}

/// The Freedesktop runtime under the Flatpak `id`: its own, or the one
/// GNOME's or KDE's is built on (its GL extension's `versions`).
pub(crate) fn branch_of(env: &Env, id: &str) -> Option<&'static str> {
    let known = |v: &str| {
        BRANCHES
            .into_iter()
            .find(|b| v == *b || v.strip_prefix(b).is_some_and(|r| r.starts_with('-')))
    };
    let app = env
        .flatpak_dirs
        .iter()
        .find_map(|d| std::fs::read_to_string(d.join(id).join("current/active/metadata")).ok())?;
    let runtime = app
        .lines()
        .find_map(|l| l.trim().strip_prefix("runtime="))?
        .trim();
    let (name, rest) = runtime.split_once('/')?;
    if name == "org.freedesktop.Platform" {
        return known(rest.split_once('/')?.1);
    }
    let meta =
        runtimes(env).find_map(|r| std::fs::read_to_string(r.join(runtime).join("active/metadata")).ok())?;
    meta.lines()
        .map(str::trim)
        .skip_while(|l| *l != "[Extension org.freedesktop.Platform.GL]")
        .skip(1)
        .take_while(|l| !l.starts_with('['))
        .find_map(|l| l.strip_prefix("versions="))?
        .split(';')
        .find_map(known)
}

/// Whether the runtime extension `extension` is installed for `branch`.
pub(crate) fn has_extension(env: &Env, extension: &str, branch: &str) -> bool {
    let arch = std::env::consts::ARCH;
    runtimes(env).any(|r| r.join(extension).join(arch).join(branch).join("active").exists())
}

pub(super) fn has_layer(env: &Env, branch: &str) -> bool {
    has_extension(env, EXTENSION, branch)
}

/// The installed emulators by how a layer reaches them.
#[derive(Debug, Default)]
pub(crate) struct Reach {
    /// Flatpaks, by runtime.
    pub flatpaks: Vec<FlatpakLayer>,
    /// Flatpaks on a runtime no layer is made for.
    pub unknown: Vec<&'static str>,
    /// Some aren't Flatpaks.
    pub programs: bool,
}

/// How the layer `extension` reaches the installed emulators `can` says it
/// is for.
pub(crate) fn reach(env: &Env, extension: &str, can: impl Fn(&str) -> bool) -> Reach {
    let mut out = Reach::default();
    for e in crate::emusettings::with_settings().filter(|e| can(e.name)) {
        match env.known(e) {
            Some(Runner::Flatpak { id, .. }) => match branch_of(env, &id) {
                Some(branch) => match out.flatpaks.iter_mut().find(|f| f.branch == branch) {
                    Some(f) => f.emulators.push(e.label),
                    None => out.flatpaks.push(FlatpakLayer {
                        branch,
                        installed: has_extension(env, extension, branch),
                        emulators: vec![e.label],
                    }),
                },
                None => out.unknown.push(e.label),
            },
            Some(_) => out.programs = true,
            None => {}
        }
    }
    out
}

/// What is there and what is missing for the installed emulators.
pub fn status(env: &Env) -> Status {
    let Reach {
        flatpaks,
        unknown,
        programs,
    } = reach(env, EXTENSION, super::can);
    let mut missing: Vec<String> = unknown
        .iter()
        .map(|e| format!("{e}'s Flatpak uses a runtime lsfg-vk isn't made for: update it."))
        .collect();
    let (layer, dll) = (layer(env), dll(env, &users_config(env)));
    if dll.is_none() {
        missing.push(
            "Lossless Scaling (sold on Steam) isn't there with its lsfg-vk.dll: install it, then pick \"lsfg-vk\" in its Properties → Game Versions & Betas."
                .into(),
        );
    }
    if layer.is_none() && (programs || flatpaks.is_empty()) {
        missing.push(if layer_named(env, OLD_LAYER).is_some() {
            "The lsfg-vk here is version 1; romforge needs version 2: update it (on a Steam Deck, the Decky LSFG-VK plugin does).".into()
        } else {
            "lsfg-vk 2 isn't installed: the Decky LSFG-VK plugin installs it on a Steam Deck, elsewhere see lsfg-vk.dev.".to_owned()
        });
    }
    let lacking = flatpaks.iter().filter(|f| !f.installed);
    for f in lacking.clone() {
        missing.push(format!(
            "lsfg-vk for Flatpaks ({}) isn't installed, for {}.",
            f.branch,
            f.emulators.join(", ")
        ));
    }
    let can_install = lacking.count() > 0 && crate::obtain::flatpak_tool(env).is_some();
    Status {
        layer,
        dll,
        ready: missing.is_empty(),
        flatpaks,
        missing,
        can_install,
    }
}

/// Install lsfg-vk's layer from Flathub for the runtimes the installed
/// emulators use and lack it for. Returns those runtimes.
pub fn install_layers(env: &Env) -> Result<Vec<&'static str>, Error> {
    install_extension(env, EXTENSION, &status(env).flatpaks)
}

/// Install `extension` from Flathub for the runtimes in `flatpaks` that
/// lack it. Returns those.
pub(crate) fn install_extension(
    env: &Env,
    extension: &str,
    flatpaks: &[FlatpakLayer],
) -> Result<Vec<&'static str>, Error> {
    let lacking: Vec<&str> = flatpaks
        .iter()
        .filter(|f| !f.installed)
        .map(|f| f.branch)
        .collect();
    let refs: Vec<String> = lacking
        .iter()
        .map(|b| format!("{extension}/{}/{b}", std::env::consts::ARCH))
        .collect();
    if !refs.is_empty() {
        crate::obtain::install_from_flathub(env, &refs)?;
    }
    Ok(lacking)
}
