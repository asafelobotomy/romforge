//! Every system's DATs at once: one-file DATs are downloaded on several
//! threads (each host still at its own pace, [`fetch`]) and imported here
//! in order; TOSEC packs, serial lists and clone lists as before.

use super::{fetch_one, is_one_file};
use crate::job::{Cancel, Step};
use crate::{Error, ImportedDat, Library, fetch, systems};

impl Library {
    /// [`Library::download_dats`] for every system that has a DAT source,
    /// in one batch. `each` gets the system key too.
    pub fn download_all(
        &mut self,
        extras: bool,
        each: impl FnMut(&'static str, fetch::Source, Result<Vec<ImportedDat>, Error>),
    ) -> Result<(), Error> {
        self.download_all_with(extras, &Cancel::default(), |_| {}, each)
            .map(|_| ())
    }

    /// [`Library::download_all`] that can be stopped between sources (what
    /// is imported stays; `Ok(true)`), with `progress` over every source of
    /// every system (and, inside a TOSEC pack, its DATs one by one: one
    /// system's can be hundreds).
    pub fn download_all_with(
        &mut self,
        extras: bool,
        cancel: &Cancel,
        progress: impl FnMut(Step),
        each: impl FnMut(&'static str, fetch::Source, Result<Vec<ImportedDat>, Error>),
    ) -> Result<bool, Error> {
        let keys: Vec<&'static str> = systems::SYSTEMS.iter().map(|s| s.key).collect();
        self.download_systems_with(&keys, extras, cancel, progress, each)
    }

    /// [`Library::download_all_with`] for these systems only (keys); the
    /// ones without a source are passed over.
    pub fn download_systems_with(
        &mut self,
        keys: &[&'static str],
        extras: bool,
        cancel: &Cancel,
        progress: impl FnMut(Step),
        each: impl FnMut(&'static str, fetch::Source, Result<Vec<ImportedDat>, Error>),
    ) -> Result<bool, Error> {
        let all: Vec<(&'static str, fetch::Source)> = keys
            .iter()
            .filter_map(|k| systems::by_key(k))
            .flat_map(|s| fetch::sources(s, extras).into_iter().map(|src| (s.key, src)))
            .collect();
        self.download_sources_with(&all, cancel, progress, each)
    }

    /// [`Library::download_systems_with`] for these sources, each with
    /// the key of the system it is for: the one-file ones downloaded a few
    /// at a time on several threads, imported in order.
    pub fn download_sources_with(
        &mut self,
        all: &[(&'static str, fetch::Source)],
        cancel: &Cancel,
        mut progress: impl FnMut(Step),
        mut each: impl FnMut(&'static str, fetch::Source, Result<Vec<ImportedDat>, Error>),
    ) -> Result<bool, Error> {
        let total = all.len();
        let threads = crate::parallel::threads(crate::settings::load(&self.conn)?.threads).min(4);
        self.batch(|lib| -> Result<bool, Error> {
            let mut done = 0;
            progress(step(0, total, None));
            // A few at a time, so only a few downloads wait in memory.
            for chunk in all.chunks(threads * 2) {
                if cancel.is_set() {
                    return Ok(true);
                }
                // What each one-file DAT's server said last time, to ask
                // whether it changed.
                let mut work = Vec::with_capacity(chunk.len());
                for &(key, source) in chunk {
                    let since = match is_one_file(source) {
                        true => lib.dat_since(key, &source.url().unwrap_or_default())?,
                        false => None,
                    };
                    work.push((key, source, since));
                }
                crate::parallel::map_ordered(
                    work,
                    threads,
                    |(key, source, since)| {
                        let body = is_one_file(source)
                            .then(|| fetch_one(&source.url().unwrap_or_default(), since.as_deref()));
                        (key, source, body)
                    },
                    |_, (key, source, body)| {
                        // One failing does not stop the rest.
                        let result = match body {
                            Some(Ok(got)) => lib.import_one(key, &source.url().unwrap_or_default(), got),
                            Some(Err(e)) => Err(e),
                            // Stop is heard between a TOSEC pack's DATs.
                            None => crate::job::watching(cancel, || {
                                lib.download_dat_with(key, source, &mut |i, n| {
                                    progress(step(done, total, Some((source, i, n))))
                                })
                            }),
                        };
                        each(key, source, result);
                        done += 1;
                        progress(step(done, total, None));
                    },
                );
            }
            Ok(false)
        })
    }
}

/// `done` of `total` sources, and how far into the one being imported
/// (`i` of `n` of its DATs) when it holds many.
fn step(done: usize, total: usize, within: Option<(fetch::Source, usize, usize)>) -> Step {
    let mut detail = format!("{done} of {total} DATs");
    let mut part = 0;
    if let Some((source, i, n)) = within.filter(|w| w.2 > 0) {
        part = 1000 * i.min(n) / n;
        detail = format!("{detail}; {source}: {i} of {n}");
    }
    Step::new((1000 * done + part) as u64, 1000 * total as u64, detail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack_s_dats_move_the_bar_within_its_source() {
        let s = step(105, 264, None);
        assert_eq!(
            (s.done, s.total, s.detail.as_str()),
            (105_000, 264_000, "105 of 264 DATs")
        );
        let s = step(105, 264, Some((fetch::Source::Tosec("Commodore C64"), 120, 480)));
        assert_eq!(s.done, 105_250);
        assert!(s.detail.starts_with("105 of 264 DATs; "), "{}", s.detail);
        assert!(s.detail.ends_with(": 120 of 480"), "{}", s.detail);
        assert_eq!(step(0, 3, Some((fetch::Source::Tosec("x"), 0, 0))).done, 0);
    }
}
