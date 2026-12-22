//! `achievements`: RetroAchievements (milestone 28), as the app's
//! Achievements page: signing in, syncing, the overview, a game's set
//! and the options.

use anyhow::Result;
use clap::{Args, Subcommand, ValueEnum};

use romforge_core::Library;
use romforge_core::cheevos::{Options, Position};
use romforge_core::job::Cancel;

#[derive(Args)]
pub struct AchievementsArgs {
    #[command(subcommand)]
    pub action: Option<AchievementsAction>,
    /// Print JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Subcommand)]
pub enum AchievementsAction {
    /// Sign in: the password (read from stdin) gets the token your
    /// emulators sign in with; the Web API key lets romforge read your
    /// progress. Give either or both.
    SignIn {
        user: String,
        /// Read the password from the first line of stdin
        #[arg(long)]
        password_stdin: bool,
        /// Your Web API key (retroachievements.org, Settings, Authentication)
        #[arg(long)]
        web_key: Option<String>,
    },
    /// Forget the account and sign romforge's emulators out
    SignOut,
    /// Ask RetroAchievements for your latest progress
    Sync,
    /// A game's achievements and your leaderboard entries (its
    /// RetroAchievements game ID)
    Game {
        id: i64,
        /// Ask the site again rather than show what was kept
        #[arg(long)]
        fresh: bool,
    },
    /// RetroAchievements' guides for a game of your library, or one's text
    Guides {
        game: String,
        /// Print guide N's Markdown
        #[arg(long)]
        read: Option<usize>,
    },
    /// Show or change the options
    Options {
        /// Sign the emulators in on every start
        #[arg(long)]
        track: Option<bool>,
        #[arg(long)]
        hardcore: Option<bool>,
        /// The emulators' pop-ups on an unlock
        #[arg(long)]
        popups: Option<bool>,
        #[arg(long, value_enum)]
        position: Option<Place>,
        #[arg(long)]
        sounds: Option<bool>,
        /// Hide the titles of achievements not earned yet
        #[arg(long)]
        hide_locked: Option<bool>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Place {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl From<Place> for Position {
    fn from(p: Place) -> Position {
        match p {
            Place::TopLeft => Position::TopLeft,
            Place::TopCenter => Position::TopCenter,
            Place::TopRight => Position::TopRight,
            Place::BottomLeft => Position::BottomLeft,
            Place::BottomCenter => Position::BottomCenter,
            Place::BottomRight => Position::BottomRight,
        }
    }
}

fn hours(s: i64) -> String {
    format!("{}h{:02}", s / 3600, s % 3600 / 60)
}

fn print<T: serde::Serialize>(json: bool, v: &T, text: impl FnOnce()) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string_pretty(v)?);
    } else {
        text();
    }
    Ok(())
}

pub fn run(lib: &mut Library, args: AchievementsArgs) -> Result<()> {
    let json = args.json;
    match args.action {
        None => {
            let o = lib.cheevos_overview()?;
            print(json, &o, || {
                let Some(a) = &o.account else {
                    println!("not signed in (achievements sign-in USER)");
                    return;
                };
                println!(
                    "{}: emulators {}, progress {}",
                    a.user,
                    if a.emulators && o.options.track {
                        "signed in"
                    } else {
                        "not signed in"
                    },
                    if a.web { "readable" } else { "needs a Web API key" }
                );
                if let Some(p) = &o.profile {
                    println!(
                        "{} hardcore points, {} softcore, rank {:?}",
                        p.points, p.softcore_points, p.rank
                    );
                }
                let t = &o.totals;
                println!(
                    "{} games, {} of {} achievements, {} beaten, {} mastered, played {}",
                    t.games,
                    t.earned,
                    t.possible,
                    t.beaten,
                    t.mastered,
                    hours(t.playtime)
                );
                println!(
                    "{} library games with achievements, {} left to earn",
                    t.library_sets, t.library_left
                );
                for g in o.games.iter().take(20) {
                    println!(
                        "{:>7}  {:>3}/{:<3} {}  ({})",
                        g.progress.game_id,
                        g.progress.earned,
                        g.progress.total,
                        g.progress.title,
                        g.progress.console
                    );
                }
            })
        }
        Some(AchievementsAction::SignIn {
            user,
            password_stdin,
            web_key,
        }) => {
            let password = if password_stdin {
                let mut line = String::new();
                std::io::stdin().read_line(&mut line)?;
                Some(line.trim_end_matches(['\r', '\n']).to_owned())
            } else {
                None
            };
            lib.cheevos_sign_in(&user, password.as_deref(), web_key.as_deref())?;
            println!("signed in as {user}");
            Ok(())
        }
        Some(AchievementsAction::SignOut) => {
            lib.cheevos_sign_out()?;
            println!("signed out");
            Ok(())
        }
        Some(AchievementsAction::Sync) => {
            let r = lib.cheevos_sync(&Cancel::default(), &mut |s| {
                if s.total > 0 {
                    eprint!("\r{} of {}: {:<50.50}", s.done + 1, s.total, s.detail);
                }
            })?;
            eprintln!();
            print(json, &r, || {
                println!(
                    "{} games, {} asked for again, {} console lists",
                    r.games, r.fetched, r.consoles
                )
            })
        }
        Some(AchievementsAction::Game { id, fresh }) => {
            let (detail, boards) = lib.cheevos_game(id, fresh)?;
            print(json, &(&detail, &boards), || {
                if let Some(d) = &detail {
                    println!(
                        "{} ({}): {} of {} earned, played {}",
                        d.title,
                        d.console,
                        d.earned,
                        d.achievements.len(),
                        hours(d.playtime)
                    );
                    for a in &d.achievements {
                        let got = a.earned_hardcore_at.as_ref().or(a.earned_at.as_ref());
                        println!(
                            "  [{}] {:>3}  {} — {}",
                            if got.is_some() { "x" } else { " " },
                            a.points,
                            a.title,
                            a.description
                        );
                    }
                }
                for b in &boards {
                    println!("  #{:<6} {}  {}", b.rank, b.score, b.title);
                }
            })
        }
        Some(AchievementsAction::Guides { game, read }) => {
            lib.cheevos_refresh_guides(false, &Cancel::default())?;
            let row = lib.find_row(&game)?;
            let guides = lib.cheevos_for_game(&row.id)?.guides;
            if let Some(n) = read {
                let g = guides
                    .get(n.saturating_sub(1))
                    .ok_or_else(|| anyhow::anyhow!("{}: no guide {n}", row.title))?;
                let p = lib.cheevos_guide_page(&g.page, false)?;
                return print(json, &p, || println!("{}\n\n{}", p.url, p.text));
            }
            print(json, &guides, || {
                if guides.is_empty() {
                    println!("{}: no guide on RetroAchievements", row.title);
                }
                for (i, g) in guides.iter().enumerate() {
                    println!("{}. {}: {}", i + 1, g.label, g.page);
                }
            })
        }
        Some(AchievementsAction::Options {
            track,
            hardcore,
            popups,
            position,
            sounds,
            hide_locked,
        }) => {
            let mut o: Options = lib.cheevos_options()?;
            let changed = [track, hardcore, popups, sounds, hide_locked]
                .iter()
                .any(Option::is_some)
                || position.is_some();
            o.track = track.unwrap_or(o.track);
            o.hardcore = hardcore.unwrap_or(o.hardcore);
            o.popups = popups.unwrap_or(o.popups);
            o.sounds = sounds.unwrap_or(o.sounds);
            o.hide_locked = hide_locked.unwrap_or(o.hide_locked);
            if let Some(p) = position {
                o.position = p.into();
            }
            if changed {
                o = lib.cheevos_set_options(&o)?;
            }
            print(json, &o, || println!("{o:#?}"))
        }
    }
}
