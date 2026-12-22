//! Chosen games as Steam entries of their own, beside romforge's: each
//! starts romforge fullscreen with `--play=<system>:<title>`, which starts
//! the game at once and quits romforge when the game ends, so Steam goes
//! back to its library. The games are the ones marked for Steam
//! (`user_games`, key `steam`); [`sync`] makes Steam's list match them:
//! new ones added with the game's own art, ones no longer marked taken
//! out, every other shortcut kept as it is. As with romforge's own
//! shortcut, nothing is written while Steam runs.

use std::path::{Path, PathBuf};

use super::vdf::{self, Map, Value};
use super::{Start, app_id, entries, grid, load, quoted, refuse_while_running, running, save, shortcuts_of};
use crate::Error;

/// The tag of a game's shortcut: how romforge finds the ones it made.
pub const GAME_TAG: &str = "romforge-game";
/// The argument a game's shortcut adds.
pub const PLAY: &str = "--play=";

/// A game to have in Steam.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SteamGame {
    /// The system's key and the game's title: what `--play` names.
    pub system: String,
    pub title: String,
    /// Its name in Steam's library.
    pub name: String,
    /// Steam's four pictures, where the game has them: the box (portrait
    /// and wide), the background and the logo.
    pub boxart: Option<PathBuf>,
    pub hero: Option<PathBuf>,
    pub logo: Option<PathBuf>,
}

/// What [`sync`] did, or [`plan`] would do (names as Steam shows them).
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize)]
pub struct GamesPlan {
    pub shortcuts: PathBuf,
    pub add: Vec<String>,
    pub keep: Vec<String>,
    pub remove: Vec<String>,
    /// Other shortcuts, kept as they are.
    pub others: usize,
}

/// `--play=snes:Chrono%20Trigger`: no spaces or quotes, so it survives
/// Steam's launch options, desktop launchers and shells alike.
pub fn play_arg(system: &str, title: &str) -> String {
    let enc = |s: &str| {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-' => (b as char).to_string(),
                _ => format!("%{b:02X}"),
            })
            .collect::<String>()
    };
    format!("{PLAY}{}:{}", enc(system), enc(title))
}

/// The system key and title a `--play=` argument names.
pub fn parse_play(arg: &str) -> Option<(String, String)> {
    let dec = |s: &str| {
        let (mut out, mut bytes) = (Vec::new(), s.bytes());
        while let Some(b) = bytes.next() {
            if b == b'%' {
                let hex = [bytes.next()?, bytes.next()?];
                out.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
            } else {
                out.push(b);
            }
        }
        String::from_utf8(out).ok()
    };
    let (system, title) = arg.strip_prefix(PLAY)?.split_once(':')?;
    Some((dec(system)?, dec(title)?)).filter(|(s, t)| !s.is_empty() && !t.is_empty())
}

fn is_game(e: &Map) -> bool {
    matches!(vdf::get(e, "tags"), Some(Value::Map(t)) if t.iter().any(|(_, v)| *v == Value::Str(GAME_TAG.into())))
}

/// A game's shortcut: `Exe` as romforge's own, its launch options ending
/// in the game.
fn entry(start: &Start, g: &SteamGame, icon: &str) -> Map {
    let exe = quoted(&start.exe);
    let int = |k: &str, v: u32| (k.to_owned(), Value::Int(v));
    let s = |k: &str, v: &str| (k.to_owned(), Value::Str(v.to_owned()));
    vec![
        int("appid", app_id(&exe, &g.name)),
        s("AppName", &g.name),
        s("Exe", &exe),
        s("StartDir", &start.exe.parent().map(quoted).unwrap_or_default()),
        s("icon", icon),
        s("ShortcutPath", ""),
        s(
            "LaunchOptions",
            &format!("{} {}", start.args, play_arg(&g.system, &g.title)),
        ),
        int("IsHidden", 0),
        int("AllowDesktopConfig", 1),
        int("AllowOverlay", 1),
        int("openvr", 0),
        int("Devkit", 0),
        s("DevkitGameID", ""),
        int("DevkitOverrideAppID", 0),
        int("LastPlayTime", 0),
        (
            "tags".into(),
            Value::Map(vec![("0".into(), Value::Str(GAME_TAG.into()))]),
        ),
    ]
}

/// A game's pictures in Steam's grid folder: (what follows the id, from).
fn art(g: &SteamGame) -> Vec<(&'static str, &Path)> {
    let mut out = Vec::new();
    if let Some(b) = &g.boxart {
        out.extend([("p", b.as_path()), ("", b.as_path())]);
    }
    if let Some(h) = &g.hero {
        out.push(("_hero", h.as_path()));
    }
    if let Some(l) = &g.logo {
        out.push(("_logo", l.as_path()));
    }
    out
}

/// The grid files of shortcut `id`, whatever kind of picture each is.
fn art_of(grid: &Path, id: u32) -> Vec<PathBuf> {
    let names: Vec<String> = ["p", "", "_hero", "_logo"]
        .iter()
        .map(|s| format!("{id}{s}."))
        .collect();
    std::fs::read_dir(grid)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            names.iter().any(|n| {
                name.strip_prefix(n.as_str())
                    .is_some_and(|ext| !ext.contains('.'))
            })
        })
        .collect()
}

fn same(a: &Map, b: &Map) -> bool {
    ["appid", "Exe", "LaunchOptions"]
        .iter()
        .all(|k| vdf::get(a, k) == vdf::get(b, k))
}

/// What making Steam's list match `games` would change (nothing is written).
pub fn plan(root: &Path, account: &str, start: &Start, games: &[SteamGame]) -> Result<GamesPlan, Error> {
    Ok(work(root, account, start, games)?.0)
}

type Work = (GamesPlan, Map, Vec<Map>, Vec<u32>);

/// The plan, the file's top, its entries as they should be, and the ids
/// of the shortcuts that go.
fn work(root: &Path, account: &str, start: &Start, games: &[SteamGame]) -> Result<Work, Error> {
    if !root.join("userdata").join(account).is_dir() {
        return Err(Error::Settings(format!(
            "no Steam user {account} in {}",
            root.display()
        )));
    }
    let shortcuts = shortcuts_of(root, account);
    let top = load(&shortcuts)?;
    let old = entries(&top);
    let wanted: Vec<Map> = games.iter().map(|g| entry(start, g, "")).collect();
    let mut p = GamesPlan {
        shortcuts,
        others: old.iter().filter(|e| !is_game(e)).count(),
        ..GamesPlan::default()
    };
    let name = |e: &Map| vdf::get_str(e, "AppName").unwrap_or_default().to_owned();
    let (mut out, mut gone) = (Vec::new(), Vec::new());
    for e in old {
        if !is_game(&e) {
            out.push(e);
        } else if wanted.iter().any(|w| same(w, &e)) {
            // As it is: Steam's own notes on it (last played) stay.
            p.keep.push(name(&e));
            out.push(e);
        } else {
            p.remove.push(name(&e));
            if let Some(Value::Int(id)) = vdf::get(&e, "appid") {
                gone.push(*id);
            }
        }
    }
    for w in wanted {
        if !out.iter().any(|e| is_game(e) && same(&w, e)) {
            p.add.push(name(&w));
            gone.retain(|id| Some(&Value::Int(*id)) != vdf::get(&w, "appid"));
            out.push(w);
        }
    }
    Ok((p, top, out, gone))
}

/// Make Steam's list match `games`.
pub fn sync(root: &Path, account: &str, start: &Start, games: &[SteamGame]) -> Result<GamesPlan, Error> {
    sync_unless(root, account, start, games, running())
}

pub(super) fn sync_unless(
    root: &Path,
    account: &str,
    start: &Start,
    games: &[SteamGame],
    busy: bool,
) -> Result<GamesPlan, Error> {
    refuse_while_running(busy)?;
    let (p, top, out, gone) = work(root, account, start, games)?;
    if p.add.is_empty() && p.remove.is_empty() {
        return Ok(p);
    }
    let g = grid(root, account);
    std::fs::create_dir_all(&g)?;
    for id in gone {
        for f in art_of(&g, id) {
            let _ = std::fs::remove_file(f);
        }
    }
    let exe = quoted(&start.exe);
    for game in games.iter().filter(|x| p.add.contains(&x.name)) {
        let id = app_id(&exe, &game.name);
        for (suffix, from) in art(game) {
            let ext = from.extension().and_then(|e| e.to_str()).unwrap_or("png");
            // A picture that can't be copied leaves Steam's blank tile.
            let _ = std::fs::copy(from, g.join(format!("{id}{suffix}.{ext}")));
        }
    }
    save(&p.shortcuts, top, out)?;
    Ok(p)
}

/// How many of romforge's game shortcuts `account` has.
pub fn count(root: &Path, account: &str) -> usize {
    load(&shortcuts_of(root, account)).map_or(0, |top| entries(&top).iter().filter(|e| is_game(e)).count())
}

#[cfg(test)]
mod tests;
