//! A set several arcade systems' DATs verify goes to one of them: the
//! system Settings put first (`arcade_first`), then the systems table's
//! order. Its rows are planned in that order, and once one has taken the
//! set's own file (named after it), the others' rows are covered by it.
//! Picking a row by hand still puts the set in that row's system.

use std::collections::HashMap;
use std::path::Path;

use rusqlite::Connection;

use crate::view::GameRow;
use crate::{Error, settings::Settings};

pub(super) struct Sets {
    order: Vec<&'static str>,
    /// Each set file taken so far (file id): the system it went to.
    placed: HashMap<i64, &'static str>,
}

impl Sets {
    pub fn new(s: &Settings) -> Self {
        Sets {
            order: s.arcade_order(),
            placed: HashMap::new(),
        }
    }

    /// `rows` with the arcade ones last, in the systems' order.
    pub fn sorted(&self, mut rows: Vec<GameRow>) -> Vec<GameRow> {
        rows.sort_by_key(|r| {
            r.system
                .as_deref()
                .and_then(|k| self.order.iter().position(|a| *a == k))
        });
        rows
    }

    /// The file of `row` that is its own set (named after it).
    pub fn own_file(conn: &Connection, row: &GameRow) -> Result<Option<i64>, Error> {
        let mut path_of = conn.prepare_cached("SELECT path FROM files WHERE file_id = ?1")?;
        for &id in row.file_ids() {
            let p: String = path_of.query_row([id], |r| r.get(0))?;
            if Path::new(&p)
                .file_stem()
                .is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case(&row.title))
            {
                return Ok(Some(id));
            }
        }
        Ok(None)
    }

    /// Whether the set file `own` went to another arcade system already.
    pub fn elsewhere(&self, own: Option<i64>, system: &str) -> bool {
        own.and_then(|id| self.placed.get(&id))
            .is_some_and(|k| *k != system)
    }

    pub fn place(&mut self, own: Option<i64>, system: &'static str) {
        if let Some(id) = own {
            self.placed.entry(id).or_insert(system);
        }
    }
}
