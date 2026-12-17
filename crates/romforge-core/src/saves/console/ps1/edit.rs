//! Changing a PlayStation card as the BIOS's Memory Card screen does:
//! delete a save (its blocks marked deleted, as the BIOS marks them), take
//! one out as a single-save file (`.mcs`: its first directory frame, then
//! its blocks), and put one in (onto free blocks, linked in order). Each
//! works on a copy of the card in memory; writing it is `saves::edit`'s.

use super::{BLOCK, Card, END, FIRST, FRAME, LAST, MIDDLE, fix_checksum, frame_mut};

/// Why a change can't be made.
pub type Refused = String;

impl Card {
    /// The card with the save whose first block is `slot` deleted.
    pub fn delete(&self, slot: usize) -> Result<Card, Refused> {
        let save = self.save_at(slot).ok_or("no save starts at that block")?;
        let mut out = self.clone();
        for b in &save.blocks {
            let f = frame_mut(&mut out.body, *b);
            f[0] = match f[0] as u32 {
                FIRST => 0xa1,
                MIDDLE => 0xa2,
                _ => 0xa3,
            };
            fix_checksum(f);
        }
        Ok(out)
    }

    /// The save whose first block is `slot` as an `.mcs` file.
    pub fn export(&self, slot: usize) -> Result<Vec<u8>, Refused> {
        let save = self.save_at(slot).ok_or("no save starts at that block")?;
        let mut out = self.frame(slot).to_vec();
        out[8..10].copy_from_slice(&END.to_le_bytes());
        fix_checksum(&mut out);
        for b in &save.blocks {
            out.extend_from_slice(self.block(*b));
        }
        Ok(out)
    }

    /// The card with the save of an `.mcs` file put in. Refused when it
    /// isn't one, when a save of the same name is on the card (the BIOS
    /// refuses that too), or when there aren't enough free blocks.
    pub fn import(&self, mcs: &[u8]) -> Result<(Card, usize), Refused> {
        let head = mcs.get(..FRAME).ok_or("not a single-save file (.mcs)")?;
        let data = &mcs[FRAME..];
        let n = data.len() / BLOCK;
        if u32::from_le_bytes([head[0], head[1], head[2], head[3]]) != FIRST
            || n == 0
            || !data.len().is_multiple_of(BLOCK)
            || !data.starts_with(b"SC")
        {
            return Err("not a single-save file (.mcs)".into());
        }
        let name = &head[0x0a..0x0a + 21];
        let same = |s: &super::Save| {
            let f = self.frame(s.first());
            &f[0x0a..0x0a + 21] == name
        };
        if self.saves().iter().any(same) {
            return Err("a save of the same name is on that card already".into());
        }
        let free = self.free();
        if free.len() < n {
            return Err(format!(
                "it takes {n} block{}, and the card has {} free",
                if n == 1 { "" } else { "s" },
                free.len()
            ));
        }
        let blocks = &free[..n];
        let mut out = self.clone();
        for (i, &b) in blocks.iter().enumerate() {
            let f = frame_mut(&mut out.body, b);
            if i == 0 {
                f.copy_from_slice(head);
                f[4..8].copy_from_slice(&((n * BLOCK) as u32).to_le_bytes());
            } else {
                f.fill(0);
                let state = if i + 1 == n { LAST } else { MIDDLE };
                f[..4].copy_from_slice(&state.to_le_bytes());
            }
            let next = blocks.get(i + 1).map_or(END, |&nb| nb as u16);
            f[8..10].copy_from_slice(&next.to_le_bytes());
            fix_checksum(f);
            let at = (b + 1) * BLOCK;
            out.body[at..at + BLOCK].copy_from_slice(&data[i * BLOCK..(i + 1) * BLOCK]);
        }
        Ok((out, blocks[0]))
    }

    /// The card with the save at `slot` of `from` copied onto it.
    pub fn copy_from(&self, from: &Card, slot: usize) -> Result<(Card, usize), Refused> {
        self.import(&from.export(slot)?)
    }
}
