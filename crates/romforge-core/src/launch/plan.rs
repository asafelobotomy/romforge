use super::*;

/// [`super::start::start`], with frame generation and the filter as set for the game.
fn start(
    conn: &Connection,
    env: &Env,
    game: &str,
    system_key: &str,
    files: &[(PathBuf, String)],
    emulator: Option<&str>,
) -> Result<LaunchSpec, Error> {
    let mut spec = super::start::start(conn, env, game, system_key, files, emulator)?;
    crate::framegen::add(conn, env, &mut spec)?;
    crate::filters::add(conn, env, &mut spec)?;
    Ok(spec)
}

pub(super) fn describe(r: &Runner) -> String {
    match r {
        Runner::Program(p) => p.display().to_string(),
        Runner::Flatpak { id, .. } => format!("flatpak run {id}"),
        Runner::SteamRuntime { run, program } => format!("{} -- {}", run.display(), program.display()),
    }
}

/// A matched file of a game, or one you named in Search: (game, system key,
/// path on disk, member).
fn candidates(conn: &Connection, query: &str) -> Result<Vec<(String, String, PathBuf, String)>, Error> {
    let as_path = std::fs::canonicalize(query).ok();
    let mut stmt = conn.prepare(
        concat!("SELECT name, key, path, member FROM (
         SELECT g.name AS name, s.key AS key, f.path AS path, f.member AS member
         FROM files f JOIN matches m ON m.file_id = f.file_id AND m.out_of_scope = 0
              AND m.via IN ", crate::report::strong!(), "
         JOIN roms r ON r.rom_id = m.rom_id JOIN games g ON g.game_id = r.game_id
         JOIN dats d ON d.dat_id = g.dat_id JOIN systems s ON s.system_id = d.system_id
         WHERE f.status = 'matched' AND (f.path = ?1 OR g.name = ?2 OR (?1 IS NULL AND g.name LIKE '%' || ?3 || '%' ESCAPE '\\'))
         UNION
         SELECT mi.title, s.key, f.path, f.member
         FROM files f JOIN manual_ids mi ON mi.sha1 = f.sha1 AND mi.size = f.size
         JOIN systems s ON s.system_id = mi.system_id
         WHERE f.status = 'manual' AND (f.path = ?1 OR mi.title = ?2 OR (?1 IS NULL AND mi.title LIKE '%' || ?3 || '%' ESCAPE '\\'))
         ) ORDER BY name <> ?2, name, path, member"),
    )?;
    let rows = stmt.query_map(
        params![
            as_path.map(|p| p.to_string_lossy().into_owned()),
            query,
            crate::like_escape(query)
        ],
        |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                PathBuf::from(r.get::<_, String>(2)?),
                r.get(3)?,
            ))
        },
    )?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Work out how to start `query` (a game name, part of one, or a file path)
/// with `emulator` (a name from [`status`]) or the best installed one.
pub fn plan(conn: &Connection, env: &Env, query: &str, emulator: Option<&str>) -> Result<LaunchSpec, Error> {
    let found = candidates(conn, query)?;
    if found.is_empty() {
        // A file that isn't in the library (opened from a file manager): its
        // extension names the system when only one uses it. Never a match
        // (house rule 8), just enough to start it.
        if let Some(spec) = loose_file(conn, env, query, emulator)? {
            return Ok(spec);
        }
        // A game that is a folder (ScummVM, DOS) by its title.
        let view = crate::view::library(conn)?;
        let q = query.to_lowercase();
        let folders: Vec<&crate::view::GameRow> = view
            .rows
            .iter()
            .filter(|r| r.folder.is_some() && r.playable)
            .filter(|r| r.title == query || r.title.to_lowercase().contains(&q))
            .collect();
        return match folders.as_slice() {
            [] => Err(Error::Launch(format!("no matched file for {query:?}"))),
            [one] => plan_row_in(conn, env, &view, &one.id, emulator),
            many => match many.iter().find(|r| r.title == query) {
                Some(r) => plan_row_in(conn, env, &view, &r.id, emulator),
                None => Err(Error::Launch(format!(
                    "{query:?} matches several games: {}",
                    many.iter()
                        .take(5)
                        .map(|r| r.title.as_str())
                        .collect::<Vec<_>>()
                        .join(" | ")
                ))),
            },
        };
    };
    // A game is a title on a system: the same title on two systems is two
    // games, never one game with both's files.
    let mut games: std::collections::BTreeSet<(&str, &str)> =
        found.iter().map(|f| (f.0.as_str(), f.1.as_str())).collect();
    if games.iter().any(|g| g.0 == query) {
        games.retain(|g| g.0 == query);
    }
    // A track identical in several regions' discs (or a file two
    // revisions share) matches games you don't have: only those the
    // library lists as yours are offered, when there are any.
    if games.len() > 1 {
        let view = crate::view::library(conn)?;
        let listed = |g: &(&str, &str)| {
            view.rows
                .iter()
                .any(|r| r.playable && r.title == g.0 && r.system.as_deref() == Some(g.1))
        };
        if games.iter().any(listed) {
            games.retain(listed);
        }
    }
    // A disc the DAT lists under two names (the same files in both) is one
    // game to start: either name opens the same files.
    if games.len() > 1 {
        let files_of = |g: &(&str, &str)| -> std::collections::BTreeSet<(&Path, &str)> {
            found
                .iter()
                .filter(|f| (f.0.as_str(), f.1.as_str()) == *g)
                .map(|f| (f.2.as_path(), f.3.as_str()))
                .collect()
        };
        let first = games.iter().next().map(files_of);
        if games.iter().all(|g| Some(files_of(g)) == first) {
            let keep = *games.iter().next().expect("more than one");
            games.retain(|g| *g == keep);
        }
    }
    let (game, system_key) = match games.iter().collect::<Vec<_>>().as_slice() {
        [one] => **one,
        many => {
            let some: Vec<String> = many.iter().take(5).map(|(t, s)| format!("{t} ({s})")).collect();
            return Err(Error::Launch(format!(
                "{query:?} matches several games: {}",
                some.join(" | ")
            )));
        }
    };
    let files: Vec<(PathBuf, String)> = found
        .iter()
        .filter(|f| f.0 == game && f.1 == system_key)
        .map(|f| (f.2.clone(), f.3.clone()))
        .collect();
    begin(conn, env, game, system_key, &files, emulator)
}

/// Work out how to start one row of the library (as [`crate::view`] lists
/// it): exactly its files, whatever else shares its title.
pub fn plan_row(
    conn: &Connection,
    env: &Env,
    row_id: &str,
    emulator: Option<&str>,
) -> Result<LaunchSpec, Error> {
    plan_row_in(conn, env, &crate::view::library(conn)?, row_id, emulator)
}

/// [`plan_row`] with the library's view already built (the library keeps
/// one: a launch never builds it again).
pub fn plan_row_in(
    conn: &Connection,
    env: &Env,
    v: &crate::view::LibraryView,
    row_id: &str,
    emulator: Option<&str>,
) -> Result<LaunchSpec, Error> {
    let row = v
        .rows
        .iter()
        .find(|r| r.id == row_id)
        .ok_or_else(|| Error::Launch(format!("no library row {row_id:?}")))?;
    // A ScummVM game still in its archive plays from its copy in the
    // cache, once Play has unpacked one there.
    let cached = row
        .folder
        .as_deref()
        .filter(|_| row.packed)
        .and_then(|f| crate::cleanup::cached_copy(Path::new(f)));
    if !row.playable && cached.is_none() {
        return Err(Error::Launch(if row.packed {
            format!("{} is still in its archive: unpack it first", row.title)
        } else {
            format!("{} isn't identified yet (Search), so it isn't started", row.title)
        }));
    }
    let system = row
        .system
        .clone()
        .ok_or_else(|| Error::Launch(format!("{} has no platform", row.title)))?;
    let mut stmt = conn.prepare_cached("SELECT path, member FROM files WHERE file_id = ?1")?;
    let mut files = Vec::new();
    for id in row.file_ids() {
        let (path, member): (String, String) = stmt.query_row([id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        files.push((PathBuf::from(path), member));
    }
    files.sort();
    // An arcade game's files are in its own set's zip and its parent's and
    // BIOS's: start the one named after the game (a clone in a merged set
    // has none: then its parent's).
    if systems::by_key(&system).is_some_and(|s| s.arcade) {
        let named = |f: &(PathBuf, String)| f.0.file_stem().is_some_and(|s| s.to_string_lossy() == row.title);
        if let Some(own) = files.iter().find(|f| named(f)).cloned() {
            files.retain(|f| f.0 == own.0);
        }
    }
    if let Some(dir) = cached {
        crate::cleanup::mark_played(&dir); // kept by "after N days" (Settings)
        files = vec![(dir, String::new())];
    } else if let Some(folder) = &row.folder {
        let folder = PathBuf::from(folder);
        // A DOS game in a folder starts from its program (DOSBox mounts the
        // folder around it); in an archive, from the archive. A folder of
        // its own (ScummVM) is handed over as the folder.
        let dos = systems::by_key(&system).is_some_and(|s| s.folders == systems::Folders::Zip);
        if folder.is_dir() {
            let program = files
                .iter()
                .find(|f| dos && f.1.is_empty() && crate::view::is_program(&f.0.to_string_lossy()))
                .cloned();
            files = vec![program.unwrap_or((folder, String::new()))];
        } else {
            files.retain(|f| f.0 == folder && !f.1.is_empty());
        }
    }
    // The emulator picked for this game, unless one is asked for; if it
    // has gone, romforge's own choice.
    if emulator.is_none()
        && let Some(mine) = crate::user_games::emulator(conn, &system, &row.title)?
        && let Ok(spec) = start(conn, env, &row.title, &system, &files, Some(&mine))
    {
        return Ok(spec);
    }
    begin(conn, env, &row.title, &system, &files, emulator)
}

/// An existing file that no library row owns, started by its extension's
/// system. `None` when `query` isn't a file or its extension is shared
/// (`.bin`, `.iso`): those need the library's identification.
fn loose_file(
    conn: &Connection,
    env: &Env,
    query: &str,
    emulator: Option<&str>,
) -> Result<Option<LaunchSpec>, Error> {
    let path = Path::new(query);
    if !path.is_file() {
        return Ok(None);
    }
    let Some(system) = path
        .extension()
        .and_then(|e| e.to_str())
        .and_then(systems::by_extension)
    else {
        return Ok(None);
    };
    let path = std::fs::canonicalize(path).map_err(|e| Error::Launch(format!("{query}: {e}")))?;
    let title = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| query.to_string());
    begin(conn, env, &title, system.key, &[(path, String::new())], emulator).map(Some)
}

/// [`start`] with the platform's emulator the user picked, unless one is
/// asked for; if it has gone or can't start this game, romforge's
/// recommendation, saying why the pick was passed over.
fn begin(
    conn: &Connection,
    env: &Env,
    game: &str,
    system_key: &str,
    files: &[(PathBuf, String)],
    emulator: Option<&str>,
) -> Result<LaunchSpec, Error> {
    let Some(mine) = emulator
        .is_none()
        .then(|| platform_picked(conn, system_key))
        .transpose()?
        .flatten()
    else {
        return start(conn, env, game, system_key, files, emulator);
    };
    match start(conn, env, game, system_key, files, Some(&mine)) {
        Ok(spec) => Ok(spec),
        Err(e) => {
            let mut spec = start(conn, env, game, system_key, files, None)?;
            let why = match e {
                Error::Launch(m) => m,
                e => e.to_string(),
            };
            spec.skipped
                .insert(0, format!("{} (your pick for {system_key}): {why}", label(&mine)));
            Ok(spec)
        }
    }
}
