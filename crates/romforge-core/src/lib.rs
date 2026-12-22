//! romforge core: DAT import, scanning, hashing and identification.
//!
//! Scanning and identifying never touch ROM files. Only [`organize`]
//! (milestone 2) moves and renames them, and only [`cleanup`] (milestone
//! 10) repacks them, each after a dry run and journaled for undo.

pub mod artsources;
mod atomic;
pub mod av;
pub mod background;
pub mod browse;
pub mod cache;
pub mod cheevos;
pub mod chunks;
pub mod cleanup;
pub mod controller;
pub mod dashboard;
pub mod dat;
mod db;
pub mod disc;
pub mod discfix;
mod du;
pub mod emusettings;
pub mod enrich;
pub mod extdb;
pub mod fetch;
pub mod filters;
pub mod firmware;
pub mod framegen;
pub mod gamefile;
pub mod gamescope;
mod gone;
pub mod guide;
pub mod hash;
pub mod headers;
pub mod home;
pub mod host;
pub mod hotkeys;
pub mod ident;
mod identify;
pub mod job;
pub mod keys;
pub mod launch;
pub mod layout;
mod library;
pub mod manual;
pub mod music;
pub mod names;
pub mod news;
pub mod nx;
pub mod obtain;
pub mod organize;
pub mod overview;
pub mod oysterav;
pub mod parallel;
pub mod patch;
pub mod patcher;
pub mod plain;
pub mod rar;
pub mod recognise;
mod report;
pub mod reset;
pub mod rvz;
pub mod saves;
pub mod scan;
pub mod scummvm;
pub mod search;
pub mod serialdb;
pub mod settings;
pub mod steam;
pub mod suggest;
pub mod systems;
pub mod themes;
pub mod thumbs;
pub mod titles;
pub mod uq;
/// uQ's shared values (uQ's native/uq-consts), vendored unchanged.
#[rustfmt::skip]
pub mod uq_consts;
pub mod user_games;
/// uQ's log format and crash records (uQ's `native/uq-diag`, vendored unchanged).
#[rustfmt::skip]
pub mod uq_diag;
/// Handing scans to oysterAV and downloads to hauler (uQ's `native/uq-handoff`, vendored unchanged).
#[rustfmt::skip]
#[allow(dead_code)]
pub mod uq_handoff;
mod vcdiff;
pub mod view;
pub mod wikidata;
pub mod wua;
pub mod xboxhdd;
pub mod z3ds;

use std::path::PathBuf;

use rusqlite::Connection;

pub use identify::{Scope, Status};
pub use library::{
    AvTarget, DatState, DatStatus, DiscExtras, FilterView, FolderScan, FramegenView, ImportedDat,
    ListOptions, ListsReport, PlatformIcons, PreviewGame, RefreshResult, Refreshed, ScanPreview,
    ScanProgress, ScanReport, ScummvmList, SkippedKind, UnusedDats,
};
pub use report::{DatGame, DatSummary, LibraryFile, LibraryFilter, Summary, SystemInfo};
pub use scan::ScanOptions;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("database: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("zip: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("7z: {0}")]
    SevenZ(#[from] sevenz_rust2::Error),
    #[error("RAR: {0}")]
    Rar(String),
    #[error("DAT: {0}")]
    Dat(String),
    #[error("database schema version {0} is newer than this romforge")]
    Schema(i64),
    #[error("unknown system {0:?}")]
    UnknownSystem(String),
    #[error("no DAT with id {0}")]
    UnknownDat(i64),
    #[error("download: {0}")]
    Http(String),
    /// A server asking to be left alone (429/503 with a long wait, a
    /// used-up quota), or a host that did earlier in the run.
    #[error("download: {0}")]
    RateLimited(String),
    /// A server refusing the key or account it was given (401, 403;
    /// ScreenScraper's API closed, 423): asking again won't help.
    #[error("download: {0}")]
    Refused(String),
    /// A server that couldn't be reached, didn't answer in time, or
    /// failed itself (HTTP 5xx): likely the same for the next request.
    #[error("download: {0}")]
    Unreachable(String),
    #[error("no DAT source is known for {0}")]
    NoDownload(&'static str),
    #[error("organize: {0}")]
    Organize(String),
    #[error("CHD: {0}")]
    Chd(String),
    #[error("launch: {0}")]
    Launch(String),
    /// Getting an emulator, a core or an AppImage (said as it is).
    #[error("{0}")]
    Install(String),
    #[error("antivirus: {0}")]
    Antivirus(String),
    #[error("{0}")]
    Guide(String),
    #[error("manual: {0}")]
    Manual(String),
    #[error("settings: {0}")]
    Settings(String),
    #[error("search: {0}")]
    Search(String),
    #[error("cleanup: {0}")]
    Cleanup(String),
    #[error("picture: {0}")]
    Image(String),
    /// RetroAchievements (milestone 28), said as it is.
    #[error("{0}")]
    Cheevos(String),
    /// Stopped at a safe point because it was asked to ([`job::Cancel`]).
    #[error("stopped")]
    Cancelled,
    /// A quick edit ([`Library::edit`]) found the library held by another
    /// connection's long write. The message starts with `busy:` so a
    /// caller can tell it apart and wait for the job instead.
    #[error("busy: the library is held by a running scan, refresh or DAT import until it ends")]
    Busy,
}

impl Error {
    /// Whether SQLite gave up waiting for another connection's write.
    pub fn is_busy(&self) -> bool {
        use rusqlite::ErrorCode::{DatabaseBusy, DatabaseLocked};
        match self {
            Error::Busy => true,
            Error::Sql(rusqlite::Error::SqliteFailure(e, _)) => {
                matches!(e.code, DatabaseBusy | DatabaseLocked)
            }
            _ => false,
        }
    }
}

/// `s` for a `LIKE ... ESCAPE '\'` pattern: `%`, `_` and `\` match
/// themselves.
pub(crate) fn like_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The default database location: `$XDG_DATA_HOME/romforge/romforge.db`.
pub fn default_db_path() -> PathBuf {
    layout::xdg(layout::XDG_DATA)
        .unwrap_or_else(|| PathBuf::from(layout::APP_DIR))
        .join(layout::DB_FILE)
}

/// The library the app opens: `$ROMFORGE_DB`, else the RomForge folder's
/// database, else [`default_db_path`].
pub fn db_path() -> PathBuf {
    std::env::var_os("ROMFORGE_DB")
        .map(PathBuf::from)
        .or_else(|| home::Home::locate().map(|h| h.db()))
        .unwrap_or_else(default_db_path)
}

pub struct Library {
    conn: Connection,
    path: Option<PathBuf>,
    /// The RomForge folder the database is in (milestone 13), if it is.
    home: Option<home::Home>,
    /// Inside [`Library::batch`]: DAT imports skip re-identifying.
    batch_depth: u32,
    /// A DAT was imported inside the batch; identify when it ends.
    batch_dirty: bool,
    /// Where the downloaded databases and lists are, when not the usual
    /// place (Scan folder's dry run reads the library's own on its copy).
    databases: Option<PathBuf>,
    /// The library view, kept until the database changes (by any
    /// connection: SQLite's `data_version`, and this one's own changes).
    view_cache: std::sync::Mutex<Option<CachedView>>,
}

/// ((SQLite data_version, this connection's total changes), the view's
/// fingerprint, the view): nothing written since, or nothing the view
/// shows changed, and the view stands.
type CachedView = ((i64, u64), u64, std::sync::Arc<view::LibraryView>);
