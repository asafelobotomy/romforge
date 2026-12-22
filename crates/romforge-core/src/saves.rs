//! Milestone 27: in-game saves (memory cards, battery saves, save folders;
//! not save states) in `RomForge/Saves/<system>/`. Where each emulator is
//! pointed is set at its start (`launch/owned/saves.rs`); the saves it made
//! before, in the places it used until now, come in with [`gather`]; the
//! saves that must stay elsewhere get copies with [`backup`]; [`index`] lists
//! what is in `Saves/` and which game each belongs to; [`console`] reads
//! them as each console showed them, and [`edit`] copies, deletes, exports
//! and imports them there.

pub mod backup;
pub mod console;
pub mod edit;
pub mod gather;
pub mod index;
pub mod mirror;
pub mod page;
pub mod states;
