//! Organize, cleanup, convert and the trash.

use std::path::{Path, PathBuf};

use romforge_core::Library;
use romforge_core::cleanup::{Batch as CleanupBatch, CleanupPlan, CleanupReport, CleanupUndone};
use romforge_core::organize::{Applied, Batch as OrganizeBatch, OrganizeOptions, Plan, Undone};

use crate::db::{Db, Res, read, with};
use crate::jobs::Job;

fn organize_options(from: &str, dest: &str, one_g1r: bool) -> OrganizeOptions {
    OrganizeOptions {
        one_g1r,
        ..OrganizeOptions::new(from, dest)
    }
}

#[tauri::command]
pub async fn organize_plan(db: tauri::State<'_, Db>, from: String, dest: String, one_g1r: bool) -> Res<Plan> {
    read(&db, move |lib| {
        lib.organize_plan(&organize_options(&from, &dest, one_g1r))
    })
    .await
}

#[tauri::command]
pub async fn organize_apply(
    app: tauri::AppHandle,
    db: tauri::State<'_, Db>,
    from: String,
    dest: String,
    one_g1r: bool,
    job: Option<u64>,
) -> Res<Applied> {
    let mut job = Job::start(&app, job);
    with(&db, move |lib| {
        let plan = lib.organize_plan(&organize_options(&from, &dest, one_g1r))?;
        let cancel = job.cancel.clone();
        lib.organize_apply_with(&plan, &PathBuf::from(&dest), &cancel, |n, total| {
            job.count(n, total, format!("{n} of {total} files"))
        })
    })
    .await
}

/// Undo a batch of Organize: `batch` (Advanced: any earlier one), else the
/// last.
#[tauri::command]
pub async fn organize_undo(db: tauri::State<'_, Db>, batch: Option<i64>) -> Res<Undone> {
    with(&db, move |lib| lib.organize_undo(batch)).await
}

/// Every Organize batch, with whether it was undone.
#[tauri::command]
pub async fn organize_batches(db: tauri::State<'_, Db>) -> Res<Vec<OrganizeBatch>> {
    read(&db, move |lib| lib.organize_batches()).await
}

/// `from`: the import plan for that folder (milestone 13); else `only`:
/// these library row ids, else every identified game in Source (or, with
/// a RomForge folder, everywhere outside it).
fn plan_for(
    lib: &Library,
    only: Option<&[String]>,
    from: Option<&str>,
) -> Result<CleanupPlan, romforge_core::Error> {
    match from {
        Some(dir) => lib.import_plan(Some(Path::new(dir))),
        None => lib.cleanup_plan(only),
    }
}

#[tauri::command]
pub async fn cleanup_plan(
    db: tauri::State<'_, Db>,
    only: Option<Vec<String>>,
    from: Option<String>,
) -> Res<CleanupPlan> {
    read(&db, move |lib| plan_for(lib, only.as_deref(), from.as_deref())).await
}

/// Plans again here rather than trusting a plan sent back from the window.
#[tauri::command]
pub async fn cleanup_apply(
    app: tauri::AppHandle,
    db: tauri::State<'_, Db>,
    only: Option<Vec<String>>,
    from: Option<String>,
    job: Option<u64>,
) -> Res<CleanupReport> {
    let mut job = Job::start(&app, job);
    with(&db, move |lib| {
        let plan = plan_for(lib, only.as_deref(), from.as_deref())?;
        let (cancel, total) = (job.cancel.clone(), plan.items.len());
        job.count(0, total, "starting");
        lib.cleanup_apply_with(&plan, &cancel, |n, title| job.count(n + 1, total, title))
    })
    .await
}

/// Convert's plan: disc images into CHD where they are.
#[tauri::command]
pub async fn convert_plan(db: tauri::State<'_, Db>, only: Option<Vec<String>>) -> Res<CleanupPlan> {
    read(&db, move |lib| lib.convert_plan(only.as_deref())).await
}

/// Convert (planned again here).
#[tauri::command]
pub async fn convert_apply(
    app: tauri::AppHandle,
    db: tauri::State<'_, Db>,
    only: Option<Vec<String>>,
    job: Option<u64>,
) -> Res<CleanupReport> {
    let mut job = Job::start(&app, job);
    with(&db, move |lib| {
        let cancel = job.cancel.clone();
        lib.convert_apply_with(only.as_deref(), &cancel, |n, total, title| {
            job.count(n + 1, total, title)
        })
    })
    .await
}

/// Undo a batch of Rename & Cleanup, Convert or Import: `batch` (Advanced:
/// any earlier one), else the last.
#[tauri::command]
pub async fn cleanup_undo(db: tauri::State<'_, Db>, batch: Option<i64>) -> Res<CleanupUndone> {
    with(&db, move |lib| lib.cleanup_undo(batch)).await
}

#[tauri::command]
pub async fn trash_contents(db: tauri::State<'_, Db>) -> Res<romforge_core::cleanup::TrashSummary> {
    read(&db, move |lib| lib.trash_contents(None)).await
}

#[tauri::command]
pub async fn empty_trash(db: tauri::State<'_, Db>) -> Res<romforge_core::cleanup::TrashSummary> {
    with(&db, move |lib| lib.empty_trash(None)).await
}

#[tauri::command]
pub async fn cleanup_batches(db: tauri::State<'_, Db>) -> Res<Vec<CleanupBatch>> {
    read(&db, move |lib| lib.cleanup_batches()).await
}

/// Play on a ScummVM game still in its archive: whether a copy is
/// unpacked in the cache (Play starts it at once then).
#[tauri::command]
pub async fn scummvm_cached(db: tauri::State<'_, Db>, row_id: String) -> Res<bool> {
    read(&db, move |lib| lib.scummvm_cached(&row_id)).await
}

/// Play's unpack choices for a ScummVM game in an archive: `here` (a
/// folder beside it, journaled) or `cache` (a copy in romforge's cache,
/// the archive untouched). Rename & Cleanup is `cleanup_apply`. True
/// once done (a job's result; a failure is reported as an error).
#[tauri::command]
pub async fn scummvm_unpack(
    app: tauri::AppHandle,
    db: tauri::State<'_, Db>,
    row_id: String,
    to: String,
    job: Option<u64>,
) -> Res<bool> {
    let job = Job::start(&app, job);
    if to == "cache" {
        return read(&db, move |lib| lib.scummvm_unpack_cached(&row_id).map(|_| true)).await;
    }
    with(&db, move |lib| {
        lib.scummvm_unpack_here(&row_id, &job.cancel).map(|_| true)
    })
    .await
}

/// At start-up: the unpack cache's copies Settings says go, on a thread of
/// its own.
pub fn sweep_unpacked(lib: &romforge_core::Library) {
    if let Ok(keep) = lib.settings().map(|s| s.unpack_cache_keep()) {
        std::thread::spawn(move || {
            let root = romforge_core::cleanup::cache_root();
            if let Err(e) = romforge_core::cleanup::sweep_cache_in(&root, keep) {
                eprintln!("romforge: [ROMFORGE-009] unpack cache: {e}");
            }
        });
    }
}
