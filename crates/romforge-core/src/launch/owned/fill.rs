//! Keys romforge sets only where the user hasn't: a key the file doesn't
//! have, one Qt marks as still its default (`key\default=true`), or one
//! whose value is the emulator's own "nothing" (melonDS's `-1`, a
//! keyboard device).

use super::formats::{self, Format};
use super::{ConfigWrite, read_config};
use crate::Error;

/// [`ConfigWrite::keys`] set where unset; `unset`: values that count as
/// unset too.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Fill {
    pub write: ConfigWrite,
    pub unset: Vec<String>,
    /// Keys one by one (`None`), or all of them, the rest of the file
    /// kept, when this key is unset: a device and its bindings go
    /// together.
    pub guard: Option<String>,
    /// How the file is written.
    pub how: How,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum How {
    /// Into the file's keys ([`formats::merge`]).
    Keys,
    /// Into the file's keys whatever they were: after [`How::Missing`] has
    /// made the file.
    Set,
    /// The whole file, the one key's value, when there is none yet.
    Missing,
    /// Ryujinx's `Config.json`: the first key's value (a JSON object) as
    /// Player1's `input_config` entry where Player1 has none or the
    /// keyboard's; nothing before Ryujinx has written the file.
    RyujinxInput,
}

impl Fill {
    /// Keys one by one into `write`'s file.
    pub fn keys(write: ConfigWrite, unset: &[&str]) -> Fill {
        Fill {
            write,
            unset: unset.iter().map(|u| (*u).to_owned()).collect(),
            guard: None,
            how: How::Keys,
        }
    }

    /// `write`'s keys, set whatever they were, once the fills before it
    /// are done.
    pub fn set(write: ConfigWrite) -> Fill {
        Fill {
            how: How::Set,
            ..Fill::keys(write, &[])
        }
    }

    /// `text` as the whole of `path`, when there is no file yet.
    pub fn missing(path: std::path::PathBuf, text: String) -> Fill {
        let write = ConfigWrite {
            path,
            format: Format::Whole,
            keys: vec![(String::new(), text)],
            remove: Vec::new(),
        };
        Fill {
            how: How::Missing,
            ..Fill::keys(write, &[])
        }
    }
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
    match f.how {
        How::Missing => {
            let value = w.keys.first().map(|(_, v)| v.as_str()).unwrap_or_default();
            if read_config(&w.path)?.trim().is_empty() && !value.is_empty() {
                if let Some(folder) = w.path.parent() {
                    std::fs::create_dir_all(folder)?;
                }
                crate::atomic::write(&w.path, value.as_bytes())?;
            }
            return Ok(());
        }
        How::RyujinxInput => return super::fill_json::ryujinx(w),
        How::Keys | How::Set => {}
    }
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
    let keys: Vec<(String, String)> = match &f.guard {
        _ if f.how == How::Set => w.keys.clone(),
        Some(g) if set(g) => Vec::new(),
        Some(_) => w.keys.clone(),
        None => w.keys.iter().filter(|(k, _)| !set(k)).cloned().collect(),
    };
    if !keys.is_empty() {
        if let Some(folder) = w.path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        crate::atomic::write(&w.path, formats::merge(w.format, &old, &keys, &[])?.as_bytes())?;
    }
    Ok(())
}

/// Write romforge's own files whole, their folders made first.
pub(super) fn write_whole(files: &[(std::path::PathBuf, String)]) -> Result<(), Error> {
    for (path, text) in files {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        crate::atomic::write(path, text.as_bytes())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(path: &std::path::Path, format: Format, keys: &[(&str, &str)], unset: &[&str]) -> Fill {
        Fill::keys(
            ConfigWrite {
                path: path.to_path_buf(),
                format,
                keys: keys.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect(),
                remove: Vec::new(),
            },
            unset,
        )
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
