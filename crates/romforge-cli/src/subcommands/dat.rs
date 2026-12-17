//! `dat`'s subcommands.

use std::path::PathBuf;

use clap::Subcommand;

#[derive(Subcommand)]
pub enum DatCommand {
    /// Import Logiqx XML DATs (No-Intro, Redump, ...), or zips of them
    Import {
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// System key (see `romforge-cli dat systems`); guessed from the DAT name if omitted
        #[arg(long)]
        system: Option<String>,
    },
    /// Download and import the DATs of systems (see `dat systems`)
    ///
    /// Cartridge systems get No-Intro DATs from libretro-database's mirror,
    /// disc systems Redump game and BIOS DATs from redump.org, and home
    /// computers TOSEC DATs from tosecdev.org's pack. Run it again to update.
    Download {
        #[arg(required_unless_present_any = ["all", "mine"])]
        systems: Vec<String>,
        /// Every system that has a DAT source
        #[arg(long, conflicts_with_all = ["systems", "mine"])]
        all: bool,
        /// Only the systems your scanned files are for (see `dat recognise`)
        #[arg(long, conflicts_with = "systems")]
        mine: bool,
        /// Also libretro's ROM hack and homebrew DATs
        #[arg(long)]
        extras: bool,
    },
    /// Import the installed MAME's own list (`mame -listxml`: SHA1 of every
    /// ROM and disk) as the Arcade system's DAT; run again after updating
    /// MAME
    Mame,
    /// Compare imported DATs with No-Intro's latest versions on DAT-o-MATIC
    Check {
        /// Also list No-Intro DATs you haven't imported
        #[arg(long)]
        all: bool,
    },
    /// Which systems your files are for, told by their game and copier
    /// headers, extensions and folder names: the scanned files', or those
    /// in DIR (not scanned; nothing is hashed or written)
    Recognise { dir: Option<PathBuf> },
    /// Redump's cue and GDI sheets, LibCrypt SBI files and PS3 disc keys
    /// for your verified discs: lists what's missing; `--write` writes it
    /// beside the games (undo with `cleanup undo`)
    Extras {
        /// Write the files listed
        #[arg(long)]
        write: bool,
        /// Download Redump's packs again even if kept and recent
        #[arg(long)]
        refresh: bool,
    },
    /// List the systems whose DATs are in but that you have no files for
    Unused,
    /// Remove every DAT of these systems (with their serial and clone
    /// lists); `dat download` brings them back
    Remove {
        #[arg(required_unless_present = "unused")]
        systems: Vec<String>,
        /// The systems `dat unused` lists
        #[arg(long, conflicts_with = "systems")]
        unused: bool,
    },
    /// List imported DATs
    List,
    /// List known system keys
    Systems,
}
