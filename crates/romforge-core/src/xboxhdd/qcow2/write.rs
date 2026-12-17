//! Writing guest bytes into a qcow2 image, for putting a save back
//! (`saves::backup::xemu`). A cluster used only here (`COPIED`) is written
//! in place; an unallocated, zero or compressed one gets a new host
//! cluster at the end of the file, holding what it read as with the new
//! bytes over it. A new cluster's refcount is set first, then its data
//! (synced), then the L2 entry pointing at it, as QEMU orders them: a crash
//! leaves a leaked cluster, never one used twice. A missing L2 table or
//! refcount block is made the same way. The compressed cluster replaced is
//! leaked (`qemu-img check -r leaks` frees it).
//!
//! Refused: snapshots (clusters shared), a dirty image (lazy refcounts not
//! yet written back), one marked corrupt, refcounts other than 16 bits
//! (QEMU's default) and a full refcount table. Autoclear features are
//! cleared on open, as the format asks of a writer that doesn't keep them.

use std::fs::OpenOptions;
use std::path::Path;

use super::{COMPRESSED, COPIED, OFFSET, Qcow2, ZERO, bad, be64};
use crate::Error;
use crate::xboxhdd::{read_exact_at, write_all_at};

const DIRTY: u64 = 1;
const CORRUPT: u64 = 1 << 1;

impl Qcow2 {
    /// Open the image at `path` for reading and writing.
    pub fn open_rw(path: &Path) -> Result<Self, Error> {
        let file = OpenOptions::new().read(true).write(true).open(path)?;
        let mut q = Self::from_file(file)?;
        let m = q.meta;
        if m.snapshots != 0 {
            return Err(bad("it has snapshots, so romforge won't write to it"));
        }
        if m.incompatible & (DIRTY | CORRUPT) != 0 {
            return Err(bad(
                "it wasn't closed cleanly (open and close it in xemu or check it with qemu-img first)",
            ));
        }
        if m.refcount_order != 4 {
            return Err(bad(format!("{}-bit refcounts", 1u64 << m.refcount_order)));
        }
        if m.version == 3 && m.autoclear != 0 {
            write_all_at(&q.file, &0u64.to_be_bytes(), 88)?;
            q.meta.autoclear = 0;
        }
        let len = q.file.metadata()?.len();
        q.meta.end = len.next_multiple_of(q.cluster_size());
        Ok(q)
    }

    /// Write `data` to the guest disk at `at`.
    pub fn write_at(&mut self, mut at: u64, mut data: &[u8]) -> Result<(), Error> {
        if self.meta.end == 0 {
            return Err(bad("not opened for writing"));
        }
        if at
            .checked_add(data.len() as u64)
            .is_none_or(|end| end > self.size)
        {
            return Err(bad("a write past the end of the disk"));
        }
        let cs = self.cluster_size();
        while !data.is_empty() {
            let within = at % cs;
            let n = data.len().min((cs - within) as usize);
            self.write_in_cluster(at, &data[..n])?;
            at += n as u64;
            data = &data[n..];
        }
        Ok(())
    }

    /// Make sure everything written is on the disk.
    pub fn sync(&self) -> Result<(), Error> {
        Ok(self.file.sync_all()?)
    }

    fn write_in_cluster(&mut self, at: u64, data: &[u8]) -> Result<(), Error> {
        let cs = self.cluster_size();
        let (start, within) = (at - at % cs, (at % cs) as usize);
        let table = self.l2_table(at)?;
        let slot = table + ((at >> self.cluster_bits) % (cs / 8)) * 8;
        let entry = self.l2_entry(at)?;
        let host = entry & OFFSET;
        if entry & COMPRESSED == 0 && entry & ZERO == 0 && host != 0 {
            if entry & COPIED == 0 {
                return Err(bad("a cluster is shared (snapshots or a damaged image)"));
            }
            write_all_at(&self.file, data, host + within as u64)?;
            return Ok(());
        }
        // A new cluster: what it reads as now, the new bytes over it.
        let mut whole = vec![0u8; cs as usize];
        self.read_at(start, &mut whole)?;
        whole[within..within + data.len()].copy_from_slice(data);
        let new = self.alloc()?;
        write_all_at(&self.file, &whole, new)?;
        self.file.sync_data()?;
        write_all_at(&self.file, &(new | COPIED).to_be_bytes(), slot)?;
        Ok(())
    }

    /// The host offset of the L2 table covering `at`, made if missing.
    fn l2_table(&mut self, at: u64) -> Result<u64, Error> {
        let i = ((at >> self.cluster_bits) / (self.cluster_size() / 8)) as usize;
        let l1 = self.l1[i];
        if l1 & OFFSET != 0 {
            if l1 & COPIED == 0 {
                return Err(bad("an L2 table is shared (snapshots or a damaged image)"));
            }
            return Ok(l1 & OFFSET);
        }
        let table = self.alloc()?;
        write_all_at(&self.file, &vec![0u8; self.cluster_size() as usize], table)?;
        self.file.sync_data()?;
        let entry = table | COPIED;
        write_all_at(&self.file, &entry.to_be_bytes(), self.meta.l1_at + i as u64 * 8)?;
        self.l1[i] = entry;
        Ok(table)
    }

    /// A new host cluster at the end of the file, its refcount set to 1.
    fn alloc(&mut self) -> Result<u64, Error> {
        let at = self.meta.end;
        self.meta.end += self.cluster_size();
        self.set_refcount(at, 1)?;
        Ok(at)
    }

    /// Set the refcount of the host cluster at `host`, making its refcount
    /// block if there is none.
    fn set_refcount(&mut self, host: u64, count: u16) -> Result<(), Error> {
        let cs = self.cluster_size();
        let per_block = cs / 2;
        let index = host >> self.cluster_bits;
        let slot = index / per_block;
        if slot >= u64::from(self.meta.refcount_table_clusters) * cs / 8 {
            return Err(bad("its refcount table is full"));
        }
        let table_slot = self.meta.refcount_table_at + slot * 8;
        let mut e = [0u8; 8];
        read_exact_at(&self.file, &mut e, table_slot)?;
        let mut block = be64(&e, 0) & OFFSET;
        if block == 0 {
            block = self.meta.end;
            self.meta.end += cs;
            write_all_at(&self.file, &vec![0u8; cs as usize], block)?;
            self.file.sync_data()?;
            write_all_at(&self.file, &block.to_be_bytes(), table_slot)?;
            // The block counts itself, through this table or another slot.
            self.set_refcount(block, 1)?;
        }
        write_all_at(&self.file, &count.to_be_bytes(), block + (index % per_block) * 2)?;
        Ok(())
    }
}
