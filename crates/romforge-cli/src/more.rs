//! More top-level commands, kept apart from `args.rs` (which is full):
//! what a player marks a game with beyond a favourite.

use anyhow::{Result, bail};
use clap::Subcommand;
use romforge_core::Library;
use romforge_core::user_games::STATUSES;

#[derive(Subcommand)]
pub enum MoreCommand {
    /// How far along a game is: playing, finished or dropped
    ///
    /// Without a game, lists the ones marked. With a game, shows its mark;
    /// with a status too, sets it (`none` takes it away).
    Status {
        game: Option<String>,
        /// playing, finished, dropped or none
        status: Option<String>,
    },
    /// A game's facts set by hand: Enrich never replaces them
    ///
    /// With a game alone, lists the facts that can be set and which are
    /// yours. With a field and a value, sets it; `--clear` takes yours away
    /// so Enrich fills it again.
    Fact {
        game: String,
        /// releaseyear, genre, users, developer, publisher, franchise or description
        field: Option<String>,
        value: Option<String>,
        #[arg(long, requires = "field", conflicts_with = "value")]
        clear: bool,
    },
    /// The screenshots you took of a game (in Screenshots/), newest first
    Screenshots { game: String },
    /// Collections: lists of games you make, and searches saved as one
    #[command(subcommand)]
    Collection(CollectionCommand),
    /// A copy of Saves/ in a second folder (one Syncthing or a cloud drive
    /// watches): made after every game. Alone: where it is and what a copy
    /// now would write
    SavesCopy {
        /// Copy to this folder from now on
        #[arg(long, conflicts_with = "off")]
        to: Option<std::path::PathBuf>,
        /// Stop copying (the copy made so far stays)
        #[arg(long)]
        off: bool,
        /// The other way: saves in the folder that are newer than yours
        #[arg(long)]
        pull: bool,
        /// Copy now (out, or with --pull in)
        #[arg(long)]
        apply: bool,
    },
    /// Games as Steam entries of their own: mark them, then `sync` (Steam
    /// closed) makes Steam's list match
    #[command(subcommand)]
    SteamGames(SteamGamesCommand),
    /// The controllers connected now, as "Player 1's controller" takes them
    /// (`emulator set retroarch player1 "054c:0ce6 DualSense"`)
    Pads,
}

#[derive(Subcommand)]
pub enum SteamGamesCommand {
    /// The games marked for Steam
    List,
    /// Mark a game to have a Steam entry of its own
    Add { game: String },
    /// Unmark it
    Remove { game: String },
    /// Make Steam's list match the marked games (their art with them)
    Sync {
        /// Only show what would change
        #[arg(long)]
        dry_run: bool,
        /// The Steam account (a `userdata` folder) [default: the most recent]
        #[arg(long)]
        user: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum CollectionCommand {
    /// Every collection and what it holds
    List,
    /// Put a game in a collection (made if it isn't there)
    Add { name: String, game: String },
    /// Take a game out of a collection
    Remove { name: String, game: String },
    /// Save a filter as a collection: every game whose title it finds
    /// ("zelda -cd-i")
    Search { name: String, filter: String },
    /// Take a collection away (its games stay in the library)
    Delete { name: String },
}

pub fn run(lib: &Library, command: MoreCommand) -> Result<()> {
    match command {
        MoreCommand::Status { game: None, .. } => {
            let marks = lib.marks()?;
            if marks.status.is_empty() {
                println!("no game is marked (`status <game> {}`)", STATUSES.join("|"));
            }
            for (system, title, status) in &marks.status {
                println!("{status:<9} {title}  [{system}]");
            }
        }
        MoreCommand::Status {
            game: Some(game),
            status,
        } => {
            let row = lib.find_row(&game)?;
            let Some(system) = row.system else {
                bail!("{} has no platform, so it can't be marked", row.title);
            };
            if let Some(s) = &status {
                let s = Some(s.as_str()).filter(|s| *s != "none");
                lib.set_status(&system, &row.title, s)?;
            }
            let now = lib
                .marks()?
                .status
                .into_iter()
                .find(|m| m.0 == system && m.1 == row.title);
            println!(
                "{}  [{system}]: {}",
                row.title,
                now.map_or("not marked".to_owned(), |m| m.2)
            );
        }
        MoreCommand::Fact {
            game,
            field,
            value,
            clear,
        } => {
            let row = lib.find_row(&game)?;
            let Some(system) = row.system.clone() else {
                bail!("{} has no platform, so it has no facts to set", row.title);
            };
            if let Some(field) = &field
                && (value.is_some() || clear)
            {
                lib.set_fact(&system, &row.title, field, value.as_deref())?;
            }
            let detail = lib.game_detail(&row.id)?;
            println!("{}  [{system}]", row.title);
            for (f, name) in romforge_core::enrich::EDITABLE {
                if field.as_deref().is_some_and(|only| only != *f) {
                    continue;
                }
                let yours = detail
                    .field_sources
                    .get(*f)
                    .is_some_and(|s| s == romforge_core::enrich::USER);
                let value = detail.fields.get(*f).map_or("-", String::as_str);
                let first: String = value.lines().next().unwrap_or("").chars().take(70).collect();
                println!(
                    "  {f:<12} {first}{}  ({name})",
                    if yours { "  [yours]" } else { "" }
                );
            }
        }
        MoreCommand::Screenshots { game } => {
            let row = lib.find_row(&game)?;
            let shots = lib.game_screenshots(&row.id)?;
            if shots.is_empty() {
                println!("no screenshots of {} yet", row.title);
            }
            for s in shots {
                println!("{}", s.display());
            }
        }
        MoreCommand::Collection(c) => collection(lib, c)?,
        MoreCommand::SavesCopy { to, off, pull, apply } => {
            crate::steam_games::saves_copy(lib, to, off, pull, apply)?
        }
        MoreCommand::SteamGames(c) => crate::steam_games::run(lib, c)?,
        MoreCommand::Pads => {
            let pads = romforge_core::controller::connected();
            if pads.is_empty() {
                println!("no controller is connected");
            }
            for p in pads {
                println!("{}{}", p.value, if p.steam { "  (Steam's own)" } else { "" });
            }
        }
    }
    Ok(())
}

fn collection(lib: &Library, c: CollectionCommand) -> Result<()> {
    let (name, game, on) = match c {
        CollectionCommand::List => {
            let all = lib.marks()?.collections;
            if all.is_empty() {
                println!("no collections (`collection add <name> <game>`)");
            }
            for c in &all {
                match &c.search {
                    Some(s) => println!("{}  (saved search: {s})", c.name),
                    None => println!("{}  ({} games)", c.name, c.games.len()),
                }
                for (system, title) in &c.games {
                    println!("  {title}  [{system}]");
                }
            }
            return Ok(());
        }
        CollectionCommand::Search { name, filter } => {
            lib.create_collection(&name, Some(&filter))?;
            println!("{name} lists every game the filter {filter:?} finds");
            return Ok(());
        }
        CollectionCommand::Delete { name } => {
            lib.delete_collection(&name)?;
            println!("{name} is gone (its games stay)");
            return Ok(());
        }
        CollectionCommand::Add { name, game } => (name, game, true),
        CollectionCommand::Remove { name, game } => (name, game, false),
    };
    let row = lib.find_row(&game)?;
    let Some(system) = row.system else {
        bail!("{} has no platform, so it can't be in a collection", row.title);
    };
    lib.set_in_collection(&name, &system, &row.title, on)?;
    println!(
        "{}  [{system}] is {} {name}",
        row.title,
        if on { "in" } else { "out of" }
    );
    Ok(())
}
