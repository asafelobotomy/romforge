//! Each platform's emulator by default (`launch/default.rs`): what Play
//! starts its games in, romforge's recommendation unless the user picks one.

use crate::{Error, Library, launch, systems};

impl Library {
    /// The platforms with games in the library (every platform an
    /// installed emulator plays, when there are none), and those with a
    /// pick: each one's installed emulators, recommendation and pick.
    pub fn platform_emulators(&self) -> Result<Vec<launch::PlatformEmulator>, Error> {
        let env = self.env()?;
        let view = self.library_view()?;
        let with_games = |s: &systems::System| view.rows.iter().any(|r| r.system.as_deref() == Some(s.key));
        let any_games = systems::SYSTEMS.iter().any(with_games);
        let mut out = Vec::new();
        for s in systems::SYSTEMS {
            let p = launch::platform_emulator(&self.conn, &env, s)?;
            let shown = if any_games {
                with_games(s)
            } else {
                !p.installed.is_empty()
            };
            if (shown || p.picked.is_some()) && p.recommended.is_some() {
                out.push(p);
            }
        }
        out.sort_by(|a, b| a.name.cmp(b.name));
        Ok(out)
    }

    /// One platform's installed emulators, recommendation and pick.
    pub fn platform_emulator(&self, system: &str) -> Result<launch::PlatformEmulator, Error> {
        let s = systems::by_key(system).ok_or_else(|| Error::UnknownSystem(system.to_owned()))?;
        launch::platform_emulator(&self.conn, &self.env()?, s)
    }

    /// Pick `name` as `system`'s emulator, or none for romforge's
    /// recommendation.
    pub fn set_platform_emulator(&self, system: &str, name: Option<&str>) -> Result<(), Error> {
        launch::set_platform_picked(&self.conn, system, name)
    }
}
