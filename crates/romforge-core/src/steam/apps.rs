//! Steam's own copy of RetroArch (app 1118310), for starting it outside
//! Steam. Steam runs it in its Linux runtime's container (Steam Linux
//! Runtime 3.0, "sniper", app 1628350, `SteamLinuxRuntime_sniper/`), which
//! has the libraries it was built against; the host's may not. The
//! runtime's `run` script starts any program in that container without
//! Steam ("slr-for-game-developers.md" in Valve's steam-runtime-tools):
//! `run -- <program> <args>`.

use std::path::{Path, PathBuf};

use super::vdf::{self, Value};

/// Steam's RetroArch's folder in a library's `steamapps/common`.
pub const RETROARCH_DIR: &str = "RetroArch";
/// The runtime's folder in a library's `steamapps/common`.
pub const SNIPER_DIR: &str = "SteamLinuxRuntime_sniper";
/// Installs the runtime (Steam opens its install dialog).
pub const SNIPER_INSTALL: &str = "steam://install/1628350";

/// Steam's RetroArch as found: its program and, when Steam has the
/// runtime, the runtime's `run` script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamRetroArch {
    pub program: PathBuf,
    pub run: Option<PathBuf>,
}

impl SteamRetroArch {
    /// Its cores (Steam installs each core's DLC here).
    pub fn cores(&self) -> Option<PathBuf> {
        self.program.parent().map(|d| d.join("cores"))
    }
}

/// The Steam libraries of `root`: itself, then the others
/// `steamapps/libraryfolders.vdf` lists, each once.
pub fn libraries(root: &Path) -> Vec<PathBuf> {
    let mut out = vec![root.to_path_buf()];
    let text = std::fs::read_to_string(root.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    if let Ok(top) = vdf::read_text(&text)
        && let Some(Value::Map(folders)) = vdf::get(&top, "libraryfolders")
    {
        for (_, f) in folders {
            if let Value::Map(f) = f
                && let Some(p) = vdf::get_str(f, "path")
            {
                out.push(PathBuf::from(p));
            }
        }
    }
    let mut seen: Vec<PathBuf> = Vec::new();
    out.retain(|p| {
        let real = p.canonicalize().unwrap_or_else(|_| p.clone());
        let new = p.is_absolute() && !seen.contains(&real);
        seen.push(real);
        new
    });
    out
}

/// Steam's RetroArch in any library of the Steam folders `roots` (from
/// [`super::roots`]), with the sniper runtime from any of them.
pub fn retroarch_in(roots: &[PathBuf]) -> Option<SteamRetroArch> {
    let common: Vec<PathBuf> = roots
        .iter()
        .flat_map(|r| libraries(r))
        .map(|l| l.join("steamapps/common"))
        .collect();
    let program = common
        .iter()
        .map(|c| c.join(RETROARCH_DIR).join("retroarch"))
        .find(|p| crate::launch::is_executable(p))?;
    let run = common
        .iter()
        .map(|c| c.join(SNIPER_DIR).join("run"))
        .find(|p| crate::launch::is_executable(p));
    Some(SteamRetroArch { program, run })
}

/// Steam's RetroArch on this computer, if Steam has it.
pub fn retroarch() -> Option<SteamRetroArch> {
    retroarch_in(&super::roots())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exe(p: &Path) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn retroarch_and_the_runtime_are_found_in_any_library() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("Steam");
        let games = t.path().join("games");
        std::fs::create_dir_all(root.join("steamapps")).unwrap();
        std::fs::write(
            root.join("steamapps/libraryfolders.vdf"),
            format!(
                "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
                root.display(),
                games.display()
            ),
        )
        .unwrap();
        assert_eq!(libraries(&root), [root.clone(), games.clone()]);
        assert_eq!(retroarch_in(std::slice::from_ref(&root)), None, "not installed");

        let ra = games.join("steamapps/common/RetroArch/retroarch");
        exe(&ra);
        let found = retroarch_in(std::slice::from_ref(&root)).unwrap();
        assert_eq!(found.program, ra);
        assert_eq!(found.run, None, "no runtime: said, not started");
        assert_eq!(
            found.cores(),
            Some(games.join("steamapps/common/RetroArch/cores"))
        );

        let run = root.join("steamapps/common/SteamLinuxRuntime_sniper/run");
        exe(&run);
        assert_eq!(retroarch_in(&[root]).unwrap().run, Some(run));
    }
}
