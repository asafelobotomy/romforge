//! Stage 2, step 7: romforge in Steam, as one non-Steam shortcut (the way
//! in on a Steam Deck, and in Big Picture), started in the fullscreen mode,
//! with romforge's own art and a Steam Input template for the Deck. Games
//! are picked inside romforge, which starts the emulators as its children
//! (gamescope loses windows that are handed off).
//!
//! Formats as Steam writes them, checked in Steam ROM Manager's, BoilR's
//! and EmuDeck's code: `userdata/<account>/config/shortcuts.vdf` (binary
//! VDF, [`vdf`]), the shortcut's id `crc32(Exe + AppName) | 0x80000000`,
//! art in `config/grid/` by that id, templates in
//! `controller_base/templates/`. Steam rewrites `shortcuts.vdf` when it
//! closes, so nothing is written while it runs. Every write is planned
//! first ([`plan`], the dry run) and `shortcuts.vdf` is backed up.

use std::path::{Path, PathBuf};

use crate::Error;

pub mod apps;
pub mod find;
mod remove;
mod start;
pub mod template;
pub mod vdf;
pub use remove::remove;
#[cfg(test)]
use remove::remove_unless;
use remove::{remove_art, shortcuts_of};

pub use find::{User, roots, running, users};
pub use start::{Start, this_start};
use vdf::{Map, Value};

/// The shortcut's name in Steam's library.
pub const APP_NAME: &str = "romforge";
/// Its tag: with [`APP_NAME`], it finds the shortcut again (whatever its
/// Exe has become). Neither alone: a user's own collection may be called
/// "romforge" too.
const TAG: &str = "romforge";
/// The backup of `shortcuts.vdf` from before romforge last changed it.
pub const BACKUP: &str = "shortcuts.vdf.romforge-backup";
/// The file as it was before romforge first changed it, kept for good:
/// [`BACKUP`] is replaced at each change.
pub const ORIGINAL: &str = "shortcuts.vdf.romforge-original";

/// romforge's art for Steam: (grid file after the id, bytes).
const ART: &[(&str, &[u8])] = &[
    ("p.png", include_bytes!("../assets/steam/capsule.png")),
    (".png", include_bytes!("../assets/steam/wide.png")),
    ("_hero.png", include_bytes!("../assets/steam/hero.png")),
    ("_logo.png", include_bytes!("../assets/steam/logo.png")),
    ("_icon.png", include_bytes!("../assets/steam/icon.png")),
];

/// A shortcut's id, from its `Exe` (as stored, quotes and all) and name.
pub fn app_id(exe: &str, name: &str) -> u32 {
    let mut h = crc32fast::Hasher::new();
    h.update(exe.as_bytes());
    h.update(name.as_bytes());
    h.finalize() | 0x8000_0000
}

/// What [`apply`] would do.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SteamPlan {
    pub root: PathBuf,
    pub account: String,
    pub shortcuts: PathBuf,
    /// `Exe` as Steam keeps it (quoted).
    pub exe: String,
    pub launch_options: String,
    pub app_id: u32,
    /// A romforge shortcut is there already (it is replaced).
    pub replaces: bool,
    /// Other shortcuts, kept as they are.
    pub others: usize,
    /// Every file written.
    pub files: Vec<PathBuf>,
    /// Something that won't work as it should from this install.
    pub warning: Option<String>,
}

fn quoted(p: &Path) -> String {
    format!("\"{}\"", p.display())
}

fn grid(root: &Path, account: &str) -> PathBuf {
    root.join("userdata").join(account).join("config/grid")
}

fn template_path(root: &Path) -> PathBuf {
    root.join("controller_base/templates").join(template::FILE)
}

/// The shortcuts in `path` (none if the file isn't there yet).
fn load(path: &Path) -> Result<Map, Error> {
    match std::fs::read(path) {
        Ok(b) => vdf::read(&b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Ok(vec![("shortcuts".into(), Value::Map(Vec::new()))])
        }
        Err(e) => Err(e.into()),
    }
}

fn entries(top: &Map) -> Vec<Map> {
    match vdf::get(top, "shortcuts") {
        Some(Value::Map(m)) => m
            .iter()
            .filter_map(|(_, v)| match v {
                Value::Map(e) => Some(e.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// A shortcut romforge made: its name and its tag.
fn is_ours(e: &Map) -> bool {
    let tagged = matches!(vdf::get(e, "tags"), Some(Value::Map(t)) if t.iter().any(|(_, v)| *v == Value::Str(TAG.into())));
    tagged && vdf::get_str(e, "AppName") == Some(APP_NAME)
}

/// romforge's shortcut among `all`, if there is one; more than one is
/// refused (romforge can't tell which to change).
fn ours(all: &[Map], account: &str) -> Result<Option<Map>, Error> {
    let mut found = all.iter().filter(|e| is_ours(e));
    let first = found.next().cloned();
    if found.next().is_some() {
        return Err(Error::Settings(format!(
            "Steam user {account} has more than one shortcut named {APP_NAME} with the {TAG} tag: \
             take out all but one in Steam, then try again"
        )));
    }
    Ok(first)
}

/// The Steam to use and the account in it: `user` (an account number or
/// a name, as `users` gives them), else the most recent one.
pub fn resolve(user: Option<&str>) -> Result<(PathBuf, String), Error> {
    let root = roots()
        .into_iter()
        .next()
        .ok_or_else(|| Error::Settings("Steam isn't installed here (no Steam folder found)".into()))?;
    let users = users(&root);
    let account = match user {
        Some(u) => users
            .iter()
            .find(|x| x.account == u || x.name == u)
            .map(|x| x.account.clone())
            .ok_or_else(|| Error::Settings(format!("no Steam user {u:?} here")))?,
        None => users
            .first()
            .map(|u| u.account.clone())
            .ok_or_else(|| Error::Settings("no Steam user has signed in here yet".into()))?,
    };
    Ok((root, account))
}

/// What a Flatpak romforge can't do in Steam's Game Mode, said before it
/// is added and in Settings.
pub const FLATPAK_GAME_MODE: &str = "romforge is a Flatpak here: it starts emulators outside its sandbox, \
     and Steam's Game Mode may not show their windows (they aren't part of the game Steam started). \
     On a Steam Deck, use romforge's AppImage for Game Mode.";

/// What adding romforge to the Steam in `root` for `account` would write
/// (nothing is written), the shortcut starting `exe --fullscreen`.
pub fn plan(root: &Path, account: &str, exe: &Path) -> Result<SteamPlan, Error> {
    plan_start(root, account, &Start::app(exe))
}

/// As [`plan`], the shortcut starting `start`.
pub fn plan_start(root: &Path, account: &str, start: &Start) -> Result<SteamPlan, Error> {
    let exe = start.exe.as_path();
    let shortcuts = shortcuts_of(root, account);
    if !root.join("userdata").join(account).is_dir() {
        return Err(Error::Settings(format!(
            "no Steam user {account} in {}",
            root.display()
        )));
    }
    let exe_q = quoted(exe);
    let id = app_id(&exe_q, APP_NAME);
    let all = entries(&load(&shortcuts)?);
    let replaces = ours(&all, account)?.is_some();
    let g = grid(root, account);
    let mut files = vec![shortcuts.clone()];
    files.extend(ART.iter().map(|(suffix, _)| g.join(format!("{id}{suffix}"))));
    files.push(template_path(root));
    Ok(SteamPlan {
        root: root.to_path_buf(),
        account: account.to_owned(),
        others: all.iter().filter(|e| !is_ours(e)).count(),
        shortcuts,
        exe: exe_q,
        launch_options: start.args.clone(),
        warning: start.flatpak.then(|| FLATPAK_GAME_MODE.to_owned()),
        app_id: id,
        replaces,
        files,
    })
}

fn refuse_while_running(busy: bool) -> Result<(), Error> {
    if busy {
        return Err(Error::Settings(
            "Steam is running: close it first (it rewrites its list of shortcuts when it closes)".into(),
        ));
    }
    Ok(())
}

/// Rewrite `shortcuts.vdf` with `entries` (renumbered), backing it up.
fn save(path: &Path, top: Map, entries: Vec<Map>) -> Result<(), Error> {
    if path.is_file() {
        let original = path.with_file_name(ORIGINAL);
        if !original.exists() {
            std::fs::copy(path, &original)?;
        }
        std::fs::copy(path, path.with_file_name(BACKUP))?;
    }
    let numbered: Map = entries
        .into_iter()
        .enumerate()
        .map(|(i, e)| (i.to_string(), Value::Map(e)))
        .collect();
    let mut top = top;
    match top.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case("shortcuts")) {
        Some((_, v)) => *v = Value::Map(numbered),
        None => top.push(("shortcuts".into(), Value::Map(numbered))),
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    crate::atomic::write(path, &vdf::write(&top))?;
    Ok(())
}

/// Do `p`: romforge's shortcut added (or put in place of its old one),
/// every other shortcut kept as it was, the art and the template written.
pub fn apply(p: &SteamPlan) -> Result<(), Error> {
    apply_unless(p, running())
}

fn apply_unless(p: &SteamPlan, busy: bool) -> Result<(), Error> {
    refuse_while_running(busy)?;
    let exe_path = p.exe.trim_matches('"');
    let start_dir = Path::new(exe_path).parent().map(quoted).unwrap_or_default();
    let top = load(&p.shortcuts)?;
    let old = entries(&top);
    let before = ours(&old, &p.account)?;
    let g = grid(&p.root, &p.account);
    let icon = g.join(format!("{}_icon.png", p.app_id));
    let int = |k: &str, v: u32| (k.to_owned(), Value::Int(v));
    let s = |k: &str, v: &str| (k.to_owned(), Value::Str(v.to_owned()));
    let mine: Map = vec![
        int("appid", p.app_id),
        s("AppName", APP_NAME),
        s("Exe", &p.exe),
        s("StartDir", &start_dir),
        s("icon", &icon.display().to_string()),
        s("ShortcutPath", ""),
        s("LaunchOptions", &p.launch_options),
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
            Value::Map(vec![("0".into(), Value::Str(TAG.into()))]),
        ),
    ];
    // Ours goes where the old one was, else at the end.
    let mut out = Vec::new();
    let mut placed = false;
    for e in old {
        if is_ours(&e) {
            if !placed {
                out.push(mine.clone());
                placed = true;
            }
        } else {
            out.push(e);
        }
    }
    if !placed {
        out.push(mine);
    }
    std::fs::create_dir_all(&g)?;
    for (suffix, bytes) in ART {
        crate::atomic::write(&g.join(format!("{}{suffix}", p.app_id)), bytes)?;
    }
    // A new Exe is a new id: the old id's art goes.
    if let Some(Value::Int(id)) = before.as_ref().and_then(|e| vdf::get(e, "appid"))
        && *id != p.app_id
    {
        remove_art(&g, *id);
    }
    let t = template_path(&p.root);
    if let Some(dir) = t.parent() {
        std::fs::create_dir_all(dir)?;
    }
    crate::atomic::write(&t, template::text().as_bytes())?;
    save(&p.shortcuts, top, out)
}

/// Steam on this computer, as Settings shows it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Status {
    pub root: Option<PathBuf>,
    pub users: Vec<User>,
    pub running: bool,
    /// Accounts with romforge in their library, and the Exe each starts.
    pub added: Vec<(String, String)>,
    /// What a shortcut would start now.
    pub exe: Option<PathBuf>,
    /// romforge runs as a Flatpak ([`FLATPAK_GAME_MODE`]).
    pub flatpak: bool,
}

pub fn status() -> Status {
    let root = roots().into_iter().next();
    let users = root.as_deref().map(users).unwrap_or_default();
    let added = root
        .as_deref()
        .map(|r| {
            users
                .iter()
                .filter_map(|u| {
                    let all = entries(&load(&shortcuts_of(r, &u.account)).ok()?);
                    let e = all.into_iter().find(is_ours)?;
                    Some((
                        u.account.clone(),
                        vdf::get_str(&e, "Exe").unwrap_or_default().to_owned(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let start = this_start().ok();
    Status {
        root,
        users,
        running: running(),
        added,
        exe: start.as_ref().map(|s| s.exe.clone()),
        flatpak: start.is_some_and(|s| s.flatpak),
    }
}

#[cfg(test)]
mod tests;
