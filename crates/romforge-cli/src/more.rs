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
    /// Collections: lists of games you make, and searches saved as one
    #[command(subcommand)]
    Collection(CollectionCommand),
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
        MoreCommand::Collection(c) => collection(lib, c)?,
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
