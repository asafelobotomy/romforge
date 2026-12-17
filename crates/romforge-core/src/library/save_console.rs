//! Each console's own view of its saves and the changes made there
//! (milestone 27, stages 3 and 4; [`crate::saves::console`],
//! [`crate::saves::edit`]).

use std::collections::BTreeMap;
use std::path::Path;

use crate::dat::serial_key;
use crate::saves::console::{self, ConsoleSaves, Entry, Look, gc, sfo, wii};
use crate::saves::edit::{self, Action, EditPlan, journal};
use crate::{Error, Library, launch, systems};

impl Library {
    /// `system`'s saves as its console showed them; `None` for a system
    /// without a view of its own (the plain list is its view).
    pub fn console_saves(&self, system: &str) -> Result<Option<ConsoleSaves>, Error> {
        let (Some(look), Some(home)) = (console::look_of(system), &self.home) else {
            return Ok(None);
        };
        let Some(sys) = systems::by_key(system) else {
            return Ok(None);
        };
        let dir = home.saves().join(sys.key);
        let user = self.env().ok().and_then(|e| e.user);
        let tree = |name: &str| launch::save_tree(name, home, user.as_ref());
        let read_only = Some("Inside the emulator's own data, so only shown and exported here.".to_owned());
        let mut cards = match look {
            Look::Ps1 => console::ps1_cards(&dir),
            Look::Ps2 => console::ps2_cards(&dir),
            Look::Vmu => console::vmu::cards(&dir),
            Look::Notes if sys.key == systems::key!("N64") => console::n64::cards(&dir),
            Look::Notes => console::saturn::cards(&dir),
            Look::GameCube => gc::cards(&dir),
            Look::SavedData if sys.key == systems::key!("PSP") => {
                vec![sfo::card(&dir, "Memory Stick", true, None)]
            }
            Look::SavedData => tree("rpcs3")
                .map(|t| sfo::card(&t.root.join("savedata"), "Saved Data", false, read_only))
                .into_iter()
                .collect(),
            Look::Wii => tree("dolphin")
                .map(|t| wii::card(&t.root, read_only))
                .into_iter()
                .collect(),
            Look::Titles => self.title_cards(sys, home, user.as_ref(), read_only)?,
            Look::Slots => self.scummvm_cards(&dir)?,
        };
        cards.retain(|c| !c.entries.is_empty() || c.editable);
        let titles = self.save_titles_by_serial(sys, cards.iter().flat_map(|c| &c.entries))?;
        let v = self.cached_view()?;
        let mut rows: BTreeMap<&str, Option<&str>> = BTreeMap::new();
        for r in v.rows.iter().filter(|r| {
            r.system
                .as_deref()
                .is_some_and(|s| s.eq_ignore_ascii_case(sys.key))
        }) {
            rows.entry(r.title.as_str())
                .and_modify(|e| *e = None)
                .or_insert(Some(r.id.as_str()));
        }
        for e in cards.iter_mut().flat_map(|c| c.entries.iter_mut()) {
            if let Some(t) = e.serial.as_ref().and_then(|s| titles.get(s)) {
                e.game = Some(t.clone());
            }
            e.row = e
                .game
                .as_deref()
                .and_then(|g| rows.get(g).copied().flatten())
                .map(str::to_owned);
        }
        Ok(Some(ConsoleSaves {
            look,
            system: sys.key.to_owned(),
            cards,
        }))
    }

    /// serial -> the one DAT title with it on `sys` (by its whole serial for
    /// Sony's systems, by the game code for Nintendo's).
    fn save_titles_by_serial<'a>(
        &self,
        sys: &systems::System,
        entries: impl Iterator<Item = &'a Entry>,
    ) -> Result<BTreeMap<String, String>, Error> {
        let mut out = BTreeMap::new();
        let mut stmt = self.conn.prepare_cached(
            "SELECT DISTINCT title, serial FROM serials WHERE system_id = ?1
               AND (key = ?2 OR (length(?2) = 4 AND instr(key, ?2) > 0))",
        )?;
        for serial in entries.filter_map(|e| e.serial.as_ref()) {
            if out.contains_key(serial) {
                continue;
            }
            let mut key = serial_key(serial);
            // Nintendo's game codes (`GALE`, `NSME`) sit inside the DATs' serials.
            let code = matches!(console::look_of(sys.key), Some(Look::GameCube | Look::Wii))
                || sys.key == systems::key!("N64");
            if code {
                key.truncate(4);
            }
            if key.len() < 4 {
                continue;
            }
            let mut titles = std::collections::BTreeSet::new();
            for r in stmt.query_map(rusqlite::params![sys.id, key], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })? {
                let (title, stored) = r?;
                // A game code must be a whole part of the serial
                // (`DL-DOL-GALE-USA`), or the serial with its maker.
                let k = serial_key(&stored);
                let whole = stored
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .any(|p| p.eq_ignore_ascii_case(&key));
                if k == key || (code && (whole || (k.len() == 6 && k.starts_with(&key)))) {
                    titles.insert(title);
                }
            }
            if titles.len() == 1
                && let Some(t) = titles.into_iter().next()
            {
                out.insert(serial.clone(), t);
            }
        }
        Ok(out)
    }

    /// What `action` on `system`'s saves would do.
    pub fn save_edit_plan(&self, system: &str, action: &Action) -> Result<EditPlan, Error> {
        let home = self.need_saves_home()?;
        let mut plan = edit::plan(&home.saves(), action);
        if plan.problem.is_none()
            && let Some(label) = running_for(system)
        {
            plan.problem = Some(format!("{label} is running: close it first"));
        }
        Ok(plan)
    }

    /// Make `action` on `system`'s saves (journaled). Returns what it did.
    pub fn save_edit(&mut self, system: &str, action: &Action) -> Result<String, Error> {
        let home = self.need_saves_home()?.clone();
        refuse_running(system)?;
        let (change, says) = edit::prepare(&home.saves(), action).map_err(Error::Launch)?;
        journal::apply(&self.conn, &home, system, &change, &says)?;
        Ok(says)
    }

    /// Take back the last change to `system`'s saves. Returns what it did.
    pub fn undo_save_edit(&mut self, system: &str) -> Result<String, Error> {
        let home = self.need_saves_home()?.clone();
        refuse_running(system)?;
        journal::undo(&self.conn, &home, system)
    }

    /// The last change to `system`'s saves that undo would take back.
    pub fn last_save_edit(&self, system: &str) -> Option<String> {
        journal::last(&self.conn, system)
    }

    /// Save `id` of `card` written to `to` as a file of its own (`.mcs`,
    /// `.gci`, a zip). Reads only.
    pub fn export_save(&self, card: &Path, id: &str, to: &Path) -> Result<(), Error> {
        edit::export(card, id, to).map_err(Error::Launch)
    }

    fn need_saves_home(&self) -> Result<&crate::home::Home, Error> {
        self.home
            .as_ref()
            .ok_or_else(|| Error::Settings("no RomForge folder: create one first".into()))
    }
}

/// A running emulator that plays `system` (RetroArch when a core does).
fn running_for(system: &str) -> Option<&'static str> {
    let sys = systems::by_key(system)?;
    let retroarch = (!sys.cores.is_empty()).then_some("retroarch");
    sys.emulators
        .iter()
        .copied()
        .chain(retroarch)
        .filter_map(launch::known)
        .find(|e| launch::running(e))
        .map(|e| e.label)
}

fn refuse_running(system: &str) -> Result<(), Error> {
    match running_for(system) {
        Some(label) => Err(Error::Launch(format!("{label} is running: close it first"))),
        None => Ok(()),
    }
}
