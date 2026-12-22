//! `guide`: a game's guides, your own files and Wikibooks'.

use anyhow::Result;

use romforge_core::Library;
use romforge_core::job::Cancel;

use crate::args::Command;
use crate::subcommands::GuideCommand;

pub fn run(lib: &mut Library, command: Command) -> Result<()> {
    let Command::Guide(cmd) = command else {
        unreachable!()
    };
    match cmd {
        GuideCommand::List { game } => {
            let row = lib.find_row(&game)?;
            let all = lib.guides(&row.id)?;
            if all.is_empty() {
                println!("{}: no guides (`guide add`)", row.title);
            }
            for (i, g) in all.iter().enumerate() {
                println!("{}. {} ({})", i + 1, g.name, g.path.display());
            }
        }
        GuideCommand::Add { game, file } => {
            let row = lib.find_row(&game)?;
            println!("{}: {}", row.title, lib.add_guide(&row.id, &file)?.path.display());
        }
        GuideCommand::Find { game } => {
            let row = lib.find_row(&game)?;
            let all = lib.guide_offers(&row.id)?;
            if all.is_empty() {
                println!("{}: nothing on Wikibooks that isn't here already", row.title);
            }
            for (i, o) in all.iter().enumerate() {
                println!("{}. {} ({}) {}", i + 1, o.book, o.covers, o.url);
            }
        }
        GuideCommand::Download { game, pick } => {
            let row = lib.find_row(&game)?;
            let all = lib.guide_offers(&row.id)?;
            let o = all
                .get(pick.saturating_sub(1))
                .ok_or_else(|| anyhow::anyhow!("{}: no guide {pick} (see `guide find`)", row.title))?;
            let g = lib.download_guide(&row.id, &o.book, &Cancel::default(), &mut |_| {})?;
            println!("{}: {}", row.title, g.path.display());
        }
        GuideCommand::Remove { game, pick, yes } => {
            if !yes {
                anyhow::bail!("refusing to remove a guide without --yes");
            }
            let row = lib.find_row(&game)?;
            let all = lib.guides(&row.id)?;
            let g = all
                .get(pick.saturating_sub(1))
                .ok_or_else(|| anyhow::anyhow!("{}: no guide {pick} (see `guide list`)", row.title))?;
            lib.remove_guide(g.id)?;
            println!("{}: {} removed", row.title, g.name);
        }
    }
    Ok(())
}
