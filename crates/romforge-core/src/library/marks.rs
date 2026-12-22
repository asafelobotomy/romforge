//! What the user marks a game with: a favourite, hidden, how far along.

use crate::user_games::collections;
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

    /// Make a collection, or save a filter as one (`user_games/collections.rs`).
    pub fn create_collection(&self, name: &str, search: Option<&str>) -> Result<(), Error> {
        collections::create(&self.conn, name, search)
    }

    pub fn delete_collection(&self, name: &str) -> Result<(), Error> {
        collections::delete(&self.conn, name)
    }

    /// Put a game in a collection, or take it out.
    pub fn set_in_collection(&self, name: &str, system: &str, title: &str, on: bool) -> Result<(), Error> {
        collections::put(&self.conn, name, system, title, on)
    }

    /// Set one of a game's facts by hand, or clear it (`enrich/own.rs`).
    pub fn set_fact(
        &self,
        system: &str,
        title: &str,
        field: &str,
        value: Option<&str>,
    ) -> Result<bool, Error> {
        crate::enrich::set_fact(&self.conn, system, title, field, value)
    }

    pub fn set_platform_hidden(&self, system: &str, on: bool) -> Result<(), Error> {
        crate::user_games::set_platform_hidden(&self.conn, system, on)
    }
}
