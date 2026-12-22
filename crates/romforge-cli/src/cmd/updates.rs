//! `emulator update`: the installed emulators with a newer release, and
//! getting it (`obtain/update.rs`).

use anyhow::Result;
use romforge_core::Library;
use romforge_core::obtain::InstallKind;

pub fn run(lib: &Library, emulator: Option<String>, apply: bool) -> Result<()> {
    println!("looking for updates…");
    let mut updates = lib.emulator_updates(true)?;
    if let Some(name) = &emulator {
        updates.retain(|u| u.name == *name);
    }
    if updates.is_empty() {
        match emulator {
            Some(name) => println!("{name}: no update found"),
            None => println!("every emulator romforge installed is up to date"),
        }
        return Ok(());
    }
    let mut failed = 0;
    for u in &updates {
        let what = match u.kind {
            InstallKind::Appimage => "its official AppImage",
            _ if u.system => "its Flatpak (the system's)",
            _ => "its Flatpak",
        };
        let to = u
            .latest
            .as_deref()
            .map(|v| format!(" to {v}"))
            .unwrap_or_default();
        if !apply {
            println!("{}: would update {what}{to}", u.name);
            continue;
        }
        println!("{}: updating {what}{to}…", u.name);
        match lib.update_emulator(&u.name) {
            Ok(done) => println!("{done}"),
            Err(e) => {
                failed += 1;
                eprintln!("{}: {e}", u.name);
            }
        }
    }
    if !apply {
        println!("(run again with --apply)");
    } else if failed > 0 {
        anyhow::bail!("{failed} of {} failed", updates.len());
    }
    Ok(())
}
