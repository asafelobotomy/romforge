//! Migrations 52 to 67 (see `MIGRATIONS`).

pub(super) const MIGRATIONS_52_67: &[&str] = &[
    // 52: a name Auto-identify gave (Search): the facts it rests on, so
    // Details says romforge picked it, and Forget keeps it from coming back.
    "ALTER TABLE manual_ids ADD COLUMN auto TEXT;",
];
