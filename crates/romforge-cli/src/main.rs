//! Thin command-line shell over romforge-core.

mod args;
mod cmd;
mod more;
mod print;
mod steam_games;
mod subcommands;

use anyhow::{Context, Result, bail};
use clap::Parser;

use romforge_core::{Library, systems};

use crate::args::{Cli, Command};
use crate::subcommands::{DatCommand, EmulatorCommand, HomeCommand, ThemesCommand};

/// The commands that sound alike, told apart.
pub(crate) const WHICH: &str = "Which one?
  Files: `import` brings a scanned folder's games into the RomForge folder; `cleanup` does the same from the Source in Settings; `organize` only renames and moves, without repacking; `convert` compresses disc images where they are.
  Lists: `games` is the library as the app shows it (`browse` the same for a fixed command line, `info` one game's details); `overview` and `dashboard` are summaries; `report` is per file and per DAT.";

fn main() -> Result<()> {
    // Like other command-line tools, end quietly when the reader of our
    // output goes away (`romforge-cli report | head`) instead of panicking.
    #[cfg(unix)]
    // SAFETY: restoring the default action of a signal before any thread
    // starts.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    // In a Flatpak, use the host's folders, shared with the AUR install.
    romforge_core::host::adopt_host_dirs();
    let cli = Cli::parse();
    let home = romforge_core::home::Home::locate();
    let db = cli
        .db
        .clone()
        .or_else(|| home.as_ref().map(|h| h.db()))
        .unwrap_or_else(romforge_core::default_db_path);

    match &cli.command {
        Command::Home(HomeCommand::Create { parent }) => {
            use romforge_core::home::{Created, Home};
            // The folder in use: the one the database given is in, else
            // the one recorded.
            let current = match &cli.db {
                Some(d) => Home::of_db(d),
                None => home.clone(),
            };
            let made = romforge_core::home::create(parent, current.as_ref(), &db);
            if made.result.is_err() {
                match &made.db {
                    Some(at) => eprintln!("the library is at {}", at.display()),
                    None => eprintln!("the library couldn't be found again"),
                }
            }
            let done = made
                .result
                .with_context(|| format!("setting up the RomForge folder in {}", parent.display()))?;
            let new = done.home();
            match &done {
                Created::Existing { .. } => println!("{} is already a RomForge folder", new.root().display()),
                Created::Adopted { moved: a, .. } => println!(
                    "moved the library into {}: database {}, {} downloaded databases, {} images",
                    new.root().display(),
                    if a.database { "yes" } else { "no" },
                    a.databases,
                    a.art
                ),
                Created::New { .. } => {}
            }
            println!("using {}", new.root().display());
            // --db or ROMFORGE_DB would still open the old place next time
            // (an empty library, made anew), not the one moved in.
            if let Some(d) = cli.db.as_ref().filter(|d| **d != new.db()) {
                eprintln!(
                    "note: --db or ROMFORGE_DB names {}; leave it out (unset ROMFORGE_DB) to use the RomForge folder's library",
                    d.display()
                );
            }
            return Ok(());
        }
        Command::Home(HomeCommand::Move { new_parent }) => {
            let Some(old) = &home else {
                bail!("no RomForge folder yet (`romforge-cli home create <parent>`)");
            };
            let made = romforge_core::home::move_to(old, new_parent);
            if let (Err(_), Some(at)) = (&made.result, &made.db) {
                eprintln!("the library is still at {}", at.display());
            }
            let new = made.result?;
            // Opening it once fixes the paths it stores.
            Library::open(new.db())?;
            println!("moved to {}", new.root().display());
            return Ok(());
        }
        Command::Home(HomeCommand::Show) => {
            match &home {
                Some(h) => println!("{}", h.root().display()),
                None => println!("no RomForge folder yet (`romforge-cli home create <parent>`)"),
            }
            return Ok(());
        }
        _ => {}
    }

    // uQ search needs no library either.
    if let Command::UqSearch(c) = &cli.command {
        return cmd::uq_search::run(c);
    }

    // Steam needs no library.
    if let Command::Steam(c) = &cli.command {
        return cmd::steam::run(c);
    }

    // Making an index needs no library.
    if let Command::Themes(ThemesCommand::Index { repo, check }) = &cli.command {
        return cmd::themes::index(repo, *check);
    }

    if let Command::Dat(DatCommand::Systems) = cli.command {
        for s in systems::SYSTEMS {
            let sources: String = s.dat_sources().iter().map(|t| format!("  [{t}]")).collect();
            println!("{:<24} {}{sources}", s.key, s.name);
        }
        return Ok(());
    }

    let mut lib = Library::open(&db).with_context(|| format!("opening {}", db.display()))?;
    match cli.command {
        c @ (Command::Dat(_) | Command::Databases(_) | Command::Scummvm(_)) => cmd::dat::run(&mut lib, c)?,
        c @ (Command::Scan { .. } | Command::Refresh { .. } | Command::Report { .. }) => {
            cmd::scan::run(&mut lib, c)?
        }
        c @ Command::Organize(_) => cmd::organize::run(&mut lib, c)?,
        c @ (Command::Import { .. } | Command::Convert { .. } | Command::Cleanup(_)) => {
            cmd::cleanup::run(&mut lib, c)?
        }
        c @ Command::Patch { .. } => cmd::patch::run(&mut lib, c)?,
        c @ (Command::Enrich { .. } | Command::Info { .. }) => cmd::enrich::run(&mut lib, c)?,
        c @ (Command::Favourite(_)
        | Command::Hide(_)
        | Command::Art { .. }
        | Command::Hotkeys { .. }
        | Command::Emulator(EmulatorCommand::Pick { .. })
        | Command::Emulator(EmulatorCommand::Default { .. })) => cmd::marks::run(&mut lib, c)?,
        Command::Emulator(EmulatorCommand::Update { emulator, apply }) => {
            cmd::updates::run(&lib, emulator, apply)?
        }
        Command::Emulator(c @ (EmulatorCommand::Config { .. } | EmulatorCommand::GameSettings { .. })) => {
            cmd::emulator_config::run(&mut lib, c)?
        }
        c @ (Command::Launch { .. } | Command::Emulator(_)) => cmd::launch::run(&mut lib, c)?,
        Command::AlwaysRun(c) => cmd::always_run::run(&lib, c)?,
        Command::More(c) => more::run(&lib, c)?,
        c @ Command::Firmware(_) => cmd::firmware::run(&mut lib, c)?,
        Command::Oysterav(a) => {
            if cmd::oysterav::run(&lib, a)? {
                std::process::exit(1);
            }
        }
        Command::Threats(a) => cmd::threats::run(&mut lib, a)?,
        Command::Achievements(a) => cmd::achievements::run(&mut lib, a)?,
        Command::Reset(a) => cmd::reset::run(&mut lib, a)?,
        Command::Dashboard(a) => cmd::dashboard::dashboard(&mut lib, a)?,
        Command::News(a) => cmd::dashboard::news(&mut lib, a)?,
        c @ Command::Saves(_) => cmd::saves::run(&mut lib, c)?,
        c @ Command::Guide(_) => cmd::guide::run(&mut lib, c)?,
        c @ Command::Manual(_) => cmd::manual::run(&mut lib, c)?,
        c @ Command::Settings { .. } => cmd::settings::run(&mut lib, c)?,
        c @ Command::Search(_) => cmd::search::run(&mut lib, c)?,
        c @ (Command::Games { .. } | Command::Browse { .. } | Command::Overview { .. }) => {
            cmd::games::run(&mut lib, c)?
        }
        Command::Themes(c) => cmd::themes::run(&lib, c)?,
        Command::Steam(_) => unreachable!("handled before the library opens"),
        Command::UqSearch(_) => unreachable!("handled before the library opens"),
        Command::Home(_) => unreachable!("handled before the library opens"),
    }
    Ok(())
}
