//! The Saves page, the saves line in a game's Details, and moving the old
//! `States/` into `Saves/` (milestone 27); each console's own view and
//! the copies, deletes, exports and imports made there (stages 3 and 4).

use std::path::PathBuf;

use romforge_core::saves::edit::{Action, EditPlan};
use romforge_core::saves::gather::GatherPlan;
use romforge_core::saves::page::{GameSaves, SystemSaves};

use crate::db::{Db, Res, read, with};

/// Every save in `Saves/`, one tab per system.
#[tauri::command]
pub async fn saves_page(db: tauri::State<'_, Db>) -> Res<Vec<SystemSaves>> {
    read(&db, move |lib| lib.saves_page()).await
}

/// How many saves a library row's game has, and the newest one's time.
#[tauri::command]
pub async fn game_saves(db: tauri::State<'_, Db>, id: String) -> Res<GameSaves> {
    read(&db, move |lib| lib.game_saves(&id)).await
}

/// What moving the save states left in the old `States/` into `Saves/`
/// would do.
#[tauri::command]
pub async fn merge_states_plan(db: tauri::State<'_, Db>) -> Res<GatherPlan> {
    read(&db, move |lib| lib.merge_states_plan()).await
}

/// Move them, journaled: (journal id, files moved).
#[tauri::command]
pub async fn merge_states(db: tauri::State<'_, Db>) -> Res<(i64, usize)> {
    with(&db, move |lib| lib.merge_states()).await
}

/// Put the last move back into `States/`: how many files went back.
#[tauri::command]
pub async fn undo_merge_states(db: tauri::State<'_, Db>) -> Res<usize> {
    with(&db, move |lib| lib.undo_merge_states()).await
}

/// A system's saves as its console showed them (none for a system without
/// a view of its own), and the change undo would take back.
#[tauri::command]
pub async fn console_saves(
    db: tauri::State<'_, Db>,
    system: String,
) -> Res<(
    Option<romforge_core::saves::console::ConsoleSaves>,
    Option<String>,
)> {
    read(&db, move |lib| {
        Ok((lib.console_saves(&system)?, lib.last_save_edit(&system)))
    })
    .await
}

/// What a copy, delete or import on a system's saves would do.
#[tauri::command]
pub async fn save_edit_plan(db: tauri::State<'_, Db>, system: String, action: Action) -> Res<EditPlan> {
    read(&db, move |lib| lib.save_edit_plan(&system, &action)).await
}

/// Do it (journaled): what it did.
#[tauri::command]
pub async fn save_edit(db: tauri::State<'_, Db>, system: String, action: Action) -> Res<String> {
    with(&db, move |lib| lib.save_edit(&system, &action)).await
}

/// Take back the last change to a system's saves: what it was.
#[tauri::command]
pub async fn undo_save_edit(db: tauri::State<'_, Db>, system: String) -> Res<String> {
    with(&db, move |lib| lib.undo_save_edit(&system)).await
}

/// Write one save to a file of its own (`.mcs`, `.gci`, a zip).
#[tauri::command]
pub async fn export_save(db: tauri::State<'_, Db>, card: PathBuf, id: String, to: PathBuf) -> Res<()> {
    read(&db, move |lib| lib.export_save(&card, &id, &to)).await
}
