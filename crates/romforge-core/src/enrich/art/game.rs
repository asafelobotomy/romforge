//! One game's art: what the database says first (on the calling thread),
//! the downloads on a worker (the pictures in the game's own file, the free sources with no key, the Arcade
//! Database and GameTDB, then a Switch game's eShop pictures from
//! titledb, then libretro, then the keyed sources, then LaunchBox's
//! downloaded database, in that order: house rule 10), then
//! what was found recorded (on the calling thread again).

use std::collections::HashSet;
use std::sync::Mutex;

use super::super::*;
use super::{image_ext, thumbnail_url};
use crate::artsources::{Provider, RomRef};

/// What a worker needs for one game, read beforehand.
pub(super) struct GameIn {
    pub game: String,
    /// libretro's thumbnails to try, by kind: the game's own, then its
    /// other versions' (best region first).
    libretro: Vec<(ArtKind, Vec<String>)>,
    /// Kinds libretro can't give (or didn't before): for the others.
    missing: Vec<ArtKind>,
    /// LaunchBox's pictures of the game (from the downloaded database).
    launchbox: Vec<ArtFound>,
    /// The eShop's pictures of a Switch game (titledb).
    eshop: Vec<ArtFound>,
    /// Keyed sources to ask (not asked before, unless refreshing).
    providers: Vec<Provider>,
    rom: Option<RomRef>,
    /// Its release year, if known (IGDB tells same-named games apart by it).
    year: Option<i32>,
    /// Its header's serial (GameTDB finds games by it).
    serial: Option<crate::ident::GameId>,
    /// Its serials' keys (PlayStation's covers are found by them).
    serials: Vec<String>,
    /// Its files, when their own pictures are to be read.
    files: Vec<(PathBuf, String)>,
    /// Errors found while reading (LaunchBox's database).
    errors: Vec<String>,
    pub cached: usize,
}

/// What a worker found for one game.
pub(super) enum Got {
    /// Saved at `path`, from `source` (`url` without credentials later).
    Saved {
        kind: ArtKind,
        path: String,
        source: String,
        url: String,
    },
    /// libretro has no such picture.
    NotOnLibretro(ArtKind),
    /// A source was asked (remembered so it isn't asked again).
    Asked(&'static str),
    /// Fields of text a keyed source has for the game.
    Fields(Provider, Vec<(&'static str, String)>),
    Error(String),
}

pub(super) struct GameOut {
    pub game: String,
    pub got: Vec<Got>,
    pub missing: usize,
}

/// Everything shared by one system's games on the workers.
pub(super) struct Shared<'a> {
    pub opts: &'a EnrichOptions,
    pub system: &'static systems::System,
    pub keys: &'a crate::settings::Keys,
    /// Regions, best first (Settings).
    pub prefs: &'a [String],
    /// The language for text (Settings).
    pub language: &'static str,
    /// Video snaps are wanted (Settings).
    pub video: bool,
    /// Hosts and keyed sources that said "slow down": not asked again
    /// this run, by any worker.
    pub halted_hosts: &'a Mutex<HashSet<String>>,
    pub halted: &'a Mutex<super::ask::Sources>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn prepare(
    conn: &Connection,
    opts: &EnrichOptions,
    system: &'static systems::System,
    system_id: i64,
    lr_name: Option<&str>,
    game: &str,
    keys: &crate::settings::Keys,
    prefs: &[String],
    video: bool,
    (lbdb, tdb): (&Option<Connection>, Option<&Connection>),
) -> Result<GameIn, Error> {
    let lr_game = libretro_game(conn, system, system_id, game)?;
    // Another version's picture when this one's is missing, best region
    // first (a few: each is a request).
    let others = super::super::regions::other_versions(conn, system_id, game, prefs, 3)?;
    let mut input = GameIn {
        game: game.to_owned(),
        libretro: Vec::new(),
        missing: Vec::new(),
        launchbox: Vec::new(),
        eshop: Vec::new(),
        providers: Vec::new(),
        rom: None,
        year: None,
        serial: None,
        serials: crate::artsources::serials_for(conn, system, game)?,
        files: Vec::new(),
        errors: Vec::new(),
        cached: 0,
    };
    for &kind in opts.art.iter().filter(|k| video || **k != ArtKind::Video) {
        // A miss from before the sources learnt more counts as not asked.
        let (known, chosen): (Option<Option<String>>, bool) = conn
            .query_row(
                "SELECT path, chosen, checked_at < ?4 FROM art WHERE system_id = ?1 AND title = ?2 AND kind = ?3",
                params![system_id, game, kind.as_str(), ASK_AGAIN_SINCE],
                |r| {
                    let path: Option<String> = r.get(0)?;
                    let old: bool = r.get(2)?;
                    Ok(((path.is_some() || !old).then_some(path), r.get(1)?))
                },
            )
            .optional()?
            .unwrap_or((None, false));
        let still_there = matches!(&known, Some(Some(p)) if Path::new(p).exists());
        // One the owner picked stays, even when refreshing.
        if still_there && (!opts.refresh || chosen) {
            input.cached += 1;
            continue;
        }
        // libretro has no such kind, or didn't have this one before.
        match lr_name
            .and_then(|n| thumbnail_url(&opts.thumbnails_base, n, kind, &lr_game))
            .filter(|_| opts.refresh || !matches!(known, Some(None)))
        {
            Some(url) => {
                let mut urls = vec![url];
                urls.extend(
                    others.iter().filter_map(|o| {
                        lr_name.and_then(|n| thumbnail_url(&opts.thumbnails_base, n, kind, o))
                    }),
                );
                input.libretro.push((kind, urls));
            }
            None => input.missing.push(kind),
        }
    }
    let wants_art = !(input.libretro.is_empty() && input.missing.is_empty());
    if wants_art && let Some(index) = tdb {
        let found = super::super::titledb::listing(conn, index, system_id, game)?;
        input.eshop = found
            .map(|(t, _)| super::super::titledb::art(&t))
            .unwrap_or_default();
    }
    if wants_art && let Some(lb) = lbdb {
        match crate::extdb::launchbox_lookup(lb, system, game, &opts.launchbox_images) {
            Ok(Some(found)) => input.launchbox = found.images,
            Ok(None) => {}
            Err(e) => input.errors.push(format!("LaunchBox: {e}")),
        }
    }
    if input
        .missing
        .iter()
        .any(|k| crate::gamefile::kinds(system).contains(k))
        && (opts.refresh || !asked(conn, system_id, game, crate::gamefile::SOURCE)?)
    {
        input.files = crate::gamefile::files(conn, system_id, game)?;
    }
    for provider in Provider::available(keys, system) {
        let asked = asked(conn, system_id, game, provider.name())?;
        // One with text is asked once even when no picture is missing.
        if (!asked || opts.refresh) && (wants_art || provider.has_text()) {
            input.providers.push(provider);
        }
    }
    if input.providers.contains(&Provider::GameTdb) {
        let kinds: Vec<&str> = crate::artsources::gametdb_kinds().collect();
        input.serial = crate::artsources::serial_for(conn, system_id, game, &kinds)?;
        // GameTDB finds games only by serial: without one (none read
        // yet), it isn't asked, so it isn't stamped as asked either.
        if input.serial.is_none() {
            input.providers.retain(|p| *p != Provider::GameTdb);
        }
    }
    if !input.providers.is_empty() {
        input.rom = crate::artsources::rom_for(conn, system_id, game)?;
        input.year = crate::enrich::release_year(conn, system_id, game)?;
    }
    Ok(input)
}

/// Whether `source` was asked about the game (since it learnt more).
fn asked(conn: &Connection, system_id: i64, game: &str, source: &str) -> Result<bool, Error> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM art_lookup WHERE system_id = ?1 AND title = ?2 AND provider = ?3
           AND checked_at >= ?4)",
        params![system_id, game, source, ASK_AGAIN_SINCE],
        |r| r.get(0),
    )?)
}

/// The downloads for one game (no database), each kind from the first
/// source that has it: the free sources (the Arcade Database, GameTDB:
/// larger pictures than libretro's), libretro's thumbnails, the keyed
/// sources, then LaunchBox.
pub(super) fn fetch(sh: &Shared, input: GameIn) -> GameOut {
    let GameIn {
        game,
        libretro,
        missing,
        launchbox,
        eshop,
        providers,
        rom,
        year,
        serial,
        serials,
        files,
        errors,
        ..
    } = input;
    let mut got: Vec<Got> = errors.into_iter().map(Got::Error).collect();
    // Every kind not kept yet: libretro's, and those it can't give.
    let mut wanted: Vec<ArtKind> = libretro.iter().map(|(k, _)| *k).chain(missing).collect();
    let job = crate::artsources::Job {
        system: sh.system,
        title: &game,
        rom,
        prefs: sh.prefs,
        language: sh.language,
        year,
        serial,
        serials,
        video: sh.video,
    };
    // The IGDB token is cached for the whole process, so a session per
    // game is enough.
    let mut session = crate::artsources::Session::default();
    super::own::pictures(sh, &game, &files, &mut wanted, &mut got);
    let (free, keyed): (Vec<_>, Vec<_>) = providers.into_iter().partition(|p| p.is_free());
    for provider in free {
        super::ask::ask(sh, provider, &job, &mut wanted, &mut got, &mut session);
    }
    from_list(sh, &game, eshop, "titledb", &mut wanted, &mut got);
    'kinds: for (kind, urls) in libretro {
        if !wanted.contains(&kind) {
            continue;
        }
        for url in &urls {
            match image(url, sh.halted_hosts) {
                Ok(Some(data)) => {
                    if super::ask::keep(sh, &game, kind, &data, "libretro", url, &mut got) {
                        wanted.retain(|k| *k != kind);
                    }
                    continue 'kinds;
                }
                Ok(None) => {}
                // Not reached (offline, rate-limited): looked for again
                // next time, neither missing nor asked elsewhere now.
                Err(e) => {
                    got.push(Got::Error(e.to_string()));
                    wanted.retain(|k| *k != kind);
                    continue 'kinds;
                }
            }
        }
        got.push(Got::NotOnLibretro(kind));
    }
    for provider in keyed {
        super::ask::ask(sh, provider, &job, &mut wanted, &mut got, &mut session);
    }
    // LaunchBox last (downloaded by the user, published without a
    // licence): only what every other source left missing (house rule 10).
    from_list(sh, &game, launchbox, "launchbox", &mut wanted, &mut got);
    GameOut {
        game,
        got,
        // Few systems have video snaps anywhere: one not found isn't
        // counted as missing art.
        missing: wanted.iter().filter(|k| **k != ArtKind::Video).count(),
    }
}

/// Pictures a database listed (titledb's, LaunchBox's), each kind still
/// wanted from the first that downloads.
fn from_list(
    sh: &Shared,
    game: &str,
    list: Vec<ArtFound>,
    source: &str,
    wanted: &mut Vec<ArtKind>,
    got: &mut Vec<Got>,
) {
    for ArtFound { kind, url, .. } in list {
        if !wanted.contains(&kind) {
            continue;
        }
        match image(&url, sh.halted_hosts) {
            Ok(Some(data)) => {
                if super::ask::keep(sh, game, kind, &data, source, &url, got) {
                    wanted.retain(|k| *k != kind);
                }
            }
            Ok(None) => {}
            Err(e) => {
                let name = if source == "launchbox" {
                    "LaunchBox"
                } else {
                    source
                };
                got.push(Got::Error(format!("{name}: {e}")));
            }
        }
    }
}

/// Record what a worker found for a game.
pub(super) fn record_out(
    conn: &Connection,
    system_id: i64,
    out: &GameOut,
    report: &mut EnrichReport,
) -> Result<(), Error> {
    for g in &out.got {
        match g {
            Got::Saved {
                kind,
                path,
                source,
                url,
            } => {
                super::record(conn, system_id, &out.game, *kind, Some(path), source)?;
                super::record_url(conn, system_id, &out.game, *kind, url)?;
                report.art_saved += 1;
            }
            Got::NotOnLibretro(kind) => super::record(conn, system_id, &out.game, *kind, None, "libretro")?,
            Got::Asked(source) => {
                conn.execute(
                    concat!(
                        "INSERT INTO art_lookup (system_id, title, provider, checked_at)
                         VALUES (?1, ?2, ?3, ",
                        crate::db::now!(),
                        ")
                         ON CONFLICT(system_id, title, provider) DO UPDATE SET checked_at = excluded.checked_at"
                    ),
                    params![system_id, out.game, source],
                )?;
            }
            Got::Fields(provider, fields) => {
                put_fields(conn, system_id, &out.game, fields, provider.name())?;
            }
            Got::Error(e) => report.errors.push(e.clone()),
        }
    }
    report.art_missing += out.missing;
    Ok(())
}

/// Where a game's picture of `kind` is kept.
pub(super) fn art_path(
    opts: &EnrichOptions,
    system: &systems::System,
    game: &str,
    kind: ArtKind,
    ext: &str,
) -> PathBuf {
    opts.art_dir
        .clone()
        .unwrap_or_else(|| opts.cache_dir.join(crate::layout::LOOSE_ART_DIR))
        .join(system.key)
        .join(kind.as_str())
        .join(format!("{}.{ext}", super::cache_stem(game)))
}

/// A picture, unless its host rate-limited this run (any worker); one that
/// does now is added. `None`: not there, or not a picture.
pub(super) fn image(url: &str, mut halted: &Mutex<HashSet<String>>) -> Result<Option<Vec<u8>>, Error> {
    let r = super::halting(&fetch::Request::image(url), &mut halted)?;
    Ok(r.filter(|d| image_ext(d).is_some()))
}
