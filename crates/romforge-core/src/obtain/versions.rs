//! Each emulator's latest release, for the Emulators page: from its own
//! GitHub releases where romforge downloads its AppImage, else from
//! Flathub's listing of its Flatpak (`releases`, newest first). Kept with
//! the downloaded databases and fetched again when asked.

use std::collections::BTreeMap;
use std::path::Path;

use crate::Error;
use crate::launch::KnownEmulator;
use crate::layout::EMULATOR_VERSIONS;

/// A release: its version and the day it came out.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Release {
    pub version: String,
    /// `YYYY-MM-DD`.
    pub date: Option<String>,
    /// Where it was read: "GitHub" or "Flathub".
    pub from: String,
}

/// The list as last fetched.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Versions {
    /// When it was fetched (seconds since 1970).
    pub checked: Option<u64>,
    pub releases: BTreeMap<String, Release>,
}

pub fn load_versions(db_dir: &Path) -> Versions {
    std::fs::read(db_dir.join(EMULATOR_VERSIONS))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Fetch every emulator's latest release; one that can't be read keeps
/// what was there before. Returns the list.
pub fn refresh_versions(db_dir: &Path) -> Result<Versions, Error> {
    let mut v = load_versions(db_dir);
    for e in crate::emusettings::with_settings() {
        if e.discontinued.is_some() {
            continue;
        }
        if let Ok(Some(r)) = latest(e) {
            v.releases.insert(e.name.to_owned(), r);
        }
    }
    v.checked = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs());
    std::fs::create_dir_all(db_dir)?;
    let json = serde_json::to_vec_pretty(&v).map_err(|e| Error::Install(e.to_string()))?;
    crate::atomic::write(&db_dir.join(EMULATOR_VERSIONS), &json)?;
    Ok(v)
}

/// `e`'s latest release, if it is published somewhere romforge reads.
fn latest(e: &KnownEmulator) -> Result<Option<Release>, Error> {
    if let Some((repo, _)) = e.official_appimage {
        let body = crate::fetch::get(&format!("https://api.github.com/repos/{repo}/releases/latest"))?;
        return Ok(from_github(&body));
    }
    match e.flatpak.filter(|id| !id.is_empty()) {
        Some(id) => Ok(from_flathub(&crate::fetch::get(&format!(
            "https://flathub.org/api/v2/appstream/{id}"
        ))?)),
        None => Ok(None),
    }
}

fn from_github(body: &[u8]) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_slice(body).ok()?;
    Some(Release {
        version: v["tag_name"].as_str()?.to_owned(),
        date: v["published_at"]
            .as_str()
            .and_then(|d| d.get(..10))
            .map(str::to_owned),
        from: "GitHub".into(),
    })
}

/// Flathub's `releases` are newest first; the timestamp is a string of
/// seconds (a number in older listings).
fn from_flathub(body: &[u8]) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_slice(body).ok()?;
    let r = v["releases"].as_array()?.first()?;
    let ts = &r["timestamp"];
    let secs = ts.as_u64().or_else(|| ts.as_str().and_then(|s| s.parse().ok()));
    Some(Release {
        version: r["version"].as_str()?.to_owned(),
        date: secs.map(|s| crate::saves::backup::stamp(s)[..10].to_owned()),
        from: "Flathub".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_github_and_flathub() {
        let gh = br#"{"tag_name":"v0.0.38","published_at":"2026-11-02T10:00:00Z","assets":[]}"#;
        assert_eq!(
            from_github(gh),
            Some(Release {
                version: "v0.0.38".into(),
                date: Some("2026-11-02".into()),
                from: "GitHub".into()
            })
        );
        let fh = br#"{"id":"org.duckstation.DuckStation","releases":[{"timestamp":"1795046400","version":"v0.1-12640","type":"stable"},{"timestamp":"1790000000","version":"old"}]}"#;
        let r = from_flathub(fh).unwrap();
        assert_eq!(
            (r.version.as_str(), r.date.as_deref()),
            ("v0.1-12640", Some("2026-11-19"))
        );
        assert_eq!(
            from_flathub(br#"{"releases":[{"timestamp":1795046400,"version":"x"}]}"#)
                .unwrap()
                .date
                .as_deref(),
            Some("2026-11-19")
        );
        assert_eq!(from_flathub(br#"{"releases":[]}"#), None);
    }
}
