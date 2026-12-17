//! xemu's saves, read out of its hard disk image (`xboxhdd`): each game's
//! folder in `E:\UDATA\<title ID>\` is one save folder (`UDATA/4d530004`),
//! its name from `TitleMeta.xbx`. The image is the one romforge's config
//! points xemu at (`launch::xemu_hdd`), never touched while xemu runs (the
//! caller checks). Backups only read it; a restore ([`put`]) writes the
//! copy into free space, reads it back, links it in place of the game's
//! folder, then frees the old one (`xboxhdd::fatx::write`).

use std::io::Write;
use std::path::{Path, PathBuf};

use sha1::Digest;

use super::source::{Contents, Source};
use crate::Error;
use crate::home::Home;
use crate::launch::existing::UserDirs;
use crate::systems::key;
use crate::xboxhdd::{self, Entry, Fatx, UDATA};

/// The biggest `TitleMeta.xbx` read for a name.
const META_MOST: u32 = 64 * 1024;

/// xemu's disk, open on its data partition.
pub(super) struct Disk {
    pub(super) image: PathBuf,
    fs: Fatx,
    /// `UDATA`'s folders.
    titles: Vec<Entry>,
}

impl Disk {
    /// The image romforge's config points xemu at (`None`: there is none).
    pub(super) fn open(home: &Home, user: Option<&UserDirs>) -> Result<Option<Self>, Error> {
        let Some(image) = crate::launch::xemu_hdd(home, user) else {
            return Ok(None);
        };
        let fs = xboxhdd::data_partition(&image)
            .map_err(|e| Error::Launch(format!("{}: {e}", image.display())))?;
        let titles = match fs.find(Path::new(UDATA))? {
            Some(u) if u.dir => fs.read_dir(u.first)?.into_iter().filter(|e| e.dir).collect(),
            _ => Vec::new(),
        };
        Ok(Some(Self { image, fs, titles }))
    }

    /// The title folder `save` (`UDATA/<title ID>`).
    fn title_dir(&self, save: &Path) -> Option<&Entry> {
        let id = title_id(save)?;
        self.titles.iter().find(|e| e.name == id)
    }

    /// Copy the save folder `save` out to the host folder `to` (made).
    pub(super) fn copy_out(&self, save: &Path, to: &Path) -> Result<(), Error> {
        std::fs::create_dir_all(to)?;
        for (rel, _) in self.contents(save)? {
            let target = to.join(&rel);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            self.copy(save, &rel, &target)?;
        }
        Ok(())
    }

    fn files(&self, save: &Path) -> Result<Vec<(PathBuf, Entry)>, Error> {
        match self.title_dir(save) {
            Some(dir) => self.fs.files(dir),
            None => Ok(Vec::new()),
        }
    }
}

/// A writer that only hashes.
struct Sha1Writer(sha1::Sha1);

impl Write for Sha1Writer {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.update(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Each file below the folder `dir` → (size, SHA1).
fn tree_contents(fs: &Fatx, dir: &Entry) -> Result<Contents, Error> {
    let mut out = Contents::new();
    for (rel, e) in fs.files(dir)? {
        let mut h = Sha1Writer(sha1::Sha1::new());
        fs.read_file(&e, &mut h)?;
        out.insert(rel, (u64::from(e.size), crate::hash::hex(&h.0.finalize())));
    }
    Ok(out)
}

/// The title ID of `save` (`UDATA/<title ID>`).
fn title_id(save: &Path) -> Option<&str> {
    let mut parts = save.iter();
    let (udata, id) = (parts.next()?, parts.next()?);
    (udata == UDATA && parts.next().is_none())
        .then(|| id.to_str())
        .flatten()
}

/// Put the host folder `from` into xemu's disk as the save folder `save`,
/// over the one there now; with `None`, take `save` out. Fails with the
/// disk as it was unless the new folder is linked in (freeing the old one
/// after that only leaks space if it fails).
pub(super) fn put(
    home: &Home,
    user: Option<&UserDirs>,
    save: &Path,
    from: Option<&Path>,
) -> Result<(), Error> {
    let Some(id) = title_id(save) else {
        return Err(Error::Launch(format!(
            "{} is not an Xbox save folder",
            save.display()
        )));
    };
    let Some(image) = crate::launch::xemu_hdd(home, user) else {
        return Err(Error::Launch("xemu has no hard disk image".into()));
    };
    let mut fs = Fatx::open(xboxhdd::Disk::open_rw(&image)?, xboxhdd::DATA)?;
    let Some(udata) = fs.find(Path::new(UDATA))?.filter(|u| u.dir) else {
        return Err(Error::Launch(
            "xemu's disk has no UDATA folder yet: start a game that saves in xemu once".into(),
        ));
    };
    let new = match from {
        Some(from) => {
            let new = fs.write_tree(from, id)?;
            fs.sync()?;
            if tree_contents(&fs, &new)? != super::contents(from)? {
                let _ = fs.free_tree(&new);
                return Err(Error::Launch(format!(
                    "{} didn't read back as written",
                    save.display()
                )));
            }
            Some(new)
        }
        None => None,
    };
    if let Some(old) = fs.link(udata.first, id, new.as_ref())? {
        let _ = fs.free_tree(&old);
    }
    Ok(())
}

impl Source for Disk {
    fn system(&self) -> &'static str {
        key!("Xbox")
    }

    fn folders(&self) -> Result<Vec<PathBuf>, Error> {
        let mut out: Vec<PathBuf> = self
            .titles
            .iter()
            .map(|e| Path::new(UDATA).join(&e.name))
            .collect();
        out.sort();
        Ok(out)
    }

    fn contents(&self, save: &Path) -> Result<Contents, Error> {
        match self.title_dir(save) {
            Some(dir) => tree_contents(&self.fs, dir),
            None => Ok(Contents::new()),
        }
    }

    fn copy(&self, save: &Path, rel: &Path, to: &Path) -> Result<(), Error> {
        let Some((_, e)) = self.files(save)?.into_iter().find(|(r, _)| r == rel) else {
            return Err(Error::Launch(format!(
                "{} is gone from xemu's disk",
                save.join(rel).display()
            )));
        };
        let mut out = std::fs::File::create_new(to)?;
        self.fs.read_file(&e, &mut out)?;
        out.sync_all()?;
        Ok(())
    }

    fn place(&self, save: &Path) -> Option<PathBuf> {
        self.title_dir(save).map(|_| self.image.clone())
    }

    fn title(&self, save: &Path) -> Option<String> {
        let dir = self.title_dir(save)?;
        let meta = self
            .fs
            .read_dir(dir.first)
            .ok()?
            .into_iter()
            .find(|e| e.name.eq_ignore_ascii_case("TitleMeta.xbx"))?;
        xboxhdd::title_name(&self.fs.read_small(&meta, META_MOST).ok()??)
    }
}
