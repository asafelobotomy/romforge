//! RetroBIOS's emulator profiles (`api/v1/emulators.json`, MIT): for each
//! emulator or core, the files it loads. Read leniently: a hash may be one
//! value, a list, or a comma-separated list, and most fields are optional.

use serde_json::Value;

use crate::Error;

/// One emulator or core as RetroBIOS profiles it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub id: String,
    pub display_name: String,
    /// libretro core names it covers.
    pub cores: Vec<String>,
    /// RetroBIOS system ids.
    pub systems: Vec<String>,
    pub files: Vec<FileReq>,
}

/// A member of a BIOS zip (MAME-style): what RetroBIOS lists it with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    pub size: Option<u64>,
    pub sha1: Vec<String>,
    pub md5: Vec<String>,
}

/// A file an emulator loads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileReq {
    pub name: String,
    /// Where it goes, relative to the emulator's BIOS folder (else `name`).
    pub path: Option<String>,
    /// Where the standalone emulator reads it, relative to its data folder,
    /// when that differs from `path` (Dolphin's `GC/USA/IPL.bin`).
    pub standalone_path: Option<String>,
    pub required: bool,
    /// The emulator runs without it (high-level emulation).
    pub hle: bool,
    pub size: Option<u64>,
    /// Accepted hashes, lower case.
    pub sha1: Vec<String>,
    pub md5: Vec<String>,
    /// For a file listed without a hash: the hashes other profiles give a
    /// file of its name for its system (`known.rs`). A dump matching one is
    /// accepted; another is still present, not wrong.
    pub known_sha1: Vec<String>,
    pub known_md5: Vec<String>,
    /// For a file listed with a size and no hash: the hashes other
    /// emulators list for its system under another name, at its size, where
    /// no emulator lists the two names as two files (`known.rs`). A dump
    /// matching one is accepted only under this file's name (melonDS's
    /// `bios7.bin`, which DeSmuME knows as `biosnds7.rom`).
    pub alike_sha1: Vec<String>,
    pub alike_md5: Vec<String>,
    /// The RetroBIOS system it is for, when the profile covers several.
    pub system: Option<String>,
    /// An archive of several files (MAME-style BIOS zips).
    pub archive: bool,
    /// For an archive: the members it should hold, checked by contents.
    pub contents: Vec<Member>,
    /// The regions it is loaded for (a regional BIOS is needed only for
    /// games of its regions); empty: all.
    pub regions: Vec<String>,
    /// Files of one group are alternatives: one of them is enough.
    pub variant_group: Option<String>,
    /// Other names the emulator also takes it under, in the same folder.
    pub aliases: Vec<String>,
    /// The emulator takes any file in its folder that is a PS2 BIOS (found
    /// by its romdir, whatever its name: `content.rs`), within these sizes.
    pub romdir: bool,
    pub min_size: Option<u64>,
    pub max_size: Option<u64>,
    /// A folder the emulator needs files in (`type: directory`: the
    /// Switch firmware's `registered/`), present when it holds any.
    pub directory: bool,
}

impl FileReq {
    /// Where it goes under the emulator's BIOS folder.
    pub fn place(&self) -> &str {
        self.path
            .as_deref()
            .filter(|p| !p.is_empty())
            .unwrap_or(&self.name)
    }

    /// The emulator's code checks its hash.
    pub fn hashed(&self) -> bool {
        !self.sha1.is_empty() || !self.md5.is_empty()
    }

    /// `d` is a dump of it that is accepted: its size, and a SHA1 or MD5
    /// the emulator or (for a file it checks no hash of) another one knows.
    pub fn accepts(&self, d: &crate::hash::Digest) -> bool {
        self.size.is_none_or(|s| s == d.size)
            && (self.sha1.contains(&d.sha1)
                || self.md5.contains(&d.md5)
                || self.known_sha1.contains(&d.sha1)
                || self.known_md5.contains(&d.md5))
    }

    /// `d`, a file of this one's name, is accepted: [`Self::accepts`], or a
    /// dump other emulators know under another name (`alike_*`).
    pub fn accepts_named(&self, d: &crate::hash::Digest) -> bool {
        self.accepts(d)
            || (self.size == Some(d.size)
                && (self.alike_sha1.contains(&d.sha1) || self.alike_md5.contains(&d.md5)))
    }
}

/// The profiles in `bytes`, aliases resolved to what they point to
/// (`generated_at` too).
pub fn parse(bytes: &[u8]) -> Result<(Vec<Profile>, String), Error> {
    let bad = || Error::Launch("RetroBIOS's emulator list has an unexpected shape".into());
    let doc: Value = serde_json::from_slice(bytes).map_err(|_| bad())?;
    let items = doc.get("items").and_then(Value::as_array).ok_or_else(bad)?;
    let generated = doc
        .get("generated_at")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let mut out = Vec::new();
    let mut aliases = Vec::new();
    for item in items {
        let (Some(id), Some(p)) = (item.get("id").and_then(Value::as_str), item.get("profile")) else {
            continue;
        };
        if let Some(of) = p.get("alias_of").and_then(Value::as_str) {
            aliases.push((id.to_owned(), of.to_owned(), strings(p.get("cores"))));
            continue;
        }
        out.push(Profile {
            id: id.to_owned(),
            display_name: p
                .get("display_name")
                .and_then(Value::as_str)
                .unwrap_or(id)
                .to_owned(),
            cores: strings(p.get("cores")),
            systems: strings(p.get("systems")),
            files: p
                .get("files")
                .and_then(Value::as_array)
                .map(|fs| fs.iter().filter_map(file).collect())
                .unwrap_or_default(),
        });
    }
    // An alias's cores are its target's.
    for (id, of, cores) in aliases {
        if let Some(t) = out.iter_mut().find(|p| p.id == of) {
            t.cores.push(id);
            t.cores.extend(cores);
        }
    }
    super::known::tidy(&mut out);
    Ok((out, generated))
}

/// A file entry; `None` when it has no name, or when a name or path could
/// leave the BIOS folder (absolute, `..`, a drive): the list is downloaded,
/// and its paths are joined under the user's folders. A name in angle
/// brackets (`<firmware>.zip`: what you install from, not a file the
/// emulator loads) is no file either.
fn file(v: &Value) -> Option<FileReq> {
    let name = v.get("name").and_then(Value::as_str)?.to_owned();
    let path = v.get("path").and_then(Value::as_str).map(str::to_owned);
    let standalone_path = v
        .get("standalone_path")
        .and_then(Value::as_str)
        .map(str::to_owned);
    if name.is_empty()
        || name.contains('<')
        || !relative(&name)
        || [&path, &standalone_path]
            .into_iter()
            .flatten()
            .any(|p| !relative(p))
    {
        return None;
    }
    let flag = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
    Some(FileReq {
        name,
        path,
        standalone_path,
        required: flag("required"),
        hle: flag("hle_fallback"),
        size: v.get("size").and_then(Value::as_u64),
        sha1: hashes(v.get("sha1"), 40),
        md5: hashes(v.get("md5"), 32),
        system: v.get("system").and_then(Value::as_str).map(str::to_owned),
        archive: v
            .get("contents")
            .and_then(Value::as_array)
            .is_some_and(|c| !c.is_empty()),
        contents: v
            .get("contents")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|m| {
                Some(Member {
                    name: m.get("name").and_then(Value::as_str)?.to_owned(),
                    size: m.get("size").and_then(Value::as_u64),
                    sha1: hashes(m.get("sha1"), 40),
                    md5: hashes(m.get("md5"), 32),
                })
            })
            .collect(),
        regions: strings(v.get("region")),
        // `group` (a plain name) also marks alternatives: PX68k's fonts,
        // PicoDrive's Mega-CD BIOSes; pom2's per-machine objects are not.
        variant_group: v
            .get("variant_group")
            .or_else(|| v.get("group"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        aliases: strings(v.get("aliases"))
            .into_iter()
            .filter(|a| !a.is_empty() && !a.contains('/') && relative(a))
            .collect(),
        romdir: v.get("found_by").and_then(Value::as_str) == Some("content")
            && strings(v.get("validation")).iter().any(|k| k == "romdir"),
        min_size: v.get("min_size").and_then(Value::as_u64),
        max_size: v.get("max_size").and_then(Value::as_u64),
        directory: v.get("type").and_then(Value::as_str) == Some("directory"),
        ..FileReq::default()
    })
}

/// Whether `p` stays inside the folder it is joined to: only plain names
/// (no root, `.`, `..` or drive), and no `\\` (a separator on Windows).
fn relative(p: &str) -> bool {
    !p.contains('\\')
        && std::path::Path::new(p)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
}

/// One string, a list of them, or an object's keys (snes9x lists its
/// cores as an object of notes per core).
fn strings(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
        Some(Value::Object(o)) => o.keys().cloned().collect(),
        _ => Vec::new(),
    }
}

/// Hex hashes of `len` digits in a value: one, a list, or comma-separated.
fn hashes(v: Option<&Value>, len: usize) -> Vec<String> {
    strings(v)
        .iter()
        .flat_map(|s| s.split(','))
        .map(|h| h.trim().to_ascii_lowercase())
        .filter(|h| h.len() == len && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .collect()
}
