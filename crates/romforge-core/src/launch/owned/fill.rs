//! Keys romforge sets only where the user hasn't: a key the file doesn't
//! have, one Qt marks as still its default (`key\default=true`), or one
//! whose value is the emulator's own "nothing" (melonDS's `-1`).

use super::formats::{self, Format};
use super::{ConfigWrite, read_config};
use crate::Error;

/// [`ConfigWrite::keys`] set where unset; `unset`: values that count as
/// unset too.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Fill {
    pub write: ConfigWrite,
    pub unset: Vec<String>,
}

/// The `[Section]key`s Qt marks as still their default.
fn qt_defaults(text: &str) -> Vec<String> {
    let mut section = String::new();
    let mut out = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            section = name.trim().to_owned();
        } else if let Some((k, v)) = line.split_once('=')
            && let Some(k) = k.trim().strip_suffix("\\default")
            && v.trim() == "true"
        {
            out.push(format!("[{section}]{k}"));
        }
    }
    out
}

/// Write `f`'s keys that the file leaves unset.
pub(super) fn apply(f: &Fill) -> Result<(), Error> {
    let w = &f.write;
    let old = read_config(&w.path)?;
    let there = formats::read(w.format, &old);
    let defaults = if w.format == Format::QtIni {
        qt_defaults(&old)
    } else {
        Vec::new()
    };
    let set = |k: &str| {
        !defaults.iter().any(|d| d == k)
            && there
                .iter()
                .any(|(t, v)| t == k && !f.unset.iter().any(|u| u == v.trim_matches('"')))
    };
    let keys: Vec<(String, String)> = w.keys.iter().filter(|(k, _)| !set(k)).cloned().collect();
    if !keys.is_empty() {
        crate::atomic::write(&w.path, formats::merge(w.format, &old, &keys, &[])?.as_bytes())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(path: &std::path::Path, format: Format, keys: &[(&str, &str)], unset: &[&str]) -> Fill {
        Fill {
            write: ConfigWrite {
                path: path.to_path_buf(),
                format,
                keys: keys.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect(),
                remove: Vec::new(),
            },
            unset: unset.iter().map(|u| (*u).into()).collect(),
        }
    }

    #[test]
    fn only_unset_keys_are_written() {
        let t = tempfile::tempdir().unwrap();
        let qt = t.path().join("qt-config.ini");
        std::fs::write(
            &qt,
            "[Controls]\nprofiles\\1\\button_a\\default=true\nprofiles\\1\\button_a=\"engine:keyboard,code:65\"\n\
             profiles\\1\\button_b\\default=false\nprofiles\\1\\button_b=\"mine\"\n",
        )
        .unwrap();
        apply(&fill(
            &qt,
            Format::QtIni,
            &[
                ("[Controls]profiles\\1\\button_a", "\"pad a\""),
                ("[Controls]profiles\\1\\button_b", "\"pad b\""),
            ],
            &[],
        ))
        .unwrap();
        let text = std::fs::read_to_string(&qt).unwrap();
        assert!(text.contains("profiles\\1\\button_a = \"pad a\""), "{text}");
        assert!(text.contains("profiles\\1\\button_b=\"mine\""), "{text}");

        let toml = t.path().join("melonDS.toml");
        std::fs::write(&toml, "[Instance0.Joystick]\nA = -1\nB = 0\n").unwrap();
        apply(&fill(
            &toml,
            Format::Toml,
            &[("[Instance0.Joystick]A", "1"), ("[Instance0.Joystick]B", "1")],
            &["-1"],
        ))
        .unwrap();
        let text = std::fs::read_to_string(&toml).unwrap();
        assert!(text.contains("A = 1") && text.contains("B = 0"), "{text}");
    }
}
