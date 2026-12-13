//! The subcommands of `dat`, `organize`, `cleanup`, `search`, ….

use std::path::PathBuf;

use clap::{Args, Subcommand};

use romforge_core::organize;

mod emulator;
mod firmware;
mod saves;
pub use emulator::EmulatorCommand;
pub use firmware::FirmwareCommand;
pub use saves::SavesCommand;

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
    /// List imported DATs
    List,
    /// List known system keys
    Systems,
}

#[derive(Subcommand)]
pub enum OrganizeCommand {
    /// Show what would move where; changes nothing
    Plan(OrganizeArgs),
    /// Move the files as `plan` shows, journaled for `undo`
    Apply(OrganizeArgs),
    /// Move the files of the latest batch (or --batch N) back
    Undo {
        #[arg(long)]
        batch: Option<i64>,
    },
    /// List applied batches
    History,
}

#[derive(Subcommand)]
pub enum DatabasesCommand {
    /// What is downloaded, and when
    List,
    /// Download (or update) one: openvgdb or launchbox
    Download { name: String },
    /// Build one from a zip you downloaded yourself
    Import { name: String, zip: PathBuf },
    /// Delete the local copy
    Remove {
        name: String,
        /// Confirm deletion
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
pub enum HomeCommand {
    /// Create the RomForge folder in PARENT (or use PARENT if it is one)
    /// and make it the one used; an existing library (database, art,
    /// downloaded databases) moves into it
    Create { parent: PathBuf },
    /// Where the RomForge folder is
    Show,
    /// Move the RomForge folder into NEW_PARENT (everything in it comes
    /// along; nothing is ever replaced)
    Move { new_parent: PathBuf },
}

#[derive(Subcommand)]
pub enum ScummvmCommand {
    /// Ask the installed ScummVM for its detection list
    /// (`--dump-all-detection-entries`), keep it in the databases folder
    /// and name the ScummVM games in every scanned folder by it; then ask
    /// ScummVM itself (`--detect`) about those folders, for the engines
    /// its list leaves out (SCUMM, SCI, Sky, Glk)
    Read,
    /// The same from a list you saved yourself
    /// (`scummvm --dump-all-detection-entries > list.dat`)
    Import { file: PathBuf },
    /// Name a folder (or a zip or 7z) neither names as ScummVM game ID by
    /// hand (identified by you); TITLE defaults to libretro's name for it
    Name {
        place: PathBuf,
        id: String,
        #[arg(long)]
        title: Option<String>,
    },
    /// Take back a name given with `scummvm name`
    Forget { place: PathBuf },
}

#[derive(Subcommand)]
pub enum CleanupCommand {
    /// Show what would be written; changes nothing
    Plan {
        /// Also list each game's files and what happens to them
        #[arg(long, short)]
        verbose: bool,
    },
    /// Write the files as `plan` shows, journaled for `undo`
    Apply {
        #[arg(long, short)]
        verbose: bool,
    },
    /// Remove the latest batch's (or --batch N's) files and restore the
    /// originals
    Undo {
        #[arg(long)]
        batch: Option<i64>,
    },
    /// List applied batches
    History,
    /// Delete the originals kept in the trash for undo, for good (their
    /// batches can't be undone after). Shows what would go unless --yes
    EmptyTrash {
        /// Only batches made more than this many days ago
        #[arg(long, value_name = "DAYS")]
        older_than: Option<u32>,
        /// Delete them
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
pub enum SearchCommand {
    /// What needs you, with each row's id
    Queue,
    /// Search for a row: DAT titles (offline) or Wikidata items like its
    /// title or file name (or TEXT)
    #[command(alias = "suggest")]
    Find {
        row: String,
        text: Option<String>,
        /// dat or wikidata
        #[arg(long, default_value = "dat")]
        scraper: String,
        /// Only this platform (system key)
        #[arg(long)]
        system: Option<String>,
    },
    /// Name rows by their strongest suggestion, when it is a name match or
    /// better (a translation or hack as one, when its name says so)
    Accept { rows: Vec<String> },
    /// Name the rows no hash identified (all of them, or ROWS) where
    /// several facts agree (name, header title and platform, serial, size,
    /// CRC32, region, a patch beside it), none contradicts and no other
    /// game fits as well; never verified. `--dry-run` only lists
    Auto {
        rows: Vec<String>,
        #[arg(long)]
        dry_run: bool,
    },
    /// Name a row's files yourself ("identified by you"), or as a
    /// translation or hack of a DAT game ("translation of X")
    Name {
        row: String,
        #[arg(long)]
        system: String,
        #[arg(long, required_unless_present_any = ["translation_of", "hack_of"])]
        title: Option<String>,
        /// The DAT game it is a translation of (its title is made from it)
        #[arg(long, conflicts_with_all = ["title", "hack_of"])]
        translation_of: Option<String>,
        /// The DAT game it is a hack of
        #[arg(long, conflicts_with = "title")]
        hack_of: Option<String>,
        /// What the translation or hack is ("English v2.0 Addendum")
        #[arg(long)]
        tag: Option<String>,
    },
    /// Undo `name`
    Forget { row: String },
    /// Settle a row's Wikidata item (e.g. Q12345)
    Wikidata { row: String, qid: String },
}

#[derive(Subcommand)]
pub enum ManualCommand {
    /// Where the game's manual is, or whether Vimm's Lair has one (asks
    /// Hasheous once, by the game's hash)
    Show { game: String },
    /// The manuals archive.org has for the game (retrokit-manuals,
    /// Kirkland's Manual Labor), numbered for `manual get`
    Find { game: String },
    /// Download one of `manual find`'s manuals (the first by default)
    Get {
        game: String,
        #[arg(long, default_value_t = 1)]
        pick: usize,
    },
    /// Keep this PDF as the game's manual (a copy)
    Add { game: String, pdf: std::path::PathBuf },
    /// Download the game's manual from Vimm's Lair (one at a time)
    Download {
        game: String,
        /// Scan resolution in dpi (clamped to each manual's own max on Vimm's Lair)
        #[arg(long, default_value_t = 100)]
        dpi: u32,
    },
    /// Forget the game's manual and delete romforge's copy
    Remove {
        game: String,
        /// Confirm deletion
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand)]
pub enum ThemesCommand {
    /// The themes there are here, and whether each is usable
    List,
    /// The pick the fullscreen mode applies: theme, colours, layout, text size
    Show,
    /// Pick a theme for the fullscreen mode (what its Themes screen does)
    ///
    /// Anything not given keeps its value when it suits the theme, else
    /// the theme's own.
    Use {
        id: String,
        /// A colour scheme the theme has (empty: follow the system's)
        #[arg(long)]
        scheme: Option<String>,
        /// A layout the theme allows (empty: the theme's own)
        #[arg(long)]
        layout: Option<String>,
        /// Text size in percent (90, 100, 115 or 130)
        #[arg(long)]
        text_size: Option<u32>,
        /// One of the theme's own choices, KEY=VALUE (repeat)
        #[arg(long = "option", value_name = "KEY=VALUE")]
        options: Vec<String>,
    },
    /// The community index's themes (romforge-themes), and which you have
    Available {
        /// Another index: a URL to themes.json, a themes.json, or its folder
        /// [default: $ROMFORGE_THEMES_INDEX, else romforge-themes on GitHub]
        #[arg(long)]
        index: Option<String>,
    },
    /// Download (or update) a community theme into your themes folder
    Install {
        id: String,
        /// You have read the theme's licence (printed first) and accept it
        #[arg(long)]
        accept_licence: bool,
        #[arg(long)]
        index: Option<String>,
    },
    /// Remove a theme romforge downloaded (never one of your own)
    Remove { id: String },
    /// Write themes.json for a romforge-themes checkout from its themes/
    /// folders, each checked as romforge checks any theme
    Index {
        repo: PathBuf,
        /// Only check that themes.json is up to date (for CI)
        #[arg(long)]
        check: bool,
    },
}

#[derive(Subcommand)]
pub enum FavouriteCommand {
    /// The favourites (the fullscreen mode's shelf), and what was played
    List,
    Add {
        game: String,
    },
    Remove {
        game: String,
    },
}

#[derive(Subcommand)]
pub enum AlwaysRunCommand {
    /// Every game whose Play starts one version without asking
    List,
    /// A game's playable versions, numbered, and the one Play always runs
    Show { game: String },
    /// Have Play always run one version (its number from `show`, or title)
    Set { game: String, version: String },
    /// Have Play ask which version again
    Clear { game: String },
}

#[derive(Subcommand)]
pub enum SteamCommand {
    /// Steam's folder, its users, and whether romforge is in their library
    Status,
    /// Add romforge to Steam (or move its shortcut to this romforge)
    Add {
        /// Only show what would be written
        #[arg(long)]
        dry_run: bool,
        /// The Steam account (a `userdata` folder) [default: the most recent]
        #[arg(long)]
        user: Option<String>,
    },
    /// Take romforge out of Steam (its shortcut, art and template)
    Remove {
        #[arg(long)]
        user: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum UqSearchCommand {
    /// Whether romforge's games are in uQ's search, and what adding would write
    Status,
    /// Add them: a copy of romforge-provider and two small files in your
    /// own data folder (nothing in /usr)
    Add,
    /// Take those files away again
    Remove,
}

#[derive(Args)]
pub struct OrganizeArgs {
    /// Destination folder; files go to DEST/<system>/...
    #[arg(long)]
    pub dest: PathBuf,
    /// Folder (or file) whose identified files move; nothing outside it does
    #[arg(long)]
    pub from: PathBuf,
    /// Only files of this system
    #[arg(long)]
    pub system: Option<String>,
    /// Keep one version per title (best region, then highest revision)
    #[arg(long = "1g1r")]
    pub one_g1r: bool,
    /// Region preference for --1g1r, best first
    #[arg(long, value_delimiter = ',', default_value = "USA,World,Europe,Japan")]
    pub regions: Vec<String>,
    /// Also list files that won't move, with the reason
    #[arg(long, short)]
    pub verbose: bool,
}

impl OrganizeArgs {
    pub fn options(&self) -> organize::OrganizeOptions {
        organize::OrganizeOptions {
            system: self.system.clone(),
            one_g1r: self.one_g1r,
            regions: self.regions.clone(),
            ..organize::OrganizeOptions::new(&self.from, &self.dest)
        }
    }
}

#[derive(Args)]
#[group(multiple = false)]
pub struct ScopeArgs {
    /// Only identify against DATs of this system
    #[arg(long)]
    pub system: Option<String>,
    /// Only identify against this DAT id
    #[arg(long)]
    pub dat: Option<i64>,
}
