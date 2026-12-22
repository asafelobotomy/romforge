//! Milestone 18, 1.4: getting emulators and cores from inside romforge.
//! Like house rule 10's "the user downloads it": nothing is shipped, each
//! is fetched from its own project when the user asks.
//!
//! - RetroArch cores from the libretro buildbot (what RetroArch's own
//!   updater uses; no published terms, `robots.txt` sets none), into
//!   `RomForge/Emulators/cores/`, which romforge looks in first. Each
//!   core's licence comes from libretro's core info and is shown first;
//!   non-commercial ones are flagged.
//! - RetroArch and standalone emulators from Flathub, in the user's own
//!   Flatpak installation (no root), with the `flatpak` tool the way
//!   romforge already starts Flatpaks. romforge never bundles an emulator.
//! - An emulator's official AppImage from its own GitHub releases, where
//!   the table names one (RPCS3's, whose Flatpak warns on every start).
//! - Install all: every emulator not installed, or what the library's
//!   identified games need, each from where its own button would get it
//!   (`all.rs`).
//! - The Emulators page's list by platform, with each one's latest
//!   release (`catalog.rs`, `versions.rs`).
//! - Updates for the ones installed (`update.rs`).

mod cores;
pub use cores::*;
mod flathub;
pub use flathub::*;
mod appimage;
pub use appimage::install_appimage;
mod all;
pub use all::*;
mod catalog;
pub use catalog::*;
mod versions;
pub use versions::*;
mod update;
pub use update::*;
