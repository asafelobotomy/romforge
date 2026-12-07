//! Migrations 52 to 67 (see `MIGRATIONS`).

pub(super) const MIGRATIONS_52_67: &[&str] = &[
    // 52: a name Auto-identify gave (Search): the facts it rests on, so
    // Details says romforge picked it, and Forget keeps it from coming back.
    "ALTER TABLE manual_ids ADD COLUMN auto TEXT;",
    // 53: a ScummVM folder (or zip / 7z) you named by hand: kept with the
    // ones --detect named, shown as identified by you, never detected.
    "ALTER TABLE scummvm_ids ADD COLUMN by_you INTEGER NOT NULL DEFAULT 0;
     ALTER TABLE folder_games ADD COLUMN by_you INTEGER NOT NULL DEFAULT 0;",
];
