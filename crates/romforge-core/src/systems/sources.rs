//! Which kinds of DAT the table names for a system.

use super::System;

impl System {
    /// The DAT families the table names for it, in the table's order:
    /// `no-intro`, `redump`, `tosec`, `hacks`, `homebrew`, `mame-softlist`, `titledb`.
    pub fn dat_sources(&self) -> Vec<&'static str> {
        [
            (!self.nointro.is_empty(), "no-intro"),
            (!self.redump.is_empty(), "redump"),
            (!self.tosec.is_empty(), "tosec"),
            (!self.hacks.is_empty(), "hacks"),
            (!self.homebrew.is_empty(), "homebrew"),
            (!self.softlist_dat().is_empty(), "mame-softlist"),
            (self.ident.contains(&"switch"), "titledb"),
        ]
        .into_iter()
        .filter_map(|(has, tag)| has.then_some(tag))
        .collect()
    }

    /// MAME's software lists as its DATs: only for a system with no DAT of
    /// another kind (where the lists are Enrich's alone).
    pub fn softlist_dat(&self) -> &'static [&'static str] {
        let others = !self.nointro.is_empty()
            || !self.redump.is_empty()
            || !self.tosec.is_empty()
            || !self.dats.is_empty()
            || !self.urls.is_empty()
            || !self.dat_names.is_empty();
        if others { &[] } else { self.softlists }
    }
}
