//! The game just started gets a scope of its own in `app.slice`
//! (`romforge_core::uq::scope`), asked of systemd's user manager on the
//! session bus: `StartTransientUnit` with the game's pid, as a desktop's
//! launcher does, so no `systemd-run`. Only the process romforge started
//! moves; what it starts from then on is in the scope with it.

use romforge_core::launch::Playing;
use romforge_core::uq::scope;
use zbus::Variant as Value;

const SYSTEMD: &str = "org.freedesktop.systemd1";
const PATH: &str = "/org/freedesktop/systemd1";
const MANAGER: &str = "org.freedesktop.systemd1.Manager";

/// The properties of `p`'s scope.
pub fn properties(p: &Playing) -> Vec<(&'static str, Value<'static>)> {
    vec![
        ("Description", Value::from(scope::description(p))),
        ("Slice", Value::from(scope::SLICE)),
        // Gone from `systemctl --user` once the game ends, even on a crash.
        ("CollectMode", Value::from("inactive-or-failed")),
        ("PIDs", Value::from(vec![p.pid])),
    ]
}

/// Move the game into its scope. An error (no systemd on this bus, the
/// game already gone) leaves it where it was, still playing.
pub async fn enter(conn: &zbus::Connection, p: &Playing) -> Result<String, String> {
    let name = scope::unit_name(p);
    let aux: Vec<(&str, Vec<(&str, Value)>)> = Vec::new();
    conn.call_method(
        Some(SYSTEMD),
        PATH,
        Some(MANAGER),
        "StartTransientUnit",
        &(name.as_str(), "fail", properties(p), aux),
    )
    .await
    .map_err(|e| format!("{name}: {e}"))?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scope_holds_the_games_pid_in_app_slice() {
        let p = Playing {
            pid: 77,
            game: "Tetris".into(),
            system: "gb".into(),
            emulator: "retroarch".into(),
            started: 0,
            skipped: vec![],
            framegen: Default::default(),
            filter: Default::default(),
        };
        let props = properties(&p);
        let get = |k: &str| {
            props
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.clone())
                .unwrap()
        };
        assert_eq!(get("Slice"), Value::from("app.slice"));
        assert_eq!(get("PIDs"), Value::from(vec![77u32]));
        assert_eq!(get("CollectMode"), Value::from("inactive-or-failed"));
        assert_eq!(
            get("Description"),
            Value::from("Tetris (retroarch), started by romforge")
        );
        // The call's signature is systemd's: (s s a(sv) a(sa(sv))).
        let aux: Vec<(&str, Vec<(&str, Value)>)> = Vec::new();
        let sig = zbus::DynamicType::signature(&("n", "fail", properties(&p), aux));
        assert_eq!(sig.to_string(), "(ssa(sv)a(sa(sv)))");
    }
}
