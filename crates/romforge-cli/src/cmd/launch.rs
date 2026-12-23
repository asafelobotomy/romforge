//! `launch` and `emulator`.

use anyhow::{Result, bail};

use romforge_core::{Library, emusettings, launch};

use crate::args::Command;
use crate::subcommands::EmulatorCommand;

pub fn run(lib: &mut Library, command: Command) -> Result<()> {
    match command {
        Command::Launch {
            query,
            emulator,
            dry_run,
            wait,
        } => {
            let spec = lib.launch_plan(&lib.env()?, &query, emulator.as_deref())?;
            let shown: Vec<String> = std::iter::once(spec.program.display().to_string())
                .chain(spec.args.iter().map(|a| {
                    if a.contains(' ') {
                        format!("'{a}'")
                    } else {
                        a.clone()
                    }
                }))
                .collect();
            println!(
                "{} [{}] with {}: {}",
                spec.game,
                spec.system,
                spec.emulator,
                shown.join(" ")
            );
            for why in &spec.skipped {
                println!("  passed over {why}");
            }
            for note in [&spec.framegen.note, &spec.filter.note].into_iter().flatten() {
                println!("  {note}");
            }
            for w in &spec.prepare.writes {
                let verb = if dry_run { "would set" } else { "sets" };
                println!("  {verb} {} key(s) in {}", w.keys.len(), w.path.display());
            }
            if wait && !dry_run {
                let session = launch::Session::start(&spec)?;
                println!("started (pid {}); waiting for it to end…", session.playing.pid);
                let ended = session.wait();
                let kept = lib.record_play(&ended)?;
                println!(
                    "ended after {} s{}",
                    ended.seconds,
                    if kept {
                        "; play time recorded"
                    } else {
                        " (too short to count)"
                    }
                );
            } else if !dry_run {
                let pid = launch::spawn(&spec)?;
                println!("started (pid {pid})");
            }
        }
        Command::Emulator(EmulatorCommand::List { all }) => {
            for e in lib.emulators(&lib.env()?)? {
                match (&e.found, all) {
                    (Some(how), _) => println!("{:<28} {:<40} {how}", e.name, e.systems.join(", ")),
                    (None, true) => println!("{:<28} {:<40} -", e.name, e.systems.join(", ")),
                    (None, false) => {}
                }
            }
        }
        Command::Emulator(EmulatorCommand::Add {
            name,
            system,
            program,
            args,
            archives,
        }) => {
            lib.add_emulator(&launch::UserEmulator {
                name: name.clone(),
                system,
                program,
                args: args.split_whitespace().map(str::to_owned).collect(),
                archives,
            })?;
            println!("added {name}");
        }
        Command::Emulator(EmulatorCommand::Settings) => {
            let v = lib.emulator_settings()?;
            let show = |scope: &str, values: &emusettings::Values| {
                for (k, val) in values {
                    println!("{scope:<16} {k:<12} {val}");
                }
            };
            show("global", &v.values.global);
            for (name, values) in &v.values.emulators {
                show(name, values);
            }
            if v.values.global.is_empty() && v.values.emulators.is_empty() {
                println!("nothing set: every setting is at its default");
            }
            // What `emulator set global KEY VALUE` takes, so the keys needn't be known.
            let global = v.settings.iter().filter(|d| d.global);
            let keys: Vec<String> = global
                .map(|d| match d.default {
                    "" => d.key.to_owned(),
                    default => format!("{} ({default})", d.key),
                })
                .collect();
            println!("for every emulator (default): {}", keys.join(", "));
            for tab in &v.installed {
                println!(
                    "installed: {} ({})",
                    tab.label,
                    tab.found.as_deref().unwrap_or("-")
                );
            }
        }
        Command::Emulator(EmulatorCommand::Set { emulator, key, value }) => {
            let mut s = lib.emulator_settings()?.values;
            s.set(&emulator, &key, value.clone());
            lib.save_emulator_settings(&s)?;
            match value {
                Some(v) => println!("{emulator} {key} = {v}"),
                None => println!("{emulator} {key} unset"),
            }
        }
        Command::Emulator(EmulatorCommand::Framegen { install }) => {
            if install {
                match lib.install_framegen()?.as_slice() {
                    [] => println!("No installed Flatpak emulator lacks lsfg-vk."),
                    done => println!("lsfg-vk installed for Flatpaks ({}).", done.join(", ")),
                }
            }
            let status = lib.framegen(None)?.status;
            if status.ready {
                println!("Frame generation is ready.");
            }
            for m in &status.missing {
                println!("{m}");
            }
        }
        Command::Emulator(EmulatorCommand::Filters { install }) => {
            if install {
                match lib.install_filters()?.as_slice() {
                    [] => println!("No installed Flatpak emulator lacks vkBasalt."),
                    done => println!("vkBasalt installed for Flatpaks ({}).", done.join(", ")),
                }
            }
            let status = lib.filter(None)?.status;
            if status.ready {
                println!("Screen filters are ready.");
            }
            for m in &status.missing {
                println!("{m}");
            }
        }
        Command::Emulator(EmulatorCommand::ImportSetup {
            emulator,
            apply,
            undo,
        }) => {
            if undo {
                let u = lib.undo_emulator_setup(&emulator)?;
                println!("{emulator}: {} file(s) taken back", u.files);
                if let Some(trash) = &u.trash {
                    println!("  moved to the trash: {}", trash.display());
                }
                if !u.changed.is_empty() {
                    println!(
                        "  {} had changed since the import (saves made since?):",
                        u.changed.len()
                    );
                    for p in &u.changed {
                        println!("    {}", p.display());
                    }
                }
            } else if !apply {
                println!(
                    "{emulator}: would copy its existing setup into romforge (run again with --apply; --undo takes the last import back)"
                );
            } else {
                let d = lib.import_emulator_setup(&emulator)?;
                println!(
                    "{emulator}: {} file(s) copied ({} KiB; {} saves and states), {} already there kept",
                    d.copied,
                    d.bytes / 1024,
                    d.saves,
                    d.kept
                );
            }
        }
        Command::Emulator(EmulatorCommand::MoveData {
            emulator,
            apply,
            undo,
        }) => {
            if undo {
                let n = lib.undo_move_data(&emulator)?;
                println!("{emulator}: {n} item(s) put back where they were");
                return Ok(());
            }
            let p = lib.move_data_plan(&emulator)?;
            for i in &p.items {
                println!(
                    "{}: {} file(s), {} MiB\n    from {}\n    to   {}",
                    i.what,
                    i.files,
                    i.bytes >> 20,
                    i.from.display(),
                    i.to.display()
                );
            }
            if let Some(f) = p.free {
                println!("{} MiB to move, {} MiB free there", p.bytes >> 20, f >> 20);
            }
            match (&p.problem, apply) {
                (Some(why), _) => println!("{emulator}: can't move: {why}"),
                (None, false) => println!("run again with --apply to move it (--undo takes it back)"),
                (None, true) => {
                    let id = lib.move_data(&emulator)?;
                    println!("{emulator}: moved into RomForge (move #{id}; originals in the trash)");
                }
            }
        }
        Command::Emulator(EmulatorCommand::Cores { refresh }) => {
            if refresh {
                println!("buildbot: {} cores listed", lib.refresh_emulator_cores()?);
            }
            let list = lib.emulator_cores()?;
            if !list.checked {
                println!("(the buildbot's list hasn't been fetched: --refresh)");
            }
            for c in &list.cores {
                let state = match (&c.installed, &c.ours, c.update) {
                    (_, Some(d), true) => {
                        format!("romforge's {d}, update {}", c.available.as_deref().unwrap_or(""))
                    }
                    (_, Some(d), false) => format!("romforge's {d}"),
                    (Some(p), None, _) => format!("installed: {}", p.display()),
                    (None, None, _) => "not installed".to_owned(),
                };
                let nc = if c.non_commercial { " NON-COMMERCIAL" } else { "" };
                println!(
                    "{:<22} {:<40} [{}{nc}] {state}",
                    c.name, c.display_name, c.license
                );
            }
        }
        Command::Emulator(EmulatorCommand::GetCore { core: None, yes, .. }) => {
            let results = lib.download_all_cores(yes, |n, total, name| {
                println!("[{}/{total}] {name}", n + 1);
            })?;
            let failed = results.iter().filter(|(_, r)| r.is_err()).count();
            for (core, r) in &results {
                match r {
                    Ok(date) => println!("{core} ({date}) downloaded"),
                    Err(e) => eprintln!("{core}: {e}"),
                }
            }
            if !yes {
                println!("(non-commercial cores were left out: --yes to accept their licences)");
            }
            println!("{} downloaded, {failed} failed", results.len() - failed);
        }
        Command::Emulator(EmulatorCommand::GetCore {
            core: Some(core),
            yes,
            ..
        }) => {
            let list = lib.emulator_cores()?;
            let shown = list.cores.iter().find(|c| c.name == core);
            // The licence is known once the buildbot's list is fetched.
            if let Some(c) = shown.filter(|c| !c.license.is_empty()) {
                println!("{}: licence {}", c.display_name, c.license);
            }
            let date = lib.download_core(&core, yes).map_err(|e| match shown {
                Some(c) if c.non_commercial && !yes => {
                    anyhow::anyhow!("{e} (run again with --yes to accept it)")
                }
                _ => e.into(),
            })?;
            println!("{core} ({date}) downloaded into the RomForge folder's Emulators/cores");
        }
        Command::Emulator(EmulatorCommand::RemoveCore { core, yes }) => {
            if !yes {
                bail!("refusing to remove {core} without --yes");
            }
            lib.remove_core(&core)?;
            println!("{core} removed");
        }
        Command::Emulator(EmulatorCommand::Install {
            emulator: None,
            games,
            yes,
            apply,
            ..
        }) => {
            let plan = lib.install_plan(games)?;
            for s in &plan.steps {
                let made = if s.official { "" } else { ", made by others" };
                let nc = if s.non_commercial {
                    ", non-commercial licence"
                } else {
                    ""
                };
                let replaces = if s.replaces {
                    ", replacing yours made by others"
                } else {
                    ""
                };
                let systems = if s.systems.is_empty() {
                    String::new()
                } else {
                    format!(" for {}", s.systems.join(", "))
                };
                println!("{} ({}{made}{nc}{replaces}){systems}", s.label, s.source);
            }
            for l in &plan.left_out {
                println!("left out: {}: {}", l.label, l.why);
            }
            if plan.steps.is_empty() {
                println!("nothing to install");
                return Ok(());
            }
            if !apply {
                println!("(run again with --apply to install these)");
                return Ok(());
            }
            let results = lib.install_all(games, yes, |n, total, name| {
                println!("[{}/{total}] {name}", n + 1);
            })?;
            let failed = results.iter().filter(|(_, r)| r.is_err()).count();
            for (what, r) in &results {
                match r {
                    Ok(at) => println!("{what}: {at}"),
                    Err(e) => eprintln!("{what}: {e}"),
                }
            }
            println!("{} installed, {failed} failed", results.len() - failed);
        }
        Command::Emulator(EmulatorCommand::Install {
            emulator: Some(emulator),
            apply,
            appimage,
            ..
        }) if appimage => {
            if !apply {
                println!(
                    "would download {emulator}'s official AppImage into RomForge/Emulators/ (run again with --apply)"
                );
                return Ok(());
            }
            println!("downloading {emulator}'s official AppImage…");
            let at = lib.install_appimage(&emulator)?;
            println!(
                "downloaded {} (checked against its published SHA-256)",
                at.display()
            );
        }
        Command::Emulator(EmulatorCommand::Install {
            emulator: Some(emulator),
            apply,
            ..
        }) => {
            if !apply {
                let (id, remote, repo) = romforge_core::obtain::flatpak_source(&emulator)?;
                println!(
                    "would install {id} from the {remote} remote ({repo}) into your user Flatpak (run again with --apply)"
                );
                return Ok(());
            }
            println!("installing {emulator}'s official Flatpak (this takes a while)…");
            let id = lib.install_emulator(&emulator)?;
            println!("installed {id}");
        }
        Command::Emulator(EmulatorCommand::InstallCia { game, apply }) => {
            if !apply {
                println!("would run Azahar's installer on {game:?} (run again with --apply)");
                return Ok(());
            }
            let done = lib.install_cia(&game)?;
            match (&done.app, &done.title_id) {
                (Some(app), _) => println!("installed; Play starts {}", app.display()),
                (None, Some(id)) => println!("installed {id} on {}", done.sdmc.display()),
                (None, None) => println!("installed on {}", done.sdmc.display()),
            }
        }
        Command::Emulator(EmulatorCommand::Remove { name }) => {
            let n = lib.remove_emulator(&name)?;
            if n == 0 {
                bail!("no emulator named {name:?} (only ones you added can be removed)");
            }
            println!("removed {name}");
        }
        _ => unreachable!(),
    }
    Ok(())
}
