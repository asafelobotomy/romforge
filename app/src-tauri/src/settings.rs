//! Settings.

use romforge_core::settings::{Settings, default_staging_dir};

use romforge_core::reset::{Done, Part, PartInfo};

use crate::db::{Db, Res, edit, read, read_net, with};

#[tauri::command]
pub async fn get_settings(db: tauri::State<'_, Db>) -> Res<Settings> {
    read(&db, move |lib| lib.settings_masked()).await
}

#[tauri::command]
pub async fn save_settings(db: tauri::State<'_, Db>, settings: Settings) -> Res<Settings> {
    edit(&db, move |lib| lib.save_settings_from_form(&settings)).await
}

/// Reset romforge…: what each part holds (its folders are measured, so
/// on a connection of its own).
#[tauri::command]
pub async fn reset_preview(db: tauri::State<'_, Db>) -> Res<Vec<PartInfo>> {
    read_net(&db, move |lib| lib.reset_preview()).await
}

/// Reset romforge…: wipe the parts the owner picked and confirmed. Waits
/// for a running job, as the jobs queue runs it.
#[tauri::command]
pub async fn reset_romforge(db: tauri::State<'_, Db>, parts: Vec<Part>) -> Res<Vec<Done>> {
    with(&db, move |lib| lib.reset(&parts)).await
}

/// The fullscreen mode's Start → Details: keep which details it shows.
#[tauri::command]
pub async fn set_fs_details(db: tauri::State<'_, Db>, shown: Vec<String>) -> Res<Vec<String>> {
    edit(&db, move |lib| lib.set_fs_details(&shown)).await
}

/// The fullscreen mode's Start → Bookshelf: keep how it stands the games.
#[tauri::command]
pub async fn set_fs_bookshelf(
    db: tauri::State<'_, Db>,
    shelf: romforge_core::settings::Bookshelf,
) -> Res<romforge_core::settings::Bookshelf> {
    edit(&db, move |lib| lib.set_fs_bookshelf(&shelf)).await
}

#[derive(serde::Serialize)]
pub struct SettingsInfo {
    /// What each setting starts as, for marking the ones that were changed.
    defaults: romforge_core::settings::Settings,
    default_staging: String,
    /// The languages descriptions can be fetched in: (code, name).
    languages: &'static [(&'static str, &'static str)],
    /// What an empty language setting means here (the system's).
    system_language: &'static str,
    /// The fullscreen mode's details and the bookshelf's choices, named.
    fs_details: romforge_core::settings::DetailsInfo,
    fs_bookshelf: romforge_core::settings::BookshelfInfo,
    /// The arcade systems a set can go to first: (key, name).
    arcade_systems: Vec<(&'static str, &'static str)>,
}

#[tauri::command]
pub async fn settings_info() -> Res<SettingsInfo> {
    Ok(SettingsInfo {
        defaults: romforge_core::settings::Settings::default(),
        default_staging: default_staging_dir().display().to_string(),
        languages: romforge_core::settings::LANGUAGES,
        system_language: romforge_core::settings::Settings::default().language(),
        fs_details: romforge_core::settings::fs_details_info(),
        fs_bookshelf: romforge_core::settings::bookshelf_info(),
        arcade_systems: romforge_core::settings::arcade_choices(),
    })
}

/// Flagged files (Settings → Flagged files, and after a scan that found
/// some): waiting, quarantined or warned about; `all`: past ones too.
#[tauri::command]
pub async fn threats(db: tauri::State<'_, Db>, all: bool) -> Res<Vec<romforge_core::av::record::Threat>> {
    read(&db, move |lib| lib.threats(all)).await
}

/// Quarantine, restore, delete or allow one flagged file.
#[tauri::command]
pub async fn threat_action(
    db: tauri::State<'_, Db>,
    id: i64,
    action: String,
) -> Res<romforge_core::av::record::Threat> {
    edit(&db, move |lib| lib.threat_action(id, &action)).await
}
