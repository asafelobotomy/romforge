//! DATs, the third-party databases and ScummVM's list.

use std::path::PathBuf;
use std::sync::Mutex;

use romforge_core::extdb::{ExtDb, ExtDbInfo};
use romforge_core::recognise::Recognition;
use romforge_core::{DatStatus, ImportedDat, Library};

use crate::db::{Db, Res, blocking, in_folder, read, read_net, with, write_net};
use crate::jobs::Job;

#[derive(serde::Serialize)]
pub struct Downloaded {
    imported: usize,
    unchanged: usize,
    errors: Vec<String>,
}

fn extdb_named(name: &str) -> Res<ExtDb> {
    ExtDb::parse(name).ok_or_else(|| format!("unknown database {name:?}"))
}

/// Where the downloaded databases are, looked up under [`in_folder`]
/// (so a move of the RomForge folder can't change it meanwhile).
fn extdb_dir(read: &Mutex<Library>) -> Result<PathBuf, romforge_core::Error> {
    read.lock()
        .unwrap_or_else(|e| e.into_inner())
        .extdb_dir()
        .ok_or_else(|| romforge_core::Error::Settings("no folder for databases".into()))
}

#[tauri::command]
pub async fn extdb_list(db: tauri::State<'_, Db>) -> Res<Vec<ExtDbInfo>> {
    in_folder(&db, |read| Ok(romforge_core::extdb::list(&extdb_dir(read)?))).await
}

/// Downloads without holding the library, so the window stays usable; a
/// move of the RomForge folder waits for it.
#[tauri::command]
pub async fn extdb_download(
    app: tauri::AppHandle,
    db: tauri::State<'_, Db>,
    name: String,
    job: Option<u64>,
) -> Res<ExtDbInfo> {
    let which = extdb_named(&name)?;
    let job = Job::start(&app, job);
    in_folder(&db, move |read| {
        let dir = extdb_dir(read)?;
        job.watch(&name, || {
            romforge_core::extdb::download(which, &dir, &Default::default(), |_| {})
        })
    })
    .await
}

#[tauri::command]
pub async fn extdb_remove(db: tauri::State<'_, Db>, name: String) -> Res<()> {
    let which = extdb_named(&name)?;
    in_folder(&db, move |read| {
        romforge_core::extdb::remove(which, &extdb_dir(read)?)
    })
    .await
}

/// The installed MAME's own list as the Arcade DAT (`mame -listxml`).
#[tauri::command]
pub async fn mame_dat(db: tauri::State<'_, Db>) -> Res<romforge_core::ImportedDat> {
    with(&db, move |lib| {
        let env = lib.env()?;
        lib.mame_dat(&env)
    })
    .await
}

/// Whether any DAT is imported; Scan folder offers to download them first
/// when none is.
#[tauri::command]
pub async fn has_dats(db: tauri::State<'_, Db>) -> Res<bool> {
    read(&db, move |lib| lib.has_dats()).await
}

/// The systems of the files this library has scanned (DATs view's
/// "Download DATs for my systems").
#[tauri::command]
pub async fn recognised_systems(db: tauri::State<'_, Db>) -> Res<Recognition> {
    read(&db, move |lib| lib.recognised_systems()).await
}

/// The systems of the files in `dir`, before it is scanned (Scan folder
/// with no DAT yet offers to download only theirs). Reads names, and the
/// first bytes of files whose extension several systems share.
#[tauri::command]
pub async fn recognise_folder(app: tauri::AppHandle, dir: String, job: Option<u64>) -> Res<Recognition> {
    let mut job = Job::start(&app, job);
    blocking(move || {
        let cancel = job.cancel.clone();
        romforge_core::recognise::folder(std::path::Path::new(&dir), &cancel, |n| {
            job.count(n, 0, format!("{n} files looked at"))
        })
    })
    .await
}

/// The systems whose DATs are in but that you have no files for.
#[tauri::command]
pub async fn unused_dat_systems(db: tauri::State<'_, Db>) -> Res<Vec<romforge_core::UnusedDats>> {
    read(&db, move |lib| lib.unused_dat_systems()).await
}

/// Remove every DAT of these systems (keys); how many went.
#[tauri::command]
pub async fn remove_dats_of(db: tauri::State<'_, Db>, systems: Vec<String>) -> Res<usize> {
    with(&db, move |lib| {
        let keys: Vec<&str> = systems.iter().map(String::as_str).collect();
        lib.remove_dats_of(&keys)
    })
    .await
}

/// `systems`: only these platforms (their keys; Advanced), else every
/// platform's.
#[tauri::command]
pub async fn download_dats(
    app: tauri::AppHandle,
    db: tauri::State<'_, Db>,
    extras: bool,
    systems: Option<Vec<String>>,
    job: Option<u64>,
) -> Res<Downloaded> {
    let mut job = Job::start(&app, job);
    with(&db, move |lib| {
        let mut out = Downloaded {
            imported: 0,
            unchanged: 0,
            errors: Vec::new(),
        };
        let mut count = |key: &str,
                         source: romforge_core::fetch::Source,
                         r: Result<Vec<ImportedDat>, romforge_core::Error>| match r {
            Ok(dats) => {
                for d in dats {
                    if d.unchanged {
                        out.unchanged += 1;
                    } else {
                        out.imported += 1;
                    }
                }
            }
            Err(e) => out.errors.push(format!("{key}: {source}: {e}")),
        };
        match systems.filter(|s| !s.is_empty()) {
            Some(keys) => {
                // A key that isn't a platform is refused, not passed over.
                let keys = keys
                    .iter()
                    .map(|k| {
                        romforge_core::systems::by_key(k)
                            .map(|s| s.key)
                            .ok_or_else(|| romforge_core::Error::UnknownSystem(k.clone()))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let cancel = job.cancel.clone();
                let progress = |s| job.step(s);
                lib.download_systems_with(&keys, extras, &cancel, progress, |key, source, r| {
                    count(key, source, r)
                })?;
            }
            None => {
                let cancel = job.cancel.clone();
                let progress = |s| job.step(s);
                lib.download_all_with(extras, &cancel, progress, count)?;
            }
        }
        Ok(out)
    })
    .await
}

/// Import DAT files (or zips of them) from disk: `system` is for a file
/// that doesn't say which platform it is for. Advanced; the CLI's
/// `dat import`.
#[tauri::command]
pub async fn import_dat_files(
    db: tauri::State<'_, Db>,
    files: Vec<String>,
    system: Option<String>,
) -> Res<Vec<ImportedDat>> {
    with(&db, move |lib| {
        lib.batch(|lib| {
            let mut all = Vec::new();
            for file in &files {
                all.extend(lib.import_dats(file, system.as_deref())?);
            }
            Ok::<_, romforge_core::Error>(all)
        })
    })
    .await
}

/// Which of No-Intro's DATs for the platforms romforge knows are missing
/// or outdated here (it asks No-Intro for its list). The CLI's `dat check`.
#[tauri::command]
pub async fn nointro_status(db: tauri::State<'_, Db>) -> Res<Vec<DatStatus>> {
    read_net(&db, move |lib| {
        let profile = romforge_core::fetch::nointro_profile()?;
        lib.nointro_status(&profile)
    })
    .await
}

/// Read ScummVM's detection list from the installed ScummVM, or from
/// `file` (one saved with `scummvm --dump-all-detection-entries`). On its
/// own connection ([`write_net`]): it downloads libretro's titles first.
#[tauri::command]
pub async fn scummvm_list(db: tauri::State<'_, Db>, file: Option<String>) -> Res<romforge_core::ScummvmList> {
    write_net(&db, move |lib| {
        let bytes = file.map(std::fs::read).transpose()?;
        lib.scummvm_refresh(bytes.as_deref())
    })
    .await
}

/// Name a folder (or a zip or 7z) as ScummVM's game `code` by hand; the
/// title it got. The CLI's `scummvm name`.
#[tauri::command]
pub async fn scummvm_name(
    db: tauri::State<'_, Db>,
    place: String,
    code: String,
    title: Option<String>,
) -> Res<String> {
    with(&db, move |lib| {
        lib.scummvm_name(&PathBuf::from(place), &code, title.as_deref())
    })
    .await
}

/// Redump's sheets, SBI files and disc keys your verified discs lack
/// (Redump's packs are fetched first, unless kept and recent). Writes
/// nothing. The CLI's `dat extras`.
#[tauri::command]
pub async fn disc_extras(db: tauri::State<'_, Db>, refresh: bool) -> Res<romforge_core::DiscExtras> {
    read_net(&db, move |lib| lib.disc_extras(refresh)).await
}

/// Write what [`disc_extras`] lists beside the games, as one batch that
/// Rename & Cleanup's history can undo. The CLI's `dat extras --write`.
#[tauri::command]
pub async fn apply_disc_extras(db: tauri::State<'_, Db>) -> Res<romforge_core::discfix::Applied> {
    with(&db, move |lib| lib.apply_disc_extras(None)).await
}
