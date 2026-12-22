//! Emulator Settings. Core downloads, installs and the core list's
//! refresh run on a connection of their own ([`read_net`]): they take
//! minutes, and `read` serves the library list meanwhile.

use romforge_core::emusettings::{EmulatorSettings, EmulatorSettingsView};

use crate::db::{Db, Res, edit, read, read_net, with};

#[tauri::command]
pub async fn get_emulator_settings(db: tauri::State<'_, Db>) -> Res<EmulatorSettingsView> {
    read(&db, move |lib| lib.emulator_settings()).await
}

#[tauri::command]
pub async fn save_emulator_settings(
    db: tauri::State<'_, Db>,
    now: tauri::State<'_, crate::play::Now>,
    settings: EmulatorSettings,
) -> Res<EmulatorSettings> {
    let saved = edit(&db, move |lib| lib.save_emulator_settings(&settings)).await?;
    crate::framegen::refresh(&db, now).await;
    Ok(saved)
}

/// The emulators added by hand (Advanced), and the two commands that
/// add and remove them. `args` is one string split at spaces, `{rom}`
/// standing for the file, as the CLI's `emulator add --args` takes it.
#[tauri::command]
pub async fn user_emulators(db: tauri::State<'_, Db>) -> Res<Vec<romforge_core::launch::UserEmulator>> {
    read(&db, move |lib| lib.user_emulators()).await
}

#[tauri::command]
pub async fn add_emulator(
    db: tauri::State<'_, Db>,
    name: String,
    system: String,
    program: String,
    args: String,
    archives: bool,
) -> Res<()> {
    edit(&db, move |lib| {
        lib.add_emulator(&romforge_core::launch::UserEmulator {
            name: name.trim().to_owned(),
            system,
            program: program.trim().to_owned(),
            args: args.split_whitespace().map(str::to_owned).collect(),
            archives,
        })
    })
    .await
}

/// Remove one added by hand: whether there was one.
#[tauri::command]
pub async fn remove_emulator(db: tauri::State<'_, Db>, name: String) -> Res<bool> {
    edit(&db, move |lib| Ok(lib.remove_emulator(&name)? > 0)).await
}

#[tauri::command]
pub async fn import_emulator_setup(
    db: tauri::State<'_, Db>,
    emulator: String,
) -> Res<romforge_core::launch::existing::SetupImported> {
    with(&db, move |lib| lib.import_emulator_setup(&emulator)).await
}

/// What moving an emulator's game data into RomForge would do.
#[tauri::command]
pub async fn move_data_plan(
    db: tauri::State<'_, Db>,
    emulator: String,
) -> Res<romforge_core::launch::move_in::MovePlan> {
    read(&db, move |lib| lib.move_data_plan(&emulator)).await
}

/// Move it in (originals to the trash).
#[tauri::command]
pub async fn move_data(db: tauri::State<'_, Db>, emulator: String) -> Res<i64> {
    with(&db, move |lib| lib.move_data(&emulator)).await
}

/// Take the last move back.
#[tauri::command]
pub async fn undo_move_data(db: tauri::State<'_, Db>, emulator: String) -> Res<usize> {
    with(&db, move |lib| lib.undo_move_data(&emulator)).await
}

/// What gathering an emulator's saves into Saves/ would do.
#[tauri::command]
pub async fn gather_saves_plan(
    db: tauri::State<'_, Db>,
    emulator: String,
) -> Res<romforge_core::saves::gather::GatherPlan> {
    read(&db, move |lib| lib.gather_saves_plan(&emulator)).await
}

/// Gather them: (gathering id, files moved).
#[tauri::command]
pub async fn gather_saves(db: tauri::State<'_, Db>, emulator: String) -> Res<(i64, usize)> {
    with(&db, move |lib| lib.gather_saves(&emulator)).await
}

/// Put the last gathering back.
#[tauri::command]
pub async fn undo_gather_saves(db: tauri::State<'_, Db>, emulator: String) -> Res<String> {
    with(&db, move |lib| lib.undo_gather_saves(&emulator).map(|u| u.say())).await
}

/// Copy an emulator's saves that stay outside Saves/.
#[tauri::command]
pub async fn backup_saves(
    db: tauri::State<'_, Db>,
    emulator: String,
) -> Res<romforge_core::saves::backup::BackedUp> {
    read(&db, move |lib| lib.backup_saves(&emulator)).await
}

/// Its backed-up save folders and their copies.
#[tauri::command]
pub async fn save_backups(
    db: tauri::State<'_, Db>,
    emulator: String,
) -> Res<Vec<romforge_core::saves::backup::Backed>> {
    read(&db, move |lib| lib.save_backups(&emulator)).await
}

/// Put a save folder back from its copy (the newest unless `version`).
#[tauri::command]
pub async fn restore_save(
    db: tauri::State<'_, Db>,
    emulator: String,
    save: std::path::PathBuf,
    version: Option<String>,
) -> Res<i64> {
    with(&db, move |lib| {
        lib.restore_save(&emulator, &save, version.as_deref())
    })
    .await
}

/// Take the last restore back.
#[tauri::command]
pub async fn undo_restore_save(db: tauri::State<'_, Db>, emulator: String) -> Res<std::path::PathBuf> {
    with(&db, move |lib| lib.undo_restore_save(&emulator)).await
}

#[tauri::command]
pub async fn undo_emulator_setup(
    db: tauri::State<'_, Db>,
    emulator: String,
) -> Res<romforge_core::launch::existing::SetupUndone> {
    with(&db, move |lib| lib.undo_emulator_setup(&emulator)).await
}

#[tauri::command]
pub async fn emulator_cores(db: tauri::State<'_, Db>, refresh: bool) -> Res<romforge_core::obtain::CoreList> {
    read_net(&db, move |lib| {
        if refresh {
            lib.refresh_emulator_cores()?;
        }
        lib.emulator_cores()
    })
    .await
}

/// `accept`: the user agreed to a non-commercial licence (the core
/// refuses one without it).
#[tauri::command]
pub async fn download_core(
    app: tauri::AppHandle,
    db: tauri::State<'_, Db>,
    core: String,
    accept: Option<bool>,
    job: Option<u64>,
) -> Res<String> {
    let job = crate::jobs::Job::start(&app, job);
    let accept = accept.unwrap_or(false);
    read_net(&db, move |lib| {
        job.watch(&core, || lib.download_core(&core, accept))
    })
    .await
}

/// Every missing or out-of-date core, as one job; `accept`: the user
/// agreed to the non-commercial licences too. Returns (core, date or
/// why it failed) for each.
#[tauri::command]
pub async fn download_all_cores(
    app: tauri::AppHandle,
    db: tauri::State<'_, Db>,
    accept: Option<bool>,
    job: Option<u64>,
) -> Res<Vec<romforge_core::obtain::CoreDownload>> {
    let mut job = crate::jobs::Job::start(&app, job);
    let accept = accept.unwrap_or(false);
    read_net(&db, move |lib| {
        lib.download_all_cores(accept, |n, total, name| {
            job.count(n, total, format!("Downloading {name}"))
        })
    })
    .await
}

#[tauri::command]
pub async fn remove_core(db: tauri::State<'_, Db>, core: String) -> Res<()> {
    read_net(&db, move |lib| lib.remove_core(&core)).await
}

/// Download an emulator's official AppImage into RomForge/Emulators/.
#[tauri::command]
pub async fn install_appimage(db: tauri::State<'_, Db>, emulator: String) -> Res<String> {
    read_net(&db, move |lib| {
        lib.install_appimage(&emulator).map(|p| p.display().to_string())
    })
    .await
}

#[tauri::command]
pub async fn install_emulator(db: tauri::State<'_, Db>, emulator: String) -> Res<String> {
    read_net(&db, move |lib| lib.install_emulator(&emulator)).await
}

/// Every emulator romforge knows, grouped by platform.
#[tauri::command]
pub async fn emulator_catalog(db: tauri::State<'_, Db>) -> Res<Vec<romforge_core::obtain::CatalogGroup>> {
    read(&db, move |lib| lib.emulator_catalog()).await
}

/// Their latest releases (fetched again with `refresh`).
#[tauri::command]
pub async fn emulator_versions(
    db: tauri::State<'_, Db>,
    refresh: bool,
) -> Res<romforge_core::obtain::Versions> {
    read_net(&db, move |lib| lib.emulator_versions(refresh)).await
}

/// What Install all (or, with `games`, Install for my games) would
/// install, and what it leaves out.
#[tauri::command]
pub async fn install_plan(db: tauri::State<'_, Db>, games: bool) -> Res<romforge_core::obtain::InstallPlan> {
    read_net(&db, move |lib| lib.install_plan(games)).await
}

/// Install them, as one job; `accept`: the user agreed to non-commercial
/// cores' licences. Returns (what, where it went or why it failed).
#[tauri::command]
pub async fn install_all(
    app: tauri::AppHandle,
    db: tauri::State<'_, Db>,
    games: bool,
    accept: Option<bool>,
    job: Option<u64>,
) -> Res<Vec<romforge_core::obtain::CoreDownload>> {
    let mut job = crate::jobs::Job::start(&app, job);
    let accept = accept.unwrap_or(false);
    read_net(&db, move |lib| {
        lib.install_all(games, accept, |n, total, name| {
            job.count(n, total, format!("Installing {name}"))
        })
    })
    .await
}

/// The installed emulators with a newer release (`obtain/update.rs`).
#[tauri::command]
pub async fn emulator_updates(
    db: tauri::State<'_, Db>,
    refresh: bool,
) -> Res<Vec<romforge_core::obtain::Update>> {
    read_net(&db, move |lib| lib.emulator_updates(refresh)).await
}

/// Update one emulator, or with none named every one, as one job.
#[tauri::command]
pub async fn update_emulators(
    app: tauri::AppHandle,
    db: tauri::State<'_, Db>,
    emulator: Option<String>,
    job: Option<u64>,
) -> Res<Vec<romforge_core::obtain::CoreDownload>> {
    let mut job = crate::jobs::Job::start(&app, job);
    read_net(&db, move |lib| match emulator {
        Some(name) => Ok(vec![(
            name.clone(),
            lib.update_emulator(&name).map_err(|e| e.to_string()),
        )]),
        None => lib.update_emulators(|n, total, name| job.count(n, total, format!("Updating {name}"))),
    })
    .await
}

/// All settings: every key in romforge's copy of an emulator's config.
#[tauri::command]
pub async fn raw_settings(
    db: tauri::State<'_, Db>,
    emulator: String,
) -> Res<romforge_core::emusettings::raw::RawView> {
    read(&db, move |lib| lib.raw_settings(&emulator)).await
}

#[tauri::command]
pub async fn edit_raw_settings(
    db: tauri::State<'_, Db>,
    emulator: String,
    edits: Vec<romforge_core::emusettings::raw::RawEdit>,
) -> Res<i64> {
    edit(&db, move |lib| lib.edit_raw_settings(&emulator, &edits)).await
}

#[tauri::command]
pub async fn undo_raw_settings(db: tauri::State<'_, Db>, emulator: String) -> Res<usize> {
    edit(&db, move |lib| lib.undo_raw_settings(&emulator)).await
}

/// MAME's `-createconfig` into romforge's `mame.ini`.
#[tauri::command]
pub async fn mame_write_defaults(db: tauri::State<'_, Db>) -> Res<String> {
    read_net(&db, move |lib| {
        lib.mame_write_defaults().map(|p| p.display().to_string())
    })
    .await
}

/// Settings for one game.
#[tauri::command]
pub async fn game_settings(
    db: tauri::State<'_, Db>,
    system: String,
    title: String,
) -> Res<romforge_core::emusettings::GameSettingsView> {
    read(&db, move |lib| lib.game_settings(&system, &title)).await
}

#[tauri::command]
pub async fn set_game_settings(
    db: tauri::State<'_, Db>,
    now: tauri::State<'_, crate::play::Now>,
    system: String,
    title: String,
    values: romforge_core::emusettings::Values,
) -> Res<romforge_core::emusettings::Values> {
    let saved = edit(&db, move |lib| lib.set_game_settings(&system, &title, &values)).await?;
    crate::framegen::refresh(&db, now).await;
    Ok(saved)
}

/// Install a library row's 3DS CIA into Azahar.
#[tauri::command]
pub async fn install_cia(
    db: tauri::State<'_, Db>,
    row_id: String,
) -> Res<romforge_core::launch::CiaInstalled> {
    read_net(&db, move |lib| lib.install_cia_row(&row_id)).await
}
