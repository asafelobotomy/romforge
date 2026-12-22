//! romforge's own windows without lsfg-vk. Its layer is an implicit one:
//! the Vulkan loader puts it in every program that uses Vulkan, and the
//! Decky plugin's profile matches by Steam app id, which romforge's window,
//! its web processes and the hotkeys' ring all share with the games they
//! start. With the plugin's Zink switch on, romforge's window is drawn
//! through Vulkan too, so the layer (built for games) loads into it.

use std::ffi::{OsStr, OsString};
use std::process::Command;
use std::sync::OnceLock;

/// What turns lsfg-vk 2 and the older lsfg-vk 1 off in a process.
const OFF: [&str; 2] = ["DISABLE_LSFGVK", "DISABLE_LSFG"];

/// The plugin's Zink switch (OpenGL drawn through Vulkan), meant for the
/// game: left out of romforge's own windows when its wrapper set it.
const ZINK: [(&str, &str); 3] = [
    ("MESA_LOADER_DRIVER_OVERRIDE", "zink"),
    ("GALLIUM_DRIVER", "zink"),
    ("__GLX_VENDOR_LIBRARY_NAME", "mesa"),
];

/// What [`keep_out`] changed, as it was.
static WAS: OnceLock<Vec<(&'static str, Option<OsString>)>> = OnceLock::new();

/// The variables to change for romforge itself: (name, its new value).
fn changes(var: impl Fn(&str) -> Option<OsString>) -> Vec<(&'static str, Option<&'static str>)> {
    let mut out: Vec<_> = OFF.iter().map(|k| (*k, Some("1"))).collect();
    // The wrapper always names its config; Zink set by hand stays.
    let zink = var(ZINK[0].0).is_some_and(|v| v == ZINK[0].1);
    if var("LSFGVK_CONFIG").is_some() && zink {
        let its = |(k, v): &&(&str, &str)| var(k).is_some_and(|x| x == *v);
        out.extend(ZINK.iter().filter(its).map(|(k, _)| (*k, None)));
    }
    out
}

/// At start-up, before any window or thread: keep lsfg-vk out of this
/// process and the ones that draw for it. Emulators get the variables back
/// as they were ([`give_back`]).
pub fn keep_out() {
    let changes = changes(|k| std::env::var_os(k));
    let was = changes.iter().map(|(k, _)| (*k, std::env::var_os(k))).collect();
    if WAS.set(was).is_err() {
        return;
    }
    for (k, v) in changes {
        // SAFETY: called at start-up, before romforge starts any thread.
        unsafe {
            match v {
                Some(v) => std::env::set_var(k, v),
                None => std::env::remove_var(k),
            }
        }
    }
}

/// Give a program romforge starts the environment as it was before
/// [`keep_out`], but for what `cmd` sets itself. One that gets romforge's
/// lsfg-vk config gets no other lsfg-vk settings beside it.
pub(crate) fn give_back(cmd: &mut Command) {
    let vars = std::env::vars_os().map(|(k, _)| k);
    give_back_from(cmd, WAS.get().map_or(&[], Vec::as_slice), vars);
}

fn give_back_from(
    cmd: &mut Command,
    was: &[(&'static str, Option<OsString>)],
    inherited: impl Iterator<Item = OsString>,
) {
    let own: Vec<OsString> = cmd.get_envs().map(|(k, _)| k.to_os_string()).collect();
    let sets = |k: &OsStr| own.iter().any(|o| o == k);
    for (k, v) in was.iter().filter(|(k, _)| !sets(OsStr::new(k))) {
        match v {
            Some(v) => cmd.env(k, v),
            None => cmd.env_remove(k),
        };
    }
    if sets(OsStr::new("LSFGVK_CONFIG")) {
        cmd.env_remove("DISABLE_LSFGVK");
        for k in inherited.filter(|k| k.to_string_lossy().starts_with("LSFGVK_") && !sets(k)) {
            cmd.env_remove(k);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &'static [(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.into())
    }

    #[test]
    fn romforge_turns_the_layer_off_and_leaves_zink_set_by_hand() {
        let off = [("DISABLE_LSFGVK", Some("1")), ("DISABLE_LSFG", Some("1"))];
        assert_eq!(changes(env(&[])), off);
        assert_eq!(changes(env(&[("MESA_LOADER_DRIVER_OVERRIDE", "zink")])), off);
        let plugin = changes(env(&[
            ("LSFGVK_CONFIG", "/home/deck/.config/lsfg-vk/conf.toml"),
            ("MESA_LOADER_DRIVER_OVERRIDE", "zink"),
            ("GALLIUM_DRIVER", "zink"),
        ]));
        assert_eq!(plugin[..2], off);
        assert_eq!(
            plugin[2..],
            [("MESA_LOADER_DRIVER_OVERRIDE", None), ("GALLIUM_DRIVER", None)]
        );
    }

    #[test]
    fn a_game_gets_the_environment_as_it_was() {
        let get = |c: &Command, k: &str| {
            c.get_envs()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.map(|v| v.to_string_lossy().into_owned()))
        };
        let was = [
            ("DISABLE_LSFGVK", None),
            ("DISABLE_LSFG", Some("0".into())),
            ("GALLIUM_DRIVER", Some("zink".into())),
        ];
        let theirs = || {
            ["LSFGVK_CONFIG", "LSFGVK_ENV", "HOME"]
                .into_iter()
                .map(OsString::from)
        };
        let mut plain = Command::new("true");
        give_back_from(&mut plain, &was, theirs());
        assert_eq!(get(&plain, "DISABLE_LSFGVK"), Some(None));
        assert_eq!(get(&plain, "DISABLE_LSFG"), Some(Some("0".into())));
        assert_eq!(get(&plain, "GALLIUM_DRIVER"), Some(Some("zink".into())));
        assert_eq!(get(&plain, "LSFGVK_ENV"), None, "the user's own stays");

        let mut off = Command::new("true");
        off.env("DISABLE_LSFGVK", "1");
        give_back_from(&mut off, &was, theirs());
        assert_eq!(get(&off, "DISABLE_LSFGVK"), Some(Some("1".into())));

        let mut on = Command::new("true");
        on.env("LSFGVK_CONFIG", "/ours.toml");
        give_back_from(&mut on, &was, theirs());
        assert_eq!(get(&on, "LSFGVK_CONFIG"), Some(Some("/ours.toml".into())));
        assert_eq!(get(&on, "LSFGVK_ENV"), Some(None), "it would win over the config");
        assert_eq!(get(&on, "DISABLE_LSFGVK"), Some(None));
        assert_eq!(get(&on, "HOME"), None);
    }
}
