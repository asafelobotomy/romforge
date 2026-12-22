//! gamescope's own ReShade reader: it draws the effect named by the property
//! `GAMESCOPE_RESHADE_EFFECT` of its X display's root window over the game,
//! under Steam's menus and romforge's ring. The name is a file's in
//! `~/.local/share/gamescope/reshade/Shaders`, whatever `XDG_DATA_HOME` says
//! (gamescope's `reshade_effect_manager.cpp`, `DirHelpers.cpp` and
//! `steamcompmgr.cpp`, December 2026).
//!
//! The property is the whole session's, not one game's, so it is taken away
//! when the game ends, and one another program set (Decky's Reshadeck) comes
//! back then. gamescope keeps what it compiled by name: a file's name says
//! what is in it.

use std::path::PathBuf;

use sha1::{Digest, Sha1};

use crate::launch::Env;

const OURS: &str = "romforge-";

/// Where `effect` goes and its name for gamescope.
pub(super) fn file(env: &Env, effect: &str) -> Result<(PathBuf, String), String> {
    let home = &env.user.as_ref().ok_or("no home folder")?.home;
    let hash = Sha1::digest(effect.as_bytes());
    let short: String = hash.iter().take(6).map(|b| format!("{b:02x}")).collect();
    let name = format!("{OURS}{short}.fx");
    Ok((
        home.join(".local/share/gamescope/reshade/Shaders").join(&name),
        name,
    ))
}

/// Have gamescope draw the effect `name`; `None`: what was there before
/// romforge's. Returns whether gamescope could be told.
#[cfg(unix)]
pub(super) fn show(name: Option<&str>) -> bool {
    match x11::Property::open() {
        Ok(p) => p.show(name).is_ok(),
        Err(e) => {
            if name.is_some() {
                eprintln!("romforge: the screen filter didn't reach gamescope: {e}");
            }
            false
        }
    }
}

#[cfg(not(unix))]
pub(super) fn show(_: Option<&str>) -> bool {
    false
}

#[cfg(unix)]
mod x11 {
    use std::error::Error;
    use std::sync::Mutex;

    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, PropMode};
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    use super::OURS;

    /// What another program had set before romforge.
    static BEFORE: Mutex<Option<Vec<u8>>> = Mutex::new(None);

    pub(super) struct Property {
        x: RustConnection,
        root: u32,
        atom: u32,
    }

    impl Property {
        pub(super) fn open() -> Result<Property, Box<dyn Error>> {
            let (x, screen) = x11rb::connect(None)?;
            let root = x.setup().roots[screen].root;
            let atom = x.intern_atom(false, b"GAMESCOPE_RESHADE_EFFECT")?.reply()?.atom;
            Ok(Property { x, root, atom })
        }

        pub(super) fn get(&self) -> Result<Vec<u8>, Box<dyn Error>> {
            let p = self
                .x
                .get_property(false, self.root, self.atom, AtomEnum::ANY, 0, 1024)?;
            Ok(p.reply()?.value)
        }

        pub(super) fn show(&self, name: Option<&str>) -> Result<(), Box<dyn Error>> {
            let mut before = BEFORE.lock().unwrap_or_else(|e| e.into_inner());
            let now = self.get()?;
            let ours = now.starts_with(OURS.as_bytes());
            match name {
                Some(name) => {
                    if !ours {
                        *before = Some(now).filter(|v| !v.is_empty());
                    }
                    self.set(name.as_bytes())
                }
                None if !ours => Ok(()),
                None => match before.take() {
                    Some(v) => self.set(&v),
                    None => {
                        self.x.delete_property(self.root, self.atom)?.check()?;
                        Ok(())
                    }
                },
            }
        }

        pub(super) fn set(&self, value: &[u8]) -> Result<(), Box<dyn Error>> {
            self.x
                .change_property8(PropMode::REPLACE, self.root, self.atom, AtomEnum::STRING, value)?
                .check()?;
            Ok(())
        }
    }

    /// Needs an X display, so only where one is given for it:
    /// `ROMFORGE_TEST_X11=1 xvfb-run cargo test -p romforge-core x11`.
    #[test]
    fn the_filter_comes_and_goes_and_another_s_comes_back() {
        if std::env::var_os("ROMFORGE_TEST_X11").is_none() {
            return;
        }
        let p = Property::open().unwrap();
        p.show(Some("romforge-a.fx")).unwrap();
        assert_eq!(p.get().unwrap(), b"romforge-a.fx");
        p.show(None).unwrap();
        assert_eq!(p.get().unwrap(), b"");
        p.set(b"theirs.fx").unwrap();
        p.show(None).unwrap();
        assert_eq!(p.get().unwrap(), b"theirs.fx", "not romforge's to take away");
        p.show(Some("romforge-a.fx")).unwrap();
        p.show(Some("romforge-b.fx")).unwrap();
        p.show(None).unwrap();
        assert_eq!(p.get().unwrap(), b"theirs.fx");
    }
}
