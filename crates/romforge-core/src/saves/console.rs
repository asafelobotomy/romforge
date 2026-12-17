//! Milestone 27, stage 3: each console's own view of its saves, read from
//! the save files (titles, icons and banners are the user's own data; the
//! frame around them on the page is romforge's). One module per format
//! (rule 11): [`ps1`] memory cards, [`gc`] GameCube GCI folders and raw
//! cards, [`sfo`] PSP and PS3 save folders, [`wii`] Wii save banners.
//! Changing them (copy, delete, export, import) is [`super::edit`]'s.

use std::path::{Path, PathBuf};

pub mod gc;
pub mod n64;
pub mod pixels;
pub mod ps1;
pub mod ps2;
pub mod saturn;
pub mod scummvm;
pub mod sfo;
pub mod text;
pub mod title_meta;
pub mod titles;
pub mod vmu;
pub mod wii;

/// Which console's screen a system's saves are drawn as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Look {
    /// The Memory Card screen: two cards of 15 blocks.
    Ps1,
    /// The memory card screen: banners, icons and comments.
    GameCube,
    /// The XMB's Saved Data list (PSP and PS3).
    SavedData,
    /// Data Management's grid of banners.
    Wii,
    /// The Browser: each save on its background colours.
    Ps2,
    /// The VMU file manager: each file's animated icon and descriptions.
    Vmu,
    /// A text list (N64 Controller Paks, Saturn backup memory), as their
    /// managers were.
    Notes,
    /// The 3DS and Wii U data managers: each game's icon and name.
    Titles,
    /// ScummVM's Load dialog: each game's slots, with screenshots.
    Slots,
}

/// A save's animated icon: its frames as PNG data URLs, and how long each
/// shows.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize)]
pub struct Icon {
    pub frames: Vec<String>,
    pub ms: Vec<u32>,
}

/// One save as the console showed it.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize)]
pub struct Entry {
    /// What a change names it by: a PS1 save's first block, a GCI's or a
    /// save folder's name.
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub detail: String,
    /// Its serial or game code, as written.
    pub serial: Option<String>,
    /// The game it belongs to, matched by serial only (rule 8).
    pub game: Option<String>,
    /// That game's library row, when exactly one row has its title.
    pub row: Option<String>,
    /// Blocks it takes (PS1, GameCube); 0 where a console counted none.
    pub blocks: u16,
    /// Its first block on a PS1 card (its place in the 3 × 5 grid).
    pub slot: u16,
    /// Every block it takes on a PS1 card, first block first.
    pub places: Vec<u16>,
    pub size: u64,
    /// Seconds since 1970 (0 when unknown).
    pub modified: u64,
    pub icon: Icon,
    /// A banner (GameCube 96 × 32, Wii 192 × 64), a data URL.
    pub banner: Option<String>,
    /// The PS2 Browser's background behind it: top left, top right,
    /// bottom left, bottom right (`#rrggbb`).
    pub colours: Vec<String>,
    /// A background picture file (PSP and PS3's `PIC1.PNG`).
    pub picture: Option<PathBuf>,
    pub path: PathBuf,
}

/// A card or a folder of saves.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize)]
pub struct Card {
    /// Its name as shown (`Shared card 1`, `USA`, `Memory Stick`).
    pub name: String,
    pub path: PathBuf,
    /// Copies, deletes and imports may change it: it is in `Saves/` and
    /// in a format romforge writes.
    pub editable: bool,
    /// Why it can't be changed, or what to know about it.
    pub note: Option<String>,
    /// Its blocks, and how many are free (0 where a console counted none).
    pub blocks: u16,
    pub free: u16,
    pub entries: Vec<Entry>,
}

/// One system's saves in its console's view.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ConsoleSaves {
    pub look: Look,
    pub system: String,
    pub cards: Vec<Card>,
}

/// Seconds since 1970 of a file's modification.
pub(crate) fn mtime(p: &Path) -> u64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

/// The entries of `dir`, sorted by name; none when unreadable.
pub(crate) fn sorted(dir: &Path) -> Vec<std::fs::DirEntry> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .map(|r| r.filter_map(Result::ok).collect())
        .unwrap_or_default();
    v.sort_by_key(|e| e.file_name());
    v
}

/// Folders of a system's `Saves/` folder that hold no cards.
fn skipped(name: &std::ffi::OsStr) -> bool {
    name == "backup" || name == super::states::STATES || crate::layout::is_part(&name.to_string_lossy())
}

/// The PlayStation cards in `dir` (a system's `Saves/` folder), any
/// folder below it too.
pub fn ps1_cards(dir: &Path) -> Vec<Card> {
    let mut out = Vec::new();
    ps1_cards_in(dir, dir, &mut out);
    out
}

fn ps1_cards_in(root: &Path, dir: &Path, out: &mut Vec<Card>) {
    for e in sorted(dir) {
        let p = e.path();
        if p.is_dir() {
            if !skipped(&e.file_name()) {
                ps1_cards_in(root, &p, out);
            }
            continue;
        }
        let Ok(meta) = e.metadata() else { continue };
        let len = meta.len() as usize;
        if ![ps1::CARD, ps1::CARD + 64, ps1::CARD + 3904].contains(&len) {
            continue;
        }
        let Ok(bytes) = std::fs::read(&p) else { continue };
        let Some(card) = ps1::Card::read(&bytes) else {
            continue;
        };
        out.push(ps1_card(root, &p, &card));
    }
}

/// The PlayStation 2 cards in `dir` (`Saves/PlayStation 2/`): each file
/// that opens with the card's magic and is its size.
pub fn ps2_cards(dir: &Path) -> Vec<Card> {
    let mut out = Vec::new();
    for e in sorted(dir) {
        let p = e.path();
        if !p.is_file() {
            continue;
        }
        let mut head = [0u8; 28];
        let opened = std::fs::File::open(&p).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head));
        if opened.is_err() || head != ps2::MAGIC {
            continue;
        }
        if let Ok(bytes) = std::fs::read(&p)
            && let Some(card) = ps2::Card::read(bytes)
        {
            out.push(ps2::card(dir, &p, &card));
        }
    }
    out
}

/// A PS1 card as the page shows it.
pub fn ps1_card(root: &Path, path: &Path, card: &ps1::Card) -> Card {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let modified = mtime(path);
    let entries = card
        .saves()
        .into_iter()
        .map(|s| Entry {
            id: s.first().to_string(),
            serial: crate::saves::index::serial_in(&s.name),
            subtitle: s.name.clone(),
            title: if s.title.is_empty() {
                s.name.clone()
            } else {
                s.title.clone()
            },
            blocks: s.blocks.len() as u16,
            slot: s.first() as u16,
            places: s.blocks.iter().map(|&b| b as u16).collect(),
            size: (s.blocks.len() * ps1::BLOCK) as u64,
            modified,
            icon: Icon {
                frames: s.icon.iter().filter_map(pixels::Rgba::data_url).collect(),
                // The BIOS shows each frame for about a sixth of a second.
                ms: vec![160; s.icon.len()],
            },
            path: path.to_path_buf(),
            ..Entry::default()
        })
        .collect();
    Card {
        name: rel.to_string_lossy().into_owned(),
        path: path.to_path_buf(),
        editable: card.prefix == 0,
        note: (card.prefix != 0)
            .then(|| "A DexDrive or VGS card: shown, not changed. Copy its saves to a raw card.".into()),
        blocks: ps1::SLOTS as u16,
        free: card.free().len() as u16,
        entries,
    }
}

/// The console view a system's saves have, by its key.
pub fn look_of(system: &str) -> Option<Look> {
    use crate::systems::key;
    let s = system;
    let is = |k: &str| s.eq_ignore_ascii_case(k);
    if is(key!("PlayStation")) {
        Some(Look::Ps1)
    } else if is(key!("PlayStation 2")) {
        Some(Look::Ps2)
    } else if is(key!("GameCube")) {
        Some(Look::GameCube)
    } else if is(key!("PSP")) || is(key!("PlayStation 3")) {
        Some(Look::SavedData)
    } else if is(key!("Wii")) {
        Some(Look::Wii)
    } else if is(key!("Dreamcast")) {
        Some(Look::Vmu)
    } else if is(key!("N64")) || is(key!("Saturn")) {
        Some(Look::Notes)
    } else if is(key!("Nintendo 3DS")) || is(key!("Wii U")) {
        Some(Look::Titles)
    } else if is(key!("ScummVM")) {
        Some(Look::Slots)
    } else {
        None
    }
}
