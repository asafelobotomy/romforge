//! Changing a PS2 card: deleting a save (its clusters freed in the FAT,
//! its folder's entry marked gone, as the Browser does) and putting one in
//! from a `.psu` (its folder and files on free clusters, an entry for it in
//! the root, reusing a gone entry or adding one). Every cluster written
//! gets fresh ECC on a card that has it (a Hamming code over each 128
//! bytes, as mymc and the console compute it). Each works on a copy.

use super::{CLUSTER, Card, DIR, END, ENTRY, EXISTS, IN_USE, PAGE, le32};

/// A FAT entry for a cluster nobody uses.
const FREE: u32 = 0x7fff_ffff;

/// The 3 ECC bytes of 128 bytes of a page.
fn ecc(chunk: &[u8]) -> [u8; 3] {
    let parity = |b: u8| (b.count_ones() & 1) as u8;
    let masks = [0x55u8, 0x33, 0x0f, 0x00, 0xaa, 0xcc, 0xf0];
    let (mut cp, mut lp0, mut lp1) = (0x77u8, 0x7fu8, 0x7fu8);
    for (i, &b) in chunk.iter().enumerate() {
        let mut m = 0u8;
        for (bit, mask) in masks.iter().enumerate() {
            if parity(b & mask) == 1 {
                m |= 1 << bit;
            }
        }
        cp ^= m;
        if parity(b) == 1 {
            lp0 ^= !(i as u8);
            lp1 ^= i as u8;
        }
    }
    [cp, lp0 & 0x7f, lp1]
}

/// A save as a `.psu` holds it.
struct Psu<'a> {
    folder: &'a [u8],
    files: Vec<(&'a [u8], &'a [u8])>,
}

fn read_psu(b: &[u8]) -> Result<Psu<'_>, String> {
    let bad = || "not a PS2 save (.psu)".to_owned();
    let folder = b.get(..ENTRY).ok_or_else(bad)?;
    let mode = u16::from_le_bytes([folder[0], folder[1]]);
    let n = le32(folder, 4) as usize;
    if mode & (EXISTS | DIR) != EXISTS | DIR || !(2..=4096).contains(&n) {
        return Err(bad());
    }
    let mut at = 3 * ENTRY;
    let mut files = Vec::new();
    for _ in 2..n {
        let e = b.get(at..at + ENTRY).ok_or_else(bad)?;
        let len = le32(e, 4) as usize;
        let data = b.get(at + ENTRY..at + ENTRY + len).ok_or_else(bad)?;
        files.push((e, data));
        at += ENTRY + len.div_ceil(CLUSTER) * CLUSTER;
    }
    Ok(Psu { folder, files })
}

fn set32(b: &mut [u8], i: usize, v: u32) {
    b[i..i + 4].copy_from_slice(&v.to_le_bytes());
}

impl Card {
    /// The card's bytes.
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    /// Write cluster `n` (from the card's start), with its ECC.
    fn put_cluster(&mut self, n: u32, data: &[u8]) -> Result<(), String> {
        // A damaged card can name a cluster it doesn't have, or its own
        // first one (what the card is: never written here).
        let end = (n as usize * 2 + 2).checked_mul(self.page);
        if n == 0 || n >= self.clusters || end.is_none_or(|end| end > self.data.len()) || data.len() < CLUSTER
        {
            return Err("the card is damaged: it names a cluster that isn't there to write".into());
        }
        for p in 0..2 {
            let at = (n as usize * 2 + p) * self.page;
            let page = &data[p * PAGE..(p + 1) * PAGE];
            self.data[at..at + PAGE].copy_from_slice(page);
            if self.page > PAGE {
                for (k, chunk) in page.chunks(128).enumerate() {
                    self.data[at + PAGE + k * 3..at + PAGE + k * 3 + 3].copy_from_slice(&ecc(chunk));
                }
            }
        }
        Ok(())
    }

    fn set_fat(&mut self, rel: u32, v: u32) -> Result<(), String> {
        let per = (CLUSTER / 4) as u32;
        let fat_cluster = rel / per;
        let ifc = *self
            .ifc
            .get((fat_cluster / per) as usize)
            .ok_or("the card's FAT is short")?;
        let list = self.cluster(ifc).ok_or("the card's FAT is short")?;
        let fc = le32(&list, ((fat_cluster % per) * 4) as usize);
        let mut fat = self.cluster(fc).ok_or("the card's FAT is short")?;
        set32(&mut fat, ((rel % per) * 4) as usize, v);
        self.put_cluster(fc, &fat)
    }

    /// The clusters of a chain, as numbers from where allocation starts.
    fn chain_of(&self, rel: u32) -> Vec<u32> {
        let mut out = vec![rel];
        let mut at = rel;
        while let Some(e) = self.fat(at)
            && e & IN_USE != 0
            && e & END != END
            && out.len() < self.clusters as usize
        {
            at = e & END;
            out.push(at);
        }
        out
    }

    /// `n` free clusters, marked as one chain (in use, each naming the next).
    fn allocate(&mut self, n: usize) -> Result<Vec<u32>, String> {
        let end = le32(&self.data, 0x38);
        let free: Vec<u32> = (0..end)
            .filter(|&c| self.fat(c).is_some_and(|e| e & IN_USE == 0))
            .take(n)
            .collect();
        if free.len() < n {
            return Err(format!(
                "it takes {n} clusters, and the card has {} free",
                free.len()
            ));
        }
        for (i, &c) in free.iter().enumerate() {
            let next = free.get(i + 1).map_or(IN_USE | END, |&nc| IN_USE | nc);
            self.set_fat(c, next)?;
        }
        Ok(free)
    }

    /// Write entry `k` of the folder whose clusters are `chain`.
    fn put_entry(&mut self, chain: &[u32], k: usize, entry: &[u8]) -> Result<(), String> {
        let c = self.place(*chain.get(k / 2).ok_or("the folder is short")?);
        let mut data = self.cluster(c).ok_or("the folder is short")?;
        data[(k % 2) * ENTRY..(k % 2 + 1) * ENTRY].copy_from_slice(&entry[..ENTRY]);
        self.put_cluster(c, &data)
    }

    /// The card with save folder `name` deleted.
    pub fn delete(&self, name: &str) -> Result<Card, String> {
        let mut out = self.clone();
        let root = out.root();
        let k = root
            .iter()
            .position(|e| e.mode & EXISTS != 0 && e.is_dir() && e.name == name)
            .ok_or_else(|| format!("no save {name:?} on the card"))?;
        let folder = root[k].clone();
        for f in out.files(&folder) {
            if f.length > 0 {
                for c in out.chain_of(f.cluster) {
                    out.set_fat(c, FREE)?;
                }
            }
        }
        for c in out.chain_of(folder.cluster) {
            out.set_fat(c, FREE)?;
        }
        let mut gone = folder.raw.clone();
        gone[1] &= !((EXISTS >> 8) as u8);
        let chain = out.chain_of(out.root);
        out.put_entry(&chain, k, &gone)?;
        Ok(out)
    }

    /// The card with the save of a `.psu` put in. Refused when a save of
    /// its name is there or the card is too full.
    pub fn import(&self, psu: &[u8]) -> Result<Card, String> {
        let p = read_psu(psu)?;
        let name = super::text::latin(&p.folder[0x40..0x60]);
        let mut out = self.clone();
        let root = out.root();
        if root.iter().any(|e| e.mode & EXISTS != 0 && e.name == name) {
            return Err(format!("a save named {name} is on the card already"));
        }
        // The folder's entries, then each file's clusters.
        let n = p.files.len() + 2;
        let dir = out.allocate(n.div_ceil(2))?;
        let mut entries: Vec<Vec<u8>> = Vec::with_capacity(n);
        for (dot, mode, len, cluster) in [(".", 0x8427u16, n as u32, dir[0]), ("..", 0xa426, 0, out.root)] {
            let mut e = p.folder.to_vec();
            e[..2].copy_from_slice(&mode.to_le_bytes());
            set32(&mut e, 4, len);
            set32(&mut e, 0x10, cluster);
            e[0x40..0x60].fill(0);
            e[0x40..0x40 + dot.len()].copy_from_slice(dot.as_bytes());
            entries.push(e);
        }
        for (e, data) in &p.files {
            let clusters = out.allocate(data.len().div_ceil(CLUSTER).max(1))?;
            for (i, &c) in clusters.iter().enumerate() {
                let mut chunk = vec![0xffu8; CLUSTER];
                let part = data
                    .get(i * CLUSTER..((i + 1) * CLUSTER).min(data.len()))
                    .unwrap_or_default();
                chunk[..part.len()].copy_from_slice(part);
                out.put_cluster(out.place(c), &chunk)?;
            }
            let mut e = e.to_vec();
            set32(&mut e, 0x10, clusters[0]);
            entries.push(e);
        }
        for (k, e) in entries.iter().enumerate() {
            out.put_entry(&dir, k, e)?;
        }
        // Its entry in the root: a gone one's place, else a new one.
        let mut folder = p.folder.to_vec();
        set32(&mut folder, 4, n as u32);
        set32(&mut folder, 0x10, dir[0]);
        let mut chain = out.chain_of(out.root);
        let k = match root.iter().position(|e| e.mode & EXISTS == 0) {
            Some(k) => k,
            None => {
                let k = root.len();
                if k / 2 >= chain.len() {
                    let more = out.allocate(1)?[0];
                    out.set_fat(*chain.last().unwrap_or(&out.root), IN_USE | more)?;
                    let blank = vec![0u8; CLUSTER];
                    out.put_cluster(out.place(more), &blank)?;
                    chain.push(more);
                }
                let first = root
                    .first()
                    .ok_or("the card is damaged: its root folder can't be read")?;
                let mut dot = first.raw.clone();
                set32(&mut dot, 4, k as u32 + 1);
                out.put_entry(&chain, 0, &dot)?;
                k
            }
        };
        out.put_entry(&chain, k, &folder)?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::card_bytes;
    use super::*;

    #[test]
    fn ecc_of_an_empty_chunk_is_the_formatted_cards() {
        assert_eq!(ecc(&[0u8; 128]), [0x77, 0x7f, 0x7f]);
        assert_eq!(ecc(&[0xffu8; 128]), [0x77, 0x7f, 0x7f]);
        let mut one = [0u8; 128];
        one[5] = 1;
        // Byte 5 = 1: masks 0x55, 0x33 and 0x0f see an odd bit; line 5.
        assert_eq!(ecc(&one), [0x77 ^ 0b111, (0x7f ^ !5u8) & 0x7f, 0x7f ^ 5]);
    }

    #[test]
    fn a_save_goes_out_and_back_in() {
        for with_ecc in [false, true] {
            let card = Card::read(card_bytes(with_ecc)).unwrap();
            let psu = card.export_psu("BASLUS-20062GT4").unwrap();
            assert!(card.import(&psu).unwrap_err().contains("already"));
            let gone = card.delete("BASLUS-20062GT4").unwrap();
            assert!(gone.saves().is_empty());
            assert!(gone.delete("BASLUS-20062GT4").is_err());
            let back = gone.import(&psu).unwrap();
            let saves = back.saves();
            assert_eq!(saves.len(), 1);
            assert_eq!(saves[0].title, "GT4");
            assert_eq!(back.export_psu("BASLUS-20062GT4").unwrap(), psu);
            // A second save (renamed) takes a new root entry.
            let mut other = psu.clone();
            other[0x40..0x50].copy_from_slice(b"BASLUS-20063XYZ\0");
            let two = back.import(&other).unwrap();
            assert_eq!(two.saves().len(), 2);
            let reread = Card::read(two.bytes().to_vec()).unwrap();
            assert_eq!(reread.saves().len(), 2);
            if with_ecc {
                // A page written (the FAT's, cluster 9) has its ECC.
                let page = &two.bytes()[18 * 528..19 * 528];
                assert_eq!(&page[512..515], &ecc(&page[..128]));
            }
        }
    }

    #[test]
    fn a_damaged_card_is_refused_not_a_crash() {
        let good = Card::read(card_bytes(false)).unwrap();
        let psu = good.export_psu("BASLUS-20062GT4").unwrap();
        let mut other = psu.clone();
        other[0x40..0x50].copy_from_slice(b"BASLUS-20063XYZ\0");
        // Where its files start (0x34), its root folder (0x3c) and its FAT
        // (0x50) pointing past the card, and every byte of them set.
        for at in [0x34, 0x3c, 0x50] {
            for v in [u32::MAX, 0x7fff_ffff, 60, 64, 1 << 20] {
                let mut b = card_bytes(false);
                b[at..at + 4].copy_from_slice(&v.to_le_bytes());
                let card = Card::read(b).unwrap();
                let _ = card.saves();
                let _ = card.delete("BASLUS-20062GT4");
                for save in [&psu, &other] {
                    if let Ok(c) = card.import(save) {
                        assert!(Card::read(c.bytes().to_vec()).is_some());
                    }
                }
            }
        }
        // Wiped past its first page: nothing to read, and nothing goes in.
        let mut b = card_bytes(false);
        b[512..].fill(0);
        let card = Card::read(b).unwrap();
        assert!(card.saves().is_empty());
        assert!(card.import(&other).is_err());
    }
}
