use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Via {
    Sha1,
    Md5,
    Crc32,
    /// An arcade DAT's ROM that has only a CRC32 (FBNeo's), its size and
    /// CRC32 fitting the file, whose SHA1 fits a ROM of the same size and
    /// CRC32 in another DAT (MAME's): size + SHA1 after all (milestone 17).
    Confirmed,
    /// An arcade DAT's disk (MAME's `<disk>`), by the SHA1 a CHD's header
    /// keeps: SHA1 alone, as disks have no size or CRC32 in the DAT.
    Disk,
}

impl Via {
    pub(super) fn parse(s: &str) -> Option<Via> {
        match s {
            "sha1" => Some(Via::Sha1),
            "md5" => Some(Via::Md5),
            "crc32" => Some(Via::Crc32),
            "confirmed" => Some(Via::Confirmed),
            "disk" => Some(Via::Disk),
            _ => None,
        }
    }

    pub(super) fn as_str(self) -> &'static str {
        match self {
            Via::Sha1 => "sha1",
            Via::Md5 => "md5",
            Via::Crc32 => "crc32",
            Via::Confirmed => "confirmed",
            Via::Disk => "disk",
        }
    }

    pub(super) fn strong(self) -> bool {
        self != Via::Crc32
    }
}

pub(super) struct RomRow {
    pub(super) rom_id: i64,
    pub(super) game_id: i64,
    pub(super) dat_id: i64,
    pub(super) system_id: Option<i64>,
    pub(super) size: Option<u64>,
    pub(super) crc32: Option<String>,
    pub(super) md5: Option<String>,
    pub(super) sha1: Option<String>,
}

pub(super) fn compare(d: &Digest, rom: &RomRow) -> Option<Via> {
    if rom.size != Some(d.size) {
        return None;
    }
    if let Some(sha1) = &rom.sha1 {
        return (*sha1 == d.sha1).then_some(Via::Sha1);
    }
    if let Some(md5) = &rom.md5 {
        return (*md5 == d.md5).then_some(Via::Md5);
    }
    (rom.crc32.as_deref() == Some(d.crc32.as_str())).then_some(Via::Crc32)
}

pub(super) struct Hit {
    pub(super) rom_id: i64,
    pub(super) game_id: i64,
    pub(super) via: Via,
    pub(super) stripped: bool,
    pub(super) in_scope: bool,
}

pub(super) fn lookup(conn: &Connection, d: &Digest) -> Result<Vec<RomRow>, Error> {
    let mut stmt = conn.prepare_cached(
        "SELECT r.rom_id, g.dat_id, d.system_id, r.size, nullif(lower(hex(r.crc32_bin)), ''),
                nullif(lower(hex(r.md5_bin)), ''), nullif(lower(hex(r.sha1_bin)), ''), r.game_id
         FROM roms r JOIN games g ON g.game_id = r.game_id JOIN dats d ON d.dat_id = g.dat_id
         WHERE r.sha1_bin = unhex(?1) OR r.md5_bin = unhex(?2) OR r.crc32_bin = unhex(?3)",
    )?;
    let rows = stmt.query_map(params![d.sha1, d.md5, d.crc32], |r| {
        Ok(RomRow {
            rom_id: r.get(0)?,
            dat_id: r.get(1)?,
            system_id: r.get(2)?,
            size: r.get(3)?,
            crc32: r.get(4)?,
            md5: r.get(5)?,
            sha1: r.get(6)?,
            game_id: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The disks (MAME's `<disk>`) with this CHD SHA1.
pub(super) fn disks(conn: &Connection, sha1: &str) -> Result<Vec<RomRow>, Error> {
    let mut stmt = conn.prepare_cached(
        "SELECT r.rom_id, g.dat_id, d.system_id, r.game_id
         FROM roms r JOIN games g ON g.game_id = r.game_id JOIN dats d ON d.dat_id = g.dat_id
         WHERE r.disk = 1 AND r.sha1_bin = unhex(?1)",
    )?;
    let rows = stmt.query_map([sha1], |r| {
        Ok(RomRow {
            rom_id: r.get(0)?,
            dat_id: r.get(1)?,
            system_id: r.get(2)?,
            game_id: r.get(3)?,
            size: None,
            crc32: None,
            md5: None,
            sha1: Some(sha1.to_owned()),
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod guard_tests {
    use super::Via;

    /// Every way a file can match, written out so a new one is a compile
    /// error here until it is added.
    fn all() -> Vec<Via> {
        let every = [Via::Sha1, Via::Md5, Via::Crc32, Via::Confirmed, Via::Disk];
        for v in every {
            match v {
                Via::Sha1 | Via::Md5 | Via::Crc32 | Via::Confirmed | Via::Disk => {}
            }
        }
        every.to_vec()
    }

    /// The report's SQL set of strong matches is exactly the ones
    /// `Via::strong` counts (house rule 8: one list, never two that drift).
    #[test]
    fn the_reports_strong_set_is_vias_own() {
        let mut ours: Vec<&str> = all()
            .into_iter()
            .filter(|v| v.strong())
            .map(Via::as_str)
            .collect();
        let mut sql: Vec<&str> = crate::report::strong!()
            .trim_matches(['(', ')'])
            .split(',')
            .map(|s| s.trim().trim_matches('\''))
            .collect();
        ours.sort_unstable();
        sql.sort_unstable();
        assert_eq!(ours, sql);
        for v in all() {
            assert_eq!(Via::parse(v.as_str()), Some(v));
        }
    }

    /// The files table's CHECK list of statuses is `Status::ALL`.
    #[test]
    fn the_databases_statuses_are_the_enums() {
        let conn = crate::db::open_in_memory().unwrap();
        let sql: String = conn
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'files'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let list = sql
            .split("CHECK (status IN (")
            .nth(1)
            .and_then(|r| r.split(')').next())
            .unwrap();
        let mut db: Vec<&str> = list.split(',').map(|s| s.trim().trim_matches('\'')).collect();
        let mut ours: Vec<&str> = crate::Status::ALL.iter().map(|s| s.as_str()).collect();
        db.sort_unstable();
        ours.sort_unstable();
        assert_eq!(db, ours);
    }
}
