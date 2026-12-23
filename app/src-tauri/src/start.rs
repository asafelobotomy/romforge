//! How the app was started (`romforge-app --fullscreen` opens its
//! fullscreen mode, for a pad and a TV) and quitting it from that mode.

const HELP: &str = "Usage: romforge-app [OPTION]

romforge's window (the `romforge-cli` command works from a terminal).

  -f, --fullscreen      start in the fullscreen, controller-first view
  --play=SYSTEM:TITLE   start that game at once and quit when it ends (what a
                        game's own Steam entry runs; `%20` for a space)
  --overlay[=EMULATOR]  only the radial menu's overlay over a running game
  -V, --version         print the version
  -h, --help            print this help
";

/// `--version` and `--help` answer on the terminal, before anything needs a display.
pub fn answer_version_or_help() {
    for a in std::env::args_os().skip(1) {
        match a.to_str() {
            Some("--version" | "-V") => println!("romforge-app {}", env!("CARGO_PKG_VERSION")),
            Some("--help" | "-h") => print!("{HELP}"),
            _ => continue,
        }
        std::process::exit(0);
    }
}

/// What the command line asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct StartOptions {
    pub fullscreen: bool,
    /// `--play=`: the game to start at once (its system key and title).
    pub play: Option<(String, String)>,
    /// `ROMFORGE_ATTRACT_SECONDS`: attract mode after this many seconds,
    /// whatever Settings says (for trying it out).
    pub attract_seconds: Option<u32>,
}

/// Read `args` (without the program's name). Unknown ones are left alone:
/// Steam and desktop launchers add their own.
pub fn start_options<S: AsRef<str>>(args: impl IntoIterator<Item = S>) -> StartOptions {
    let args: Vec<S> = args.into_iter().collect();
    StartOptions {
        fullscreen: args.iter().any(|a| matches!(a.as_ref(), "--fullscreen" | "-f")),
        play: args
            .iter()
            .find_map(|a| romforge_core::steam::games::parse_play(a.as_ref())),
        attract_seconds: std::env::var("ROMFORGE_ATTRACT_SECONDS")
            .ok()
            .and_then(|v| v.parse().ok())
            .filter(|&n| n > 0),
    }
}

/// How this run was started, for the page.
#[tauri::command]
pub fn start_options_now(opts: tauri::State<'_, StartOptions>) -> StartOptions {
    opts.inner().clone()
}

/// Quit romforge (the fullscreen mode's menu).
#[tauri::command]
pub fn quit(app: tauri::AppHandle) {
    app.exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_fullscreen_and_ignores_the_rest() {
        assert!(start_options(["--fullscreen"]).fullscreen);
        let o = start_options(["--fullscreen", "--play=snes:Chrono%20Trigger"]);
        assert_eq!(o.play, Some(("snes".into(), "Chrono Trigger".into())));
        assert!(o.fullscreen && start_options(["--play"]).play.is_none());
        assert!(start_options(["-f"]).fullscreen);
        assert!(!start_options(["--something-steam-adds"]).fullscreen);
        assert!(!start_options(Vec::<String>::new()).fullscreen);
    }
}
