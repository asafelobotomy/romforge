//! The Dashboard: the whole library at a glance. Games and platforms (from
//! [`crate::overview`]), which platforms can start their games as far as
//! BIOS files go, saves, what the library takes on disk, and the disc games
//! Convert would still shrink. It only reads: nothing here scans, downloads
//! or writes (the news card is [`crate::news`]).

use serde::Serialize;

pub mod layout;

use crate::cleanup::{CleanupPlan, Format};
use crate::firmware::FirmwareReport;
use crate::overview::{Overview, PlatformCount};
use crate::saves::page::SystemSaves;

/// Where a platform stands on BIOS files, for the emulator Play would use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BiosState {
    /// It needs BIOS files and has every required one.
    Ready,
    /// It lacks a required BIOS file.
    Missing,
    /// Its emulator needs none (or runs without them).
    NotNeeded,
    /// No emulator for it is installed, so nothing to check yet.
    NoEmulator,
    /// RetroBIOS has no list for its emulator: can't tell.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlatformBios {
    pub system: String,
    pub name: String,
    pub short: String,
    pub games: usize,
    pub state: BiosState,
    /// The emulator Play would start, when one is installed.
    pub emulator: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SavesTotal {
    pub saves: usize,
    pub states: usize,
    /// Systems with saves or states.
    pub systems: usize,
    /// Games (cards on the Saves page) with saves or states.
    pub games: usize,
    pub bytes: u64,
    /// The newest one's modification time, seconds since 1970 (0: none).
    pub latest: u64,
}

/// One of the RomForge folder's folders, or the cache.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Folder {
    /// "games", "media", "saves", "bios", "screenshots", "emulators",
    /// "databases", "trash" or "cache".
    pub key: &'static str,
    pub path: String,
    pub files: usize,
    pub bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Storage {
    /// Every scanned file (games, their versions, BIOS files, unknowns),
    /// wherever it is.
    pub scanned_files: i64,
    pub scanned_bytes: u64,
    /// The RomForge folder's folders and the cache, largest first.
    pub folders: Vec<Folder>,
    /// The drive holding the RomForge folder (else the Library folder).
    pub drive_free: Option<u64>,
    pub drive_size: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConvertKind {
    pub format: Format,
    pub games: usize,
    /// Bytes of the files they are made from now.
    pub bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Conversions {
    /// Identified disc games Convert would write as CHD, RVZ, Z3DS or WUA.
    pub games: usize,
    pub bytes: u64,
    pub kinds: Vec<ConvertKind>,
    /// Disc games it would leave as they are, and why (the first few).
    pub skipped: usize,
    pub skipped_why: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dashboard {
    pub overview: Overview,
    /// One row per platform of the library; `None` without a RomForge
    /// folder or RetroBIOS's list (the BIOS page fetches it).
    pub bios: Option<Vec<PlatformBios>>,
    pub saves: SavesTotal,
    pub storage: Storage,
    /// `None` when Convert has nowhere to look (no folder set).
    pub convert: Option<Conversions>,
    /// Bytes of each platform's games, all their versions (system key ->
    /// bytes), largest first.
    pub platform_bytes: Vec<(String, u64)>,
}

/// Each of `platforms` with where it stands on BIOS files in `report`.
pub fn bios_split(platforms: &[PlatformCount], report: &FirmwareReport) -> Vec<PlatformBios> {
    platforms
        .iter()
        .map(|p| {
            let sys = report
                .systems
                .iter()
                .find(|s| s.key.eq_ignore_ascii_case(&p.system));
            let first = sys.and_then(|s| s.emulators.iter().find(|e| e.installed));
            let missing = report
                .needs
                .iter()
                .any(|n| n.system.eq_ignore_ascii_case(&p.system));
            let state = match (sys, first) {
                _ if missing => BiosState::Missing,
                // No emulator it knows lists a BIOS file for the system.
                (None, _) => BiosState::NotNeeded,
                (Some(_), None) => BiosState::NoEmulator,
                (Some(_), Some(e)) if !e.profiled => BiosState::Unknown,
                (Some(_), Some(e)) => {
                    let needs_files = e
                        .files
                        .iter()
                        .any(|f| f.required && !f.hle && f.only_for.is_none());
                    if e.ready && needs_files {
                        BiosState::Ready
                    } else {
                        BiosState::NotNeeded
                    }
                }
            };
            PlatformBios {
                system: p.system.clone(),
                name: p.name.clone(),
                short: p.short.clone(),
                games: p.games,
                state,
                emulator: first.map(|e| e.label.clone()),
            }
        })
        .collect()
}

/// The Saves page's tabs added up.
pub fn saves_total(tabs: &[SystemSaves]) -> SavesTotal {
    let mut t = SavesTotal::default();
    for tab in tabs.iter().filter(|t| !t.cards.is_empty()) {
        t.systems += 1;
        t.saves += tab.saves;
        t.states += tab.states;
        t.games += tab.cards.len();
        for c in &tab.cards {
            t.bytes += c.saves.iter().map(|s| s.size).sum::<u64>();
            t.bytes += c.states.iter().map(|s| s.save.size).sum::<u64>();
            t.latest = t.latest.max(c.latest);
        }
    }
    t
}

/// How many games of Convert's `plan` go into each format, and their size.
pub fn conversions(plan: &CleanupPlan) -> Conversions {
    let mut kinds: Vec<ConvertKind> = Vec::new();
    for item in plan.items.iter().filter(|i| !i.existing) {
        let bytes: u64 = item.parts.iter().map(|p| p.size).sum();
        match kinds.iter_mut().find(|k| k.format == item.format) {
            Some(k) => {
                k.games += 1;
                k.bytes += bytes;
            }
            None => kinds.push(ConvertKind {
                format: item.format,
                games: 1,
                bytes,
            }),
        }
    }
    kinds.sort_by_key(|k| std::cmp::Reverse(k.bytes));
    Conversions {
        games: kinds.iter().map(|k| k.games).sum(),
        bytes: kinds.iter().map(|k| k.bytes).sum(),
        kinds,
        skipped: plan.skipped.len(),
        skipped_why: plan.skipped.iter().take(5).cloned().collect(),
    }
}

#[cfg(test)]
mod tests;
