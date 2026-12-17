//! `saves`.

use anyhow::Result;

use romforge_core::Library;
use romforge_core::saves::index::MatchedBy;

use crate::args::Command;
use crate::subcommands::SavesCommand;

pub fn run(lib: &mut Library, command: Command) -> Result<()> {
    let Command::Saves(c) = command else {
        return Ok(());
    };
    if super::save_cards::run(lib, &c)? {
        return Ok(());
    }
    match c {
        SavesCommand::Of { game } => {
            let row = lib.find_row(&game)?;
            let s = lib.game_saves(&row.id)?;
            println!(
                "{}: {} save(s), {} state(s){}",
                row.title,
                s.count,
                s.states,
                if s.latest > 0 {
                    format!(", the newest {} s since 1970", s.latest)
                } else {
                    String::new()
                }
            );
        }
        SavesCommand::MergeStates { apply, undo } => {
            if undo {
                let n = lib.undo_merge_states()?;
                println!("{n} file(s) went back into States/");
                return Ok(());
            }
            let p = lib.merge_states_plan()?;
            show_plan(&p);
            match (&p.problem, apply) {
                (Some(why), _) => println!("nothing to move: {why}"),
                (None, false) => println!("run again with --apply to move them (--undo puts them back)"),
                (None, true) => {
                    let (id, n) = lib.merge_states()?;
                    println!("{n} save state file(s) moved into Saves/ (move #{id})");
                }
            }
        }
        SavesCommand::List { system } => {
            let saves: Vec<_> = lib
                .list_saves()?
                .into_iter()
                .filter(|s| system.as_ref().is_none_or(|k| s.system.eq_ignore_ascii_case(k)))
                .collect();
            for s in &saves {
                let game = match (&s.game, s.matched_by) {
                    (Some(g), Some(how)) => format!("{g}  (by {})", how_label(how)),
                    _ => "not matched".to_owned(),
                };
                println!("{}/{}  {} bytes  {game}", s.system, s.file.display(), s.size);
            }
            let matched = saves.iter().filter(|s| s.game.is_some()).count();
            println!("{} saves, {matched} matched to a game", saves.len());
        }
        SavesCommand::Gather {
            emulator,
            apply,
            undo,
        } => gather(lib, &emulator, apply, undo)?,
        SavesCommand::Backup { emulator } => {
            let d = lib.backup_saves(&emulator)?;
            println!(
                "{emulator}: {} save folder(s) copied, {} unchanged, {} old copies removed",
                d.copied, d.same, d.pruned
            );
        }
        SavesCommand::Backups { emulator } => {
            for b in lib.save_backups(&emulator)? {
                let gone = if b.source.is_none() {
                    "  (gone from the emulator)"
                } else {
                    ""
                };
                let title = b.title.map(|t| format!("  {t}")).unwrap_or_default();
                println!("{}{title}{gone}", b.save.display());
                match b.versions.as_slice() {
                    [] => println!("    no copy yet"),
                    v => println!("    {}", v.join(", ")),
                }
                if !b.restorable {
                    println!("    (copies only: they can't be put back yet)");
                }
            }
        }
        SavesCommand::Restore {
            emulator,
            save,
            version,
            apply,
            undo,
        } => {
            if undo {
                let at = lib.undo_restore_save(&emulator)?;
                println!("{emulator}: {} is as it was before the restore", at.display());
                return Ok(());
            }
            let save = save.unwrap_or_default();
            let p = lib.restore_save_plan(&emulator, &save, version.as_deref())?;
            if let Some(why) = &p.problem {
                println!("{emulator}: can't restore {}: {why}", save.display());
                return Ok(());
            }
            println!("{}\n    → {}", p.from.display(), p.to.display());
            if p.replaces {
                println!("    the save there now goes to the trash");
            }
            if apply {
                let id = lib.restore_save(&emulator, &save, version.as_deref())?;
                println!("{emulator}: restored from {} (restore #{id})", p.version);
            } else {
                println!("run again with --apply to restore it (--undo takes it back)");
            }
        }
        _ => {}
    }
    Ok(())
}

fn gather(lib: &mut Library, emulator: &str, apply: bool, undo: bool) -> Result<()> {
    if undo {
        let u = lib.undo_gather_saves(emulator)?;
        println!("{emulator}: {}", u.say());
        return Ok(());
    }
    let p = lib.gather_saves_plan(emulator)?;
    show_plan(&p);
    match (&p.problem, apply) {
        (Some(why), _) => println!("{emulator}: nothing to gather: {why}"),
        (None, false) => println!("run again with --apply to move them (--undo puts them back)"),
        (None, true) => {
            let (id, n) = lib.gather_saves(emulator)?;
            println!("{emulator}: {n} save file(s) moved into Saves/ (gathering #{id})");
        }
    }
    Ok(())
}

fn show_plan(p: &romforge_core::saves::gather::GatherPlan) {
    for m in &p.moves {
        let taken = if m.taken { "  (a file is there: stays)" } else { "" };
        println!("{}\n    → {}{taken}", m.from.display(), m.to.display());
    }
    for u in &p.unplaced {
        println!("{}\n    stays: its game isn't in the library", u.display());
    }
}

fn how_label(how: MatchedBy) -> &'static str {
    match how {
        MatchedBy::Serial => "serial",
        MatchedBy::FileName => "file name",
    }
}
