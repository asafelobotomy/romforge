//! Milestone 27, stage 4: copy, delete, export and import saves on the
//! consoles' own views ([`super::console`]): a PS1 save between cards (the
//! Memory Card screen's Copy), a GameCube save between GCI folders or out
//! of a raw card, deleting one (a PS1 save's blocks marked deleted as the
//! BIOS does, a GCI or a PSP save folder to the trash), exporting one
//! (`.mcs`, `.gci`, `.psu`, a folder as a zip) and importing one (`.mcs` onto a
//! card, `.gci` into a folder).
//!
//! Rule 6's guardrails, though saves aren't ROMs: [`plan`] first (nothing
//! written), and only cards and folders inside `Saves/` change. A card is
//! rewritten only after the new one, written beside it, reads back the
//! same; the one it replaces, and anything deleted, goes to the trash;
//! every change is journaled (`save_edits`) for [`journal::undo`]. The
//! caller refuses while an emulator of the system runs.

use std::path::{Path, PathBuf};

use super::console::gc::{Gci, raw::Raw};
use super::console::{ps1, ps2, sorted};

pub mod journal;

/// A change asked for.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Action {
    /// Copy save `id` of card `from` onto card `to`.
    Copy { from: PathBuf, id: String, to: PathBuf },
    /// Delete save `id` of `card`.
    Delete { card: PathBuf, id: String },
    /// Put the save in `file` (`.mcs`, `.gci`) onto `card`.
    Import { file: PathBuf, card: PathBuf },
}

/// What a change does to the disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// `target` written with `bytes`; the file there now (if any) to the
    /// trash.
    Write { target: PathBuf, bytes: Vec<u8> },
    /// `target` (a file or a folder) to the trash.
    Remove { target: PathBuf },
}

impl Change {
    pub fn target(&self) -> &Path {
        match self {
            Change::Write { target, .. } | Change::Remove { target } => target,
        }
    }
}

/// What a change would do, said in a line, or why it can't be done.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize)]
pub struct EditPlan {
    pub says: String,
    /// The card or file it changes.
    pub target: PathBuf,
    pub problem: Option<String>,
}

/// Whether `p` is inside `saves` (`Saves/`), by its components: changes
/// stay there.
fn inside(saves: &Path, p: &Path) -> bool {
    p.starts_with(saves)
        && p != saves
        && !p
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
}

fn read_ps1(p: &Path) -> Result<(Vec<u8>, ps1::Card), String> {
    let bytes = std::fs::read(p).map_err(|e| format!("can't read {}: {e}", p.display()))?;
    let card =
        ps1::Card::read(&bytes).ok_or_else(|| format!("{} is not a PlayStation memory card", p.display()))?;
    Ok((bytes, card))
}

fn slot(id: &str) -> Result<usize, String> {
    id.parse().map_err(|_| format!("no save {id:?} on the card"))
}

/// A GCI's file in a folder card (a name, never a path).
fn gci_in(dir: &Path, id: &str) -> Result<PathBuf, String> {
    if id.contains('/')
        || id.contains('\\')
        || id.starts_with('.')
        || !id.to_ascii_lowercase().ends_with(".gci")
    {
        return Err(format!("no save {id:?} in the folder"));
    }
    Ok(dir.join(id))
}

/// The save `id` of a GameCube card (a GCI folder or a raw card) as its
/// `.gci` file's bytes.
fn gc_save(card: &Path, id: &str) -> Result<Vec<u8>, String> {
    if card.is_dir() {
        let p = gci_in(card, id)?;
        let bytes = std::fs::read(&p).map_err(|e| format!("can't read {}: {e}", p.display()))?;
        Gci::read(&bytes).ok_or("not a GameCube save (.gci)")?;
        return Ok(bytes);
    }
    let bytes = std::fs::read(card).map_err(|e| format!("can't read {}: {e}", card.display()))?;
    let raw = Raw::read(&bytes).ok_or("not a GameCube memory card")?;
    let i: usize = id.parse().map_err(|_| format!("no save {id:?} on the card"))?;
    raw.gci(i)
        .map(|g| g.file())
        .ok_or_else(|| format!("no save {id:?} on the card"))
}

/// Putting the GCI `bytes` into folder `dir`: refused when a save with the
/// same game and name is there (Dolphin would load only one).
fn gci_into(dir: &Path, bytes: &[u8]) -> Result<Change, String> {
    let gci = Gci::read(bytes).ok_or("not a GameCube save (.gci)")?;
    for e in sorted(dir) {
        if let Ok(other) = std::fs::read(e.path())
            && let Some(o) = Gci::read(&other)
            && o.key() == gci.key()
        {
            return Err(format!(
                "the same save is in the folder already ({})",
                e.file_name().to_string_lossy()
            ));
        }
    }
    let target = dir.join(gci.dolphin_name());
    if target.exists() {
        return Err(format!("{} is in the folder already", gci.dolphin_name()));
    }
    Ok(Change::Write {
        target,
        bytes: bytes.to_vec(),
    })
}

/// The change `action` makes, and a line saying it; `saves` is `Saves/`.
pub fn prepare(saves: &Path, action: &Action) -> Result<(Change, String), String> {
    let target = match action {
        Action::Copy { to, .. } => to,
        Action::Delete { card, .. } | Action::Import { card, .. } => card,
    };
    if !inside(saves, target) {
        return Err("only cards and folders in RomForge's Saves folder are changed".into());
    }
    match action {
        Action::Copy { from, id, to } if to.is_dir() => {
            let bytes = gc_save(from, id)?;
            let change = gci_into(to, &bytes)?;
            Ok((change, format!("Copy the save to {}", name(to))))
        }
        Action::Copy { from, id, to } => {
            let (_, source) = read_ps1(from)?;
            let (bytes, card) = read_ps1(to)?;
            editable(&card)?;
            let (new, _) = card.copy_from(&source, slot(id)?)?;
            Ok((
                write(to, new.to_file(&bytes)),
                format!("Copy the save to {}", name(to)),
            ))
        }
        Action::Delete { card, id } if card.is_dir() => {
            let p = if id.to_ascii_lowercase().ends_with(".gci") {
                gci_in(card, id)?
            } else if id.contains('/') || id.starts_with('.') || id.is_empty() {
                return Err(format!("no save {id:?} in the folder"));
            } else {
                card.join(id)
            };
            if !p.exists() {
                return Err(format!("no save {id:?} in the folder"));
            }
            Ok((
                Change::Remove { target: p },
                format!("Delete {id} (to the trash)"),
            ))
        }
        Action::Delete { card, id } => {
            let (bytes, c) = read_ps1(card)?;
            editable(&c)?;
            let new = c.delete(slot(id)?)?;
            Ok((
                write(card, new.to_file(&bytes)),
                format!("Delete the save from {}", name(card)),
            ))
        }
        Action::Import { file, card } => {
            let bytes = std::fs::read(file).map_err(|e| format!("can't read {}: {e}", file.display()))?;
            if card.is_dir() {
                return Ok((
                    gci_into(card, &bytes)?,
                    format!("Put {} into {}", name(file), name(card)),
                ));
            }
            let (old, c) = read_ps1(card)?;
            editable(&c)?;
            let (new, _) = c.import(&bytes)?;
            Ok((
                write(card, new.to_file(&old)),
                format!("Put {} onto {}", name(file), name(card)),
            ))
        }
    }
}

fn write(target: &Path, bytes: Vec<u8>) -> Change {
    Change::Write {
        target: target.to_path_buf(),
        bytes,
    }
}

fn editable(card: &ps1::Card) -> Result<(), String> {
    if card.prefix != 0 {
        return Err("a DexDrive or VGS card is only read: copy its saves to a raw card".into());
    }
    Ok(())
}

fn name(p: &Path) -> String {
    p.file_name()
        .map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// What `action` would do.
pub fn plan(saves: &Path, action: &Action) -> EditPlan {
    match prepare(saves, action) {
        Ok((change, says)) => EditPlan {
            says,
            target: change.target().to_path_buf(),
            problem: None,
        },
        Err(why) => EditPlan {
            problem: Some(why),
            ..EditPlan::default()
        },
    }
}

/// The save `id` of `card` as a file of its own: `.mcs` (PS1), `.gci`
/// (GameCube), else its folder as a zip. Written to `to` whole (beside it
/// first). Reads only: no card changes.
pub fn export(card: &Path, id: &str, to: &Path) -> Result<(), String> {
    let file = if card.is_file() {
        std::fs::read(card).unwrap_or_default()
    } else {
        Vec::new()
    };
    let bytes = if ps1::Card::read(&file).is_some() {
        let (_, c) = read_ps1(card)?;
        c.export(slot(id)?)?
    } else if file.starts_with(ps2::MAGIC) {
        let c = ps2::Card::read(file).ok_or("not a PlayStation 2 memory card")?;
        c.export_psu(id)
            .ok_or_else(|| format!("no save {id:?} on the card"))?
    } else if id.to_ascii_lowercase().ends_with(".gci") || card.is_file() {
        gc_save(card, id)?
    } else {
        if id.contains("..") || id.starts_with('/') || id.is_empty() {
            return Err(format!("no save {id:?} in the folder"));
        }
        zip_folder(&card.join(id))?
    };
    crate::atomic::write(to, &bytes).map_err(|e| format!("can't write {}: {e}", to.display()))
}

/// A folder's files in a zip, below a folder of its name.
fn zip_folder(dir: &Path) -> Result<Vec<u8>, String> {
    use std::io::Write;
    let top = name(dir);
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut any = false;
    for e in walkdir::WalkDir::new(dir).sort_by_file_name() {
        let e = e.map_err(|e| e.to_string())?;
        if !e.file_type().is_file() {
            continue;
        }
        let rel = e.path().strip_prefix(dir).unwrap_or(e.path());
        let inner = format!("{top}/{}", rel.to_string_lossy());
        zip.start_file(inner, opts).map_err(|e| e.to_string())?;
        let data = std::fs::read(e.path()).map_err(|e| e.to_string())?;
        zip.write_all(&data).map_err(|e| e.to_string())?;
        any = true;
    }
    if !any {
        return Err(format!("{} has no files", dir.display()));
    }
    Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
}

#[cfg(test)]
mod tests;
