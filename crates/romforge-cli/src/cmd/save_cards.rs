//! `saves cards|copy|delete|import|export|undo-edit`: each console's own
//! view of its saves, and the changes made there (milestone 27, stages 3
//! and 4).

use anyhow::Result;

use romforge_core::Library;
use romforge_core::saves::edit::Action;

use crate::subcommands::SavesCommand;

/// Handle `c` if it is one of these; `false` when it isn't.
pub fn run(lib: &mut Library, c: &SavesCommand) -> Result<bool> {
    let (system, action, apply) = match c {
        SavesCommand::Cards { system } => {
            cards(lib, system)?;
            return Ok(true);
        }
        SavesCommand::Export { card, id, to } => {
            lib.export_save(card, id, to)?;
            println!("written: {}", to.display());
            return Ok(true);
        }
        SavesCommand::UndoEdit { system } => {
            println!("taken back: {}", lib.undo_save_edit(system)?);
            return Ok(true);
        }
        SavesCommand::Copy {
            system,
            from,
            id,
            to,
            apply,
        } => (
            system,
            Action::Copy {
                from: from.clone(),
                id: id.clone(),
                to: to.clone(),
            },
            *apply,
        ),
        SavesCommand::Delete {
            system,
            card,
            id,
            apply,
        } => (
            system,
            Action::Delete {
                card: card.clone(),
                id: id.clone(),
            },
            *apply,
        ),
        SavesCommand::Import {
            system,
            file,
            card,
            apply,
        } => (
            system,
            Action::Import {
                file: file.clone(),
                card: card.clone(),
            },
            *apply,
        ),
        _ => return Ok(false),
    };
    let plan = lib.save_edit_plan(system, &action)?;
    if let Some(why) = plan.problem {
        println!("can't: {why}");
    } else if apply {
        println!("done: {}", lib.save_edit(system, &action)?);
    } else {
        println!(
            "{} ({})\nrun again with --apply to do it (`saves undo-edit` takes it back)",
            plan.says,
            plan.target.display()
        );
    }
    Ok(true)
}

fn cards(lib: &Library, system: &str) -> Result<()> {
    let Some(view) = lib.console_saves(system)? else {
        println!("{system} has no console view of its own: `saves list --system {system}`");
        return Ok(());
    };
    for card in &view.cards {
        let room = if card.blocks > 0 {
            format!("  {} of {} blocks free", card.free, card.blocks)
        } else {
            String::new()
        };
        println!("{}{room}\n  {}", card.name, card.path.display());
        if let Some(n) = &card.note {
            println!("  {n}");
        }
        for e in &card.entries {
            let game = e.game.as_deref().map(|g| format!("  [{g}]")).unwrap_or_default();
            let sub = if e.subtitle.is_empty() {
                String::new()
            } else {
                format!(" / {}", e.subtitle)
            };
            println!("    {:>4}  {}{sub}{game}", e.id, e.title);
        }
    }
    if view.cards.is_empty() {
        println!("no {system} saves");
    }
    Ok(())
}
