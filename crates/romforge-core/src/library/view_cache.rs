//! The library view and its caches.

use std::path::PathBuf;

use crate::{Error, Library, view};

/// The list view kept on disk beside the database
/// (`<db>-view.json`), so opening the library doesn't build it again when
/// nothing changed: `key` says which generation of which database, built
/// by which romforge.
#[derive(serde::Serialize, serde::Deserialize)]
struct ViewSnapshot {
    key: String,
    view: view::LibraryView,
    inner: Vec<view::RowInner>,
}

impl Library {
    /// One row per game (unidentified files as their own rows) and the
    /// platforms they're on, for the app's library screen.
    pub fn library_view(&self) -> Result<view::LibraryView, Error> {
        Ok((*self.cached_view()?).clone())
    }

    /// Everything known about one row of [`Library::library_view`], without
    /// files that are gone since the last scan.
    pub fn game_detail(&self, id: &str) -> Result<view::GameDetail, Error> {
        let v = self.cached_view()?;
        let mut d = view::detail_in(&self.conn, &v, id)?;
        self.without_gone(&mut d)?;
        Ok(d)
    }

    /// The list view's generation: it changes only when something the list
    /// shows does ([`view::fingerprint`]), so an app can keep the view it
    /// has until then.
    pub fn view_generation(&self) -> Result<i64, Error> {
        // 52 bits: a JavaScript number holds it exactly.
        Ok((self.view_key()?.1 & ((1 << 52) - 1)) as i64)
    }

    /// (what SQLite says about writes, the view's fingerprint): the
    /// fingerprint is worked out again only after a write.
    fn view_key(&self) -> Result<((i64, u64), u64), Error> {
        let writes = self.writes()?;
        {
            let cache = self.view_cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((w, f, _)) = cache.as_ref()
                && *w == writes
            {
                return Ok((writes, *f));
            }
        }
        Ok((writes, view::fingerprint(&self.conn)?))
    }

    /// What SQLite says about writes on this connection: `data_version`
    /// (another connection's commits) and this one's own changes.
    fn writes(&self) -> Result<(i64, u64), Error> {
        let version: i64 = self.conn.pragma_query_value(None, "data_version", |r| r.get(0))?;
        Ok((version, self.conn.total_changes()))
    }

    /// Take `from`'s list view as this connection's own, so a connection
    /// opened for one call (a search, a preview, a quick edit) doesn't
    /// work out the fingerprint and read the snapshot again. This
    /// connection's writes are noted before `from` checks its view, so a
    /// write by anyone in between makes this one look again.
    pub fn share_view(&self, from: &Library) -> Result<(), Error> {
        let writes = self.writes()?;
        from.cached_view()?;
        let shared = from.view_cache.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some((_, fingerprint, v)) = shared {
            *self.view_cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((writes, fingerprint, v));
        }
        Ok(())
    }

    /// The library view if its generation isn't `known` (with the
    /// generation either way): an app asks again after each action and
    /// gets the whole view only when it changed.
    /// The view is the cached one itself (a big library's is megabytes:
    /// it is sent as it is, not copied first).
    pub fn library_view_since(
        &self,
        known: Option<i64>,
    ) -> Result<(i64, Option<std::sync::Arc<view::LibraryView>>), Error> {
        let generation = self.view_generation()?;
        if known == Some(generation) {
            return Ok((generation, None));
        }
        Ok((generation, Some(self.cached_view()?)))
    }

    /// The library view built afresh, ignoring every cache (to check them).
    pub fn library_view_fresh(&self) -> Result<view::LibraryView, Error> {
        view::listing(&self.conn)
    }

    /// The library view, built again only when its fingerprint changed:
    /// from memory, else the snapshot beside the database, else built (and
    /// the snapshot written).
    pub(super) fn cached_view(&self) -> Result<std::sync::Arc<view::LibraryView>, Error> {
        let (writes, fingerprint) = self.view_key()?;
        let mut cache = self.view_cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, f, v)) = cache.as_ref()
            && *f == fingerprint
        {
            let v = v.clone();
            *cache = Some((writes, fingerprint, v.clone()));
            return Ok(v);
        }
        let key = self.snapshot_key(fingerprint as i64);
        let stored = self.view_snapshot().and_then(|p| {
            let snap: ViewSnapshot = serde_json::from_slice(&std::fs::read(p).ok()?).ok()?;
            let mut v = snap.view;
            (Some(&snap.key) == key.as_ref() && v.restore(snap.inner)).then_some(v)
        });
        let v = match stored {
            Some(v) => std::sync::Arc::new(v),
            None => {
                let v = std::sync::Arc::new(view::listing(&self.conn)?);
                if let (Some(path), Some(key)) = (self.view_snapshot(), key) {
                    // A snapshot that can't be written only costs a rebuild.
                    let snap = ViewSnapshot {
                        key,
                        view: (*v).clone(),
                        inner: v.inner(),
                    };
                    if let Ok(bytes) = serde_json::to_vec(&snap) {
                        let _ = crate::atomic::write(&path, &bytes);
                    }
                }
                v
            }
        };
        *cache = Some((writes, fingerprint, v.clone()));
        Ok(v)
    }

    /// Where the view's snapshot lives: `<db>-view.json`. None in memory.
    fn view_snapshot(&self) -> Option<PathBuf> {
        let p = self.path.as_ref()?;
        Some(PathBuf::from(format!("{}-view.json", p.display())))
    }

    /// What a snapshot must say to be used: the generation, this database,
    /// and this build of romforge (its program file's time), since a new
    /// romforge may list things differently.
    fn snapshot_key(&self, generation: i64) -> Option<String> {
        let exe = std::env::current_exe().ok()?;
        let built = exe
            .metadata()
            .ok()?
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos();
        Some(format!(
            "{generation}|{}|{}|{built}|{}",
            self.path.as_ref()?.display(),
            exe.display(),
            env!("CARGO_PKG_VERSION")
        ))
    }
}
