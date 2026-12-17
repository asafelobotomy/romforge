//! PSP and PS3 saves: a folder each (`ULUS10041DATA00`, `BLUS30443-SAVE00`)
//! holding `PARAM.SFO` (its titles, plain even when the save's data is
//! encrypted), `ICON0.PNG` and sometimes `PIC1.PNG`, as the XMB's Saved
//! Data list shows them.

use std::collections::BTreeMap;
use std::path::Path;

use base64::Engine;

use super::{Card, Entry, Icon, mtime, sorted, text};

fn le16(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

fn le32(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

/// A `PARAM.SFO`'s text values by key (numbers are left out).
pub fn param_sfo(b: &[u8]) -> Option<BTreeMap<String, String>> {
    if !b.starts_with(b"\0PSF") {
        return None;
    }
    let keys = le32(b, 8)? as usize;
    let data = le32(b, 12)? as usize;
    let count = le32(b, 16)? as usize;
    let mut out = BTreeMap::new();
    for i in 0..count.min(256) {
        let at = 20 + i * 16;
        let key_at = keys + le16(b, at)? as usize;
        let fmt = le16(b, at + 2)?;
        let len = le32(b, at + 4)? as usize;
        let val_at = data + le32(b, at + 12)? as usize;
        let key = b.get(key_at..)?;
        let key = text::latin(&key[..key.iter().position(|&c| c == 0).unwrap_or(key.len())]);
        if fmt == 0x0204 {
            out.insert(key, text::utf8(b.get(val_at..val_at + len)?));
        }
    }
    Some(out)
}

/// One save folder as the page shows it.
pub fn entry(dir: &Path) -> Option<Entry> {
    let sfo = param_sfo(&std::fs::read(dir.join("PARAM.SFO")).ok()?)?;
    let get = |k: &str| sfo.get(k).cloned().unwrap_or_default();
    let id = dir.file_name()?.to_string_lossy().into_owned();
    let pick = |a: &str, b: &str| {
        let v = get(a);
        if v.is_empty() { get(b) } else { v }
    };
    let icon = std::fs::read(dir.join("ICON0.PNG")).ok().map(|png| {
        format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(png)
        )
    });
    let (mut size, mut modified) = (0, 0);
    for e in sorted(dir) {
        if let Ok(m) = e.metadata()
            && m.is_file()
        {
            size += m.len();
            modified = modified.max(mtime(&e.path()));
        }
    }
    let title = get("TITLE");
    Some(Entry {
        serial: crate::saves::index::serial_in(&id),
        title: if title.is_empty() { id.clone() } else { title },
        subtitle: pick("SAVEDATA_TITLE", "SUB_TITLE"),
        detail: pick("SAVEDATA_DETAIL", "DETAIL"),
        size,
        modified,
        icon: Icon {
            frames: icon.into_iter().collect(),
            ms: vec![0],
        },
        picture: Some(dir.join("PIC1.PNG")).filter(|p| p.is_file()),
        path: dir.to_path_buf(),
        id,
        ..Entry::default()
    })
}

/// The save folders in `dir`, newest first, as one card.
pub fn card(dir: &Path, name: &str, editable: bool, note: Option<String>) -> Card {
    let mut entries: Vec<Entry> = sorted(dir)
        .into_iter()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| entry(&e.path()))
        .collect();
    entries.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.id.cmp(&b.id)));
    Card {
        name: name.to_owned(),
        path: dir.to_path_buf(),
        editable,
        note,
        entries,
        ..Card::default()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A PARAM.SFO with these text values.
    pub(crate) fn sfo(values: &[(&str, &str)]) -> Vec<u8> {
        let mut keys = Vec::new();
        let mut data = Vec::new();
        let mut index = Vec::new();
        for (k, v) in values {
            let val = [v.as_bytes(), b"\0"].concat();
            index.extend((keys.len() as u16).to_le_bytes());
            index.extend(0x0204u16.to_le_bytes());
            index.extend((val.len() as u32).to_le_bytes());
            index.extend((val.len() as u32).to_le_bytes());
            index.extend((data.len() as u32).to_le_bytes());
            keys.extend(k.as_bytes());
            keys.push(0);
            data.extend(val);
        }
        let key_at = 20 + index.len();
        let data_at = key_at + keys.len();
        let mut out = b"\0PSF".to_vec();
        out.extend(0x101u32.to_le_bytes());
        out.extend((key_at as u32).to_le_bytes());
        out.extend((data_at as u32).to_le_bytes());
        out.extend((values.len() as u32).to_le_bytes());
        out.extend(index);
        out.extend(keys);
        out.extend(data);
        out
    }

    #[test]
    fn a_save_folder_shows_its_titles_and_icon() {
        let dir = tempfile::tempdir().unwrap();
        let save = dir.path().join("ULUS10041DATA00");
        std::fs::create_dir(&save).unwrap();
        let p = sfo(&[
            ("TITLE", "Lumines"),
            ("SAVEDATA_TITLE", "System data"),
            ("SAVEDATA_DETAIL", "Score"),
        ]);
        std::fs::write(save.join("PARAM.SFO"), p).unwrap();
        std::fs::write(save.join("ICON0.PNG"), b"\x89PNG").unwrap();
        std::fs::create_dir(dir.path().join("empty")).unwrap();
        let c = card(dir.path(), "Memory Stick", true, None);
        assert_eq!(c.entries.len(), 1);
        let e = &c.entries[0];
        assert_eq!(
            (e.title.as_str(), e.subtitle.as_str(), e.detail.as_str()),
            ("Lumines", "System data", "Score")
        );
        assert_eq!(e.serial.as_deref(), Some("ULUS-10041"));
        assert!(e.icon.frames[0].starts_with("data:image/png;base64,"));
        assert_eq!(e.picture, None);
        assert!(param_sfo(b"nope").is_none());
    }
}
