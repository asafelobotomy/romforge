//! `threats`: files the antivirus flagged when a scan or BIOS import first
//! saw them, and what to do with each (as the app's Flagged files dialog).

use anyhow::Result;
use clap::{Args, Subcommand};

use romforge_core::Library;
use romforge_core::av::record::{AvCheck, Threat};

#[derive(Args)]
pub struct ThreatsArgs {
    #[command(subcommand)]
    pub action: Option<ThreatAction>,
    /// List every file ever flagged, allowed and deleted ones too
    #[arg(long)]
    pub all: bool,
    /// Print JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Subcommand)]
pub enum ThreatAction {
    /// Move it out of reach: into oysterAV's quarantine when oysterAV is
    /// installed, else romforge's `.romforge-quarantine/` (read-only)
    Quarantine { id: i64 },
    /// Put a quarantined file back where it was (flagged and held again)
    Restore { id: i64 },
    /// Delete a quarantined file for good
    Delete { id: i64 },
    /// A false alarm: let it into the library (the next scan of its folder adds it)
    Allow { id: i64 },
}

fn line(t: &Threat) -> String {
    format!(
        "{:>4}  {:<11} {}  {} ({}, {})",
        t.id,
        t.state,
        t.path.display(),
        t.threat,
        t.engine,
        t.found_at
    )
}

pub fn run(lib: &mut Library, args: ThreatsArgs) -> Result<()> {
    let (id, action) = match args.action {
        None => {
            let list = lib.threats(args.all)?;
            if args.json {
                println!("{}", serde_json::to_string_pretty(&list)?);
            } else if list.is_empty() {
                println!("no flagged files");
            } else {
                for t in &list {
                    println!("{}", line(t));
                }
            }
            return Ok(());
        }
        Some(ThreatAction::Quarantine { id }) => (id, "quarantine"),
        Some(ThreatAction::Restore { id }) => (id, "restore"),
        Some(ThreatAction::Delete { id }) => (id, "delete"),
        Some(ThreatAction::Allow { id }) => (id, "allow"),
    };
    let t = lib.threat_action(id, action)?;
    if args.json {
        println!("{}", serde_json::to_string_pretty(&t)?);
    } else {
        println!("{}", line(&t));
        if let Some(v) = &t.vault {
            println!("      in quarantine: {v}");
        }
    }
    Ok(())
}

/// What the antivirus said about a scan or an import, for the person at
/// the terminal: threats on stdout, the rest on stderr.
pub fn print_check(check: Option<&AvCheck>) {
    let Some(c) = check else { return };
    match &c.engine {
        None if c.unchecked > 0 => eprintln!(
            "malware: {} new file(s) not checked: neither oysterAV nor ClamAV is installed",
            c.unchecked
        ),
        Some(e) if c.checked > 0 => eprintln!("malware: {e} looked at {} new file(s)", c.checked),
        _ => {}
    }
    if let Some(why) = &c.error {
        eprintln!(
            "malware: {} file(s) could not be checked ({why}); they will be looked at again next time",
            c.unchecked
        );
    }
    if c.threats.is_empty() {
        return;
    }
    let held = c.threats.iter().any(|t| t.state == "held");
    println!(
        "THREATS: {} file(s) flagged{}:",
        c.threats.len(),
        if held {
            ", held out of the library"
        } else {
            " (let in: Settings says warn)"
        }
    );
    for t in &c.threats {
        println!("{}", line(t));
    }
    println!("deal with them: romforge-cli threats quarantine|delete|restore|allow ID");
}
