//! The RomForge folder: where it is, making it and moving it.

use std::path::{Path, PathBuf};

use romforge_core::Library;
use romforge_core::browse::{Folder, Place};
use romforge_core::home::Home;

use crate::art::ArtRoots;
use crate::db::{Db, MOVE_WAIT, Res, alone, blocking, db_path, read};

#[derive(serde::Serialize)]
pub struct HomeInfo {
    /// The RomForge folder, if there is one yet.
    root: Option<PathBuf>,
    /// A library from before the RomForge folder, which moves into it.
    existing: bool,
    /// Where to suggest creating it: the home folder.
    suggested: Option<PathBuf>,
}

#[tauri::command]
pub async fn home_info(db: tauri::State<'_, Db>) -> Res<HomeInfo> {
    read(&db, |lib| {
        Ok(HomeInfo {
            root: lib.home().map(|h| h.root().to_owned()),
            existing: lib.home().is_none() && !lib.is_empty()?,
            suggested: std::env::var_os("HOME").map(PathBuf::from),
        })
    })
    .await
}

/// What `dir` holds, for the page's own file picker (`browse`), with the
/// RomForge folder and the folders in Settings among its places.
#[tauri::command]
pub async fn list_folder(
    db: tauri::State<'_, Db>,
    dir: Option<PathBuf>,
    files: bool,
    extensions: Vec<String>,
) -> Res<Folder> {
    let places = read(&db, |lib| {
        let set = lib.settings()?;
        let named = [
            ("RomForge", lib.home().map(|h| h.root().to_owned())),
            ("Source", set.source_dir),
            ("Library", set.library_dir),
        ];
        Ok(named
            .into_iter()
            .filter_map(|(name, path)| {
                Some(Place {
                    name: name.into(),
                    path: path?,
                })
            })
            .collect::<Vec<_>>())
    })
    .await?;
    blocking(move || romforge_core::browse::list(dir.as_deref(), files, &extensions, places)).await
}

/// Create the RomForge folder in `parent`, move the current library into
/// it (database, art, downloaded databases) and use it from now on.
#[tauri::command]
pub async fn home_create(
    db: tauri::State<'_, Db>,
    roots: tauri::State<'_, ArtRoots>,
    parent: String,
) -> Res<PathBuf> {
    detached(&db, &roots, move |current, _| {
        let old = db_path();
        let made = romforge_core::home::create(Path::new(&parent), current.as_ref(), &old);
        let Some(at) = made.db else {
            return Err(romforge_core::Error::Settings(format!(
                "{}; the library couldn't be found again: restart romforge",
                made.result.err().map_or_else(String::new, |e| e.to_string())
            )));
        };
        let result = made.result;
        let finish = move || Ok(result?.home().root().to_owned());
        Ok((at, old, Box::new(finish) as Finish))
    })
    .await
}

/// Move the RomForge folder into `parent`: both connections close, the
/// folder moves, and the library reopens there (fixing its stored paths).
/// Refused while a game, a job or a download runs.
#[tauri::command]
pub async fn home_move(
    app: tauri::AppHandle,
    db: tauri::State<'_, Db>,
    roots: tauri::State<'_, ArtRoots>,
    parent: String,
) -> Res<PathBuf> {
    // The core refuses while an emulator runs; this is the app's own game,
    // and no Play starts until the move is done.
    let _no_play = crate::play::hold_off(&app)?;
    detached(&db, &roots, move |current, was| {
        let Some(old) = current else {
            let no = || Err(romforge_core::Error::Settings("no RomForge folder yet".into()));
            return Ok((was.clone(), was, Box::new(no) as Finish));
        };
        let made = romforge_core::home::move_to(&old, Path::new(&parent));
        let at = made.db.unwrap_or_else(|| old.db());
        let result = made.result;
        let finish = move || Ok(result?.root().to_owned());
        Ok((at, old.db(), Box::new(finish) as Finish))
    })
    .await
}

/// What a move says once both connections are open again.
type Finish = Box<dyn FnOnce() -> Result<PathBuf, romforge_core::Error> + Send>;

/// Run `change` (given the RomForge folder in use and where the database
/// is) with no connection open on the database: the background ones done
/// first, both of the app's in memory meanwhile. It moves the database
/// and says where it is now, where it was, and what to answer; both
/// connections then open there ([`reopen`]) and the art roots follow.
async fn detached(
    db: &tauri::State<'_, Db>,
    roots: &tauri::State<'_, ArtRoots>,
    change: impl FnOnce(Option<Home>, PathBuf) -> Result<(PathBuf, PathBuf, Finish), romforge_core::Error>
    + Send
    + 'static,
) -> Res<PathBuf> {
    let (write, read, roots) = (db.write.clone(), db.read.clone(), roots.inner().clone());
    let detached = db.detached.clone();
    blocking(move || {
        // Never during a job, a download or a fetch on its own connection
        // (refused after a moment, not queued behind them).
        let mut alone = alone(&write, &read, &detached, MOVE_WAIT)?;
        let (w, r) = (&mut *alone.write, &mut *alone.read);
        // Both connections close before the database moves.
        let current = w.home().cloned();
        let was = w.path().map_or_else(db_path, Path::to_owned);
        *w = Library::open_in_memory()?;
        *r = Library::open_in_memory()?;
        let (at, fallback, finish) = change(current, was)?;
        reopen(w, r, &at, &fallback)?;
        roots.set(w);
        finish()
    })
    .await
}

/// Open both connections on `at`, else back on `fallback` (where the
/// library was), so a failure never leaves the app on an empty library in
/// memory; if neither opens, say to restart.
fn reopen(w: &mut Library, r: &mut Library, at: &Path, fallback: &Path) -> Result<(), romforge_core::Error> {
    let open = |p: &Path| -> Result<(Library, Library), romforge_core::Error> {
        Ok((Library::open(p)?, Library::open(p)?))
    };
    let (nw, nr) = match open(at) {
        Ok(pair) => pair,
        // Never a new, empty database where the library was.
        Err(first) if !fallback.is_file() => {
            return Err(romforge_core::Error::Settings(format!(
                "the library couldn't be opened again ({}: {first}); restart romforge",
                at.display()
            )));
        }
        Err(first) => open(fallback).map_err(|second| {
            romforge_core::Error::Settings(format!(
                "the library couldn't be opened again ({}: {first}; {}: {second}); restart romforge",
                at.display(),
                fallback.display()
            ))
        })?,
    };
    *w = nw;
    *r = nr;
    Ok(())
}
