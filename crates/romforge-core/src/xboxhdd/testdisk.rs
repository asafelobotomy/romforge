//! Tests only: a small Xbox disk made in memory, a FATX partition with the
//! files asked for, written out as a qcow2 image (some clusters compressed)
//! or a raw one. Laid out as `pyfatx` and `qemu-img` lay theirs out.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

/// A file or a folder to put on the disk.
pub enum Node {
    File(&'static str, Vec<u8>),
    Dir(&'static str, Vec<Node>),
}

/// The guest disk: only the 64 KiB blocks written.
#[derive(Default)]
pub struct Guest(BTreeMap<u64, Vec<u8>>);

const BLOCK: u64 = 1 << 16;
pub const DISK: u64 = 8 << 30;

impl Guest {
    pub fn write(&mut self, mut at: u64, mut data: &[u8]) {
        while !data.is_empty() {
            let (b, within) = (at / BLOCK, (at % BLOCK) as usize);
            let n = data.len().min(BLOCK as usize - within);
            let block = self.0.entry(b).or_insert_with(|| vec![0; BLOCK as usize]);
            block[within..within + n].copy_from_slice(&data[..n]);
            at += n as u64;
            data = &data[n..];
        }
    }
}

/// A FATX partition at (start, size) holding `root`, 16 KiB clusters.
pub fn format(g: &mut Guest, (start, size): (u64, u64), root: Vec<Node>) {
    let cluster = 0x4000u64;
    let clusters = size / cluster + 1;
    let wide = clusters >= 0xFFF0;
    let entry = if wide { 4 } else { 2 };
    let fat_len = (clusters * entry).next_multiple_of(0x1000);
    let data_at = start + 0x1000 + fat_len;
    let mut sb = b"FATX".to_vec();
    sb.extend(0x1234u32.to_le_bytes());
    sb.extend(32u32.to_le_bytes());
    sb.extend(1u32.to_le_bytes());
    g.write(start, &sb);
    let mut fat: Vec<u32> = vec![0xFFFF_FFF8, 0xFFFF_FFFF];
    let mut alloc = |g: &mut Guest, data: &[u8]| -> u32 {
        if data.is_empty() {
            return 0;
        }
        let first = fat.len() as u32;
        let n = (data.len() as u64).div_ceil(cluster) as u32;
        for i in 0..n {
            fat.push(if i + 1 == n { 0xFFFF_FFFF } else { first + i + 1 });
        }
        g.write(data_at + u64::from(first - 1) * cluster, data);
        first
    };
    let root_dir = dir(g, &mut alloc, root);
    g.write(data_at, &root_dir);
    let fat: Vec<u8> = fat
        .iter()
        .flat_map(|&v| {
            if wide {
                v.to_le_bytes().to_vec()
            } else {
                (v as u16).to_le_bytes().to_vec()
            }
        })
        .collect();
    g.write(start + 0x1000, &fat);
}

/// A folder's entries (written by the caller), its files and folders
/// allocated.
fn dir(g: &mut Guest, alloc: &mut dyn FnMut(&mut Guest, &[u8]) -> u32, nodes: Vec<Node>) -> Vec<u8> {
    let mut out = Vec::new();
    for n in nodes {
        let (name, attr, first, size) = match n {
            Node::File(name, data) => (name, 0u8, alloc(g, &data), data.len() as u32),
            Node::Dir(name, kids) => {
                let mut entries = dir(g, alloc, kids);
                entries.resize(0x4000, 0);
                (name, 0x10, alloc(g, &entries), 0)
            }
        };
        let mut e = vec![name.len() as u8, attr];
        let mut field = name.as_bytes().to_vec();
        field.resize(42, 0xFF);
        e.extend(field);
        e.extend(first.to_le_bytes());
        e.extend(size.to_le_bytes());
        e.resize(64, 0);
        out.extend(e);
    }
    // A deleted entry, to be skipped.
    let mut deleted = vec![0xE5, 0];
    deleted.resize(64, 0);
    out.extend(deleted);
    out
}

/// Write `g` as a raw image.
pub fn raw(g: &Guest, path: &Path) {
    let f = std::fs::File::create(path).unwrap();
    f.set_len(DISK).unwrap();
    let mut f = std::io::BufWriter::new(f);
    for (b, data) in &g.0 {
        use std::io::Seek;
        f.seek(std::io::SeekFrom::Start(b * BLOCK)).unwrap();
        f.write_all(data).unwrap();
    }
}

/// Write `g` as a qcow2 image (version 3, 64 KiB clusters), every other
/// block compressed with raw deflate as `qemu-img convert -c` does.
pub fn qcow2(g: &Guest, path: &Path) {
    let per_l2 = BLOCK / 8;
    let l1_size = DISK.div_ceil(BLOCK * per_l2);
    // Header, L1, refcount table, refcount block.
    let mut img = vec![0u8; 4 * BLOCK as usize];
    // References per host cluster.
    let mut refs: BTreeMap<u64, u16> = (0..4).map(|c| (c, 1)).collect();
    let mut l1 = vec![0u64; l1_size as usize];
    let mut l2s: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for (i, (b, data)) in g.0.iter().enumerate() {
        let entry = if i % 2 == 1 {
            let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            z.write_all(data).unwrap();
            let packed = z.finish().unwrap();
            // Not on a sector boundary, as qemu packs them.
            img.extend([0u8; 7]);
            let host = img.len() as u64;
            img.extend(&packed);
            let sectors = (host + packed.len() as u64 - 1) / 512 - host / 512;
            for c in host / BLOCK..=(host + packed.len() as u64 - 1) / BLOCK {
                *refs.entry(c).or_default() += 1;
            }
            (1 << 62) | (sectors << 54) | host
        } else {
            img.resize(img.len().next_multiple_of(BLOCK as usize), 0);
            let host = img.len() as u64;
            refs.insert(host / BLOCK, 1);
            img.extend(data);
            (1 << 63) | host
        };
        l2s.entry(b / per_l2).or_insert_with(|| vec![0; per_l2 as usize])[(b % per_l2) as usize] = entry;
    }
    for (i, l2) in l2s {
        img.resize(img.len().next_multiple_of(BLOCK as usize), 0);
        l1[i as usize] = (1 << 63) | img.len() as u64;
        refs.insert(img.len() as u64 / BLOCK, 1);
        img.extend(l2.iter().flat_map(|e| e.to_be_bytes()));
    }
    let mut h = Vec::new();
    h.extend(b"QFI\xfb");
    h.extend(3u32.to_be_bytes());
    h.extend(0u64.to_be_bytes()); // backing file
    h.extend(0u32.to_be_bytes());
    h.extend(16u32.to_be_bytes()); // cluster bits
    h.extend(DISK.to_be_bytes());
    h.extend(0u32.to_be_bytes()); // not encrypted
    h.extend((l1_size as u32).to_be_bytes());
    h.extend(BLOCK.to_be_bytes()); // L1 at cluster 1
    h.extend((2 * BLOCK).to_be_bytes()); // refcount table at cluster 2
    h.extend(1u32.to_be_bytes());
    h.extend([0u8; 4 + 8]); // no snapshots
    h.extend([0u8; 24]); // features
    h.extend(4u32.to_be_bytes()); // refcount order
    h.extend(104u32.to_be_bytes()); // header length
    img[..h.len()].copy_from_slice(&h);
    let l1: Vec<u8> = l1.iter().flat_map(|e| e.to_be_bytes()).collect();
    img[BLOCK as usize..BLOCK as usize + l1.len()].copy_from_slice(&l1);
    img.resize(img.len().next_multiple_of(BLOCK as usize), 0);
    // One refcount block (cluster 3) covers 32768 clusters: 2 GiB here.
    assert!(img.len() as u64 / BLOCK < BLOCK / 2);
    img[2 * BLOCK as usize..2 * BLOCK as usize + 8].copy_from_slice(&(3 * BLOCK).to_be_bytes());
    for (c, n) in refs {
        let at = (3 * BLOCK + c * 2) as usize;
        img[at..at + 2].copy_from_slice(&n.to_be_bytes());
    }
    std::fs::write(path, img).unwrap();
}
