//! The Achievements page (RetroAchievements, milestone 28).

use std::path::PathBuf;

use romforge_core::cheevos::guides::{Page, Saved};
use romforge_core::cheevos::overview::Overview;
use romforge_core::cheevos::sync::SyncReport;
use romforge_core::cheevos::{Board, ForGame, GameDetail, Options, Unlock};
use romforge_core::enrich::default_cache_dir;
use romforge_core::job::Cancel;

use crate::db::{Db, Res, blocking, edit, read, read_net, write_net};
use crate::jobs::Job;

#[tauri::command]
pub async fn cheevos_overview(db: tauri::State<'_, Db>) -> Res<Overview> {
    read(&db, move |lib| lib.cheevos_overview()).await
}

/// Sign in: the password (for the emulators' token, not kept) and the
/// Web API key (for the page) are each optional.
#[tauri::command]
pub async fn cheevos_sign_in(
    db: tauri::State<'_, Db>,
    user: String,
    password: Option<String>,
    web_key: Option<String>,
) -> Res<()> {
    write_net(&db, move |lib| {
        lib.cheevos_sign_in(&user, password.as_deref(), web_key.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn cheevos_sign_out(db: tauri::State<'_, Db>) -> Res<()> {
    edit(&db, move |lib| lib.cheevos_sign_out()).await
}

#[tauri::command]
pub async fn cheevos_set_options(db: tauri::State<'_, Db>, options: Options) -> Res<Options> {
    edit(&db, move |lib| lib.cheevos_set_options(&options)).await
}

/// Sync the account's progress (a job: games of those that changed).
#[tauri::command]
pub async fn cheevos_sync(
    app: tauri::AppHandle,
    db: tauri::State<'_, Db>,
    job: Option<u64>,
) -> Res<SyncReport> {
    let mut job = Job::start(&app, job);
    write_net(&db, move |lib| {
        let cancel = job.cancel.clone();
        lib.cheevos_sync(&cancel, &mut |s| job.step(s))
    })
    .await
}

/// A game's set and the account's leaderboard entries.
#[tauri::command]
pub async fn cheevos_game(
    db: tauri::State<'_, Db>,
    game: i64,
    fresh: bool,
) -> Res<(Option<GameDetail>, Vec<Board>)> {
    write_net(&db, move |lib| lib.cheevos_game(game, fresh)).await
}

/// What was unlocked in the last `minutes` (a game just ended), and the
/// options (whether and where its toasts show).
#[tauri::command]
pub async fn cheevos_recent(db: tauri::State<'_, Db>, minutes: u64) -> Res<(Vec<Unlock>, Options)> {
    read_net(&db, move |lib| {
        Ok((lib.cheevos_recent(minutes)?, lib.cheevos_options()?))
    })
    .await
}

/// A site picture on disk (fetched first when needed), for `art://`.
#[tauri::command]
pub async fn cheevos_picture(path: String) -> Res<Option<PathBuf>> {
    blocking(move || romforge_core::cheevos::pictures::picture(&default_cache_dir(), &path)).await
}

/// A library game's Achievements tab, from what is kept.
#[tauri::command]
pub async fn cheevos_for_game(db: tauri::State<'_, Db>, row_id: String) -> Res<ForGame> {
    read(&db, move |lib| lib.cheevos_for_game(&row_id)).await
}

/// Ask which games the guides wiki has guides for (once a week).
#[tauri::command]
pub async fn cheevos_refresh_guides(db: tauri::State<'_, Db>) -> Res<bool> {
    write_net(&db, move |lib| {
        lib.cheevos_refresh_guides(false, &Cancel::default())
    })
    .await
}

/// A page of the guides wiki, fetched or kept.
#[tauri::command]
pub async fn cheevos_guide_page(db: tauri::State<'_, Db>, page: String, fresh: bool) -> Res<Page> {
    read_net(&db, move |lib| lib.cheevos_guide_page(&page, fresh)).await
}

/// A guide's picture on disk (fetched first when needed), for `art://`.
#[tauri::command]
pub async fn cheevos_guide_picture(url: String) -> Res<Option<PathBuf>> {
    blocking(move || romforge_core::cheevos::guides::picture(&default_cache_dir(), &url)).await
}

/// Keep a guide and its pictures for reading offline (a job).
#[tauri::command]
pub async fn cheevos_save_guide(
    app: tauri::AppHandle,
    db: tauri::State<'_, Db>,
    page: String,
    pictures: Vec<String>,
    job: Option<u64>,
) -> Res<Saved> {
    let mut job = Job::start(&app, job);
    read_net(&db, move |lib| {
        let cancel = job.cancel.clone();
        lib.cheevos_save_guide(&page, &pictures, &cancel, &mut |s| job.step(s))
    })
    .await
}
