//! Compressed images that give back, byte for byte, the image they were
//! made from: PSP / PS2 CSO and ZSO, Dolphin's GCZ, and ECM'd CD tracks
//! (`.bin.ecm`). A scan hashes the image they hold, so they meet the DAT
//! as the plain `.iso` or `.bin` (as an RVZ or a Z3DS file does), and
//! Cleanup reads them as that image. Read as streams; nothing is unpacked
//! to disk.
//!
//! Lossy containers (WBFS, Wii CISO, NKit, PBP) can't give the image back,
//! so they keep only their header's ID ([`crate::ident::read_container`]).

mod cso;
mod ecc;
mod ecm;
mod gcz;

use std::fs::File;
use std::io::{self, BufReader, Read, Seek};
use std::path::Path;

use crate::gamefile::Forward;

/// The largest image read (a dual-layer DVD is 8.5 GB).
const MAX_IMAGE: u64 = 16 << 30;

/// The extension an ECM'd file adds to its own (`Game (Track 1).bin.ecm`).
pub const ECM_EXT: &str = "ecm";

/// A name without its `.ecm`: what the file holds, for its extension.
pub fn inner_name(name: &str) -> &str {
    match name.len().checked_sub(ECM_EXT.len() + 1) {
        Some(at)
            if name.is_char_boundary(at)
                && name[at..].starts_with('.')
                && name[at + 1..].eq_ignore_ascii_case(ECM_EXT)
                && name[..at].contains('.') =>
        {
            &name[..at]
        }
        _ => name,
    }
}

/// The image a file at `path` holds, and its size, when the file is one
/// of these containers; `None` for anything else.
pub fn open(path: &Path) -> io::Result<Option<(u64, Box<dyn Read + Send>)>> {
    let mut file = BufReader::new(File::open(path)?);
    let mut magic = [0u8; 4];
    let n = crate::chunks::read_full(&mut file, &mut magic)?;
    if n < magic.len() {
        return Ok(None);
    }
    let file = BufReader::new(File::open(path)?);
    Ok(match &magic {
        b"CISO" | b"ZISO" => cso::open(file)?.map(|(size, r)| (size, Box::new(r) as Box<dyn Read + Send>)),
        b"ECM\0" => {
            let size = ecm::size(BufReader::new(File::open(path)?))?;
            Some((size, Box::new(ecm::Ecm::new(file)?)))
        }
        _ if u32::from_le_bytes(magic) == gcz::MAGIC => {
            gcz::open(file)?.map(|(size, r)| (size, Box::new(r) as Box<dyn Read + Send>))
        }
        _ => None,
    })
}

/// [`open`]'s image (a CSO, ZSO or GCZ), passing over blocks without
/// decoding them.
pub(crate) fn forward(path: &Path) -> io::Result<Option<Box<dyn Forward>>> {
    let mut file = BufReader::new(File::open(path)?);
    let mut magic = [0u8; 4];
    if crate::chunks::read_full(&mut file, &mut magic)? < magic.len() {
        return Ok(None);
    }
    file.rewind()?;
    Ok(match &magic {
        b"CISO" | b"ZISO" => cso::open(file)?.map(|(_, r)| Box::new(r) as Box<dyn Forward>),
        _ if u32::from_le_bytes(magic) == gcz::MAGIC => {
            gcz::open(file)?.map(|(_, r)| Box::new(r) as Box<dyn Forward>)
        }
        _ => None,
    })
}

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_owned())
}

#[cfg(test)]
pub(crate) mod tests;
