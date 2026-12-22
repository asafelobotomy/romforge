//! `favourite`, `art`, `hotkeys`, `emulator pick` and `emulator default`:
//! what the fullscreen mode and the game details let you set for a game,
//! and the emulator a platform's games start in.

use anyhow::{Context, Result, bail};

use romforge_core::enrich::{ArtKind, EnrichOptions, default_cache_dir};
use romforge_core::{Library, hotkeys, launch};

use crate::args::Command;
use crate::subcommands::{EmulatorCommand, FavouriteCommand, HideCommand};

/// How a game is named in these lists.
fn shown(system: &str, title: &str) -> String {
    format!("{title}  [{system}]")
}

pub fn run(lib: &mut Library, command: Command) -> Result<()> {
    match command {
        Command::Favourite(FavouriteCommand::List) => {
            let marks = lib.marks()?;
            if marks.favourites.is_empty() {
                println!("no favourites (`favourite add <game>`)");
            }
            for (system, title) in &marks.favourites {
                println!("{}", shown(system, title));
            }
            if !marks.played.is_empty() {
                println!("played, the latest first:");
                for p in &marks.played {
                    let mins = p.seconds / 60;
                    println!(
                        "  {}  {} session(s), {}h {:02}m",
                        shown(&p.system, &p.title),
                        p.sessions,
                        mins / 60,
                        mins % 60
                    );
                }
            }
        }
        Command::Favourite(c) => {
            let (game, on) = match c {
                FavouriteCommand::Add { game } => (game, true),
                FavouriteCommand::Remove { game } => (game, false),
                FavouriteCommand::List => unreachable!(),
            };
            let row = lib.find_row(&game)?;
            let Some(system) = row.system else {
                bail!("{} has no platform, so it can't be a favourite", row.title);
            };
            lib.set_favourite(&system, &row.title, on)?;
            println!(
                "{} {} favourites",
                shown(&system, &row.title),
                if on { "added to the" } else { "removed from the" }
            );
        }
        Command::Hide(c) => hide(lib, c)?,
        Command::Art { game, kind, pick } => {
            let kind = ArtKind::parse(&kind).with_context(|| format!("no art kind {kind:?}"))?;
            let row = lib.find_row(&game)?;
            let opts = EnrichOptions::new(default_cache_dir());
            let found = lib.art_choices(&opts, &row.id, kind)?;
            for e in &found.errors {
                eprintln!("error: {e}");
            }
            let Some(n) = pick else {
                println!(
                    "{} ({}): {} to pick from",
                    row.title,
                    kind.as_str(),
                    found.choices.len()
                );
                for (i, c) in found.choices.iter().enumerate() {
                    println!(
                        "  {:>2}  {:<13} {}{}",
                        i + 1,
                        c.source,
                        c.label.as_deref().unwrap_or(""),
                        if c.current { "  (in use)" } else { "" }
                    );
                }
                if !found.choices.is_empty() {
                    println!("`art {game:?} {} --pick N` keeps one", kind.as_str());
                }
                return Ok(());
            };
            let Some(c) = n.checked_sub(1).and_then(|i| found.choices.get(i)) else {
                bail!("no number {n}: {} picture(s) are on offer", found.choices.len());
            };
            lib.choose_art(&opts, &row.id, kind, &c.url, &c.source)?;
            println!("{} now uses {}'s {}", row.title, c.source, kind.as_str());
        }
        Command::Hotkeys { emulator } => {
            let emulators = if emulator.is_empty() {
                lib.emulators(&lib.env()?)?
                    .into_iter()
                    .filter(|e| e.found.is_some())
                    .map(|e| e.name)
                    .collect()
            } else {
                emulator
            };
            let v =
                hotkeys::view(emulators.iter().map(String::as_str)).hardcore(lib.cheevos_options()?.hardcore);
            println!("{}", v.hint);
            if let Some(note) = v.hardcore {
                println!("{note}");
            }
            for h in &v.hotkeys {
                println!(
                    "  {:<22} {}{}",
                    h.label,
                    h.chord.join("+"),
                    if h.hold { " (hold)" } else { "" }
                );
            }
            let ring: Vec<_> = v.radial.iter().map(|s| s.label).collect();
            println!(
                "radial menu: hold {} for {} s: {}",
                v.radial_button,
                v.radial_hold_secs,
                ring.join(", ")
            );
            for s in &v.support {
                let name = |a: &hotkeys::Action| hotkeys::label(*a);
                let actions: Vec<_> = s.actions.iter().map(name).collect();
                println!("{}: {}", s.emulator, actions.join(", "));
                if let Some(n) = s.note {
                    println!("    {n}");
                }
            }
        }
        Command::Emulator(EmulatorCommand::Pick {
            game,
            emulator,
            clear,
        }) => {
            let row = lib.find_row(&game)?;
            let Some(system) = row.system else {
                bail!("{} has no platform", row.title);
            };
            let env = lib.env()?;
            if let Some(name) = emulator {
                lib.set_game_emulator(&env, &system, &row.title, Some(&name))?;
                println!("{} now starts in {name}", shown(&system, &row.title));
            } else if clear {
                lib.set_game_emulator(&env, &system, &row.title, None)?;
                println!(
                    "{}: romforge chooses the emulator again",
                    shown(&system, &row.title)
                );
            } else {
                let (picked, choices) = lib.game_emulator(&env, &system, &row.title)?;
                println!(
                    "{}: {}",
                    shown(&system, &row.title),
                    picked
                        .as_ref()
                        .map_or("romforge's choice".to_owned(), |p| format!("always {p}"))
                );
                for c in &choices {
                    println!("  {c}");
                }
                if choices.is_empty() {
                    println!("  no installed emulator plays {system} (`emulator list --all`)");
                }
            }
        }
        Command::Emulator(EmulatorCommand::Default {
            system,
            emulator,
            clear,
        }) => platform_default(lib, system, emulator, clear)?,
        _ => unreachable!(),
    }
    Ok(())
}

/// `hide`: games and platforms kept out of the app's lists.
fn hide(lib: &Library, c: HideCommand) -> Result<()> {
    let (game, on) = match c {
        HideCommand::List => {
            let marks = lib.marks()?;
            if marks.hidden.is_empty() && marks.hidden_platforms.is_empty() {
                println!("nothing is hidden (`hide add <game>`, `hide platform <key>`)");
            }
            for system in &marks.hidden_platforms {
                println!("{system}  (the whole platform)");
            }
            for (system, title) in &marks.hidden {
                println!("{}", shown(system, title));
            }
            return Ok(());
        }
        HideCommand::Platform { system, show } => {
            lib.set_platform_hidden(&system, !show)?;
            println!("{system} is {}", if show { "shown again" } else { "hidden" });
            return Ok(());
        }
        HideCommand::Add { game } => (game, true),
        HideCommand::Remove { game } => (game, false),
    };
    let row = lib.find_row(&game)?;
    let Some(system) = row.system else {
        bail!("{} has no platform, so it can't be hidden", row.title);
    };
    lib.set_hidden(&system, &row.title, on)?;
    println!(
        "{} is {}",
        shown(&system, &row.title),
        if on { "hidden" } else { "shown again" }
    );
    Ok(())
}

/// `emulator default`: show or set a platform's emulator.
fn platform_default(
    lib: &Library,
    system: Option<String>,
    emulator: Option<String>,
    clear: bool,
) -> Result<()> {
    if let Some(system) = &system
        && (emulator.is_some() || clear)
    {
        lib.set_platform_emulator(system, emulator.as_deref())?;
    }
    let all = match &system {
        Some(s) => vec![lib.platform_emulator(s)?],
        None => lib.platform_emulators()?,
    };
    for p in &all {
        let uses = p.uses.as_deref().map_or_else(
            || {
                format!(
                    "nothing installed; recommended: {}",
                    p.recommended.as_deref().map_or("-".into(), launch::label)
                )
            },
            launch::label,
        );
        let how = match (&p.picked, &p.uses) {
            (Some(k), Some(u)) if k == u => "your pick",
            (Some(_), _) => "your pick isn't installed: recommended",
            (None, _) => "recommended",
        };
        println!("{:<24} {uses} ({how})", p.system);
        if system.is_some() {
            for e in &p.installed {
                println!("  {e}");
            }
        }
    }
    Ok(())
}
