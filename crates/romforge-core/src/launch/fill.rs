//! An emulator's arguments, filled in for a game.

use std::path::Path;

/// What an emulator's arguments are filled with.
pub(crate) struct Vars<'a> {
    pub rom: &'a Path,
    /// An arcade game's DAT name, else the file's stem.
    pub set: &'a str,
    pub core: Option<&'a Path>,
    /// romforge's config folder for the emulator, if it writes one.
    pub config: Option<&'a Path>,
    /// Its folder in the RomForge folder's `Bios/`: for a known emulator
    /// only when it holds a file (its `bios` flags come with it).
    pub bios: Option<&'a Path>,
    /// The game's system (its key).
    pub system: &'a str,
}

/// An emulator's arguments for a game: `{rom}` the file, `{dir}` its
/// folder, `{set}` the set's name, `{core}` the RetroArch core, `{config}`
/// romforge's config folder, `{bios}` its BIOS folder, `{system}` the
/// system. One pass: a value that
/// itself holds a placeholder's text (a ROM named `{set}.zip`) stays as it is.
pub(super) fn fill(args: &[impl AsRef<str>], v: &Vars) -> Vec<String> {
    let rom = v.rom.to_string_lossy();
    let dir = v.rom.parent().unwrap_or(Path::new(".")).to_string_lossy();
    let core = v.core.map(|c| c.to_string_lossy()).unwrap_or_default();
    let config = v.config.map(|c| c.to_string_lossy()).unwrap_or_default();
    let bios = v.bios.map(|c| c.to_string_lossy()).unwrap_or_default();
    let vars: [(&str, &str); 7] = [
        ("{rom}", &rom),
        ("{dir}", &dir),
        ("{set}", v.set),
        ("{core}", &core),
        ("{config}", &config),
        ("{bios}", &bios),
        ("{system}", v.system),
    ];
    args.iter()
        .map(|a| {
            let mut rest = a.as_ref();
            let mut out = String::with_capacity(rest.len());
            while let Some(i) = rest.find('{') {
                out.push_str(&rest[..i]);
                rest = &rest[i..];
                match vars.iter().find(|(k, _)| rest.starts_with(k)) {
                    Some((k, value)) => {
                        out.push_str(value);
                        rest = &rest[k.len()..];
                    }
                    None => {
                        out.push('{');
                        rest = &rest[1..];
                    }
                }
            }
            out.push_str(rest);
            out
        })
        .collect()
}
