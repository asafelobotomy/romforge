//! Files Play can't start as they are: why, and what to do instead.

use std::path::Path;

use crate::systems::System;

/// Why `rom` of `game` can't be started, if it can't.
pub(super) fn unstartable(game: &str, system: &System, rom: &Path) -> Option<String> {
    let ext = rom.extension()?.to_string_lossy().to_ascii_lowercase();
    // Azahar and its predecessors (standalone and core) have no loader for
    // a CIA: they install one into their SD card and start the installed
    // title. Once romforge has had Azahar install it, Play starts that
    // (`launch/cia.rs`), so this is a CIA not installed yet.
    if system.emulators.contains(&"azahar") && ["cia", "zcia"].contains(&ext.as_str()) {
        return Some(format!(
            "{game}: 3DS emulators install CIA files rather than starting them: use Install into Azahar in its details first, then Play starts the installed game"
        ));
    }
    // RPCS3 boots a disc or a game folder; a PKG is an installer
    // ("Invalid file or folder", 0.0.43).
    if system.emulators.contains(&"rpcs3") && ext == "pkg" {
        return Some(format!(
            "{game}: RPCS3 installs PKG files rather than starting them: install it from RPCS3's File menu"
        ));
    }
    // No emulator reads RAR, and romforge never unpacks one to start it.
    if crate::rar::is_rar(&ext) {
        return Some(format!(
            "{game} is in a RAR, which emulators can't read: repack it first (Cleanup & rename)"
        ));
    }
    None
}
