//! PlayStation 2 memory cards: PCSX2's 8 MiB card files (`Mcd001.ps2`),
//! pages of 512 bytes (each followed by 16 bytes of ECC on a card dumped
//! with it), two pages to a cluster. The superblock names the clusters of
//! the indirect FAT, where allocation starts and the root directory; each
//! save is a folder in the root, its `icon.sys` holding the title (two
//! lines, Shift-JIS) and the Browser's background colours. Our own reader,
//! from the ps2mc description (PLAN.md: `ps2mc` is too new to rely on).
//! A save is exported as a `.psu` (the folder's entries and files, as
//! uLaunchELF and mymc write it); [`write`] deletes and imports; [`icn`]
//! draws the 3D icon's first pose.

use super::{Card as Shown, Entry, mtime, text};

pub const MAGIC: &[u8] = b"Sony PS2 Memory Card Format ";
const PAGE: usize = 512;
const ECC_PAGE: usize = 528;
pub const CLUSTER: usize = 1024;
const ENTRY: usize = 512;

const EXISTS: u16 = 0x8000;
const DIR: u16 = 0x0020;
/// A FAT entry in use; the rest is the next cluster, all ones at the end.
const IN_USE: u32 = 0x8000_0000;
const END: u32 = 0x7fff_ffff;

fn le16(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn le32(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// A card's bytes and the superblock's numbers.
#[derive(Debug, Clone)]
pub struct Card {
    data: Vec<u8>,
    page: usize,
    alloc_offset: u32,
    root: u32,
    ifc: Vec<u32>,
    clusters: u32,
}

/// A directory entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    pub raw: Vec<u8>,
    pub mode: u16,
    /// Entries (a folder) or bytes (a file).
    pub length: u32,
    /// Its first cluster, from where allocation starts.
    pub cluster: u32,
    pub name: String,
    /// Seconds since 1970.
    pub modified: u64,
}

impl DirEntry {
    fn read(b: &[u8]) -> DirEntry {
        DirEntry {
            raw: b[..ENTRY].to_vec(),
            mode: le16(b, 0),
            length: le32(b, 4),
            cluster: le32(b, 0x10),
            name: text::latin(&b[0x40..0x60]),
            modified: tod(&b[0x18..0x20]),
        }
    }

    pub fn is_dir(&self) -> bool {
        self.mode & DIR != 0
    }
}

/// A card's time (Japan's, UTC+9): unused, seconds, minutes, hours, day,
/// month, year (u16), as seconds since 1970.
fn tod(b: &[u8]) -> u64 {
    let (s, mi, h, d, mo, y) = (
        b[1] as i64,
        b[2] as i64,
        b[3] as i64,
        b[4] as i64,
        b[5] as i64,
        le16(b, 6) as i64,
    );
    if !(1..=12).contains(&mo) || d == 0 || y < 1970 {
        return 0;
    }
    // Days since 1970 of a civil date (Howard Hinnant's algorithm).
    let (y2, m2) = if mo <= 2 { (y - 1, mo + 9) } else { (y, mo - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    (days * 86_400 + h * 3600 + mi * 60 + s - 9 * 3600).max(0) as u64
}

/// A save on the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Save {
    pub folder: DirEntry,
    pub title: String,
    pub subtitle: String,
    /// The Browser's four background colours (top left, top right, bottom
    /// left, bottom right), RGB.
    pub colours: [[u8; 3]; 4],
    pub size: u64,
    /// The 3D icon's first pose, drawn (see [`icn`]).
    pub icon: Option<super::pixels::Rgba>,
}

impl Card {
    /// A card's bytes, if they are one.
    pub fn read(data: Vec<u8>) -> Option<Card> {
        if !data.starts_with(MAGIC) || data.len() < PAGE {
            return None;
        }
        let sb = &data[..PAGE];
        if le16(sb, 0x28) as usize != PAGE || le16(sb, 0x2a) != 2 {
            return None;
        }
        let clusters = le32(sb, 0x30);
        let pages = clusters as usize * 2;
        let page = if data.len() == pages * ECC_PAGE {
            ECC_PAGE
        } else if data.len() == pages * PAGE {
            PAGE
        } else {
            return None;
        };
        let ifc = (0..32)
            .map(|i| le32(sb, 0x50 + i * 4))
            .take_while(|&c| c != 0)
            .collect();
        Some(Card {
            alloc_offset: le32(sb, 0x34),
            root: le32(sb, 0x3c),
            ifc,
            clusters,
            page,
            data,
        })
    }

    /// Cluster `rel` of the allocatable ones, counted from the card's start.
    /// A damaged card's numbers are untrusted: one past the end reads as
    /// no cluster, never an overflow.
    fn place(&self, rel: u32) -> u32 {
        self.alloc_offset.saturating_add(rel)
    }

    /// Cluster `n` (counted from the card's start).
    fn cluster(&self, n: u32) -> Option<Vec<u8>> {
        if n >= self.clusters {
            return None;
        }
        let mut out = Vec::with_capacity(CLUSTER);
        for p in 0..2 {
            let at = (n as usize * 2 + p) * self.page;
            out.extend_from_slice(self.data.get(at..at + PAGE)?);
        }
        Some(out)
    }

    /// The FAT entry of cluster `rel` (counted from where allocation starts).
    fn fat(&self, rel: u32) -> Option<u32> {
        let per = (CLUSTER / 4) as u32;
        let fat_cluster = rel / per;
        let ifc = *self.ifc.get((fat_cluster / per) as usize)?;
        let list = self.cluster(ifc)?;
        let fc = le32(&list, ((fat_cluster % per) * 4) as usize);
        let fat = self.cluster(fc)?;
        Some(le32(&fat, ((rel % per) * 4) as usize))
    }

    /// The clusters of the chain starting at `rel`, as data.
    fn chain(&self, rel: u32, max_bytes: usize) -> Vec<u8> {
        let mut out = Vec::new();
        let mut at = rel;
        let mut seen = 0;
        while out.len() < max_bytes && seen < self.clusters {
            let Some(c) = self.cluster(self.place(at)) else {
                break;
            };
            out.extend(c);
            seen += 1;
            match self.fat(at) {
                Some(e) if e & IN_USE != 0 && e & END != END => at = e & END,
                _ => break,
            }
        }
        out.truncate(max_bytes);
        out
    }

    /// The entries of the folder whose first cluster is `rel` and which
    /// holds `count` entries.
    fn entries(&self, rel: u32, count: u32) -> Vec<DirEntry> {
        let count = count.min(4096) as usize;
        let data = self.chain(rel, count * ENTRY);
        data.as_chunks::<ENTRY>()
            .0
            .iter()
            .map(|e| DirEntry::read(e))
            .collect()
    }

    /// The root folder's entries (its `.` entry says how many).
    fn root(&self) -> Vec<DirEntry> {
        let first = self.chain(self.root, ENTRY);
        if first.len() < ENTRY {
            return Vec::new();
        }
        let count = DirEntry::read(&first).length;
        self.entries(self.root, count)
    }

    /// The files of a save's folder (without `.` and `..`).
    pub fn files(&self, folder: &DirEntry) -> Vec<DirEntry> {
        self.entries(folder.cluster, folder.length)
            .into_iter()
            .filter(|e| e.mode & EXISTS != 0 && e.name != "." && e.name != "..")
            .collect()
    }

    /// A file's bytes.
    pub fn file(&self, f: &DirEntry) -> Vec<u8> {
        self.chain(f.cluster, f.length as usize)
    }

    /// The saves on the card.
    pub fn saves(&self) -> Vec<Save> {
        self.root()
            .into_iter()
            .filter(|e| e.mode & EXISTS != 0 && e.is_dir() && e.name != "." && e.name != "..")
            .map(|folder| {
                let files = self.files(&folder);
                let size = files.iter().map(|f| f.length as u64).sum();
                let icon_sys = files.iter().find(|f| f.name == "icon.sys").map(|f| self.file(f));
                let (title, subtitle, colours) =
                    icon_sys.as_deref().and_then(icon_sys_text).unwrap_or_default();
                // The icon the list shows (`icon.sys` also names ones for
                // copying and deleting).
                let icon = icon_sys
                    .as_deref()
                    .and_then(|b| b.get(0x104..0x144))
                    .map(|n| {
                        String::from_utf8_lossy(n.split(|&c| c == 0).next().unwrap_or_default()).into_owned()
                    })
                    .and_then(|n| files.iter().find(|f| f.name == n))
                    .and_then(|f| icn::render(&self.file(f), 64));
                Save {
                    icon,
                    title,
                    subtitle,
                    colours,
                    size,
                    folder,
                }
            })
            .collect()
    }

    /// A save as a `.psu`: its folder's entry, `.`, `..`, then each file's
    /// entry and its data padded to a whole cluster.
    pub fn export_psu(&self, name: &str) -> Option<Vec<u8>> {
        let folder = self.saves().into_iter().find(|s| s.folder.name == name)?.folder;
        let files = self.files(&folder);
        let mut out = folder.raw.clone();
        out[4..8].copy_from_slice(&(files.len() as u32 + 2).to_le_bytes());
        for dot in [".", ".."] {
            let mut e = folder.raw.clone();
            e[4..8].copy_from_slice(&0u32.to_le_bytes());
            e[0x40..0x60].fill(0);
            e[0x40..0x40 + dot.len()].copy_from_slice(dot.as_bytes());
            out.extend(e);
        }
        for f in &files {
            out.extend(&f.raw);
            let mut data = self.file(f);
            data.resize(data.len().div_ceil(CLUSTER) * CLUSTER, 0xff);
            out.extend(data);
        }
        Some(out)
    }
}

/// `icon.sys`: the title's two lines (the second starts at the byte the
/// header names) and the four background colours.
fn icon_sys_text(b: &[u8]) -> Option<(String, String, [[u8; 3]; 4])> {
    if !b.starts_with(b"PS2D") || b.len() < 0x104 {
        return None;
    }
    let raw = &b[0xc0..0x104];
    let split = (le16(b, 6) as usize).min(raw.len());
    let mut colours = [[0u8; 3]; 4];
    for (i, c) in colours.iter_mut().enumerate() {
        // Each 0 to 128 (the console's 1.0), as four u32s.
        for (j, v) in c.iter_mut().enumerate() {
            *v = (le32(b, 0x10 + i * 16 + j * 4).min(128) * 255 / 128) as u8;
        }
    }
    Some((
        text::shift_jis(&raw[..split]),
        text::shift_jis(&raw[split..]),
        colours,
    ))
}

/// A PS2 card as the page shows it.
pub fn card(root: &std::path::Path, path: &std::path::Path, c: &Card) -> Shown {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let card_time = mtime(path);
    let entries = c
        .saves()
        .into_iter()
        .map(|s| {
            let [a, b, cc, d] = s.colours;
            let hex = |c: [u8; 3]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
            Entry {
                id: s.folder.name.clone(),
                serial: crate::saves::index::serial_in(&s.folder.name),
                title: if s.title.is_empty() {
                    s.folder.name.clone()
                } else {
                    s.title
                },
                subtitle: s.subtitle,
                colours: [a, b, cc, d].map(hex).to_vec(),
                blocks: s.size.div_ceil(CLUSTER as u64) as u16,
                size: s.size,
                modified: if s.folder.modified > 0 {
                    s.folder.modified
                } else {
                    card_time
                },
                path: path.to_path_buf(),
                icon: super::Icon {
                    frames: s.icon.and_then(|i| i.data_url()).into_iter().collect(),
                    ms: vec![],
                },
                ..Entry::default()
            }
        })
        .collect();
    Shown {
        name: rel.to_string_lossy().into_owned(),
        path: path.to_path_buf(),
        editable: true,
        note: None,
        entries,
        ..Shown::default()
    }
}

pub mod icn;
#[cfg(test)]
pub(crate) mod tests;
pub mod write;
