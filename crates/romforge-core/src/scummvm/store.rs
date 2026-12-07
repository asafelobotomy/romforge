use super::*;

/// Keep what ScummVM's --detect named. Returns how many folders.
pub(crate) fn remember(conn: &Connection, found: &[(PathBuf, String, String)]) -> Result<usize, Error> {
    let mut n = 0;
    // ScummVM lists a folder once per variant that fits (VGA and EGA):
    // its first is the one it would start.
    let mut seen = std::collections::BTreeSet::new();
    for (dir, code, title) in found.iter().filter(|(d, _, _)| seen.insert(d.clone())) {
        let Some(fp) = fingerprint(dir) else { continue };
        conn.execute(
            "INSERT INTO scummvm_ids (path, fingerprint, code, title) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(path) DO UPDATE SET fingerprint = excluded.fingerprint, code = excluded.code,
               title = excluded.title",
            params![dir.to_string_lossy(), fp, code, title],
        )?;
        n += 1;
    }
    Ok(n)
}

/// The scanned folders, without those inside another.
pub(crate) fn top_roots(conn: &Connection) -> Result<Vec<PathBuf>, Error> {
    let roots: Vec<PathBuf> = conn
        .prepare("SELECT path FROM scan_roots ORDER BY length(path), path")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(PathBuf::from)
        .collect();
    let mut top: Vec<PathBuf> = Vec::new();
    for r in roots {
        if !top.iter().any(|t| r.starts_with(t)) && r.is_dir() {
            top.push(r);
        }
    }
    Ok(top)
}

/// Name a folder (or a zip or 7z holding a game) as ScummVM's game `code`
/// by hand: kept like a --detect name, by a fingerprint of its files, so
/// it follows the folder, but shown as identified by you.
pub(crate) fn name_by_hand(conn: &Connection, place: &Path, code: &str, title: &str) -> Result<(), Error> {
    let fp = if place.is_dir() {
        fingerprint(place)
    } else {
        super::probe::archive_fingerprint(place)
    }
    .ok_or_else(|| Error::Search(format!("{} holds no files", place.display())))?;
    conn.execute(
        "INSERT INTO scummvm_ids (path, fingerprint, code, title, by_you) VALUES (?1, ?2, ?3, ?4, 1)
         ON CONFLICT(path) DO UPDATE SET fingerprint = excluded.fingerprint, code = excluded.code,
           title = excluded.title, by_you = 1",
        params![place.to_string_lossy(), fp, code, title],
    )?;
    Ok(())
}

/// Forget a folder named by hand; whether there was one.
pub(crate) fn forget_by_hand(conn: &Connection, place: &Path) -> Result<bool, Error> {
    Ok(conn.execute(
        "DELETE FROM scummvm_ids WHERE path = ?1 AND by_you = 1",
        [place.to_string_lossy()],
    )? > 0)
}

/// Names you gave files inside the ScummVM games at `games`, whose rows a
/// scan is about to drop (a game's files aren't hashed one by one): the
/// game's place and the first such title.
pub(crate) fn names_inside(
    conn: &Connection,
    games: &[(PathBuf, usize)],
) -> Result<Vec<(PathBuf, String)>, Error> {
    let mut out = Vec::new();
    let mut stmt = conn.prepare_cached(
        "SELECT m.title FROM files f JOIN manual_ids m ON m.sha1 = f.sha1 AND m.size = f.size
         WHERE (f.path = ?1 OR substr(f.path, 1, length(?1) + 1) = ?1 || '/') AND m.base IS NULL
         ORDER BY f.path LIMIT 1",
    )?;
    for (place, _) in games {
        let title: Option<String> =
            rusqlite::OptionalExtension::optional(stmt.query_row([place.to_string_lossy()], |r| r.get(0)))?;
        if let Some(t) = title {
            out.push((place.clone(), t));
        }
    }
    Ok(out)
}

/// Each of `carried` (from [`names_inside`]) becomes its game's name by
/// hand when nothing but its engine's files named the game (no ScummVM id,
/// titled by its folder); a name from ScummVM's list or --detect stays.
/// Whether any did.
pub(crate) fn carry_names(conn: &Connection, carried: &[(PathBuf, String)]) -> Result<bool, Error> {
    let mut any = false;
    for (place, title) in carried {
        let unnamed: bool = conn
            .query_row(
                "SELECT code = '' AND by_you = 0 FROM folder_games WHERE path = ?1",
                [place.to_string_lossy()],
                |r| r.get(0),
            )
            .unwrap_or(false);
        if unnamed {
            name_by_hand(conn, place, "", title)?;
            any = true;
        }
    }
    Ok(any)
}

/// A folder or archive named before: where, ScummVM's id, its title, and
/// whether you named it.
pub(crate) type Asked = (PathBuf, String, String, bool);

/// Folders ScummVM's --detect named before (or you did), where they are
/// now: at the same place with the same files, or (copied by import, which
/// writes a `.scummvm` file) wherever a folder with that fingerprint has
/// one. An archive is known by its member list.
fn asked_before(conn: &Connection, roots: &[PathBuf], named: &[PathBuf]) -> Result<Vec<Asked>, Error> {
    let rows: Vec<(String, String, String, String, bool)> = conn
        .prepare("SELECT path, fingerprint, code, title, by_you FROM scummvm_ids")?
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<Result<_, _>>()?;
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let free = |d: &Path| !named.iter().any(|n| d.starts_with(n));
    let mut out: Vec<Asked> = Vec::new();
    for (path, fp, code, title, by_you) in &rows {
        let p = PathBuf::from(path);
        let now = if p.is_dir() {
            fingerprint(&p)
        } else if p.is_file() {
            super::probe::archive_fingerprint(&p)
        } else {
            None
        };
        if free(&p) && now.as_ref() == Some(fp) {
            out.push((p, code.clone(), title.clone(), *by_you));
        }
    }
    let by_fp: HashMap<&str, (&str, &str, bool)> = rows
        .iter()
        .map(|(_, f, c, t, y)| (f.as_str(), (c.as_str(), t.as_str(), *y)))
        .collect();
    let mut with_id: Vec<PathBuf> = Vec::new();
    for root in roots {
        for e in walkdir::WalkDir::new(root)
            .follow_links(false)
            .into_iter()
            .filter_map(Result::ok)
        {
            if e.file_type().is_file()
                && e.file_name()
                    .to_string_lossy()
                    .to_lowercase()
                    .ends_with(".scummvm")
                && let Some(d) = e.path().parent()
                && !with_id.iter().any(|w| w == d)
            {
                with_id.push(d.to_owned());
            }
        }
    }
    for d in with_id {
        if !free(&d) || out.iter().any(|(p, _, _, _)| *p == d) {
            continue;
        }
        if let Some(fp) = fingerprint(&d)
            && let Some((code, title, by_you)) = by_fp.get(fp.as_str())
        {
            out.push((d.clone(), (*code).to_owned(), (*title).to_owned(), *by_you));
            conn.execute(
                "INSERT OR REPLACE INTO scummvm_ids (path, fingerprint, code, title, by_you)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![d.to_string_lossy(), fp, code, title, by_you],
            )?;
        }
    }
    Ok(out)
}

/// How many files a game's place holds and their size: a folder's on disk,
/// an archive's members.
fn place_stats(place: &Path) -> (usize, u64) {
    if place.is_dir() {
        return folder_stats(place);
    }
    super::packed::members(place).map_or((0, 0), |(_, m)| (m.len(), m.iter().map(|(_, s)| s).sum()))
}

/// A file parsed once and kept while its size and modification time stay
/// the same: the list is parsed after every scan, and it is 4 MB.
type Cached<T> = Mutex<Option<(PathBuf, crate::scan::Stamp, Arc<T>)>>;

fn cached<T>(slot: &Cached<T>, path: &Path, parse: fn(&str) -> Result<T, Error>) -> Result<Arc<T>, Error> {
    let stamp = crate::scan::Stamp::of(path);
    let mut slot = slot.lock().unwrap_or_else(|e| e.into_inner());
    if let (Some((p, s, v)), Some(now)) = (slot.as_ref(), stamp)
        && p == path
        && *s == now
    {
        return Ok(v.clone());
    }
    let v = Arc::new(parse(&String::from_utf8_lossy(&std::fs::read(path)?))?);
    *slot = stamp.map(|s| (path.to_owned(), s, v.clone()));
    Ok(v)
}

static LISTS: Cached<Vec<Entry>> = Mutex::new(None);

/// ScummVM's list in `list` (parsed once while the file stays the same);
/// empty when there is none.
pub(crate) fn load_list(list: Option<&Path>) -> Result<Arc<Vec<Entry>>, Error> {
    match list.filter(|p| p.is_file()) {
        Some(p) => cached(&LISTS, p, parse),
        None => Ok(Arc::default()),
    }
}

/// The ScummVM games under `root`, by the list or by what --detect named
/// before, with how many files each has: a scan passes over them whole
/// (their files are the game, named by the list, never hashed one by one).
pub(crate) fn games_under(
    conn: &Connection,
    list: Option<&Path>,
    root: &Path,
) -> Result<Vec<(PathBuf, usize)>, Error> {
    let entries = load_list(list)?;
    let roots = [root.to_owned()];
    let mut out: Vec<(PathBuf, usize)> = if entries.is_empty() {
        Vec::new()
    } else {
        detect(&entries, &roots)
            .into_iter()
            .map(|f| (f.dir, f.files))
            .collect()
    };
    let mut named: Vec<PathBuf> = out.iter().map(|(p, _)| p.clone()).collect();
    for (dir, _, _, _) in asked_before(conn, &roots, &named)? {
        if dir.starts_with(root) {
            let files = place_stats(&dir).0;
            named.push(dir.clone());
            out.push((dir, files));
        }
    }
    for r in recognise(&roots, &listed_names(&entries), &named) {
        out.push((r.place, r.files));
    }
    Ok(out)
}

/// Work out the ScummVM games again from the list in `list` (when there
/// is one), what ScummVM's --detect named before, and every scanned
/// folder. Returns how many there are.
pub(crate) fn refresh(conn: &Connection, list: Option<&Path>) -> Result<usize, Error> {
    static NAMES: Cached<HashMap<String, String>> = Mutex::new(None);
    let entries = load_list(list)?;
    // libretro's names, when its ScummVM.dat is kept beside the list.
    let names = list
        .and_then(Path::parent)
        .map(|d| d.join(crate::layout::SCUMMVM_TITLES))
        .filter(|p| p.is_file())
        .and_then(|p| cached(&NAMES, &p, titles).ok())
        .unwrap_or_default();
    let top = top_roots(conn)?;
    let found = if entries.is_empty() {
        Vec::new()
    } else {
        detect(&entries, &top)
    };
    let system = systems::by_key(systems::key!("ScummVM")).map_or(0, |s| s.id);
    conn.execute("DELETE FROM folder_games", [])?;
    let mut insert = conn.prepare(
        "INSERT OR IGNORE INTO folder_games (path, system_id, title, code, files, size, by_you)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?;
    for f in &found {
        let e = &entries[f.entry];
        let title = match names.get(&e.code) {
            Some(n) => Entry {
                title: n.clone(),
                ..e.clone()
            }
            .row_title(),
            None => e.row_title(),
        };
        insert.execute(params![
            f.dir.to_string_lossy(),
            system,
            title,
            e.code,
            f.files,
            f.size,
            false
        ])?;
    }
    let named: Vec<PathBuf> = found.iter().map(|f| f.dir.clone()).collect();
    let asked = asked_before(conn, &top, &named)?;
    for (dir, code, title, by_you) in &asked {
        let (n, size) = place_stats(dir);
        // Your own title stays as you gave it.
        let title = match (names.get(code), tag_of(title)) {
            _ if *by_you => title.clone(),
            (Some(name), Some(tag)) => format!("{name} {tag}"),
            (Some(name), None) => name.clone(),
            (None, _) => title.clone(),
        };
        insert.execute(params![
            dir.to_string_lossy(),
            system,
            title,
            code,
            n,
            size,
            by_you
        ])?;
    }
    // What neither names but holds an engine's files (in an archive,
    // where --detect never looks, or a folder it wasn't shown).
    let named: Vec<PathBuf> = named
        .into_iter()
        .chain(asked.iter().map(|(d, _, _, _)| d.clone()))
        .collect();
    let recognised = recognise(&top, &listed_names(&entries), &named);
    for r in &recognised {
        let (title, code) = title_of(r, &names);
        insert.execute(params![
            r.place.to_string_lossy(),
            system,
            title,
            code,
            r.files,
            r.size,
            false
        ])?;
    }
    Ok(found.len() + asked.len() + recognised.len())
}
