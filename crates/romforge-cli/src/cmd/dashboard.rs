//! `dashboard` and `news`: the app's Dashboard as text or JSON.

use anyhow::Result;
use clap::Args;

use romforge_core::Library;
use romforge_core::dashboard::BiosState;
use romforge_core::news;

use crate::print::bytes;

#[derive(Args)]
pub struct DashboardArgs {
    /// Print JSON (schema_version 1)
    #[arg(long)]
    pub json: bool,
}

#[derive(Args)]
pub struct NewsArgs {
    /// Read the feeds again even if the kept news is under an hour old
    #[arg(long)]
    pub refresh: bool,
    /// Turn on exactly these feeds (comma-separated ids; "" for none) and
    /// keep that as the setting. `--list` shows the ids.
    #[arg(long)]
    pub feeds: Option<String>,
    /// List the feeds and which are on, without reading them
    #[arg(long)]
    pub list: bool,
    #[arg(long)]
    pub json: bool,
}

pub fn dashboard(lib: &mut Library, args: DashboardArgs) -> Result<()> {
    let d = lib.dashboard()?;
    if args.json {
        return super::games::print_json(&d);
    }
    let t = &d.overview.totals;
    println!(
        "{} games ({} verified) on {} platforms, {} unidentified files",
        t.games,
        t.verified,
        d.overview.platforms.len(),
        t.unidentified
    );
    match &d.bios {
        Some(b) => {
            let n = |s: BiosState| b.iter().filter(|p| p.state == s).count();
            println!(
                "BIOS: {} in place, {} missing, {} need none, {} without an emulator, {} unknown",
                n(BiosState::Ready),
                n(BiosState::Missing),
                n(BiosState::NotNeeded),
                n(BiosState::NoEmulator),
                n(BiosState::Unknown)
            );
        }
        None => println!("BIOS: not checked (no RomForge folder or BIOS list yet)"),
    }
    let s = &d.saves;
    println!(
        "Saves: {} saves, {} states, {} games, {}",
        s.saves,
        s.states,
        s.games,
        bytes(s.bytes)
    );
    println!(
        "Scanned: {} files, {}",
        d.storage.scanned_files,
        bytes(d.storage.scanned_bytes)
    );
    for f in &d.storage.folders {
        println!("  {:<12} {:>10}  {}", f.key, bytes(f.bytes), f.path);
    }
    if let (Some(free), Some(size)) = (d.storage.drive_free, d.storage.drive_size) {
        println!("  drive: {} free of {}", bytes(free), bytes(size));
    }
    match &d.convert {
        Some(c) => {
            println!("Left to convert: {} games, {}", c.games, bytes(c.bytes));
            for k in &c.kinds {
                println!("  {:?}: {} games, {}", k.format, k.games, bytes(k.bytes));
            }
        }
        None => println!("Left to convert: no folder to look in"),
    }
    Ok(())
}

pub fn news(lib: &mut Library, args: NewsArgs) -> Result<()> {
    if let Some(ids) = &args.feeds {
        let ids: Vec<String> = ids
            .split(',')
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect();
        lib.set_news_feeds(&ids)?;
    }
    let on = lib.news_feeds()?;
    if args.list {
        for f in news::FEEDS {
            let mark = if on.iter().any(|o| o.id == f.id) {
                "on "
            } else {
                "off"
            };
            println!("{mark}  {:<17} {} ({})", f.id, f.name, f.about);
        }
        return Ok(());
    }
    let n = news::gather(&news::dir(), &on, args.refresh);
    if args.json {
        return super::games::print_json(&n);
    }
    if on.is_empty() {
        println!("News is off: turn feeds on with --feeds (see --list)");
    }
    for (name, why) in &n.failed {
        eprintln!("couldn't read {name}: {why}");
    }
    for i in &n.items {
        let site = news::by_id(&i.feed).map_or(i.feed.as_str(), |f| f.name);
        println!("{}  [{}]\n    {}", i.title, site, i.link);
    }
    Ok(())
}
