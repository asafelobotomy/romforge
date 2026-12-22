//! `steam-games`: games as Steam entries of their own; `saves-copy`: the
//! copy of Saves/ in a second folder.

use anyhow::Result;
use romforge_core::Library;
use romforge_core::steam::{self, games};

use crate::more::SteamGamesCommand;

pub fn run(lib: &Library, c: SteamGamesCommand) -> Result<()> {
    match c {
        SteamGamesCommand::List => {
            let all = lib.steam_games()?;
            if all.is_empty() {
                println!("no game is marked for Steam (`steam-games add <game>`)");
            }
            for g in all {
                println!("{}  [{}]", g.name, g.system);
            }
        }
        SteamGamesCommand::Add { game } => mark(lib, &game, true)?,
        SteamGamesCommand::Remove { game } => mark(lib, &game, false)?,
        SteamGamesCommand::Sync { dry_run, user } => {
            let (root, account) = steam::resolve(user.as_deref())?;
            let start = steam::this_start()?;
            let all = lib.steam_games()?;
            let p = if dry_run {
                games::plan(&root, &account, &start, &all)?
            } else {
                games::sync(&root, &account, &start, &all)?
            };
            println!(
                "{}{}",
                if dry_run { "would write " } else { "" },
                p.shortcuts.display()
            );
            for (what, names) in [("add", &p.add), ("take out", &p.remove), ("as it is", &p.keep)] {
                for n in names {
                    println!("  {what}: {n}");
                }
            }
            println!("  {} other shortcut(s) kept as they are", p.others);
        }
    }
    Ok(())
}

fn mark(lib: &Library, game: &str, on: bool) -> Result<()> {
    let row = lib.find_row(game)?;
    let system = row
        .system
        .ok_or_else(|| anyhow::anyhow!("{} has no platform", row.title))?;
    lib.set_in_steam(&system, &row.title, on)?;
    println!(
        "{} {} (`steam-games sync`, with Steam closed, updates Steam's list)",
        row.title,
        if on {
            "gets a Steam entry of its own"
        } else {
            "loses its Steam entry"
        }
    );
    Ok(())
}

pub fn saves_copy(
    lib: &Library,
    to: Option<std::path::PathBuf>,
    off: bool,
    pull: bool,
    apply: bool,
) -> Result<()> {
    if off {
        lib.set_saves_copy_dir(None)?;
        println!("no copy is made any more (the one made so far stays)");
        return Ok(());
    }
    if let Some(dir) = to {
        lib.set_saves_copy_dir(Some(&dir))?;
    }
    let Some(dir) = lib.saves_copy_dir()? else {
        println!("no folder is set (`saves-copy --to <folder>`)");
        return Ok(());
    };
    let p = lib.saves_copy(pull, apply)?;
    println!("the copy of your saves: {}", dir.display());
    for f in &p.files {
        println!("  {}", f.display());
    }
    println!(
        "{} {} file(s), {} bytes, {}",
        if apply { "copied" } else { "would copy" },
        p.files.len(),
        p.bytes,
        if pull {
            "into Saves/ (newer than yours)"
        } else {
            "to the folder"
        }
    );
    Ok(())
}
