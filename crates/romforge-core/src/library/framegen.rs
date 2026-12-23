//! Frame generation (`framegen.rs`): what is there, its settings from the
//! fullscreen mode, and a change reaching the game being played.

use crate::emusettings::{self, Setting, Values};
use crate::{Error, Library, framegen, launch};

/// What the menus and Emulator Settings show of frame generation, and of
/// the screen filter (`library/filters.rs`): `S` is what each needs here.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PictureView<S> {
    pub status: S,
    pub settings: &'static [Setting],
    /// Set for every emulator.
    pub global: Values,
    /// Set for the game asked about.
    pub game: Values,
}

pub type FramegenView = PictureView<framegen::Status>;

impl Library {
    /// Frame generation for every emulator and for `game` (system, title).
    pub fn framegen(&self, game: Option<(&str, &str)>) -> Result<FramegenView, Error> {
        self.picture(framegen::status(&self.env()?), emusettings::FRAMEGEN, game)
    }

    pub(super) fn picture<S>(
        &self,
        status: S,
        settings: &'static [Setting],
        game: Option<(&str, &str)>,
    ) -> Result<PictureView<S>, Error> {
        let only = |mut v: Values| {
            v.retain(|k, _| settings.iter().any(|s| s.key == k));
            v
        };
        Ok(PictureView {
            status,
            settings,
            global: only(emusettings::load(&self.conn)?.global),
            game: only(match game {
                Some((system, title)) => emusettings::game_settings(&self.conn, system, title)?,
                None => Values::new(),
            }),
        })
    }

    /// Set one of its settings (`None`: not set) for every emulator, or
    /// for one game (system, title).
    pub fn set_framegen(
        &mut self,
        game: Option<(&str, &str)>,
        key: &str,
        value: Option<&str>,
    ) -> Result<(), Error> {
        if !emusettings::FRAMEGEN.iter().any(|s| s.key == key) {
            return Err(Error::Settings(format!(
                "{key:?} isn't one of frame generation's"
            )));
        }
        self.set_picture(game, key, value)
    }

    pub(super) fn set_picture(
        &mut self,
        game: Option<(&str, &str)>,
        key: &str,
        value: Option<&str>,
    ) -> Result<(), Error> {
        let value = value.map(str::to_owned);
        match game {
            Some((system, title)) => {
                let mut v = emusettings::game_settings(&self.conn, system, title)?;
                match value {
                    Some(x) => v.insert(key.to_owned(), x),
                    None => v.remove(key),
                };
                emusettings::set_game_settings(&self.conn, system, title, &v)?;
            }
            None => {
                let mut s = emusettings::load(&self.conn)?;
                s.set("global", key, value);
                emusettings::save(&mut self.conn, &s)?;
            }
        }
        Ok(())
    }

    /// Have the game being played take up its frame generation settings as
    /// they are now. Returns whether they reached it.
    pub fn refresh_framegen(&self, playing: &launch::Playing) -> Result<bool, Error> {
        framegen::refresh(&self.conn, &self.env()?, playing)
    }

    /// Install lsfg-vk's layer for the installed Flatpak emulators
    /// (Flathub). Returns the runtimes it was installed for.
    pub fn install_framegen(&self) -> Result<Vec<&'static str>, Error> {
        framegen::install_layers(&self.env()?)
    }
}
