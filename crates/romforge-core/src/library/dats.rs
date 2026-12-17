//! Importing and downloading DATs.

use std::io::{BufReader, Read};
use std::path::Path;

use crate::{Error, Library, fetch, systems};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ImportedDat {
    pub dat_id: i64,
    pub name: String,
    pub system: Option<&'static str>,
    pub header_hint: Option<String>,
    pub games: usize,
    pub roms: usize,
    /// The older DAT with the same name that this import replaced.
    pub replaced: Option<i64>,
    /// The exact same file was already imported; nothing changed.
    pub unchanged: bool,
}

fn read_file(path: &Path) -> Result<Vec<u8>, Error> {
    let mut buf = Vec::new();
    BufReader::new(std::fs::File::open(path)?).read_to_end(&mut buf)?;
    Ok(buf)
}

impl Library {
    /// Import a DAT (Logiqx XML or clrmamepro text). The system is taken from `system_key` when
    /// given, else guessed from the DAT name; if neither works the DAT has no
    /// system (it still matches when a folder is scanned without a scope).
    pub fn import_dat(
        &mut self,
        path: impl AsRef<Path>,
        system_key: Option<&str>,
    ) -> Result<ImportedDat, Error> {
        let path = std::path::absolute(path.as_ref())?;
        let bytes = read_file(&path)?;
        self.import_dat_bytes(&bytes, &path.to_string_lossy(), system_key)
    }

    /// Import a DAT file, or every DAT inside a `.zip` of DATs (as No-Intro
    /// and Redump hand them out). `system_key` is refused for a zip holding
    /// more than one DAT, since they are for different systems.
    pub fn import_dats(
        &mut self,
        path: impl AsRef<Path>,
        system_key: Option<&str>,
    ) -> Result<Vec<ImportedDat>, Error> {
        let path = std::path::absolute(path.as_ref())?;
        let dats = fetch::dats_in(&read_file(&path)?)?;
        if system_key.is_some() && dats.len() > 1 {
            return Err(Error::Dat(format!(
                "{} holds {} DATs; --system applies to one",
                path.display(),
                dats.len()
            )));
        }
        self.batch(|lib| {
            dats.into_iter()
                .map(|fetch::DatBytes { member, bytes }| {
                    let source = match member {
                        Some(m) => format!("{}#{m}", path.display()),
                        None => path.to_string_lossy().into_owned(),
                    };
                    lib.import_dat_bytes(&bytes, &source, system_key)
                })
                .collect()
        })
    }

    /// Download a source's DATs and import them for `system_key`: one DAT,
    /// or every DAT of a TOSEC system. Downloading the same DAT again changes
    /// nothing; a newer one replaces the old. An empty result means the
    /// TOSEC release is already imported for this system, so the pack was not
    /// fetched (or, for `Serials`, that the list was stored).
    pub fn download_dat(
        &mut self,
        system_key: &str,
        source: fetch::Source,
    ) -> Result<Vec<ImportedDat>, Error> {
        self.download_dat_with(system_key, source, &mut |_, _| {})
    }

    /// [`Library::download_dat`], with `each(i, n)` after each of the `n`
    /// DATs of a source that holds many (a TOSEC pack's).
    pub fn download_dat_with(
        &mut self,
        system_key: &str,
        source: fetch::Source,
        each: &mut dyn FnMut(usize, usize),
    ) -> Result<Vec<ImportedDat>, Error> {
        if let fetch::Source::Serials(_) | fetch::Source::SerialDat(_) = source {
            self.download_serials(system_key, source)?;
            return Ok(Vec::new());
        }
        if let fetch::Source::TitleDb = source {
            self.download_titledb(system_key)?;
            return Ok(Vec::new());
        }
        if let fetch::Source::CloneList(..) = source {
            if let (Some(url), fetch::Source::CloneList(name, group)) = (source.url(), source) {
                let list = format!("{name} ({group})");
                let there = self.has_clone_list(system_key, &list)?;
                if let Some((body, validator)) = self.changed_list(&url, there)? {
                    self.store_clone_list(system_key, &list, &body)?;
                    super::fresh::keep(&self.conn, &url, validator.as_deref())?;
                }
            }
            return Ok(Vec::new());
        }
        if let fetch::Source::Tosec(name) = source {
            return self.download_tosec(system_key, name, each);
        }
        let url = source.url().unwrap_or_default();
        let since = self.dat_since(system_key, &url)?;
        let got = fetch_one(&url, since.as_deref())?;
        self.import_one(system_key, &url, got)
    }

    /// Import a one-DAT source's download ([`fetch_one`]); unchanged on the
    /// server, the DAT already in. The server's validator is kept for the
    /// next download.
    pub(super) fn import_one(
        &mut self,
        system_key: &str,
        url: &str,
        got: fetch::Fetched,
    ) -> Result<Vec<ImportedDat>, Error> {
        let (body, validator) = match got {
            fetch::Fetched::Unchanged => return Ok(vec![self.unchanged_dat(url)?]),
            fetch::Fetched::Body(b, v) => (b, v),
        };
        let mut dats = fetch::dats_in(&body)?;
        if dats.len() != 1 {
            return Err(Error::Dat(format!(
                "{url}: expected one DAT, found {}",
                dats.len()
            )));
        }
        let dat = dats.remove(0);
        let imported = self.import_dat_bytes(&dat.bytes, url, Some(system_key))?;
        super::fresh::keep(&self.conn, url, validator.as_deref())?;
        Ok(vec![imported])
    }

    /// Download and import every DAT of a system ([`fetch::sources`]; hacks
    /// and homebrew with `extras`), reporting each source as it finishes;
    /// one failing does not stop the rest.
    pub fn download_dats(
        &mut self,
        system_key: &str,
        extras: bool,
        mut each: impl FnMut(fetch::Source, Result<Vec<ImportedDat>, Error>),
    ) -> Result<(), Error> {
        let system =
            systems::by_key(system_key).ok_or_else(|| Error::UnknownSystem(system_key.to_owned()))?;
        let sources = fetch::sources(system, extras);
        if sources.is_empty() {
            return Err(Error::NoDownload(system.key));
        }
        self.batch(|lib| {
            for source in sources {
                let result = lib.download_dat(system.key, source);
                each(source, result);
            }
            Ok(())
        })
    }
}

/// A source that is one DAT file at its URL: downloaded on its own (on any
/// thread), then imported ([`Library::import_one`]).
pub(super) fn is_one_file(source: fetch::Source) -> bool {
    use fetch::Source::*;
    matches!(
        source,
        NoIntro(_) | Redump(_) | Hacks(_) | Homebrew(_) | Libretro(_) | Url(_) | SoftList(_)
    )
}

/// Download a one-DAT source (no database) unless it is unchanged since
/// `since` (its validator), refusing a web page.
pub(super) fn fetch_one(url: &str, since: Option<&str>) -> Result<fetch::Fetched, Error> {
    let got = fetch::get_if_changed(url, since)?
        .ok_or_else(|| Error::Http(format!("{}: HTTP 404", fetch::short(url))))?;
    if let fetch::Fetched::Body(body, _) = &got {
        let head = String::from_utf8_lossy(&body[..body.len().min(512)]).to_ascii_lowercase();
        if head.contains("<html") || head.contains("<!doctype html") {
            return Err(Error::Http(format!("{url}: got a web page, not a DAT")));
        }
    }
    Ok(got)
}

mod all;
mod tosec;

#[cfg(test)]
mod tests {
    use super::*;

    fn dat(name: &str, games: &[(&str, &str)]) -> String {
        let games: String = games
            .iter()
            .map(|(g, serial)| {
                format!(r#"<game name="{g}"><serial>{serial}</serial><rom name="{g}.gb" size="1" crc="0000000{}"/></game>"#, g.len() % 10)
            })
            .collect();
        format!(r#"<datafile><header><name>{name}</name></header>{games}</datafile>"#)
    }

    fn serials(lib: &Library) -> Vec<(String, String)> {
        lib.conn
            .prepare("SELECT title, serial FROM serials ORDER BY title")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    /// A replaced DAT's serials go with it; a game's new serial replaces
    /// its old one.
    #[test]
    fn serials_follow_their_dat() {
        let mut lib = Library::open_in_memory().unwrap();
        let v1 = dat(
            "Nintendo - Game Boy",
            &[("Gone", "DMG-AAAA"), ("Kept", "DMG-BBBB")],
        );
        let v2 = dat(
            "Nintendo - Game Boy",
            &[("Kept", "DMG-CCCC"), ("New", "DMG-DDDD")],
        );
        lib.import_dat_bytes(v1.as_bytes(), "https://example.org/gb.dat", None)
            .unwrap();
        lib.import_dat_bytes(v2.as_bytes(), "https://example.org/gb.dat", None)
            .unwrap();
        assert_eq!(
            serials(&lib),
            [
                ("Kept".into(), "DMG-CCCC".into()),
                ("New".into(), "DMG-DDDD".into())
            ]
        );
    }
}
