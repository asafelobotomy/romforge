//! SCI games, and SCUMM games numbered by `.lfl` rooms, still in their zip
//! or 7z: their files say the engine but not the game, and ScummVM's own
//! --detect only looks at folders. So the engine's index and resource
//! files alone (not the game's music, speech or videos) are copied out to
//! a scratch folder, ScummVM is asked about that folder, and the folder is
//! deleted. What it names is kept for the archive by a fingerprint of its
//! member list, so it is asked once.

use std::collections::{BTreeSet, HashSet};

use sha1::Sha1;

use super::*;

/// The most copied out of one archive for ScummVM to look at.
const MAX_PROBE: u64 = 256 << 20;

/// Whether a member is one the engine's detection reads.
fn wanted(engine: &str, name: &str) -> bool {
    let n = name.rsplit(['/', '\\']).next().unwrap_or(name).to_lowercase();
    match engine {
        "sci" => {
            n == "resource.map"
                || ["resource.", "resmap.", "ressci.", "message.", "altres."]
                    .iter()
                    .any(|p| {
                        n.strip_prefix(p)
                            .is_some_and(|e| e.bytes().all(|b| b.is_ascii_digit()))
                    })
        }
        _ => n.ends_with(".lfl") || n.ends_with(".lec"),
    }
}

/// An archive's member names and sizes as one SHA1 (the archive's own
/// size and time change when it is copied).
pub(crate) fn archive_fingerprint(archive: &Path) -> Option<String> {
    let (_, members) = super::packed::members(archive)?;
    let mut lines: Vec<String> = members
        .iter()
        .map(|(n, s)| format!("{}\0{s}", n.to_lowercase()))
        .collect();
    lines.sort();
    let mut h = Sha1::new();
    for l in &lines {
        h.update(l.as_bytes());
        h.update(b"\n");
    }
    Some(crate::hash::hex(&h.finalize()))
}

/// The archives under `roots` holding an SCI or numbered-room SCUMM game
/// that nothing named yet (`named`), with their fingerprints.
pub(crate) fn unnamed(
    roots: &[PathBuf],
    listed: &HashSet<String>,
    named: &[PathBuf],
) -> Vec<(Recognised, String)> {
    recognise(roots, listed, named)
        .into_iter()
        .filter(|r| r.place.is_file() && (r.engine == "sci" || (r.engine == "scumm" && r.code.is_none())))
        .filter_map(|r| archive_fingerprint(&r.place).map(|fp| (r, fp)))
        .collect()
}

/// Copy the members of `r` its engine's detection reads into `to` (made
/// fresh), keeping their folders inside the archive. False when there is
/// nothing to copy or it would be too much.
pub(crate) fn copy_out(r: &Recognised, to: &Path) -> Result<bool, Error> {
    let Some((_, members)) = super::packed::members(&r.place) else {
        return Ok(false);
    };
    let want: BTreeSet<usize> = (0..members.len())
        .filter(|&i| wanted(r.engine, &members[i].0))
        .collect();
    let total: u64 = want.iter().map(|&i| members[i].1).sum();
    if want.is_empty() || total > MAX_PROBE {
        return Ok(false);
    }
    let _ = std::fs::remove_dir_all(to);
    std::fs::create_dir_all(to)?;
    let mut failed: Option<std::io::Error> = None;
    super::packed::read_members(&r.place, &members, &want, &mut |m, reader| {
        if failed.is_some() {
            return;
        }
        let rel: PathBuf = members[m]
            .0
            .replace('\\', "/")
            .split('/')
            .filter(|c| !c.is_empty() && *c != "." && *c != "..")
            .collect();
        let out = to.join(rel);
        let r = out
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::File::create(&out))
            .and_then(|mut f| std::io::copy(&mut reader.take(MAX_PROBE), &mut f).map(|_| ()));
        if let Err(e) = r {
            failed = Some(e);
        }
    });
    match failed {
        Some(e) => Err(e.into()),
        None => Ok(true),
    }
}

/// Keep what ScummVM named for an archive (its first variant, the one it
/// would start), by the archive's fingerprint `fp`.
pub(crate) fn remember_archive(
    conn: &Connection,
    archive: &Path,
    fp: &str,
    found: &[(PathBuf, String, String)],
) -> Result<bool, Error> {
    let Some((_, code, title)) = found.first() else {
        return Ok(false);
    };
    conn.execute(
        "INSERT INTO scummvm_ids (path, fingerprint, code, title) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(path) DO UPDATE SET fingerprint = excluded.fingerprint, code = excluded.code,
           title = excluded.title, by_you = 0",
        params![archive.to_string_lossy(), fp, code, title],
    )?;
    Ok(true)
}
