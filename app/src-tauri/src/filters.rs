//! The screen filters: what is there, the setting, and a change reaching the
//! game being played where it can (Steam's Game Mode).

use romforge_core::FilterView;

use crate::db::{Db, Res, edit, read, read_net};
use crate::framegen::{Game, key};
use crate::play::Now;

#[tauri::command]
pub async fn filter_view(db: tauri::State<'_, Db>, game: Option<Game>) -> Res<FilterView> {
    read(&db, move |lib| lib.filter(key(&game))).await
}

/// Set it for `game` or every emulator (no value: not set). Answers with
/// the view as it is then.
#[tauri::command]
pub async fn set_filter(
    db: tauri::State<'_, Db>,
    now: tauri::State<'_, Now>,
    game: Option<Game>,
    value: Option<String>,
) -> Res<FilterView> {
    let view = edit(&db, move |lib| {
        lib.set_filter(key(&game), value.as_deref())?;
        lib.filter(key(&game))
    })
    .await?;
    crate::framegen::refresh(&db, now).await;
    Ok(view)
}

/// Install vkBasalt for the installed Flatpak emulators, from Flathub.
#[tauri::command]
pub async fn install_filters(db: tauri::State<'_, Db>) -> Res<Vec<&'static str>> {
    read_net(&db, move |lib| lib.install_filters()).await
}
