//! gamescope, the compositor of Steam's Game Mode (and of Steam Deck).
//! Its own Wayland socket has no `wl_subcompositor` (and no layer-shell),
//! and a GTK window there draws nothing, while through its Xwayland it
//! shows; so romforge's windows use X11 there.

/// Whether the session is gamescope's: `WAYLAND_DISPLAY` is its socket, or
/// `GAMESCOPE_WAYLAND_DISPLAY` is set (all gamescope 3.17 nested gives
/// its programs).
pub fn session(var: impl Fn(&str) -> Option<String>) -> bool {
    var("WAYLAND_DISPLAY").is_some_and(|w| w.starts_with("gamescope"))
        || var("GAMESCOPE_WAYLAND_DISPLAY").is_some_and(|w| !w.is_empty())
}

/// Whether a GTK window should be put on X11 (`GDK_BACKEND=x11`): in
/// gamescope's session, when it has an X display.
pub fn wants_x11(var: impl Fn(&str) -> Option<String>) -> bool {
    session(&var) && var("DISPLAY").is_some_and(|d| !d.is_empty())
}

/// At start-up, before GTK and before any thread: `GDK_BACKEND=x11` in
/// gamescope (unless `GDK_BACKEND` is set already), so romforge's window
/// shows in Steam's Game Mode. Returns whether it was set.
pub fn use_its_x11() -> bool {
    let var = |k: &str| std::env::var(k).ok();
    if var("GDK_BACKEND").is_some_and(|b| !b.is_empty()) || !wants_x11(var) {
        return false;
    }
    // SAFETY: called at start-up, before romforge starts any thread.
    unsafe { std::env::set_var("GDK_BACKEND", "x11") };
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string())
    }

    #[test]
    fn gamescope_s_session_uses_its_x11() {
        assert!(wants_x11(env(&[
            ("WAYLAND_DISPLAY", "gamescope-0"),
            ("DISPLAY", ":0")
        ])));
        assert!(
            !wants_x11(env(&[("WAYLAND_DISPLAY", "gamescope-0")])),
            "no X display to use"
        );
        // Steam's Game Mode on a Deck, and gamescope 3.17 nested.
        assert!(wants_x11(env(&[
            ("GAMESCOPE_WAYLAND_DISPLAY", "gamescope-0"),
            ("DISPLAY", ":1")
        ])));
        assert!(session(env(&[("GAMESCOPE_WAYLAND_DISPLAY", "gamescope-0")])));
        assert!(!wants_x11(env(&[
            ("WAYLAND_DISPLAY", "wayland-0"),
            ("DISPLAY", ":0")
        ])));
        assert!(!session(env(&[("GAMESCOPE_WAYLAND_DISPLAY", "")])));
        assert!(!wants_x11(env(&[])));
    }
}
