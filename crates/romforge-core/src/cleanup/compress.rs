//! Milestone 23: writing a game as RVZ, Z3DS, WUA, NSZ or XCZ, then reading the new
//! file back in full: it must hold exactly the bytes it was made from (the
//! part's SHA-1, or each file of a title folder), or it is removed and the
//! original stays.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use crate::Error;

use super::parts::open_part;
use super::write::sha1_of;
use super::{Format, Item};

/// Items are written several at once already: each uses two threads.
const THREADS: usize = 2;

fn failed(out: &Path, what: impl std::fmt::Display) -> Error {
    Error::Cleanup(format!("{}: {what}", out.display()))
}

/// Write `item` to `out` and check it. For a WUA, which is hashed as
/// itself, its SHA-1 and size (worked out as it is written).
pub(crate) fn write_compressed(
    item: &Item,
    staging: &Path,
    out: &Path,
    bios: Option<&Path>,
) -> Result<Option<(String, u64)>, Error> {
    match item.format {
        Format::Rvz => rvz(item, staging, out, bios).map(|()| None),
        Format::Z3ds => z3ds(item, staging, out).map(|()| None),
        Format::Wua => wua(item, out).map(Some),
        Format::Nsp | Format::Xci => switch(item, out).map(Some),
        _ => Err(failed(out, "not a compressed format")),
    }
}

/// A file being written, hashed as it goes.
struct Hashed {
    file: File,
    sha: sha1::Sha1,
    size: u64,
}

impl std::io::Write for Hashed {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.file.write(buf)?;
        sha1::Digest::update(&mut self.sha, &buf[..n]);
        self.size += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

fn rvz(item: &Item, staging: &Path, out: &Path, bios: Option<&Path>) -> Result<(), Error> {
    let part = item.parts.first().ok_or_else(|| failed(out, "no disc image"))?;
    let open = || open_part(part, staging).map_err(|e| std::io::Error::other(e.to_string()));
    let mut head = [0u8; 0x20];
    crate::chunks::read_full(&mut open()?, &mut head)?;
    let wii = head[0x18..0x1C] == crate::rvz::wii::MAGIC;
    // A Wii disc's key, read from the user's files for this disc only.
    let keys = if wii {
        let keys = crate::keys::wii_in(bios);
        if keys.common.is_none() {
            return Err(failed(out, super::plan::WII_KEY));
        }
        Some(keys)
    } else {
        None
    };
    let mut file = File::create_new(out)?;
    let made = match &keys {
        Some(k) => crate::rvz::wii::write::write(open, part.size, k, THREADS, &mut file),
        None => crate::rvz::write::write(open, part.size, THREADS, &mut file),
    };
    made?;
    file.sync_all()?;
    drop(file);
    let back = crate::rvz::Rvz::open(BufReader::new(File::open(out)?))?
        .ok_or_else(|| failed(out, "doesn't read back as RVZ"))?;
    if sha1_of(back.iso()?)? != part.sha1 {
        return Err(failed(out, "its image doesn't hash as the original"));
    }
    Ok(())
}

fn z3ds(item: &Item, staging: &Path, out: &Path) -> Result<(), Error> {
    let part = item.parts.first().ok_or_else(|| failed(out, "no 3DS file"))?;
    let mut head = vec![0u8; crate::ident::ID_PREFIX_LEN];
    let n = crate::chunks::read_full(&mut open_part(part, staging)?, &mut head)?;
    let form = crate::ident::z3ds_form(&head[..n])
        .filter(|f| f.decrypted)
        .ok_or_else(|| failed(out, "not a decrypted 3DS file"))?;
    // A CIA's 32 MiB frames: one at a time.
    let threads = if form.frame > 1 << 20 { 1 } else { THREADS };
    let mut file = File::create_new(out)?;
    crate::z3ds::write(
        open_part(part, staging)?,
        part.size,
        form.magic,
        form.frame,
        threads,
        &mut file,
    )?;
    file.sync_all()?;
    drop(file);
    let (_, inner) = crate::z3ds::open(BufReader::new(File::open(out)?))?
        .ok_or_else(|| failed(out, "doesn't read back as Z3DS"))?;
    if sha1_of(inner)? != part.sha1 {
        return Err(failed(out, "it doesn't hash as the original"));
    }
    Ok(())
}

/// A Switch NSZ or XCZ unpacked: every NCZ restored to its NCA (checked
/// against the content ID it is named by), the new file read back in full;
/// hashed as itself (SHA-1) for the name you gave it.
fn switch(item: &Item, out: &Path) -> Result<(String, u64), Error> {
    use crate::nx::{nsz, pfs::Kind, xcz};
    let part = item.parts.first().ok_or_else(|| failed(out, "no Switch file"))?;
    let mut src = BufReader::new(File::open(&part.path)?);
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(out)?;
    let checked = if item.format == super::Format::Nsp {
        let expect = nsz::unpack(&mut src, &mut file)?;
        file.sync_all()?;
        nsz::verify(&mut BufReader::new(File::open(out)?), Kind::Pfs0, 0, &expect)?
    } else {
        let expect = xcz::unpack(&mut src, &mut file)?;
        file.sync_all()?;
        xcz::verify(&mut BufReader::new(File::open(out)?), &expect)?
    };
    checked.map_err(|why| failed(out, why))?;
    let d = crate::hash::hash_stream(
        &mut BufReader::new(File::open(out)?),
        std::fs::metadata(out)?.len(),
    )?;
    Ok((d.raw.sha1, d.raw.size))
}

/// Every file under `dir`, as (path relative to it, `/`-separated; path).
fn files_under(dir: &Path) -> Result<Vec<(String, PathBuf)>, Error> {
    let mut out = Vec::new();
    for e in walkdir::WalkDir::new(dir).follow_links(false).sort_by_file_name() {
        let e = e.map_err(std::io::Error::from)?;
        if e.file_type().is_file() {
            let rel = e.path().strip_prefix(dir).unwrap_or(e.path());
            out.push((rel.to_string_lossy().replace('\\', "/"), e.path().to_owned()));
        }
    }
    Ok(out)
}

fn wua(item: &Item, out: &Path) -> Result<(String, u64), Error> {
    let dir = item
        .folder
        .as_deref()
        .ok_or_else(|| failed(out, "no title folder"))?;
    let meta = std::fs::read_to_string(dir.join("meta/meta.xml"))?;
    let top = crate::ident::wup::wua_folder(&meta).ok_or_else(|| failed(out, "no title ID in meta.xml"))?;
    let files: Vec<(String, PathBuf)> = files_under(dir)?
        .into_iter()
        .map(|(rel, path)| (format!("{top}/{rel}"), path))
        .collect();
    let mut file = Hashed {
        file: File::create_new(out)?,
        sha: sha1::Digest::new(),
        size: 0,
    };
    crate::wua::write(&files, THREADS, &mut file)?;
    file.file.sync_all()?;
    let made = (crate::hash::hex(&sha1::Digest::finalize(file.sha)), file.size);
    let mut back = crate::wua::Archive::open(BufReader::new(File::open(out)?))
        .ok_or_else(|| failed(out, "doesn't read back as a WUA"))?;
    if back.files().len() != files.len() {
        return Err(failed(out, "it holds a different number of files"));
    }
    for (name, path) in &files {
        let inside = back
            .open_file(name)
            .ok_or_else(|| failed(out, format!("{name} is missing")))?;
        if sha1_of(inside)? != sha1_of(BufReader::new(File::open(path)?))? {
            return Err(failed(out, format!("{name} doesn't hash as the original")));
        }
    }
    Ok(made)
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;
    use crate::rvz::wii::tests::{common, wii_image};

    /// A Wii disc inside a zip, which Dolphin can't play from there,
    /// becomes an RVZ with the key in `Bios/`; without it, nothing is
    /// written and the message says which key it waits for.
    #[test]
    fn a_wii_disc_in_a_zip_becomes_an_rvz_with_the_users_key() {
        let t = tempfile::tempdir().unwrap();
        let img = wii_image();
        let zip_path = t.path().join("game.zip");
        let mut zip = zip::ZipWriter::new(File::create(&zip_path).unwrap());
        zip.start_file("Game (USA).iso", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&img).unwrap();
        zip.finish().unwrap();
        let part = super::super::Part {
            name: "Game (USA).iso".into(),
            path: zip_path,
            member: "Game (USA).iso".into(),
            size: img.len() as u64,
            sha1: sha1_of(&img[..]).unwrap(),
        };
        let item = Item {
            row_id: "1".into(),
            title: "Game (USA)".into(),
            system: "Wii".into(),
            format: Format::Rvz,
            target: t.path().join("Game (USA).rvz"),
            sidecar: None,
            parts: vec![part],
            trash: Vec::new(),
            kept: Vec::new(),
            copies: Vec::new(),
            sheet: None,
            existing: false,
            folder: None,
            code: None,
        };
        let (bios, staging, out) = (
            t.path().join("Bios"),
            t.path().join("staging"),
            t.path().join("out.rvz"),
        );
        std::fs::create_dir_all(&bios).unwrap();
        let err = write_compressed(&item, &staging, &out, Some(&bios)).unwrap_err();
        assert!(
            err.to_string().contains("waiting for the Wii common key"),
            "{err}"
        );
        assert!(!out.exists());
        std::fs::write(bios.join("common-key.bin"), common()).unwrap();
        write_compressed(&item, &staging, &out, Some(&bios)).unwrap();
        let back = crate::rvz::Rvz::open(BufReader::new(File::open(&out).unwrap()))
            .unwrap()
            .unwrap();
        assert_eq!(sha1_of(back.iso().unwrap()).unwrap(), item.parts[0].sha1);
    }
}
