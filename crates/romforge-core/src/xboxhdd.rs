//! The original Xbox's hard disk as xemu keeps it (`xbox_hdd.qcow2`, or a
//! raw image), read-only: the image ([`qcow2`]), the fixed partition layout
//! (no partition table: the kernel has the offsets built in), and the
//! FATX file system on each partition ([`fatx`]). Saves are on the data
//! partition (`E:`), one folder per game in `UDATA/<title ID>/`, its name
//! in that folder's `TitleMeta.xbx`.
//!
//! Partition offsets from xboxdevwiki's Hard Drive page; FATX from
//! xboxdevwiki, the FATX notes on HackMD and aerosoul94's FATXTools write-up,
//! checked against images made by `pyfatx` (the tool xemu's own disk image
//! is made with) and converted by `qemu-img`, compressed or not.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::Error;

pub mod fatx;
pub mod qcow2;

pub use fatx::{Entry, Fatx};

/// The data partition (`E:`): where saves are. (offset, size) in bytes.
pub const DATA: (u64, u64) = (0xABE8_0000, 0x1_31F0_0000);
/// The system partition (`C:`), 16-bit FAT.
pub const SYSTEM: (u64, u64) = (0x8CA8_0000, 0x1F40_0000);
/// Where saves are on the data partition, one folder per title ID.
pub const UDATA: &str = "UDATA";

/// A disk image: qcow2, else raw.
#[derive(Debug)]
pub enum Disk {
    Raw(File, u64),
    Qcow2(qcow2::Qcow2),
}

impl Disk {
    pub fn open(path: &Path) -> Result<Self, Error> {
        if qcow2::is_qcow2(path) {
            return qcow2::Qcow2::open(path).map(Self::Qcow2);
        }
        let file = File::open(path)?;
        let size = file.metadata()?.len();
        Ok(Self::Raw(file, size))
    }

    /// Open the image at `path` for reading and writing.
    pub fn open_rw(path: &Path) -> Result<Self, Error> {
        if qcow2::is_qcow2(path) {
            return qcow2::Qcow2::open_rw(path).map(Self::Qcow2);
        }
        let file = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
        let size = file.metadata()?.len();
        Ok(Self::Raw(file, size))
    }

    /// Write `data` to the disk at `at` (opened with [`Self::open_rw`]).
    pub fn write_at(&mut self, at: u64, data: &[u8]) -> Result<(), Error> {
        match self {
            Self::Raw(f, size) => {
                if at.checked_add(data.len() as u64).is_none_or(|end| end > *size) {
                    return Err(Error::Launch("a write past the end of the disk".into()));
                }
                Ok(write_all_at(f, data, at)?)
            }
            Self::Qcow2(q) => q.write_at(at, data),
        }
    }

    /// Make sure everything written is on the disk.
    pub fn sync(&self) -> Result<(), Error> {
        match self {
            Self::Raw(f, _) => Ok(f.sync_all()?),
            Self::Qcow2(q) => q.sync(),
        }
    }

    pub fn size(&self) -> u64 {
        match self {
            Self::Raw(_, size) => *size,
            Self::Qcow2(q) => q.size(),
        }
    }

    /// Read `buf.len()` bytes of the disk from `at`.
    pub fn read_at(&self, at: u64, buf: &mut [u8]) -> Result<(), Error> {
        match self {
            Self::Raw(f, size) => {
                if at.checked_add(buf.len() as u64).is_none_or(|end| end > *size) {
                    return Err(Error::Launch("a read past the end of the disk".into()));
                }
                Ok(read_exact_at(f, buf, at)?)
            }
            Self::Qcow2(q) => q.read_at(at, buf),
        }
    }
}

/// Read into `buf` from `at` until it is full or the file ends.
fn read_up_to(file: &File, buf: &mut [u8], at: u64) -> std::io::Result<usize> {
    let mut f = file;
    f.seek(SeekFrom::Start(at))?;
    let mut got = 0;
    while got < buf.len() {
        match f.read(&mut buf[got..]) {
            Ok(0) => break,
            Ok(n) => got += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(got)
}

fn read_exact_at(file: &File, buf: &mut [u8], at: u64) -> std::io::Result<()> {
    if read_up_to(file, buf, at)? < buf.len() {
        return Err(std::io::ErrorKind::UnexpectedEof.into());
    }
    Ok(())
}

fn write_all_at(file: &File, buf: &[u8], at: u64) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = file;
    f.seek(SeekFrom::Start(at))?;
    f.write_all(buf)
}

/// The data partition of the image at `path`.
pub fn data_partition(path: &Path) -> Result<Fatx, Error> {
    Fatx::open(Disk::open(path)?, DATA)
}

/// The game's name in a `TitleMeta.xbx` (UTF-16LE, `TitleName=Halo`).
pub fn title_name(meta: &[u8]) -> Option<String> {
    let units: Vec<u16> = meta
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    let text = String::from_utf16_lossy(&units);
    text.trim_start_matches('\u{feff}')
        .lines()
        .find_map(|l| l.trim().strip_prefix("TitleName="))
        .map(|n| n.trim().to_owned())
        .filter(|n| !n.is_empty())
}

#[cfg(test)]
pub(crate) mod testdisk;
#[cfg(test)]
mod tests;
