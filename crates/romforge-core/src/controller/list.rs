//! The controllers connected now, read from `/sys/class/input` (no pad
//! library needed, so the CLI has it too), named as RetroArch reserves a
//! player's controller: `vendor:product name`.

use std::path::Path;

/// A connected controller.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Pad {
    pub name: String,
    /// `054c:0ce6 DualSense`: what the "Player 1's controller" setting holds.
    pub value: String,
    /// Steam's virtual pad (every controller looks like this from Steam).
    pub steam: bool,
}

/// Whether `value` is a controller as [`Pad::value`] writes it.
pub fn is_pad(value: &str) -> bool {
    let hex = |s: &str| s.len() == 4 && s.bytes().all(|b| b.is_ascii_hexdigit());
    value
        .split_once(' ')
        .and_then(|(ids, name)| Some((ids.split_once(':')?, name)))
        .is_some_and(|((v, p), name)| hex(v) && hex(p) && !name.trim().is_empty())
}

/// The controllers connected now, each kind once, by name.
pub fn connected() -> Vec<Pad> {
    connected_in(Path::new("/sys/class/input"))
}

fn connected_in(root: &Path) -> Vec<Pad> {
    let read = |p: std::path::PathBuf| std::fs::read_to_string(p).ok().map(|s| s.trim().to_owned());
    let mut out: Vec<Pad> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("js"))
        .filter_map(|e| {
            let dev = e.path().join("device");
            let name = read(dev.join("name")).filter(|n| !n.is_empty())?;
            let vendor = read(dev.join("id/vendor"))?;
            let product = read(dev.join("id/product"))?;
            let value = format!("{vendor}:{product} {name}");
            let ids = u16::from_str_radix(&vendor, 16)
                .ok()
                .zip(u16::from_str_radix(&product, 16).ok());
            is_pad(&value).then_some(Pad {
                name,
                value,
                steam: ids == Some(super::STEAM_PAD),
            })
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name).then(a.value.cmp(&b.value)));
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pads_are_read_from_sysfs_each_kind_once() {
        let dir = tempfile::tempdir().unwrap();
        let pad = |js: &str, name: &str, v: &str, p: &str| {
            let d = dir.path().join(js).join("device/id");
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("vendor"), format!("{v}\n")).unwrap();
            std::fs::write(d.join("product"), format!("{p}\n")).unwrap();
            std::fs::write(d.parent().unwrap().join("name"), format!("{name}\n")).unwrap();
        };
        pad("js0", "Xbox Pad", "045e", "028e");
        pad("js1", "DualSense", "054c", "0ce6");
        pad("js2", "Xbox Pad", "045e", "028e");
        pad("js3", "Steam Virtual Gamepad", "28de", "11ff");
        std::fs::create_dir_all(dir.path().join("event3/device")).unwrap();
        let got = connected_in(dir.path());
        let values: Vec<&str> = got.iter().map(|p| p.value.as_str()).collect();
        assert_eq!(
            values,
            [
                "054c:0ce6 DualSense",
                "28de:11ff Steam Virtual Gamepad",
                "045e:028e Xbox Pad"
            ]
        );
        assert!(got[1].steam && !got[0].steam);
        assert!(connected_in(&dir.path().join("none")).is_empty());
    }

    #[test]
    fn a_pad_value_is_ids_then_a_name() {
        assert!(is_pad("054c:0ce6 DualSense Wireless Controller"));
        for bad in [
            "DualSense",
            "054c:0ce6",
            "54c:ce6 DualSense",
            "054c:0ce6  ",
            "zzzz:0ce6 Pad",
        ] {
            assert!(!is_pad(bad), "{bad}");
        }
    }
}
