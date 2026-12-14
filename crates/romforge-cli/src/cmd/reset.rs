//! `reset`: Settings' Reset romforge… on the command line.

use anyhow::{Result, bail};
use clap::Args;

use romforge_core::Library;
use romforge_core::reset::Part;

use crate::print::bytes;

#[derive(Args)]
pub struct ResetArgs {
    /// What to wipe: settings, library, games, dats, databases, metadata,
    /// bios, saves, emulators, or all. None: list what each holds
    pub parts: Vec<String>,
    /// Wipe them (without it, only list what would go)
    #[arg(long)]
    pub yes: bool,
}

pub fn run(lib: &mut Library, args: ResetArgs) -> Result<()> {
    let mut parts = Vec::new();
    for p in &args.parts {
        match (p.as_str(), Part::parse(p)) {
            ("all", _) => parts.extend(Part::ALL),
            (_, Some(part)) => parts.push(part),
            _ => bail!(
                "unknown part {p:?}: settings, library, games, dats, databases, metadata, bios, saves, emulators or all"
            ),
        }
    }
    let info = lib.reset_preview()?;
    if !args.yes || parts.is_empty() {
        for i in info
            .iter()
            .filter(|i| parts.is_empty() || parts.contains(&i.part))
        {
            let what = if !i.available {
                "no RomForge folder".to_owned()
            } else if i.bytes > 0 {
                format!("{} items, {}", i.items, bytes(i.bytes))
            } else {
                format!("{} items", i.items)
            };
            println!("{:<10} {:<32} {what}\n           {}", i.key, i.name, i.about);
        }
        if !parts.is_empty() {
            println!("\nNothing was changed. Add --yes to wipe these; it can't be undone.");
        }
        return Ok(());
    }
    let mut failed = false;
    for d in lib.reset(&parts)? {
        match &d.error {
            None => println!(
                "{:<10} reset ({} items, {})",
                d.part.key(),
                d.items,
                bytes(d.bytes)
            ),
            Some(e) => {
                failed = true;
                eprintln!("{:<10} not reset: {e}", d.part.key());
            }
        }
    }
    if failed {
        bail!("some parts were not reset");
    }
    Ok(())
}
