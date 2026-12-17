//! `saves` (milestone 27: in-game saves in `Saves/<system>/`).

use clap::Subcommand;

#[derive(Subcommand)]
pub enum SavesCommand {
    /// A game's saves and save states in Saves/ (what its Details shows)
    Of { game: String },
    /// Move the save states left in the old States/ folder into
    /// Saves/<system>/states/
    ///
    /// Shows what it would do unless --apply (or --undo, to put the last
    /// move back).
    MergeStates {
        /// Move them now
        #[arg(long)]
        apply: bool,
        /// Take back the last move instead
        #[arg(long)]
        undo: bool,
    },
    /// List the saves in Saves/, each with its game when its serial or file
    /// name points at exactly one (read-only)
    List {
        /// Only this system's folder in Saves/ (`PlayStation`, `SNES`, ...)
        #[arg(long)]
        system: Option<String>,
    },
    /// Move an emulator's saves from the places it used before into
    /// Saves/<system>/ (shows the plan unless --apply; refused while it
    /// runs). A save whose place in Saves/ is taken stays where it is.
    Gather {
        emulator: String,
        /// Move them now (journaled)
        #[arg(long)]
        apply: bool,
        /// Put the last gathering back instead
        #[arg(long)]
        undo: bool,
    },
    /// Copy an emulator's saves that stay outside Saves/ (RPCS3, Cemu, the
    /// 3DS emulators on your own SD card, Dolphin's Wii NAND) into
    /// Saves/<system>/backup/ (each changed one; also done after each game)
    Backup { emulator: String },
    /// List an emulator's backed-up save folders and their copies
    Backups { emulator: String },
    /// Put a save folder back from its copy (shows the plan unless
    /// --apply; the save there now goes to the trash)
    Restore {
        emulator: String,
        /// The save folder, as `saves backups` lists it
        #[arg(required_unless_present = "undo")]
        save: Option<std::path::PathBuf>,
        /// The copy (as listed), else the newest
        #[arg(long)]
        version: Option<String>,
        /// Do it now (journaled)
        #[arg(long)]
        apply: bool,
        /// Take back the last restore instead
        #[arg(long)]
        undo: bool,
    },
    /// A system's saves as its console showed them: PS1 cards, GameCube
    /// cards and GCI folders, PSP and PS3 Saved Data, Wii saves (read-only)
    Cards { system: String },
    /// Copy a save between a system's cards (shows the plan unless
    /// --apply; the card it changes is rewritten, the old one kept in the
    /// trash)
    Copy {
        system: String,
        /// The card or GCI folder it is on (a raw GameCube card too)
        from: std::path::PathBuf,
        /// The save, as `saves cards` lists it (a PS1 save's first block,
        /// a GCI's file name)
        id: String,
        /// The card or GCI folder it goes to (in Saves/)
        to: std::path::PathBuf,
        #[arg(long)]
        apply: bool,
    },
    /// Delete a save from a card or folder in Saves/ (shows the plan unless
    /// --apply; journaled, `saves undo-edit` takes it back)
    Delete {
        system: String,
        card: std::path::PathBuf,
        id: String,
        #[arg(long)]
        apply: bool,
    },
    /// Put a save file (`.mcs`, `.psu`, `.gci`) onto a card or into a GCI
    /// folder in Saves/ (shows the plan unless --apply)
    Import {
        system: String,
        file: std::path::PathBuf,
        card: std::path::PathBuf,
        #[arg(long)]
        apply: bool,
    },
    /// Write one save to a file of its own: `.mcs` (PS1), `.gci`
    /// (GameCube), a zip of its folder (PSP, PS3, Wii)
    Export {
        card: std::path::PathBuf,
        id: String,
        to: std::path::PathBuf,
    },
    /// Take back the last copy, delete or import on a system's saves
    UndoEdit { system: String },
}
