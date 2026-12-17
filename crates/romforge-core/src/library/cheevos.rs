//! RetroAchievements (milestone 28) on the library.

use crate::cheevos::{self, Account, Board, GameDetail, Options, Unlock, api, emulators, link, store, sync};
use crate::job::{Cancel, Step};
use crate::{Error, Library, launch};

fn given(s: Option<&str>) -> Option<&str> {
    s.map(str::trim).filter(|s| !s.is_empty())
}

impl Library {
    /// The Achievements page, from what is kept.
    pub fn cheevos_overview(&self) -> Result<cheevos::overview::Overview, Error> {
        cheevos::overview::overview(&self.conn)
    }

    /// Sign in as `user`: with the password, emulators get a connect
    /// token (the password itself is not kept); with the Web API key,
    /// the page can read progress (checked first). Either may be left
    /// out to keep what is kept for the same user. Another user's kept
    /// progress is forgotten.
    pub fn cheevos_sign_in(
        &self,
        user: &str,
        password: Option<&str>,
        web_key: Option<&str>,
    ) -> Result<(), Error> {
        let user = user.trim();
        if user.is_empty() {
            return Err(Error::Cheevos("Give your RetroAchievements user name".into()));
        }
        let old = cheevos::account(&self.conn)?;
        let same = old.as_ref().filter(|a| a.user.eq_ignore_ascii_case(user));
        let mut a = Account {
            user: same.map_or(user, |a| a.user.as_str()).to_owned(),
            token: same.and_then(|a| a.token.clone()),
            web_key: same.and_then(|a| a.web_key.clone()),
        };
        if let Some(p) = given(password) {
            let (name, token) = api::login(user, p)?;
            a.user = name;
            a.token = Some(token);
        }
        if let Some(k) = given(web_key) {
            api::summary(k, &a.user, 0)?;
            a.web_key = Some(k.to_owned());
        }
        if a.token.is_none() && a.web_key.is_none() {
            return Err(Error::Cheevos(
                "Give your password (to sign your emulators in) or your Web API key (to see your progress)"
                    .into(),
            ));
        }
        if same.is_none() {
            store::clear(&self.conn)?;
        }
        cheevos::set_account(&self.conn, Some(&a))
    }

    /// Sign out: the account and what was kept go, and the emulators
    /// romforge set up stop signing in (their token goes).
    pub fn cheevos_sign_out(&self) -> Result<(), Error> {
        cheevos::set_account(&self.conn, None)?;
        let Some(home) = &self.home else { return Ok(()) };
        for name in emulators::TRACKING {
            let dir = home.emulator_config(name);
            if dir.is_dir() {
                launch::prepare(&launch::Prepare {
                    writes: emulators::writes(name, &dir, None, &[]),
                    ..launch::Prepare::default()
                })?;
            }
        }
        Ok(())
    }

    pub fn cheevos_options(&self) -> Result<Options, Error> {
        cheevos::options(&self.conn)
    }

    pub fn cheevos_set_options(&self, o: &Options) -> Result<Options, Error> {
        cheevos::set_options(&self.conn, o)?;
        cheevos::options(&self.conn)
    }

    fn cheevos_account(&self) -> Result<Account, Error> {
        cheevos::account(&self.conn)?
            .ok_or_else(|| Error::Cheevos("Sign in to RetroAchievements first".into()))
    }

    /// Ask RetroAchievements for the account's progress (a job: games
    /// asked for of those that changed).
    pub fn cheevos_sync(
        &self,
        cancel: &Cancel,
        step: &mut dyn FnMut(Step),
    ) -> Result<sync::SyncReport, Error> {
        let a = self.cheevos_account()?;
        let consoles = link::library_consoles(&self.conn)?;
        sync::sync(&self.conn, &a, &consoles, cancel, step)
    }

    /// A game's set and the account's leaderboard entries (asked for when
    /// not kept, or `fresh`).
    pub fn cheevos_game(&self, game: i64, fresh: bool) -> Result<(Option<GameDetail>, Vec<Board>), Error> {
        let a = self.cheevos_account()?;
        sync::game(&self.conn, &a, game, fresh)
    }

    /// What was unlocked in the last `minutes` (after a game, for its
    /// toasts); empty without a Web API key. The games they are in are
    /// asked for again at the next sync.
    pub fn cheevos_recent(&self, minutes: u64) -> Result<Vec<Unlock>, Error> {
        let Some(a) = cheevos::account(&self.conn)? else {
            return Ok(Vec::new());
        };
        let Some(key) = a.web_key.as_deref() else {
            return Ok(Vec::new());
        };
        Ok(cheevos::model::unlocks_from_recent(&api::recent(
            key, &a.user, minutes,
        )?))
    }
}
