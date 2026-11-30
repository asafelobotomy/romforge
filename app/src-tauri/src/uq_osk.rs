//! uQ's on-screen keyboard for the fullscreen mode's search
//! (`romforge_core::uq::osk`): what it is doing, and showing or hiding it.
//! Without uQ both answer none and the search keeps romforge's keyboard.

use romforge_core::uq::osk::{self, State};

/// uQ's keyboard now, or none without uQ.
#[tauri::command]
pub async fn uq_osk_state() -> Option<State> {
    tauri::async_runtime::spawn_blocking(|| osk::find().and_then(|o| o.state()))
        .await
        .ok()
        .flatten()
}

/// Show uQ's keyboard (`show`) or hide it; what it is doing after. None
/// without uQ.
#[tauri::command]
pub async fn uq_osk_show(show: bool) -> Result<Option<State>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(o) = osk::find() else { return Ok(None) };
        o.show(show)?;
        Ok(o.state())
    })
    .await
    .map_err(|e| e.to_string())?
}
