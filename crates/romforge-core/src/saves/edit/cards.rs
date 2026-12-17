//! A card that is one file, changed in memory: a PS1 card (raw only), a
//! PS2 card, a raw GameCube card. Each takes a save out as a file of its
//! own (`.mcs`, `.psu`, `.gci`), puts one in, and deletes one, and gives
//! the whole new card's bytes for `super::journal` to write.

use std::path::Path;

use crate::saves::console::gc::{self, raw::Raw};
use crate::saves::console::{ps1, ps2};

pub(super) enum CardFile {
    Ps1 { bytes: Vec<u8>, card: ps1::Card },
    Ps2(ps2::Card),
    Gc(Vec<u8>),
}

fn no_save(id: &str) -> String {
    format!("no save {id:?} on the card")
}

impl CardFile {
    pub(super) fn open(p: &Path) -> Result<CardFile, String> {
        let bytes = std::fs::read(p).map_err(|e| format!("can't read {}: {e}", p.display()))?;
        if let Some(card) = ps1::Card::read(&bytes) {
            return Ok(CardFile::Ps1 { bytes, card });
        }
        if bytes.starts_with(ps2::MAGIC) {
            return ps2::Card::read(bytes)
                .map(CardFile::Ps2)
                .ok_or_else(|| format!("{} is not a whole PlayStation 2 memory card", p.display()));
        }
        if Raw::read(&bytes).is_some() {
            return Ok(CardFile::Gc(bytes));
        }
        Err(format!("{} is not a memory card romforge reads", p.display()))
    }

    /// Save `id` as a file of its own.
    pub(super) fn export(&self, id: &str) -> Result<Vec<u8>, String> {
        match self {
            CardFile::Ps1 { card, .. } => card.export(id.parse().map_err(|_| no_save(id))?),
            CardFile::Ps2(card) => card.export_psu(id).ok_or_else(|| no_save(id)),
            CardFile::Gc(bytes) => {
                let raw = Raw::read(bytes).ok_or("not a GameCube memory card")?;
                let i: usize = id.parse().map_err(|_| no_save(id))?;
                raw.gci(i).map(|g| g.file()).ok_or_else(|| no_save(id))
            }
        }
    }

    /// The card's bytes with the save of `file` put in.
    pub(super) fn import(&self, file: &[u8]) -> Result<Vec<u8>, String> {
        match self {
            CardFile::Ps1 { bytes, card } => {
                only_raw(card)?;
                Ok(card.import(file)?.0.to_file(bytes))
            }
            CardFile::Ps2(card) => Ok(card.import(file)?.bytes().to_vec()),
            CardFile::Gc(bytes) => gc::write::import(bytes, file),
        }
    }

    /// The card's bytes with save `id` deleted.
    pub(super) fn delete(&self, id: &str) -> Result<Vec<u8>, String> {
        match self {
            CardFile::Ps1 { bytes, card } => {
                only_raw(card)?;
                Ok(card.delete(id.parse().map_err(|_| no_save(id))?)?.to_file(bytes))
            }
            CardFile::Ps2(card) => Ok(card.delete(id)?.bytes().to_vec()),
            CardFile::Gc(bytes) => gc::write::delete(bytes, id.parse().map_err(|_| no_save(id))?),
        }
    }

    /// Whether the new bytes read back as the same kind of card.
    pub(super) fn reads(&self, new: &[u8]) -> bool {
        match self {
            CardFile::Ps1 { .. } => ps1::Card::read(new).is_some(),
            CardFile::Ps2(_) => ps2::Card::read(new.to_vec()).is_some(),
            CardFile::Gc(_) => Raw::read(new).is_some(),
        }
    }
}

fn only_raw(card: &ps1::Card) -> Result<(), String> {
    if card.prefix != 0 {
        return Err("a DexDrive or VGS card is only read: copy its saves to a raw card".into());
    }
    Ok(())
}
