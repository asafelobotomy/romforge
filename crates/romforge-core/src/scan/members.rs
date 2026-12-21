//! Hashing one unit: a plain file, the members of a zip or 7z, or a CHD's
//! tracks.

use std::collections::HashSet;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use super::{Entry, ScanOptions, Stamp, Unit, Visit, wanted_member};
use crate::Error;
use crate::hash::{Digest, Hashes, hash_stream, hex};

/// `disks`: the SHA1s of the imported arcade DATs' disks.
pub(super) fn hash_unit(
    unit: Unit,
    stamp: Option<Stamp>,
    opts: &ScanOptions,
    disks: &HashSet<String>,
    each: &mut dyn FnMut(Visit),
) {
    // Every entry of the unit carries the file's stamp.
    let each = &mut |v: Visit| match v {
        Visit::Hashed(mut e) => {
            e.stamp = stamp;
            each(Visit::Hashed(e))
        }
        v => each(v),
    };
    let (path, result) = match unit {
        Unit::Zip(path, whole) => {
            let r = walk_zip(&path, &member_opts(opts, whole), each);
            (path, r)
        }
        Unit::SevenZ(path, whole) => {
            let r = walk_7z(&path, &member_opts(opts, whole), each);
            (path, r)
        }
        Unit::Rar(path, whole) => {
            let r = walk_rar(&path, &member_opts(opts, whole), each);
            (path, r)
        }
        Unit::Chd(path) => {
            if let Some(hashes) = known_disk(&path, disks) {
                each(Visit::Hashed(Entry {
                    stamp: None,
                    path,
                    member: String::new(),
                    hashes: Ok(hashes),
                }));
                return;
            }
            let on_disk = std::fs::metadata(&path).map_or(0, |m| m.len());
            let mut told = 0;
            let mut read = |done: u32, of: u32| {
                let now = on_disk * u64::from(done) / u64::from(of.max(1));
                // Every hundredth or so, not every hunk.
                if now - told >= on_disk / 100 && now < on_disk {
                    each(Visit::Reading(now - told));
                    told = now;
                }
            };
            let r = crate::disc::chd_members_with(&path, &mut read).map(|members| {
                for (member, hashes) in members {
                    each(Visit::Hashed(Entry {
                        stamp: None,
                        path: path.clone(),
                        member,
                        hashes: Ok(hashes),
                    }));
                }
            });
            (path, r)
        }
        Unit::File(path) => {
            let hashes = hash_file(&path).map_err(|e| e.to_string());
            each(Visit::Hashed(Entry {
                stamp: None,
                path,
                member: String::new(),
                hashes,
            }));
            return;
        }
    };
    if let Err(e) = result {
        each(Visit::Hashed(Entry {
            stamp: None,
            path,
            member: String::new(),
            hashes: Err(e.to_string()),
        }));
    }
}

/// A CHD whose header SHA1 is one of `disks`: that SHA1 is all an arcade
/// DAT gives for a disk, so a hard disk of many GiB isn't decompressed.
/// One row for the whole disk, from the header: its size and the SHA1 of
/// its data, no CRC32 or MD5.
fn known_disk(path: &Path, disks: &HashSet<String>) -> Option<Hashes> {
    if disks.is_empty() {
        return None;
    }
    let chd = chd::Chd::open(BufReader::new(File::open(path).ok()?), None).ok()?;
    let header = chd.header();
    if !disks.contains(&hex(&header.sha1()?)) {
        return None;
    }
    Some(Hashes {
        raw: Digest {
            size: header.logical_bytes(),
            crc32: String::new(),
            md5: String::new(),
            sha1: header.raw_sha1().map(|s| hex(&s)).unwrap_or_default(),
        },
        stripped: None,
        id: None,
        sheet: None,
    })
}

/// The options for an archive's members: all of them for an arcade set.
fn member_opts(opts: &ScanOptions, whole: bool) -> ScanOptions {
    ScanOptions {
        all_files: opts.all_files || whole,
        ..opts.clone()
    }
}

fn hash_file(path: &Path) -> std::io::Result<Hashes> {
    // A Z3DS file (Azahar's compressed 3DS games) is the ROM it holds: its
    // hashes, size and header ID are that ROM's (milestone 24).
    if let Some((header, inner)) = crate::z3ds::open(BufReader::new(File::open(path)?))? {
        return hash_stream(inner, header.uncompressed_size);
    }
    // A CSO, ZSO, GCZ or ECM'd track gives back the very image it was
    // made from, so it is hashed as that image and meets the DAT. One
    // that doesn't decode is hashed as the file it is, as before.
    if let Some((size, inner)) = crate::plain::open(path).ok().flatten() {
        match hash_stream(inner, size) {
            Ok(hashes) => return Ok(hashes),
            Err(e) if crate::job::stop_asked() => return Err(e),
            Err(_) => {}
        }
    }
    // A GameCube or Wii RVZ is the disc image it holds, so it meets
    // Redump's DAT (milestone 23; a Wii one encrypted again with the title
    // keys it keeps, no common key). One romforge can't read (another
    // compression, a cut file) is hashed as the file it is, as before.
    if let Ok(Some(rvz)) = crate::rvz::Rvz::open(BufReader::new(File::open(path)?))
        && matches!(rvz.disc_type, crate::rvz::GAMECUBE | crate::rvz::WII)
    {
        let size = rvz.iso_size;
        if let Ok(hashes) = rvz.iso().and_then(|iso| hash_stream(iso, size)) {
            return Ok(hashes);
        }
    }
    let file = File::open(path)?;
    let size = file.metadata()?.len();
    let mut hashes = hash_stream(BufReader::new(file), size)?;
    // A compressed disc image: its own header says what it holds.
    if hashes.id.is_none() {
        hashes.id = crate::ident::read_container(&mut BufReader::new(File::open(path)?));
    }
    // A Wii U title folder's game: its folder's `meta/meta.xml` says.
    if hashes.id.is_none() {
        hashes.id = crate::ident::wup::beside(path);
    }
    Ok(hashes)
}

fn walk_zip(path: &Path, opts: &ScanOptions, each: &mut dyn FnMut(Visit)) -> Result<(), Error> {
    let mut archive = zip::ZipArchive::new(BufReader::new(File::open(path)?))?;
    for i in 0..archive.len() {
        // Asked to stop: the rest of the members aren't opened.
        if crate::job::stop_asked() {
            break;
        }
        // One member that can't be opened (encrypted, an unsupported
        // method) is that member's error; the rest are still read.
        let name = match archive.name_for_index(i) {
            Some(Ok(n)) => n.into_owned(),
            _ => format!("#{i}"),
        };
        let mut member = match archive.by_index(i) {
            Ok(m) => m,
            Err(e) => {
                let path = path.to_path_buf();
                each(match wanted_member(&name, opts) {
                    true => Visit::Hashed(Entry {
                        stamp: None,
                        path,
                        member: name,
                        hashes: Err(e.to_string()),
                    }),
                    false => Visit::Skipped { path, member: name },
                });
                continue;
            }
        };
        if member.is_dir() {
            continue;
        }
        let name = member.name().map_or(name, |n| n.into_owned());
        if !wanted_member(&name, opts) {
            each(Visit::Skipped {
                path: path.to_path_buf(),
                member: name,
            });
            continue;
        }
        let size = member.size();
        let hashes = hash_stream(&mut member, size).map_err(|e| e.to_string());
        each(Visit::Hashed(Entry {
            stamp: None,
            path: path.to_path_buf(),
            member: name,
            hashes,
        }));
    }
    Ok(())
}

fn walk_7z(path: &Path, opts: &ScanOptions, each: &mut dyn FnMut(Visit)) -> Result<(), Error> {
    let mut archive = sevenz_rust2::ArchiveReader::open(path, sevenz_rust2::Password::empty())?;
    archive.for_each_entries(|entry, reader| {
        // Asked to stop: no more of the stream is decompressed (returning
        // false ends the walk; the archive is read again next time).
        if crate::job::stop_asked() {
            return Ok(false);
        }
        if entry.is_directory() {
            // nothing to hash
        } else if !wanted_member(entry.name(), opts) {
            // A solid archive is one stream: a member not read to its end
            // would leave the next one starting at the wrong bytes.
            std::io::copy(reader, &mut std::io::sink())?;
            each(Visit::Skipped {
                path: path.to_path_buf(),
                member: entry.name().to_owned(),
            });
        } else {
            let hashes = hash_stream(&mut *reader, entry.size()).map_err(|e| e.to_string());
            if crate::job::stop_asked() {
                return Ok(false);
            }
            if hashes.is_err() {
                let _ = std::io::copy(reader, &mut std::io::sink());
            }
            each(Visit::Hashed(Entry {
                stamp: None,
                path: path.to_path_buf(),
                member: entry.name().to_owned(),
                hashes,
            }));
        }
        Ok(true)
    })?;
    Ok(())
}

/// A RAR's members, as a 7z's: one stream for a solid archive, so a member
/// left out is passed over, not skipped. Stop ends the decoding.
fn walk_rar(path: &Path, opts: &ScanOptions, each: &mut dyn FnMut(Visit)) -> Result<(), Error> {
    for (name, _) in crate::rar::entries(path)? {
        if !wanted_member(&name, opts) {
            each(Visit::Skipped {
                path: path.to_path_buf(),
                member: name,
            });
        }
    }
    crate::rar::for_each(
        path,
        |name, _| wanted_member(name, opts),
        |name, size, reader| {
            if crate::job::stop_asked() {
                return Ok(false);
            }
            let hashes = hash_stream(reader, size).map_err(|e| e.to_string());
            if crate::job::stop_asked() {
                return Ok(false);
            }
            each(Visit::Hashed(Entry {
                stamp: None,
                path: path.to_path_buf(),
                member: name.to_owned(),
                hashes,
            }));
            Ok(true)
        },
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_gamecube_rvz_hashes_as_its_image() {
        let t = tempfile::tempdir().unwrap();
        let mut img = vec![0u8; 0x50000];
        img[..6].copy_from_slice(b"GALE01");
        img[0x1C..0x20].copy_from_slice(&[0xC2, 0x33, 0x9F, 0x3D]);
        for (i, b) in img[0x3000..].iter_mut().enumerate() {
            *b = (i % 253) as u8;
        }
        let (iso, rvz) = (t.path().join("g.iso"), t.path().join("g.rvz"));
        std::fs::write(&iso, &img).unwrap();
        let mut out = std::fs::File::create(&rvz).unwrap();
        crate::rvz::write::write(|| Ok(&img[..]), img.len() as u64, 1, &mut out).unwrap();
        drop(out);
        let (a, b) = (super::hash_file(&iso).unwrap(), super::hash_file(&rvz).unwrap());
        assert_eq!(a.raw, b.raw, "same size and hashes");
        assert_eq!(b.id.unwrap().serial.as_deref(), Some("GALE01"));
    }

    #[test]
    fn a_gcz_hashes_as_its_image_and_a_broken_one_as_itself() {
        let t = tempfile::tempdir().unwrap();
        let mut img = vec![0u8; 0x9000];
        img[..6].copy_from_slice(b"GALE01");
        img[0x1C..0x20].copy_from_slice(&[0xC2, 0x33, 0x9F, 0x3D]);
        let (iso, gcz) = (t.path().join("g.iso"), t.path().join("g.gcz"));
        std::fs::write(&iso, &img).unwrap();
        let mut packed = crate::plain::tests::gcz_of(&img, 0x4000, &[]);
        std::fs::write(&gcz, &packed).unwrap();
        let (a, b) = (super::hash_file(&iso).unwrap(), super::hash_file(&gcz).unwrap());
        assert_eq!(a.raw, b.raw, "same size and hashes");
        assert_eq!(b.id.unwrap().serial.as_deref(), Some("GALE01"));
        // Its last block cut short: the file's own hashes, its header's ID.
        packed.truncate(packed.len() - 8);
        std::fs::write(&gcz, &packed).unwrap();
        let c = super::hash_file(&gcz).unwrap();
        assert_eq!(c.raw.size, packed.len() as u64);
        assert_eq!(c.id.unwrap().image_size, Some(img.len() as u64));
    }

    #[test]
    fn a_wii_rvz_hashes_as_its_image_with_no_key() {
        let t = tempfile::tempdir().unwrap();
        let img = crate::rvz::wii::tests::wii_image();
        let (iso, rvz) = (t.path().join("w.iso"), t.path().join("w.rvz"));
        std::fs::write(&iso, &img).unwrap();
        let mut out = std::fs::File::create(&rvz).unwrap();
        let keys = crate::rvz::wii::tests::keys();
        crate::rvz::wii::write::write(|| Ok(&img[..]), img.len() as u64, &keys, 1, &mut out).unwrap();
        drop(out);
        let (a, b) = (super::hash_file(&iso).unwrap(), super::hash_file(&rvz).unwrap());
        assert_eq!(a.raw, b.raw, "same size and hashes");
    }

    #[test]
    fn a_z3ds_file_hashes_as_the_rom_it_holds() {
        let rom: Vec<u8> = (0..70_000u32).map(|i| (i * 7 % 256) as u8).collect();
        let t = tempfile::tempdir().unwrap();
        let (plain, packed) = (t.path().join("g.3ds"), t.path().join("g.zcci"));
        std::fs::write(&plain, &rom).unwrap();
        std::fs::write(&packed, crate::z3ds::tests::z3ds_of(&rom, *b"NCSD", 16)).unwrap();
        let (a, b) = (
            super::hash_file(&plain).unwrap(),
            super::hash_file(&packed).unwrap(),
        );
        assert_eq!(a.raw, b.raw, "same size and hashes");
        assert!(std::fs::metadata(&packed).unwrap().len() != rom.len() as u64);
        // Its header ID is the held file's: a CXI's product code.
        let mut cxi = vec![0u8; 0x400];
        cxi[0x100..0x104].copy_from_slice(b"NCCH");
        cxi[0x150..0x15A].copy_from_slice(b"CTR-P-AREE");
        std::fs::write(&packed, crate::z3ds::tests::z3ds_of(&cxi, *b"NCCH", 0)).unwrap();
        let id = super::hash_file(&packed).unwrap().id.unwrap();
        assert_eq!((id.kind, id.serial.as_deref()), ("3ds", Some("CTR-P-AREE")));
    }
}
