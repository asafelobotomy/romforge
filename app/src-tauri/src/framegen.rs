//! Frame generation (lsfg-vk): what is there, its settings, and a change
//! reaching the game being played at once.

use romforge_core::FramegenView;

use crate::db::{Db, Res, edit, read, read_net};
use crate::play::{Now, now_playing};

/// A game, as its own settings are kept.
#[derive(serde::Deserialize)]
pub struct Game {
    system: String,
    title: String,
}

pub fn key(g: &Option<Game>) -> Option<(&str, &str)> {
    g.as_ref().map(|g| (g.system.as_str(), g.title.as_str()))
}

#[tauri::command]
pub async fn framegen_view(db: tauri::State<'_, Db>, game: Option<Game>) -> Res<FramegenView> {
    read(&db, move |lib| lib.framegen(key(&game))).await
}

/// Set one of its settings, for `game` or every emulator (no value: not
/// set). Answers with the view as it is then.
#[tauri::command]
pub async fn set_framegen(
    db: tauri::State<'_, Db>,
    now: tauri::State<'_, Now>,
    game: Option<Game>,
    key_name: String,
    value: Option<String>,
) -> Res<FramegenView> {
    let view = edit(&db, move |lib| {
        lib.set_framegen(key(&game), &key_name, value.as_deref())?;
        lib.framegen(key(&game))
    })
    .await?;
    refresh(&db, now).await;
    Ok(view)
}

/// The game being played, if one is, takes up what was just saved: its
/// frame generation and its screen filter.
pub async fn refresh(db: &tauri::State<'_, Db>, now: tauri::State<'_, Now>) {
    if let Some(playing) = now_playing(now)
        && let Err(e) = read(db, move |lib| {
            lib.refresh_framegen(&playing)?;
            lib.refresh_filter(&playing)
        })
        .await
    {
        eprintln!("romforge: the running game's picture: {e}");
    }
}

/// Install lsfg-vk for the installed Flatpak emulators, from Flathub.
#[tauri::command]
pub async fn install_framegen(db: tauri::State<'_, Db>) -> Res<Vec<&'static str>> {
    read_net(&db, move |lib| lib.install_framegen()).await
}
