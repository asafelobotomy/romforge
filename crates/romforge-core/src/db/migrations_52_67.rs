//! Migrations 52 to 67 (see `MIGRATIONS`).

pub(super) const MIGRATIONS_52_67: &[&str] = &[
    // 52: a name Auto-identify gave (Search): the facts it rests on, so
    // Details says romforge picked it, and Forget keeps it from coming back.
    "ALTER TABLE manual_ids ADD COLUMN auto TEXT;",
    // 53: a ScummVM folder (or zip / 7z) you named by hand: kept with the
    // ones --detect named, shown as identified by you, never detected.
    "ALTER TABLE scummvm_ids ADD COLUMN by_you INTEGER NOT NULL DEFAULT 0;
     ALTER TABLE folder_games ADD COLUMN by_you INTEGER NOT NULL DEFAULT 0;",
    // 54: ROM hashes as bytes, not hex text: the ROM table and its hash
    // indexes take about a quarter less room (read back as hex with
    // `lower(hex(..))`, compared with `unhex(..)`). The old columns are
    // dropped in place, so no match is lost.
    "DROP INDEX roms_sha1;
     DROP INDEX roms_md5;
     DROP INDEX roms_crc32;
     ALTER TABLE roms ADD COLUMN crc32_bin BLOB;
     ALTER TABLE roms ADD COLUMN md5_bin BLOB;
     ALTER TABLE roms ADD COLUMN sha1_bin BLOB;
     UPDATE roms SET crc32_bin = unhex(crc32), md5_bin = unhex(md5), sha1_bin = unhex(sha1);
     ALTER TABLE roms DROP COLUMN crc32;
     ALTER TABLE roms DROP COLUMN md5;
     ALTER TABLE roms DROP COLUMN sha1;
     CREATE INDEX roms_sha1 ON roms(sha1_bin);
     CREATE INDEX roms_md5 ON roms(md5_bin);
     CREATE INDEX roms_crc32 ON roms(crc32_bin);",
    // 55: a ROM named after its game and more (`Game (USA).sfc`, most
    // cartridge ROMs) keeps only `char(1)` and the rest (`.sfc`); read back
    // with `db::rom_name!`. The column is renamed so no query reads the
    // packed form as a name.
    "ALTER TABLE roms RENAME COLUMN name TO packed_name;
     UPDATE roms SET packed_name = char(1) || substr(roms.packed_name, length(g.name) + 1)
     FROM games g
     WHERE g.game_id = roms.game_id AND g.name <> ''
       AND substr(roms.packed_name, 1, length(g.name)) = g.name;",
    // 56: milestone 27, stage 4: a change to a system's saves on its
    // console's view (a copy, delete or import; `saves::edit`), what it
    // replaced or deleted kept in the trash for undo.
    "CREATE TABLE save_edits (
        edit_id    INTEGER PRIMARY KEY,
        system     TEXT NOT NULL,
        said       TEXT NOT NULL,
        target     TEXT NOT NULL,
        trashed    TEXT,
        created_at TEXT NOT NULL,
        undone_at  TEXT
    );",
    // 57: milestone 28: what RetroAchievements' Web API answered for the
    // signed-in account (profile, games, a game's set, its leaderboards,
    // a console's hashes), as romforge's own JSON, by what it is.
    "CREATE TABLE cheevos_cache (
        what       TEXT PRIMARY KEY,
        body       TEXT NOT NULL,
        fetched_at INTEGER NOT NULL
    );",
    // 58: a game's guides, the owner's own files (a PDF, text, Markdown or
    // HTML), by system key and title, and where reading each stopped (a
    // PDF's page, else how far down the text, 0 to 1).
    "CREATE TABLE guides (
        guide_id INTEGER PRIMARY KEY,
        system   TEXT NOT NULL,
        game     TEXT NOT NULL,
        name     TEXT NOT NULL,
        path     TEXT NOT NULL,
        place    REAL NOT NULL DEFAULT 0,
        added_at TEXT NOT NULL
    );
    CREATE INDEX guides_game ON guides (system, game);",
];
