//! The screen filters (`filters.rs`): what is there, and a change reaching
//! the game being played.

use super::framegen::PictureView;
use crate::{Error, Library, emusettings, filters, launch};

pub type FilterView = PictureView<filters::Status>;

impl Library {
    /// The filter for every emulator and for `game` (system, title), and
    /// what filters need on this computer.
    pub fn filter(&self, game: Option<(&str, &str)>) -> Result<FilterView, Error> {
        self.picture(filters::status(&self.env()?), emusettings::FILTER, game)
    }

    /// Set it (`None`: not set) for every emulator, or for one game
    /// (system, title).
    pub fn set_filter(&mut self, game: Option<(&str, &str)>, value: Option<&str>) -> Result<(), Error> {
        self.set_picture(game, emusettings::FILTER[0].key, value)
    }

    /// Install vkBasalt for the installed Flatpak emulators (Flathub).
    /// Returns the runtimes it was installed for.
    pub fn install_filters(&self) -> Result<Vec<&'static str>, Error> {
        filters::install_layers(&self.env()?)
    }

    /// Show the filter as it is set now over the game being played, where
    /// that can be done. Returns whether it was.
    pub fn refresh_filter(&self, playing: &launch::Playing) -> Result<bool, Error> {
        filters::refresh(&self.conn, &self.env()?, playing)
    }
}
