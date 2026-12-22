//! romforge's own filters over a game's picture: a tube television, a
//! handheld's screen, light scan lines or sharp pixels, the same over every
//! emulator. The one shader (`filters/screen.fx`, ReShade FX) is filled in
//! for the system's screen ([`crate::systems::Screen`]) by [`look`] and read by
//!
//! - gamescope, Steam's Game Mode, which draws it over the game alone
//!   ([`gamescope`]): nothing to install, and a change shows at once;
//! - vkBasalt elsewhere, a Vulkan layer in the emulator ([`vkbasalt`]);
//!   emulators that draw with OpenGL go through Mesa's Zink.
//!
//! The setting is one of Emulator Settings' (`emusettings::FILTER`): for
//! every emulator, one, or one game. Not set, nothing is changed. Either
//! reader sees the finished picture, never the emulator's own pixels, so
//! the look is laid over where the picture should be: centred, as large as
//! its shape allows.

use rusqlite::Connection;

use crate::Error;
use crate::emusettings::{self, Values};
use crate::launch::{Env, LaunchSpec, Playing};

mod gamescope;
mod look;
mod vkbasalt;
pub use vkbasalt::{Status, install_layers, status};

/// The filter for a game being started.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Use {
    /// The effect gamescope is told to draw, by its file's name.
    pub gamescope: Option<String>,
    /// It is turned on but can't work here: why.
    pub note: Option<String>,
}

fn in_gamescope() -> bool {
    crate::gamescope::wants_x11(|k| std::env::var(k).ok())
}

/// The effect set for one game in one emulator: the game's own value, else
/// the emulator's, else the global one. `None`: no filter; `Err`: why the
/// one asked for can't be.
fn wanted(
    conn: &Connection,
    system: &str,
    game: &str,
    emulator: &str,
) -> Result<Result<Option<String>, String>, Error> {
    let all = emusettings::load(conn)?;
    let own = emusettings::game_settings(conn, system, game)?;
    let none = Values::new();
    let its = all.emulators.get(emulator).unwrap_or(&none);
    let get = |k: &str| own.get(k).or_else(|| its.get(k)).or_else(|| all.global.get(k));
    Ok(match (get("filter"), crate::systems::by_key(system)) {
        (Some(v), Some(system)) => look::effect(system, v, get("aspect").map(String::as_str)),
        _ => Ok(None),
    })
}

/// Put the filter set for its game over the one `spec` starts.
pub(crate) fn add(conn: &Connection, env: &Env, spec: &mut LaunchSpec) -> Result<(), Error> {
    add_in(conn, env, spec, in_gamescope())
}

fn add_in(conn: &Connection, env: &Env, spec: &mut LaunchSpec, in_gamescope: bool) -> Result<(), Error> {
    let name = crate::framegen::settings_name(&spec.emulator).to_owned();
    let done = match wanted(conn, &spec.system, &spec.game, &name)? {
        Ok(None) => return Ok(()),
        Ok(Some(effect)) if in_gamescope => gamescope::file(env, &effect).map(|(file, effect_name)| {
            spec.prepare.whole.push((file, effect));
            spec.filter.gamescope = Some(effect_name);
        }),
        Ok(Some(effect)) => vkbasalt::turn_on(env, spec, &name, effect),
        Err(why) => Err(why),
    };
    if let Err(why) = done {
        spec.filter.note = Some(format!("No screen filter: {why}."));
    }
    Ok(())
}

/// As a game starts: its filter on in gamescope, or one left on by a
/// romforge that ended badly off.
pub(crate) fn begin(filter: &Use) {
    if in_gamescope() {
        gamescope::show(filter.gamescope.as_deref());
    }
}

/// As a game ends: gamescope's picture as it was before.
pub(crate) fn end() {
    if in_gamescope() {
        gamescope::show(None);
    }
}

/// At start-up: take away a filter of romforge's that a crash left over
/// Steam itself.
pub fn clean_up() {
    end();
}

/// Show the filter as it is set now over the game `p`. Only gamescope can
/// while it runs; elsewhere it is for the next start. Returns whether it did.
pub fn refresh(conn: &Connection, env: &Env, p: &Playing) -> Result<bool, Error> {
    if !in_gamescope() {
        return Ok(false);
    }
    let name = crate::framegen::settings_name(&p.emulator);
    let effect = wanted(conn, &p.system, &p.game, name)?.unwrap_or_default();
    let shown = match effect {
        Some(effect) => {
            let (file, name) = gamescope::file(env, &effect).map_err(Error::Launch)?;
            crate::atomic::write(&file, effect.as_bytes())?;
            Some(name)
        }
        None => None,
    };
    Ok(gamescope::show(shown.as_deref()))
}

#[cfg(test)]
mod tests;
