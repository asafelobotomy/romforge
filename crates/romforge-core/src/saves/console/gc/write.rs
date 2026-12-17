//! Writing a raw GameCube card as the console does: a change goes into the
//! older of the two directory copies and the older of the two block maps,
//! each given the newer one's update counter plus one and fresh checksums,
//! so the card stays readable whichever copy a reader trusts. A save goes
//! in on free blocks (searched from the last one allocated, as the IPL
//! does), its entry naming its first block; a delete frees its blocks and
//! empties its entry. Each works on a copy of the card's bytes.

use super::raw::Raw;
use super::{BLOCK, ENTRY, Gci};

const DIR_COUNTER: usize = 0x1ffa;
const BAT_COUNTER: usize = 0x04;
const ENTRIES: usize = 127;

fn be16(b: &[u8], i: usize) -> u16 {
    u16::from_be_bytes([b[i], b[i + 1]])
}

fn put16(b: &mut [u8], i: usize, v: u16) {
    b[i..i + 2].copy_from_slice(&v.to_be_bytes());
}

/// The card's checksums over `b` (16-bit big-endian words): their sum, and
/// the sum of their inverses; 0xFFFF is written as 0.
fn checksums(b: &[u8]) -> (u16, u16) {
    let (mut sum, mut inv) = (0u16, 0u16);
    for w in b.as_chunks::<2>().0 {
        let v = u16::from_be_bytes(*w);
        sum = sum.wrapping_add(v);
        inv = inv.wrapping_add(v ^ 0xffff);
    }
    (
        if sum == 0xffff { 0 } else { sum },
        if inv == 0xffff { 0 } else { inv },
    )
}

/// (newer, older) of the two copies at blocks `a` and `b`.
fn order(card: &[u8], a: usize, b: usize, counter: usize) -> (usize, usize) {
    let c = |n: usize| be16(card, n * BLOCK + counter) as i16;
    if c(b).wrapping_sub(c(a)) > 0 {
        (b, a)
    } else {
        (a, b)
    }
}

/// The card's directory and block map as they are now, to change.
struct Tables {
    dir: Vec<u8>,
    bat: Vec<u8>,
    total: usize,
}

impl Tables {
    fn read(card: &[u8]) -> Result<Tables, String> {
        Raw::read(card).ok_or("not a GameCube memory card")?;
        let (dir, _) = order(card, 1, 2, DIR_COUNTER);
        let (bat, _) = order(card, 3, 4, BAT_COUNTER);
        Ok(Tables {
            dir: card[dir * BLOCK..(dir + 1) * BLOCK].to_vec(),
            bat: card[bat * BLOCK..(bat + 1) * BLOCK].to_vec(),
            total: be16(card, 0x22) as usize * 16,
        })
    }

    fn next(&self, block: usize) -> u16 {
        be16(&self.bat, 0x0a + (block - 5) * 2)
    }

    fn set_next(&mut self, block: usize, v: u16) {
        put16(&mut self.bat, 0x0a + (block - 5) * 2, v);
    }

    /// Write both tables into the older copies, counters bumped,
    /// checksums fresh.
    fn write(mut self, card: &mut [u8]) {
        let (newer, older) = order(card, 1, 2, DIR_COUNTER);
        let n = be16(card, newer * BLOCK + DIR_COUNTER).wrapping_add(1);
        put16(&mut self.dir, DIR_COUNTER, n);
        let (s, i) = checksums(&self.dir[..0x1ffc]);
        put16(&mut self.dir, 0x1ffc, s);
        put16(&mut self.dir, 0x1ffe, i);
        card[older * BLOCK..(older + 1) * BLOCK].copy_from_slice(&self.dir);
        let (newer, older) = order(card, 3, 4, BAT_COUNTER);
        let n = be16(card, newer * BLOCK + BAT_COUNTER).wrapping_add(1);
        put16(&mut self.bat, BAT_COUNTER, n);
        let (s, i) = checksums(&self.bat[4..]);
        put16(&mut self.bat, 0, s);
        put16(&mut self.bat, 2, i);
        card[older * BLOCK..(older + 1) * BLOCK].copy_from_slice(&self.bat);
    }
}

/// The card with the save of a `.gci` put in. Refused when it isn't one,
/// when the same game's save of that name is on the card, or when there is
/// no free entry or too few free blocks.
pub fn import(card: &[u8], gci: &[u8]) -> Result<Vec<u8>, String> {
    let g = Gci::read(gci).ok_or("not a GameCube save (.gci)")?;
    let mut t = Tables::read(card)?;
    let entry_of = |i: usize| &t.dir[i * ENTRY..(i + 1) * ENTRY];
    for i in 0..ENTRIES {
        let e = entry_of(i);
        if e[..4] != [0xff; 4] && (&e[..6], &e[8..0x28]) == g.key() {
            return Err("the same save is on the card already".into());
        }
    }
    let slot = (0..ENTRIES)
        .find(|&i| entry_of(i)[..4] == [0xff; 4])
        .ok_or("the card's directory is full (127 saves)")?;
    let n = g.data.len() / BLOCK;
    let last = (be16(&t.bat, 0x08) as usize).clamp(4, t.total - 1);
    let mut free = Vec::with_capacity(n);
    for k in 1..t.total - 4 {
        let b = 5 + (last + k - 5) % (t.total - 5);
        if t.next(b) == 0 {
            free.push(b);
            if free.len() == n {
                break;
            }
        }
    }
    if free.len() < n {
        return Err(format!(
            "it takes {n} blocks, and the card has {} free",
            free.len()
        ));
    }
    let mut out = card.to_vec();
    for (i, &b) in free.iter().enumerate() {
        out[b * BLOCK..(b + 1) * BLOCK].copy_from_slice(&g.data[i * BLOCK..(i + 1) * BLOCK]);
        t.set_next(b, free.get(i + 1).map_or(0xffff, |&nb| nb as u16));
    }
    let mut e = g.entry.to_vec();
    put16(&mut e, 0x36, free[0] as u16);
    t.dir[slot * ENTRY..(slot + 1) * ENTRY].copy_from_slice(&e);
    let left = be16(&t.bat, 0x06) - n as u16;
    put16(&mut t.bat, 0x06, left);
    put16(&mut t.bat, 0x08, *free.last().unwrap_or(&last) as u16);
    t.write(&mut out);
    Ok(out)
}

/// The card with the save at directory entry `i` deleted.
pub fn delete(card: &[u8], i: usize) -> Result<Vec<u8>, String> {
    let mut t = Tables::read(card)?;
    if i >= ENTRIES || t.dir[i * ENTRY..i * ENTRY + 4] == [0xff; 4] {
        return Err("no save at that entry".into());
    }
    let e = t.dir[i * ENTRY..(i + 1) * ENTRY].to_vec();
    let mut at = be16(&e, 0x36) as usize;
    let mut freed = 0u16;
    for _ in 0..be16(&e, 0x38) {
        if at < 5 || at >= t.total {
            break;
        }
        let next = t.next(at) as usize;
        t.set_next(at, 0);
        freed += 1;
        at = next;
    }
    t.dir[i * ENTRY..(i + 1) * ENTRY].fill(0xff);
    let left = be16(&t.bat, 0x06) + freed;
    put16(&mut t.bat, 0x06, left);
    let mut out = card.to_vec();
    t.write(&mut out);
    Ok(out)
}

/// A blank card of `mbits` megabits (4 for the 59-block card), as the IPL
/// formats one (its header's serial and checksums left out: romforge never
/// makes one for an emulator, only for tests).
#[cfg(test)]
pub fn blank(mbits: u16) -> Vec<u8> {
    let total = mbits as usize * 16;
    let mut b = vec![0u8; total * BLOCK];
    put16(&mut b, 0x22, mbits);
    for d in [1, 2] {
        b[d * BLOCK..d * BLOCK + ENTRIES * ENTRY].fill(0xff);
    }
    for m in [3, 4] {
        put16(&mut b, m * BLOCK + 0x06, (total - 5) as u16);
        put16(&mut b, m * BLOCK + 0x08, 4);
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saves::console::gc::tests::gci;

    #[test]
    fn saves_go_in_and_out_and_both_copies_stay_readable() {
        let card = blank(4);
        let a = import(&card, &gci(b"GALE", "a")).unwrap();
        let raw = Raw::read(&a).unwrap();
        assert_eq!((raw.saves.len(), raw.free), (1, 57));
        assert_eq!(raw.gci(0).unwrap().data, &gci(b"GALE", "a")[ENTRY..]);
        assert!(import(&a, &gci(b"GALE", "a")).unwrap_err().contains("same save"));
        let b = import(&a, &gci(b"GZLE", "b")).unwrap();
        let raw = Raw::read(&b).unwrap();
        assert_eq!((raw.saves.len(), raw.free), (2, 55));
        // The second save went on the blocks after the first's.
        assert_eq!(be16(&raw.saves[1].1, 0x36), 7);
        let c = delete(&b, 0).unwrap();
        let raw = Raw::read(&c).unwrap();
        assert_eq!((raw.saves.len(), raw.free), (1, 57));
        assert_eq!(raw.gci(1).unwrap().shown().code, "GZLE01");
        // Each write went to the other copy: block 1 and 2 alternate.
        let (newer, _) = order(&c, 1, 2, DIR_COUNTER);
        let (s, i) = checksums(&c[newer * BLOCK..newer * BLOCK + 0x1ffc]);
        assert_eq!(
            (be16(&c, newer * BLOCK + 0x1ffc), be16(&c, newer * BLOCK + 0x1ffe)),
            (s, i)
        );
        assert!(delete(&c, 0).is_err());
    }

    #[test]
    fn a_full_card_refuses() {
        let mut card = blank(4);
        for n in 0..29 {
            card = import(&card, &gci(b"GALE", &format!("s{n}"))).unwrap();
        }
        assert!(
            import(&card, &gci(b"GALE", "more"))
                .unwrap_err()
                .contains("1 free")
        );
    }
}
