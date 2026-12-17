//! Milestone 22: a Switch game's title ID, from plain fields only. An NSP
//! (or NSZ) is a PFS0 whose files are named in the clear; a ticket is
//! `<rights ID>.tik`, and a rights ID is the title ID (16 hex digits)
//! followed by the key generation (switchbrew, Ticket). An NCA's own
//! header, where the title ID also is, is encrypted and never read here.
//! An XCI's partitions hold only NCAs, so it gives no ID.

use super::{GameId, id};
use crate::nx::pfs::{self, Kind};

/// An application's title ID from any of its titles': an update is the
/// application's with `800` at the end, add-on content the application's
/// plus `0x1000` and its index (switchbrew, Title list).
pub fn application_of(title: u64) -> u64 {
    if title & 0xFFF == 0x800 {
        title & !0xFFF
    } else if title & 0x1000 != 0 {
        (title & !0xFFF) - 0x1000
    } else {
        title
    }
}

/// The title ID a ticket's file name gives.
fn ticket_title(name: &str) -> Option<u64> {
    let stem = name.strip_suffix(".tik")?;
    if stem.len() != 32 || !stem.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let title = u64::from_str_radix(&stem[..16], 16).ok()?;
    // Every Switch title ID starts 01 (switchbrew, Title list).
    (title >> 56 == 0x01).then_some(title)
}

/// An NSP or NSZ: a PFS0 holding NCAs (or NCZs), its application's title ID
/// from a ticket's name when it has one.
pub(super) fn nsp(p: &[u8]) -> Option<GameId> {
    let part = pfs::parse(Kind::Pfs0, p)?;
    let content = |n: &str| n.ends_with(".nca") || n.ends_with(".ncz");
    if !part.entries.iter().any(|e| content(&e.name)) {
        return None;
    }
    let titles: Vec<u64> = part
        .entries
        .iter()
        .filter_map(|e| ticket_title(&e.name))
        .collect();
    // The application's own ticket first, else the one its update or
    // add-on content was sold with.
    let title = titles
        .iter()
        .copied()
        .find(|&t| application_of(t) == t)
        .or_else(|| titles.first().copied())
        .map(application_of);
    Some(id("switch", title.map(|t| format!("{t:016X}")), None, None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nx::pfs::{NewEntry, header};

    fn nsp_of(names: &[&str]) -> Vec<u8> {
        let files: Vec<NewEntry> = names
            .iter()
            .map(|n| NewEntry {
                name: (*n).into(),
                size: 16,
                hashed: 0,
                sha256: [0; 32],
            })
            .collect();
        header(Kind::Pfs0, &files, 0x20)
    }

    #[test]
    fn the_title_id_comes_from_a_ticket_s_name() {
        let p = nsp_of(&[
            "0123456789abcdef0123456789abcdef.nca",
            "01007ef00011e8000000000000000008.tik",
            "01007ef00011e8000000000000000008.cert",
        ]);
        let id = nsp(&p).unwrap();
        assert_eq!(
            (id.kind, id.serial.as_deref()),
            ("switch", Some("01007EF00011E000"))
        );
        // No ticket: a Switch game, no ID.
        let id = nsp(&nsp_of(&["0123456789abcdef0123456789abcdef.ncz"])).unwrap();
        assert_eq!(id.serial, None);
        // A PFS0 with no NCA is not a game.
        assert_eq!(nsp(&nsp_of(&["a.tik"])), None);
    }

    #[test]
    fn updates_and_add_ons_give_their_application() {
        assert_eq!(application_of(0x0100_7EF0_0011_E000), 0x0100_7EF0_0011_E000);
        assert_eq!(application_of(0x0100_7EF0_0011_E800), 0x0100_7EF0_0011_E000);
        assert_eq!(application_of(0x0100_7EF0_0011_F001), 0x0100_7EF0_0011_E000);
        assert_eq!(application_of(0x0100_7EF0_0011_F0A3), 0x0100_7EF0_0011_E000);
    }
}
