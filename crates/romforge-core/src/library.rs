//! [`Library`](crate::Library)'s methods, by what they do.

mod always_run;
mod art;
mod cheevos;
mod cia;
mod contents;
mod dashboard;
mod dat_import;
mod dat_lists;
mod dat_prune;
mod dats;
mod disc_extras;
mod edit;
mod emulator_config;
mod emulators;
mod files;
mod folders;
mod framegen;
pub use framegen::FramegenView;
mod fresh;
mod gone;
mod guides;
mod install_all;
mod launcher;
mod lists;
mod manuals;
mod marks;
mod open;
mod overview;
mod oysterav;
mod patching;
mod platform_emulators;
mod reset;
mod save_console;
mod save_list;
mod save_page;
mod save_titles;
mod saves;
mod scan_report;
mod scanning;
mod scummvm_io;
mod searching;
mod themes;
mod threats;
mod titledb;
mod view_cache;

pub use art::PlatformIcons;
pub use dat_lists::{DatState, DatStatus};
pub use dat_prune::UnusedDats;
pub use dats::ImportedDat;
pub use disc_extras::DiscExtras;
pub use lists::{ListOptions, ListsReport};
pub use oysterav::AvTarget;
pub use scan_report::{
    FolderScan, PreviewGame, RefreshResult, Refreshed, ScanPreview, ScanProgress, ScanReport, SkippedKind,
};
pub use scummvm_io::ScummvmList;
