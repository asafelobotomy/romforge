//! "Add to uQ search" for a romforge that can't install into `/usr` (the
//! AppImage): the launcher provider as the user's own files, with the
//! user's say-so. Three files, all under the user's data folder:
//!
//! - a copy of `romforge-provider` at a stable path (an AppImage is
//!   mounted somewhere new on each run), `romforge/provider/`. The
//!   AppImage's comes as a kit ([`KIT`]): the provider with the libraries
//!   and loader it was built with in `lib/`, as the AppImage carries them
//!   for the app, so the copy runs on a system older than the build's;
//! - `uq/launcher/romforge.provider`, which uQ reads from the user's
//!   folder;
//! - `dbus-1/services/org.romforge.Provider.service`, whose `Exec=` is that
//!   copy, which lets the session bus start it when uQ's launcher opens
//!   (uQ asks the bus which names it can start, so the user's own
//!   services folder counts).
//!
//! The two text files start with [`MARK`]; removing only takes files that
//! do, and nothing is added next to a package that installed the provider.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::Error;

/// The bus name, the provider's own (`org.romforge.Provider`).
pub const BUS_NAME: &str = "org.romforge.Provider";

/// First line of the two files romforge writes, and how it knows them.
pub const MARK: &str = "# Added by romforge (Settings, uQ search). Remove it there, or delete this file.";

const BIN_NAME: &str = "romforge-provider";

/// The AppImage's kit: `$APPDIR/romforge-provider/` holds the provider and
/// `lib/`, its libraries and [`LOADER`] (`packaging/appimage/app.conf`).
pub const KIT: &str = "romforge-provider";
/// The kit's loader, which the service runs the provider with.
pub const LOADER: &str = "ld-linux-x86-64.so.2";

/// What adding copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// The provider.
    pub bin: PathBuf,
    /// Its kit's `lib/` (the AppImage's), copied beside it and run with
    /// its own loader; none for a provider that runs as it is.
    pub lib: Option<PathBuf>,
    /// The app the provider draws the radial menu with, passed as
    /// `--app=` (the AppImage file, which isn't on `PATH`).
    pub app: Option<PathBuf>,
}

impl Source {
    /// A provider that runs as it is, beside its app.
    pub fn plain(bin: impl Into<PathBuf>) -> Source {
        Source {
            bin: bin.into(),
            lib: None,
            app: None,
        }
    }
}

/// Where the user's files go: the data folder (`$XDG_DATA_HOME`, else
/// `~/.local/share`), and the folders a package would have installed to.
#[derive(Debug, Clone)]
pub struct Layout {
    pub data: PathBuf,
    pub system_data: Vec<PathBuf>,
}

impl Layout {
    pub fn current() -> Option<Layout> {
        let data = crate::layout::XDG_DATA.dir()?;
        let dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
        let mut system_data: Vec<PathBuf> = dirs
            .split(':')
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .collect();
        for d in ["/usr/local/share", "/usr/share"] {
            if !system_data.iter().any(|s| s == Path::new(d)) {
                system_data.push(d.into());
            }
        }
        Some(Layout { data, system_data })
    }

    pub fn binary(&self) -> PathBuf {
        self.data.join("romforge/provider").join(BIN_NAME)
    }
    /// A kit's libraries, beside the copy.
    pub fn lib(&self) -> PathBuf {
        self.data.join("romforge/provider/lib")
    }
    pub fn provider_file(&self) -> PathBuf {
        self.data.join("uq/launcher/romforge.provider")
    }
    pub fn service_file(&self) -> PathBuf {
        self.data.join(format!("dbus-1/services/{BUS_NAME}.service"))
    }

    /// A package (deb, rpm, AUR) put the provider in the system's folders.
    pub fn packaged(&self) -> bool {
        self.system_data.iter().any(|d| {
            d.join("uq/launcher/romforge.provider").is_file()
                || d.join(format!("dbus-1/services/{BUS_NAME}.service")).is_file()
        })
    }
}

/// What Settings shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Status {
    /// A package installed it: nothing to add.
    pub packaged: bool,
    /// The user's files are there (all three, and romforge's own).
    pub added: bool,
    /// Added, but the copy isn't this romforge's provider (or the service
    /// file starts it another way, an AppImage moved).
    pub stale: bool,
    /// The provider this romforge carries (adding copies it); none for a
    /// build without one beside it.
    pub source: Option<PathBuf>,
    /// The files adding writes or removing takes.
    pub files: Vec<PathBuf>,
}

/// The provider this romforge carries: the AppImage's kit
/// (`$APPDIR/romforge-provider/`, with `$APPIMAGE` for the radial menu),
/// else the one beside this program.
pub fn source() -> Option<Source> {
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let beside_exe = std::env::current_exe().ok().map(|e| e.with_file_name(BIN_NAME));
    source_from(var("APPDIR"), var("APPIMAGE"), beside_exe)
}

/// [`source`]'s choice, from the places it looks.
pub fn source_from(
    appdir: Option<PathBuf>,
    appimage: Option<PathBuf>,
    beside_exe: Option<PathBuf>,
) -> Option<Source> {
    let kit = appdir
        .map(|d| d.join(KIT))
        .filter(|k| k.join(BIN_NAME).is_file() && k.join("lib").join(LOADER).is_file());
    if let Some(kit) = kit {
        return Some(Source {
            bin: kit.join(BIN_NAME),
            lib: Some(kit.join("lib")),
            app: appimage.filter(|a| a.is_file()),
        });
    }
    beside_exe.filter(|p| p.is_file()).map(Source::plain)
}

fn ours(path: &Path) -> bool {
    std::fs::read_to_string(path).is_ok_and(|t| t.lines().next() == Some(MARK))
}

fn same_bytes(a: &Path, b: &Path) -> bool {
    match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(x), Ok(y)) if x.len() == y.len() => {
            matches!((std::fs::read(a), std::fs::read(b)), (Ok(p), Ok(q)) if p == q)
        }
        _ => false,
    }
}

pub fn provider_text() -> String {
    format!("{MARK}\n[Launcher Provider]\nBusName={BUS_NAME}\nName=romforge\nActivatable=true\n")
}

/// A path the bus's `Exec=` line can hold: it splits on spaces and has no
/// quoting worth trusting.
fn exec_word(p: &Path) -> Option<&str> {
    p.to_str().filter(|s| {
        !s.is_empty()
            && !s.chars().any(|c| {
                c.is_whitespace() || c.is_control() || c == '"' || c == '\'' || c == '\\' || c == '%'
            })
    })
}

/// The service file that starts the copy in `layout` of `src`: a kit's
/// through the loader beside it, told where its libraries are (only for
/// the provider: the games it starts get none of them). The app goes in
/// only when the line can hold it: without it only the radial menu is
/// missing.
fn service_text(layout: &Layout, src: &Source) -> Result<String, Error> {
    let bin = layout.binary();
    let odd = |p: &Path| {
        Error::Settings(format!(
            "{} has a space or an odd character in it, which the D-Bus service file can't hold; set XDG_DATA_HOME to a plainer folder",
            p.display()
        ))
    };
    let mut exec = exec_word(&bin).ok_or_else(|| odd(&bin))?.to_string();
    if src.lib.is_some() {
        let lib = layout.lib();
        let loader = lib.join(LOADER);
        exec = format!(
            "{} --library-path {} {exec}",
            exec_word(&loader).ok_or_else(|| odd(&loader))?,
            exec_word(&lib).ok_or_else(|| odd(&lib))?
        );
    }
    if let Some(app) = src.app.as_deref().and_then(exec_word) {
        exec = format!("{exec} --app={app}");
    }
    Ok(format!("{MARK}\n[D-BUS Service]\nName={BUS_NAME}\nExec={exec}\n"))
}

pub fn status_in(layout: &Layout, source: Option<&Source>) -> Status {
    let (bin, prov, svc) = (layout.binary(), layout.provider_file(), layout.service_file());
    let added = bin.is_file() && ours(&prov) && ours(&svc);
    let differs = |s: &Source| {
        !same_bytes(&s.bin, &bin)
            || service_text(layout, s).ok() != std::fs::read_to_string(&svc).ok()
            || s.lib
                .as_deref()
                .is_some_and(|l| !same_bytes(&l.join(LOADER), &layout.lib().join(LOADER)))
    };
    Status {
        packaged: layout.packaged(),
        added,
        stale: added && source.is_some_and(differs),
        source: source.map(|s| s.bin.clone()),
        files: vec![bin, prov, svc],
    }
}

/// Add (or bring up to date) the three files from `source`. Refused next
/// to a package's, and over a file of the user's own.
pub fn add_in(layout: &Layout, src: &Source) -> Result<(), Error> {
    let source = src.bin.as_path();
    if layout.packaged() {
        return Err(Error::Settings(
            "the package already installed romforge's uQ search".into(),
        ));
    }
    if !source.is_file() {
        return Err(Error::Settings(format!(
            "no {BIN_NAME} to copy: {} isn't there",
            source.display()
        )));
    }
    let (bin, prov, svc) = (layout.binary(), layout.provider_file(), layout.service_file());
    for f in [&prov, &svc] {
        if f.exists() && !ours(f) {
            return Err(Error::Settings(format!(
                "{} is yours, not romforge's: left alone",
                f.display()
            )));
        }
    }
    let service = service_text(layout, src)?;
    if let Some(dir) = bin.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // The kit's libraries first, afresh: a new AppImage's are a new set.
    let lib = layout.lib();
    if lib.is_dir() {
        std::fs::remove_dir_all(&lib)?;
    }
    if let Some(from) = &src.lib {
        std::fs::create_dir_all(&lib)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            // Files only (the kit is flat); a link is copied as what it names.
            if std::fs::metadata(e.path())?.is_file() {
                copy_program(&e.path(), &lib.join(e.file_name()))?;
            }
        }
    }
    copy_program(source, &bin)?;
    crate::atomic::write(&prov, provider_text().as_bytes())?;
    // The service file last: the bus can only start a copy that is there.
    crate::atomic::write(&svc, service.as_bytes())?;
    Ok(())
}

fn copy_program(from: &Path, to: &Path) -> Result<(), Error> {
    crate::atomic::write_new(to, |mut out| {
        std::io::copy(&mut std::fs::File::open(from)?, &mut out)?;
        Ok(())
    })?;
    set_executable(to)
}

#[cfg(unix)]
fn set_executable(path: &Path) -> Result<(), Error> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}
#[cfg(not(unix))]
fn set_executable(_: &Path) -> Result<(), Error> {
    Ok(())
}

/// Take away what adding wrote, and only that. True when anything went.
pub fn remove_in(layout: &Layout) -> Result<bool, Error> {
    let mut any = false;
    for f in [layout.service_file(), layout.provider_file()] {
        if ours(&f) {
            std::fs::remove_file(&f)?;
            any = true;
        }
    }
    let lib = layout.lib();
    if lib.is_dir() {
        std::fs::remove_dir_all(&lib)?;
        any = true;
    }
    let bin = layout.binary();
    if bin.is_file() {
        std::fs::remove_file(&bin)?;
        // Only if nothing else of ours is in there.
        let _ = std::fs::remove_dir(bin.parent().unwrap_or(&layout.data));
        any = true;
    }
    Ok(any)
}

/// A new romforge (a new AppImage) carries a new provider: when the files
/// are added and the copy differs (or the AppImage moved), copy again.
/// Nothing for what isn't added, so this never adds on its own.
pub fn refresh_in(layout: &Layout, source: &Source) -> Result<bool, Error> {
    let st = status_in(layout, Some(source));
    if st.added && st.stale {
        add_in(layout, source)?;
        return Ok(true);
    }
    Ok(false)
}

pub fn status() -> Option<Status> {
    Some(status_in(&Layout::current()?, source().as_ref()))
}

pub fn add() -> Result<(), Error> {
    let layout = Layout::current().ok_or_else(|| Error::Settings("no home folder".into()))?;
    let src = source().ok_or_else(|| {
        Error::Settings(format!(
            "this romforge has no {BIN_NAME} to add (the AppImage and the packages carry one)"
        ))
    })?;
    add_in(&layout, &src)
}

pub fn remove() -> Result<bool, Error> {
    remove_in(&Layout::current().ok_or_else(|| Error::Settings("no home folder".into()))?)
}

pub fn refresh() -> Result<bool, Error> {
    match (Layout::current(), source()) {
        (Some(l), Some(s)) => refresh_in(&l, &s),
        _ => Ok(false),
    }
}

#[cfg(test)]
mod tests;
