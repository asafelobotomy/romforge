//! Each platform's emulator by default: the one Play starts a game in
//! when no emulator was picked for the game itself. Unless the user picks
//! one for the platform, it is romforge's recommendation: the first
//! installed in the order [`super::start`] tries them (an emulator the user
//! added, the platform's standalone emulators best first, then RetroArch's
//! cores best first). With nothing installed, the recommendation is what
//! Install for my games would get. A pick whose emulator has gone, or
//! can't start a game, gives way to the recommendation.

use super::*;
use crate::settings::{key, row};

/// One platform's emulators and which one Play uses.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PlatformEmulator {
    pub system: &'static str,
    pub name: &'static str,
    /// The installed emulators that play it, in romforge's order.
    pub installed: Vec<String>,
    /// romforge's recommendation: the first of `installed`, else the one
    /// to install; `None` only for a platform no emulator plays.
    pub recommended: Option<String>,
    /// The one the user picked for the platform, even if it has gone.
    pub picked: Option<String>,
    /// What Play starts its games in: `picked` while installed, else
    /// `recommended` once installed.
    pub uses: Option<String>,
    /// A readable name for each emulator named above ([`label`]).
    pub labels: BTreeMap<String, String>,
}

/// Every emulator name `system` can be started with, installed or not, in
/// romforge's order: those the user added, its standalone emulators, then
/// RetroArch's cores.
pub fn candidates(conn: &Connection, system: &systems::System) -> Result<Vec<String>, Error> {
    let mut out: Vec<String> = user_emulators(conn)?
        .into_iter()
        .filter(|u| u.system == system.key)
        .map(|u| u.name)
        .collect();
    out.extend(system.emulators.iter().map(|e| (*e).to_owned()));
    out.extend(system.cores.iter().map(|c| format!("retroarch:{c}")));
    Ok(out)
}

/// The installed emulators that play `system`, in romforge's order.
pub fn installed(conn: &Connection, env: &Env, system: &systems::System) -> Result<Vec<String>, Error> {
    let users = user_emulators(conn)?;
    let ra = env.retroarch();
    Ok(candidates(conn, system)?
        .into_iter()
        .filter(|name| {
            if let Some(u) = users.iter().find(|u| u.system == system.key && &u.name == name) {
                return env.which(&u.program).is_some();
            }
            if let Some(core) = name.strip_prefix("retroarch:") {
                return ra.as_ref().is_some_and(|r| env.core_for(r, core).is_some());
            }
            KNOWN_EMULATORS
                .iter()
                .find(|e| e.name == name)
                .is_some_and(|e| env.known(e).is_some())
        })
        .collect())
}

fn setting(system: &str) -> String {
    format!("{}{system}", key::PLATFORM_EMULATOR)
}

/// The emulator the user picked for `system`, if any.
pub fn picked(conn: &Connection, system: &str) -> Result<Option<String>, Error> {
    Ok(row::get(conn, &setting(system))?)
}

/// Pick `name` (one of [`candidates`]) as `system`'s emulator, or none to
/// use romforge's recommendation again.
pub fn set_picked(conn: &Connection, system: &str, name: Option<&str>) -> Result<(), Error> {
    let s = systems::by_key(system).ok_or_else(|| Error::UnknownSystem(system.to_owned()))?;
    let name = match name {
        Some(n) => Some(
            candidates(conn, s)?
                .into_iter()
                .find(|c| c.eq_ignore_ascii_case(n))
                .ok_or_else(|| {
                    Error::Launch(format!(
                        "{n:?} is not an emulator for {system} (see `emulator list --all`)"
                    ))
                })?,
        ),
        None => None,
    };
    row::put(conn, &setting(s.key), name.as_deref())?;
    Ok(())
}

/// `system`'s emulators and which one Play uses.
pub fn platform(
    conn: &Connection,
    env: &Env,
    system: &'static systems::System,
) -> Result<PlatformEmulator, Error> {
    let installed = installed(conn, env, system)?;
    let picked = picked(conn, system.key)?;
    let recommended = installed
        .first()
        .cloned()
        .or_else(|| system.emulators.first().map(|e| (*e).to_owned()))
        .or_else(|| system.cores.first().map(|c| format!("retroarch:{c}")));
    let uses = picked
        .clone()
        .filter(|p| installed.contains(p))
        .or_else(|| installed.first().cloned());
    let labels = installed
        .iter()
        .chain(&recommended)
        .chain(&picked)
        .map(|n| (n.clone(), label(n)))
        .collect();
    Ok(PlatformEmulator {
        labels,
        system: system.key,
        name: system.name,
        installed,
        recommended,
        picked,
        uses,
    })
}

/// A readable name for an emulator name as `launch` takes it.
pub fn label(name: &str) -> String {
    if let Some(core) = name.strip_prefix("retroarch:") {
        return format!("RetroArch ({core})");
    }
    known(name).map_or_else(|| name.to_owned(), |e| e.label.to_owned())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn program(path: &Path) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Whatever is installed, a platform has a recommendation and Play
    /// uses it; a pick wins while it can start the game, then gives way.
    #[test]
    fn a_platform_always_has_a_recommendation_and_a_pick_gives_way_when_gone() {
        let t = tempfile::tempdir().unwrap();
        let (bin, cores) = (t.path().join("bin"), t.path().join("cores"));
        std::fs::create_dir_all(&cores).unwrap();
        let env = Env {
            path: vec![bin.clone()],
            core_dirs: vec![cores.clone()],
            ..Default::default()
        };
        let conn = crate::db::open_in_memory().unwrap();
        let gba = systems::by_key("Game Boy Advance").unwrap();
        let rom = t.path().join("Some Game.gba");
        std::fs::write(&rom, [0u8; 64]).unwrap();
        let rom = rom.to_str().unwrap();

        // Nothing installed: the one to install is recommended.
        let p = platform(&conn, &env, gba).unwrap();
        assert_eq!(
            (p.recommended.as_deref(), p.uses.as_deref()),
            (Some("mgba"), None)
        );

        // Only RetroArch and a later core: that core.
        program(&bin.join("retroarch"));
        let so = format!("vbam_libretro.{}", std::env::consts::DLL_EXTENSION);
        std::fs::write(cores.join(&so), "").unwrap();
        let p = platform(&conn, &env, gba).unwrap();
        assert_eq!(p.installed, ["retroarch:vbam"]);
        assert_eq!(p.recommended.as_deref(), Some("retroarch:vbam"));
        assert_eq!(plan(&conn, &env, rom, None).unwrap().emulator, "retroarch:vbam");

        // The standalone emulator too: it is recommended, RetroArch after.
        program(&bin.join("mgba-qt"));
        let p = platform(&conn, &env, gba).unwrap();
        assert_eq!(p.installed, ["mgba", "retroarch:vbam"]);
        assert_eq!(p.uses.as_deref(), Some("mgba"));
        assert_eq!(plan(&conn, &env, rom, None).unwrap().emulator, "mgba");

        // The user's pick wins, and is kept as they set it.
        set_picked(&conn, gba.key, Some("RetroArch:vbam")).unwrap();
        let p = platform(&conn, &env, gba).unwrap();
        assert_eq!(
            (p.picked.as_deref(), p.uses.as_deref()),
            (Some("retroarch:vbam"), Some("retroarch:vbam"))
        );
        assert_eq!(plan(&conn, &env, rom, None).unwrap().emulator, "retroarch:vbam");
        assert_eq!(
            plan(&conn, &env, rom, Some("mgba")).unwrap().emulator,
            "mgba",
            "one asked for"
        );

        // Its core gone: the recommendation, saying why.
        std::fs::remove_file(cores.join(&so)).unwrap();
        let p = platform(&conn, &env, gba).unwrap();
        assert_eq!(
            (p.picked.as_deref(), p.uses.as_deref()),
            (Some("retroarch:vbam"), Some("mgba"))
        );
        let spec = plan(&conn, &env, rom, None).unwrap();
        assert_eq!(spec.emulator, "mgba");
        assert!(spec.skipped[0].contains("your pick"), "{:?}", spec.skipped);

        assert!(
            set_picked(&conn, gba.key, Some("dolphin")).is_err(),
            "not a GBA emulator"
        );
        set_picked(&conn, gba.key, None).unwrap();
        assert_eq!(picked(&conn, gba.key).unwrap(), None);
    }
}
