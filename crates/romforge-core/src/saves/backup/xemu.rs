//! xemu's saves, read out of its hard disk image (`xboxhdd`): each game's
//! folder in `E:\UDATA\<title ID>\` is one save folder (`UDATA/4d530004`),
//! its name from `TitleMeta.xbx`. The image is the one romforge's config
//! points xemu at (`launch::xemu_hdd`); it is only read, and never while
//! xemu runs (the caller checks). Putting a copy back into the image is not
//! done yet (`restore` refuses).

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
    image: PathBuf,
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
        let mut parts = save.iter();
        let (udata, id) = (parts.next()?, parts.next()?);
        if udata != UDATA || parts.next().is_some() {
            return None;
        }
        self.titles.iter().find(|e| id == e.name.as_str())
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
        let mut out = Contents::new();
        for (rel, e) in self.files(save)? {
            let mut h = Sha1Writer(sha1::Sha1::new());
            self.fs.read_file(&e, &mut h)?;
            out.insert(rel, (u64::from(e.size), crate::hash::hex(&h.0.finalize())));
        }
        Ok(out)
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

    fn restorable(&self) -> bool {
        false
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
