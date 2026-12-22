//! romforge in Steam (stage 2, step 7): Settings → Steam's commands
//! (romforge_core::steam). Nothing is written while Steam runs.

use romforge_core::steam::games::GamesPlan;
use romforge_core::steam::{self, Status, SteamPlan};

use crate::db::{Db, Res, blocking, edit, read};

#[tauri::command]
pub async fn steam_status() -> Res<Status> {
    blocking(|| Ok(steam::status())).await
}

/// What adding romforge for `account` would write (the dry run).
fn plan(account: &str) -> Result<SteamPlan, romforge_core::Error> {
    let (root, account) = steam::resolve(Some(account))?;
    steam::plan_start(&root, &account, &steam::this_start()?)
}

#[tauri::command]
pub async fn steam_plan(account: String) -> Res<SteamPlan> {
    blocking(move || plan(&account)).await
}

#[tauri::command]
pub async fn steam_add(account: String) -> Res<()> {
    blocking(move || steam::apply(&plan(&account)?)).await
}

#[tauri::command]
pub async fn steam_remove(account: String) -> Res<bool> {
    blocking(move || {
        let (root, account) = steam::resolve(Some(&account))?;
        steam::remove(&root, &account)
    })
    .await
}

/// Mark a game to have a Steam entry of its own, or not.
#[tauri::command]
pub async fn set_in_steam(db: tauri::State<'_, Db>, system: String, title: String, on: bool) -> Res<()> {
    edit(&db, move |lib| lib.set_in_steam(&system, &title, on)).await
}

/// Make `account`'s Steam list match the games marked for it; with
/// `dry_run`, only say what would change.
#[tauri::command]
pub async fn steam_games(db: tauri::State<'_, Db>, account: String, dry_run: bool) -> Res<GamesPlan> {
    let games = read(&db, |lib| lib.steam_games()).await?;
    blocking(move || {
        let (root, account) = steam::resolve(Some(&account))?;
        let start = steam::this_start()?;
        if dry_run {
            steam::games::plan(&root, &account, &start, &games)
        } else {
            steam::games::sync(&root, &account, &start, &games)
        }
    })
    .await
}

/// The row a game's Steam entry (`--play=`) starts.
#[tauri::command]
pub async fn row_to_play(db: tauri::State<'_, Db>, system: String, title: String) -> Res<String> {
    read(&db, move |lib| lib.row_to_play(&system, &title)).await
}
