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
    }
    Ok(())
}
