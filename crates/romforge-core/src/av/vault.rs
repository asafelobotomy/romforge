//! What the user does with a flagged file: quarantine it (with oysterAV,
//! into oysterAV's own vault, `oyst-cli quarantine add`; with ClamAV,
//! into romforge's `.romforge-quarantine/`, read-only), restore it, delete
//! it from quarantine, or allow it into the library. Only these, asked for
//! by the user, ever move a flagged file; a scan never does.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;

use super::record::{THREAT_COLUMNS, Threat, threat_row};
use crate::Error;

const OYST_PREFIX: &str = "oysterav:";

fn bad(why: impl Into<String>) -> Error {
    Error::Antivirus(why.into())
}

/// Flagged files: the ones still waiting for a choice, quarantined or let
/// in with a warning (`all`: every one, allowed and deleted too), newest first.
pub fn list(conn: &Connection, all: bool) -> Result<Vec<Threat>, Error> {
    let filter = if all {
        ""
    } else {
        "WHERE state IN ('held', 'warned', 'quarantined')"
    };
    let rows = conn
        .prepare(&format!(
            "SELECT {THREAT_COLUMNS} FROM av_threats {filter} ORDER BY threat_id DESC"
        ))?
        .query_map([], threat_row)?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

pub fn get(conn: &Connection, id: i64) -> Result<Threat, Error> {
    conn.query_row(
        &format!("SELECT {THREAT_COLUMNS} FROM av_threats WHERE threat_id = ?1"),
        [id],
        threat_row,
    )
    .optional()?
    .ok_or_else(|| bad(format!("no flagged file {id}")))
}

fn set(conn: &Connection, id: i64, state: &str, vault: Option<&str>) -> Result<Threat, Error> {
    conn.execute(
        "UPDATE av_threats SET state = ?2, vault = ?3 WHERE threat_id = ?1",
        params![id, state, vault],
    )?;
    get(conn, id)
}

/// Run `oyst-cli quarantine ARGS --confirm --json`: its JSON answer.
fn oyst(args: &[&str]) -> Result<Value, Error> {
    let cli = crate::oysterav::oyst_cli();
    let out = crate::host::wrap(Command::new(&cli))
        .arg("quarantine")
        .args(args)
        .args(["--confirm", "--json"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| bad(format!("could not start oysterAV: {e}")))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let answer: Option<Value> = stdout.lines().rev().find_map(|l| serde_json::from_str(l).ok());
    let failed = answer.as_ref().and_then(|v| v.get("ok")).and_then(Value::as_bool) == Some(false);
    if !out.status.success() || failed {
        let why = answer
            .as_ref()
            .and_then(|v| v.get("error"))
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| {
                String::from_utf8_lossy(&out.stderr)
                    .lines()
                    .find(|l| !l.trim().is_empty())
                    .map(|l| l.trim().to_owned())
            })
            .unwrap_or_else(|| "oysterAV refused".to_owned());
        return Err(bad(format!("oysterAV: {why}")));
    }
    Ok(answer.unwrap_or(Value::Null))
}

/// Move `from` to `to` (a copy and a removal across drives).
fn shift(from: &Path, to: &Path) -> Result<(), Error> {
    if std::fs::rename(from, to).is_err() {
        std::fs::copy(from, to)?;
        std::fs::remove_file(from)?;
    }
    Ok(())
}

fn set_mode(p: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode));
}

/// Put a flagged file out of reach. `dir`: romforge's own quarantine
/// folder, used when oysterAV is not installed.
pub fn quarantine(conn: &Connection, id: i64, dir: Option<&Path>) -> Result<Threat, Error> {
    let t = get(conn, id)?;
    if t.state != "held" && t.state != "warned" {
        return Err(bad(format!(
            "{} is {}, not waiting for a choice",
            t.path.display(),
            t.state
        )));
    }
    if !t.path.is_file() {
        return Err(bad(format!("{} is not there any more", t.path.display())));
    }
    let path = t.path.to_string_lossy().into_owned();
    let vault = if crate::oysterav::oyst_cli().is_file() {
        let v = oyst(&["add", &path, "--threat", &t.threat])?;
        let qid = v
            .get("id")
            .map(|i| i.to_string().trim_matches('"').to_owned())
            .filter(|i| !i.is_empty() && i != "null")
            .ok_or_else(|| bad("oysterAV did not say where it put the file"))?;
        format!("{OYST_PREFIX}{qid}")
    } else {
        let dir = dir.ok_or_else(|| bad("there is no folder to quarantine into"))?;
        std::fs::create_dir_all(dir)?;
        set_mode(dir, 0o700);
        let name = t
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let to: PathBuf = dir.join(format!("{id}-{name}.quarantined"));
        shift(&t.path, &to)?;
        set_mode(&to, 0o400);
        to.to_string_lossy().into_owned()
    };
    // A file let in with a warning leaves the library with it.
    conn.execute("DELETE FROM files WHERE path = ?1", [&path])?;
    set(conn, id, "quarantined", Some(&vault))
}

/// Put a quarantined file back where it was: flagged and held again.
pub fn restore(conn: &Connection, id: i64) -> Result<Threat, Error> {
    let t = get(conn, id)?;
    let Some(vault) = t.vault.as_deref().filter(|_| t.state == "quarantined") else {
        return Err(bad(format!("{} is not in quarantine", t.path.display())));
    };
    if t.path.exists() {
        return Err(bad(format!("something else is at {} now", t.path.display())));
    }
    if let Some(qid) = vault.strip_prefix(OYST_PREFIX) {
        oyst(&["restore", qid])?;
    } else {
        if let Some(parent) = t.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        shift(Path::new(vault), &t.path)?;
        set_mode(&t.path, 0o644);
    }
    if let Some(s) = crate::scan::Stamp::of(&t.path) {
        conn.execute(
            "UPDATE av_threats SET disk_size = ?2, mtime = ?3 WHERE threat_id = ?1",
            params![id, s.size, s.mtime],
        )?;
    }
    set(conn, id, "held", None)
}

/// Delete a quarantined file for good.
pub fn delete(conn: &Connection, id: i64) -> Result<Threat, Error> {
    let t = get(conn, id)?;
    let Some(vault) = t.vault.as_deref().filter(|_| t.state == "quarantined") else {
        return Err(bad(format!(
            "{} is not in quarantine (quarantine it first)",
            t.path.display()
        )));
    };
    if let Some(qid) = vault.strip_prefix(OYST_PREFIX) {
        oyst(&["delete", qid])?;
    } else {
        match std::fs::remove_file(vault) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    set(conn, id, "deleted", None)
}

/// Let a flagged file into the library (a false alarm): the next scan of
/// its folder adds it.
pub fn allow(conn: &Connection, id: i64) -> Result<Threat, Error> {
    let t = get(conn, id)?;
    if t.state != "held" && t.state != "warned" {
        return Err(bad(format!(
            "{} is {}, not waiting for a choice",
            t.path.display(),
            t.state
        )));
    }
    set(conn, id, "allowed", None)
}
