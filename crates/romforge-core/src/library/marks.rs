//! What the user marks a game with: a favourite, hidden, how far along.

use crate::{Error, Library};

impl Library {
    /// The favourites and every game's play time and what is hidden.
    pub fn marks(&self) -> Result<crate::user_games::Marks, Error> {
        crate::user_games::marks(&self.conn)
    }

    pub fn set_favourite(&self, system: &str, title: &str, on: bool) -> Result<(), Error> {
        crate::user_games::set_favourite(&self.conn, system, title, on)
    }

    pub fn set_hidden(&self, system: &str, title: &str, on: bool) -> Result<(), Error> {
        crate::user_games::set_hidden(&self.conn, system, title, on)
    }

    pub fn set_status(&self, system: &str, title: &str, status: Option<&str>) -> Result<(), Error> {
        crate::user_games::set_status(&self.conn, system, title, status)
    }

    pub fn set_platform_hidden(&self, system: &str, on: bool) -> Result<(), Error> {
        crate::user_games::set_platform_hidden(&self.conn, system, on)
    }
}
