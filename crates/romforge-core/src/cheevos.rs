//! RetroAchievements (milestone 28): the owner's account, what romforge
//! keeps of their progress, and signing in the emulators romforge starts
//! so every game played from romforge counts.
//!
//! Two credentials, both optional settings (rule 10: a free account):
//! - the connect token, which emulators sign in with. romforge asks
//!   RetroAchievements for it once with the password ([`api::login`],
//!   the same `login2` request the emulators make) and keeps only the
//!   token, never the password;
//! - the Web API key (retroachievements.org, Settings, Authentication),
//!   which the Achievements page reads the account's progress with.
//!
//! What the Web API answered is kept in `cheevos_cache` ([`store`]), so
//! the page opens without the network; a sync ([`sync::sync`]) asks again
//! only for games whose progress changed or that were played since.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::Error;
use crate::settings::{key, row};

pub mod api;
pub mod emulators;
pub mod game_view;
pub mod guides;
pub mod link;
pub mod model;
pub mod overview;
pub mod pictures;
pub mod store;
pub mod sync;
pub mod token;

pub use game_view::ForGame;
pub use model::*;

/// The account as kept: the user name, the connect token (emulators) and
/// the Web API key (the page). Either credential may be missing.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub user: String,
    pub token: Option<String>,
    pub web_key: Option<String>,
}

/// Says which credentials are set, never what they are.
impl std::fmt::Debug for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let set = |v: &Option<String>| if v.is_some() { "set" } else { "-" };
        f.debug_struct("Account")
            .field("user", &self.user)
            .field("token", &set(&self.token))
            .field("web_key", &set(&self.web_key))
            .finish()
    }
}

/// Where an emulator's pop-up shows on the game's screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Position {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    #[default]
    BottomRight,
}

/// How achievements are tracked and shown; kept as JSON under
/// [`key::CHEEVOS`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    /// Sign the emulators in on every start.
    pub track: bool,
    /// Hardcore: no save states, rewind, slow motion or cheats; unlocks
    /// count double on the site. Off by default, as romforge's own save
    /// states would be refused.
    pub hardcore: bool,
    /// The emulators' pop-ups on an unlock (and on mastery).
    pub popups: bool,
    pub position: Position,
    /// The emulators' unlock sounds.
    pub sounds: bool,
    /// The Achievements page shows a locked achievement's badge and
    /// points but not its title or description (no spoilers).
    pub hide_locked: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            track: true,
            hardcore: false,
            popups: true,
            position: Position::default(),
            sounds: true,
            hide_locked: false,
        }
    }
}

/// What an emulator is signed in with at its start: the user, the
/// connect token and the options.
#[derive(Clone, PartialEq, Eq)]
pub struct Signin {
    pub user: String,
    pub token: String,
    pub options: Options,
}

/// The token never shows.
impl std::fmt::Debug for Signin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Signin")
            .field("user", &self.user)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

pub fn account(conn: &Connection) -> Result<Option<Account>, Error> {
    let Some(user) = row::get(conn, key::CHEEVOS_USER)? else {
        return Ok(None);
    };
    Ok(Some(Account {
        user,
        token: row::get(conn, key::CHEEVOS_TOKEN)?,
        web_key: row::get(conn, key::CHEEVOS_WEB_KEY)?,
    }))
}

/// Keep `a` (`None`: sign out, which also forgets what was synced).
pub fn set_account(conn: &Connection, a: Option<&Account>) -> Result<(), Error> {
    fn opt(v: Option<&String>) -> Option<&str> {
        v.map(String::as_str).filter(|s| !s.trim().is_empty())
    }
    row::put(conn, key::CHEEVOS_USER, a.map(|a| a.user.as_str()))?;
    row::put(conn, key::CHEEVOS_TOKEN, a.and_then(|a| opt(a.token.as_ref())))?;
    row::put(
        conn,
        key::CHEEVOS_WEB_KEY,
        a.and_then(|a| opt(a.web_key.as_ref())),
    )?;
    if a.is_none() {
        store::clear(conn)?;
    }
    Ok(())
}

pub fn options(conn: &Connection) -> Result<Options, Error> {
    Ok(row::get(conn, key::CHEEVOS)?
        .and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default())
}

pub fn set_options(conn: &Connection, o: &Options) -> Result<(), Error> {
    let json = serde_json::to_string(o).map_err(|e| Error::Settings(e.to_string()))?;
    row::set(conn, key::CHEEVOS, &json)?;
    Ok(())
}

/// What emulators sign in with: `None` when signed out, without a
/// connect token, or with tracking off.
pub fn signin(conn: &Connection) -> Result<Option<Signin>, Error> {
    let o = options(conn)?;
    Ok(account(conn)?.and_then(|a| {
        let token = a.token.filter(|_| o.track)?;
        Some(Signin {
            user: a.user,
            token,
            options: o,
        })
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_options_and_signin() {
        let lib = crate::Library::open_in_memory().unwrap();
        let c = &lib.conn;
        assert_eq!(account(c).unwrap(), None);
        assert_eq!(options(c).unwrap(), Options::default());
        assert!(signin(c).unwrap().is_none());
        let a = Account {
            user: "Player".into(),
            token: Some("s3cr3t".into()),
            web_key: Some(" ".into()),
        };
        set_account(c, Some(&a)).unwrap();
        let kept = account(c).unwrap().unwrap();
        assert_eq!(kept.web_key, None, "a blank key is no key");
        assert!(!format!("{kept:?}").contains("s3cr3t"));
        let s = signin(c).unwrap().unwrap();
        assert_eq!((s.user.as_str(), s.token.as_str()), ("Player", "s3cr3t"));
        assert!(!format!("{s:?}").contains("s3cr3t"));
        set_options(
            c,
            &Options {
                track: false,
                ..Options::default()
            },
        )
        .unwrap();
        assert!(signin(c).unwrap().is_none(), "tracking off: no sign-in");
        set_account(c, None).unwrap();
        assert_eq!(account(c).unwrap(), None);
    }
}
