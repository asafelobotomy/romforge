//! The fullscreen mode's extras (stage 2, step 6): favourites, play time
//! for Recently played and Most played, and the emulator picked per game
//! (and per platform).

use romforge_core::user_games::Marks;

use crate::db::{Db, Res, edit, read};

/// Favourites, every game's play time, and what is hidden.
#[tauri::command]
pub async fn marks(db: tauri::State<'_, Db>) -> Res<Marks> {
    read(&db, |lib| lib.marks()).await
}

#[tauri::command]
pub async fn set_favourite(db: tauri::State<'_, Db>, system: String, title: String, on: bool) -> Res<()> {
    edit(&db, move |lib| lib.set_favourite(&system, &title, on)).await
}

/// Hide a game from the lists, or show it again.
#[tauri::command]
pub async fn set_hidden(db: tauri::State<'_, Db>, system: String, title: String, on: bool) -> Res<()> {
    edit(&db, move |lib| lib.set_hidden(&system, &title, on)).await
}

/// Mark a game playing, finished or dropped, or with none clear it.
#[tauri::command]
pub async fn set_status(
    db: tauri::State<'_, Db>,
    system: String,
    title: String,
    status: Option<String>,
) -> Res<()> {
    edit(&db, move |lib| lib.set_status(&system, &title, status.as_deref())).await
}

/// Make a collection (with `search`, a filter saved as one), or with
/// `delete` take one away.
#[tauri::command]
pub async fn set_collection(
    db: tauri::State<'_, Db>,
    name: String,
    search: Option<String>,
    delete: Option<bool>,
) -> Res<()> {
    edit(&db, move |lib| match delete {
        Some(true) => lib.delete_collection(&name),
        _ => lib.create_collection(&name, search.as_deref()),
    })
    .await
}

/// Put a game in a collection, or take it out.
#[tauri::command]
pub async fn set_in_collection(
    db: tauri::State<'_, Db>,
    name: String,
    system: String,
    title: String,
    on: bool,
) -> Res<()> {
    edit(&db, move |lib| lib.set_in_collection(&name, &system, &title, on)).await
}

/// Set one of a game's facts by hand (none: clear it, for Enrich to fill).
#[tauri::command]
pub async fn set_fact(
    db: tauri::State<'_, Db>,
    system: String,
    title: String,
    field: String,
    value: Option<String>,
) -> Res<bool> {
    edit(&db, move |lib| {
        lib.set_fact(&system, &title, &field, value.as_deref())
    })
    .await
}

/// The screenshots you took of a game, newest first.
#[tauri::command]
pub async fn game_screenshots(db: tauri::State<'_, Db>, id: String) -> Res<Vec<String>> {
    read(&db, move |lib| {
        Ok(lib
            .game_screenshots(&id)?
            .iter()
            .map(|p| p.display().to_string())
            .collect())
    })
    .await
}

/// Hide a whole platform from the lists, or show it again.
#[tauri::command]
pub async fn set_platform_hidden(db: tauri::State<'_, Db>, system: String, on: bool) -> Res<()> {
    edit(&db, move |lib| lib.set_platform_hidden(&system, on)).await
}

#[derive(serde::Serialize)]
pub struct GameEmulator {
    /// The one picked for the game (none: romforge's choice).
    picked: Option<String>,
    /// The installed ones that play its system, in romforge's order.
    choices: Vec<String>,
}

#[tauri::command]
pub async fn game_emulator(db: tauri::State<'_, Db>, system: String, title: String) -> Res<GameEmulator> {
    read(&db, move |lib| {
        let (picked, choices) = lib.game_emulator(&lib.env()?, &system, &title)?;
        Ok(GameEmulator { picked, choices })
    })
    .await
}

#[tauri::command]
pub async fn set_game_emulator(
    db: tauri::State<'_, Db>,
    system: String,
    title: String,
    name: Option<String>,
) -> Res<()> {
    edit(&db, move |lib| {
        let env = lib.env()?;
        lib.set_game_emulator(&env, &system, &title, name.as_deref())
    })
    .await
}

/// What Play does with a row: start one now (`run`), or offer the game's
/// versions to pick from.
#[tauri::command]
pub async fn play_choice(
    db: tauri::State<'_, Db>,
    row_id: String,
) -> Res<romforge_core::user_games::versions::PlayChoice> {
    read(&db, move |lib| lib.play_choice(&row_id)).await
}

/// The version Play always runs for a row's game, if one is kept.
#[tauri::command]
pub async fn always_run(
    db: tauri::State<'_, Db>,
    row_id: String,
) -> Res<Option<romforge_core::view::GameRow>> {
    read(&db, move |lib| lib.always_run(&row_id)).await
}

/// Keep a version as the one Play always runs (none: ask again).
#[tauri::command]
pub async fn set_always_run(db: tauri::State<'_, Db>, row_id: String, version: Option<String>) -> Res<()> {
    edit(&db, move |lib| lib.set_always_run(&row_id, version.as_deref())).await
}

/// Each platform's emulator: romforge's recommendation, the one picked,
/// and the installed ones (the platforms with games).
#[tauri::command]
pub async fn platform_emulators(
    db: tauri::State<'_, Db>,
) -> Res<Vec<romforge_core::launch::PlatformEmulator>> {
    read(&db, |lib| lib.platform_emulators()).await
}

/// Pick `name` for a platform's games, or none for romforge's
/// recommendation.
#[tauri::command]
pub async fn set_platform_emulator(
    db: tauri::State<'_, Db>,
    system: String,
    name: Option<String>,
) -> Res<()> {
    edit(&db, move |lib| {
        lib.set_platform_emulator(&system, name.as_deref())
    })
    .await
}

/// The controllers connected now, for "Player 1's controller".
#[tauri::command]
pub fn pads() -> Vec<romforge_core::controller::Pad> {
    romforge_core::controller::connected()
}

/// The folder `Saves/` is copied to, when one is set.
#[tauri::command]
pub async fn saves_copy_dir(db: tauri::State<'_, Db>) -> Res<Option<String>> {
    read(&db, |lib| {
        Ok(lib.saves_copy_dir()?.map(|p| p.display().to_string()))
    })
    .await
}

/// Set that folder, or with none stop copying.
#[tauri::command]
pub async fn set_saves_copy_dir(db: tauri::State<'_, Db>, folder: Option<String>) -> Res<Option<String>> {
    edit(&db, move |lib| {
        let set = lib.set_saves_copy_dir(folder.as_deref().map(std::path::Path::new))?;
        Ok(set.map(|p| p.display().to_string()))
    })
    .await
}

/// What copying the saves out (or, with `pull`, in) would write; with
/// `apply`, copied.
#[tauri::command]
pub async fn saves_copy(
    db: tauri::State<'_, Db>,
    pull: bool,
    apply: bool,
) -> Res<romforge_core::saves::mirror::MirrorPlan> {
    edit(&db, move |lib| lib.saves_copy(pull, apply)).await
}
