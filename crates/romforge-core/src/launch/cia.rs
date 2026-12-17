//! Milestone 24: "Install into Azahar" for a 3DS CIA. Azahar has no
//! loader for a CIA: it installs one into its SD card (`-i <file>`,
//! `citra_qt.cpp` in 2126.2, which also takes a Z3DS `.zcia`) and starts
//! the installed program. romforge runs that install with its own Azahar
//! config, so the title lands on the SD card romforge's Azahar uses (the
//! user's own, when romforge points at it), and Play on the CIA then
//! starts the installed program (`installed_rom`).

use std::io::Read;

use super::*;
use crate::ident::{CiaTitle, cia_title};

/// What an install did.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CiaInstalled {
    /// The CIA's title ID, as 3dbrew writes it (`0004000000166F00`).
    pub title_id: Option<String>,
    /// The program Play now starts (a game or demo, not an update or DLC).
    pub app: Option<PathBuf>,
    /// The SD card it went to.
    pub sdmc: PathBuf,
}

/// A CIA, plain or as Z3DS: the extensions Azahar's `-i` takes.
pub fn is_cia(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("cia") || e.eq_ignore_ascii_case("zcia"))
}

/// The CIA among a game's files (path, archive member) that Install into
/// Azahar takes. One in an archive is an error: Azahar reads files only.
pub fn cia_of(files: &[(PathBuf, String)]) -> Result<Option<PathBuf>, Error> {
    if let Some(f) = files.iter().find(|f| f.1.is_empty() && is_cia(&f.0)) {
        return Ok(Some(f.0.clone()));
    }
    if let Some(f) = files.iter().find(|f| is_cia(Path::new(&f.1))) {
        return Err(Error::Launch(format!(
            "{} is inside {}: Azahar installs a CIA only from a file of its own, so unpack it first",
            f.1,
            f.0.display()
        )));
    }
    Ok(None)
}

/// A CIA's title, read from its header and TMD (through Z3DS for a
/// `.zcia`); `None` when they can't be read (cut short, not a CIA).
pub fn title_of(path: &Path) -> Option<CiaTitle> {
    const HEAD: u64 = 256 * 1024;
    let file = std::fs::File::open(path).ok()?;
    let mut head = Vec::new();
    match crate::z3ds::open(&file).ok()? {
        Some((_, inner)) => inner.take(HEAD).read_to_end(&mut head).ok()?,
        None => (&file).take(HEAD).read_to_end(&mut head).ok()?,
    };
    cia_title(&head)
}

/// Where Azahar keeps an installed title's program on `sdmc`
/// (`am.cpp` `GetMediaTitlePath`, `GetTitleContentPath`: the ID0 and ID1
/// folders are all zeros, the IDs in lowercase hex).
pub fn installed_app(sdmc: &Path, t: &CiaTitle) -> PathBuf {
    const ZEROS: &str = "00000000000000000000000000000000";
    let mut p = sdmc
        .join("Nintendo 3DS")
        .join(ZEROS)
        .join(ZEROS)
        .join("title")
        .join(format!("{:08x}", t.title_id >> 32))
        .join(format!("{:08x}", t.title_id & 0xFFFF_FFFF))
        .join("content");
    if t.dlc_layout {
        p.push("00000000");
    }
    p.join(format!("{:08x}.app", t.boot))
}

/// Azahar as romforge sets it up: the emulator, its runner, its config
/// and the SD card that config names.
fn azahar(env: &Env) -> Result<(&'static KnownEmulator, Runner, Prepare, PathBuf), Error> {
    if env.home.is_none() {
        return Err(Error::Settings(
            "romforge sets Azahar up in a RomForge folder; create one first".into(),
        ));
    }
    let e = known("azahar").ok_or_else(|| Error::Launch("Azahar is not in the table".into()))?;
    let runner = env.known(e).ok_or_else(|| {
        Error::Launch("Azahar isn't installed: install it on the Emulators page first".into())
    })?;
    let (prep, sdmc) =
        owned_sdmc(env, e).ok_or_else(|| Error::Launch("romforge doesn't set Azahar up".into()))?;
    Ok((e, runner, prep, sdmc))
}

/// Azahar's config from romforge and the SD card folder it names.
fn owned_sdmc(env: &Env, e: &KnownEmulator) -> Option<(Prepare, PathBuf)> {
    let home = env.home.as_ref()?;
    let system = systems::by_key(systems::key!("Nintendo 3DS"))?;
    let (_, prep) = owned::owned(e, home, system, &env.options(e), env.user.as_ref())?;
    let sdmc = prep
        .writes
        .iter()
        .flat_map(|w| &w.keys)
        .find(|(k, _)| k == "[Data%20Storage]sdmc_directory")
        .map(|(_, v)| PathBuf::from(v.trim_end_matches('/')))?;
    Some((prep, sdmc))
}

/// For Play: the installed program of `rom` when it is a CIA Azahar (as
/// romforge sets it up) has installed, else `None`.
pub(super) fn installed_rom(env: &Env, rom: &Path) -> Option<PathBuf> {
    if !is_cia(rom) {
        return None;
    }
    let t = title_of(rom).filter(CiaTitle::playable)?;
    let (_, sdmc) = owned_sdmc(env, known("azahar")?)?;
    Some(installed_app(&sdmc, &t)).filter(|p| p.is_file())
}

/// Why Azahar's `-i` failed, by its exit code (`InstallStatus` + 2).
fn failure(code: Option<i32>) -> &'static str {
    match code {
        Some(3) => "it couldn't open the file",
        Some(4) => "it found no file there",
        Some(5) => "the install was stopped",
        Some(6) => "the CIA is invalid",
        Some(7) => "the CIA is encrypted (Azahar installs decrypted CIAs only)",
        _ => "it stopped without saying why",
    }
}

/// Install `cia` into Azahar's SD card with romforge's Azahar config,
/// refused while Azahar runs (its title list would be stale).
pub fn install_cia(env: &Env, cia: &Path) -> Result<CiaInstalled, Error> {
    if !cia.is_file() || !is_cia(cia) {
        return Err(Error::Launch(format!("{} isn't a CIA file", cia.display())));
    }
    let (e, runner, prep, sdmc) = azahar(env)?;
    if running(e) {
        return Err(Error::Launch("Azahar is running: close it first".into()));
    }
    prepare(&prep)?;
    let cia = std::fs::canonicalize(cia).map_err(|err| Error::Launch(format!("{}: {err}", cia.display())))?;
    let home = env.home.as_ref().map(|h| h.root().to_path_buf());
    let grants: Vec<PathBuf> = cia
        .parent()
        .map(Path::to_path_buf)
        .into_iter()
        .chain(home)
        .chain(std::iter::once(sdmc.clone()))
        .collect();
    let args = vec!["-i".to_owned(), cia.to_string_lossy().into_owned()];
    let (program, args, envs) = command(&runner, args, &grants, &prep.env);
    let mut cmd = std::process::Command::new(&program);
    cmd.args(&args).envs(envs).stdin(std::process::Stdio::null());
    let out = output_within(cmd, RUN_LIMIT)
        .map_err(|err| Error::Launch(format!("{}: {err}", program.display())))?;
    if !out.status.success() {
        return Err(Error::Launch(format!(
            "Azahar didn't install {}: {}{}",
            cia.display(),
            failure(out.status.code()),
            stderr_tail(&out)
        )));
    }
    let title = title_of(&cia);
    let app = title
        .filter(CiaTitle::playable)
        .map(|t| installed_app(&sdmc, &t))
        .filter(|p| p.is_file());
    Ok(CiaInstalled {
        title_id: title.map(|t| format!("{:016X}", t.title_id)),
        app,
        sdmc,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_installed_program_is_where_azahar_puts_it() {
        let t = CiaTitle {
            title_id: 0x0004_0000_0016_6F00,
            boot: 0xA,
            dlc_layout: false,
        };
        let z = "00000000000000000000000000000000";
        assert_eq!(
            installed_app(Path::new("/sd"), &t),
            PathBuf::from(format!(
                "/sd/Nintendo 3DS/{z}/{z}/title/00040000/00166f00/content/0000000a.app"
            ))
        );
        let dlc = CiaTitle {
            dlc_layout: true,
            ..t
        };
        assert!(installed_app(Path::new("/sd"), &dlc).ends_with("content/00000000/0000000a.app"));
    }

    #[test]
    fn a_cia_in_an_archive_is_refused_and_a_loose_one_taken() {
        let loose = vec![(PathBuf::from("/g/A.cia"), String::new())];
        assert_eq!(cia_of(&loose).unwrap(), Some(PathBuf::from("/g/A.cia")));
        let zipped = vec![(PathBuf::from("/g/A.zip"), "A.cia".to_owned())];
        assert!(
            cia_of(&zipped)
                .unwrap_err()
                .to_string()
                .contains("unpack it first")
        );
        let card = vec![(PathBuf::from("/g/A.3ds"), String::new())];
        assert_eq!(cia_of(&card).unwrap(), None);
        assert!(is_cia(Path::new("x.ZCIA")) && !is_cia(Path::new("x.cci")));
    }

    #[test]
    fn azahar_s_exit_codes_say_why() {
        assert!(failure(Some(7)).contains("encrypted"));
        assert!(failure(Some(6)).contains("invalid"));
        assert!(failure(None).contains("without saying"));
    }
}
