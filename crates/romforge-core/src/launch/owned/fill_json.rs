//! Ryujinx's `Config.json` ([`super::fill::How::RyujinxInput`]): Player1's
//! `input_config` entry, where it has none or the keyboard's
//! (`WindowKeyboard`, Ryujinx's default). The file is Ryujinx's to make:
//! it writes every setting with its own version, so romforge only edits
//! one it has written.

use serde_json::Value;

use super::{ConfigWrite, read_config};
use crate::Error;

pub(super) fn ryujinx(w: &ConfigWrite) -> Result<(), Error> {
    let text = read_config(&w.path)?;
    let Some((_, entry)) = w.keys.first() else {
        return Ok(());
    };
    let (Ok(mut config), Ok(entry)) = (
        serde_json::from_str::<Value>(&text),
        serde_json::from_str::<Value>(entry),
    ) else {
        return Ok(());
    };
    let Some(inputs) = config.get_mut("input_config").and_then(Value::as_array_mut) else {
        return Ok(());
    };
    let player = |v: &Value| v.get("player_index").and_then(Value::as_str) == entry["player_index"].as_str();
    match inputs.iter().position(player) {
        Some(i) if inputs[i].get("backend").and_then(Value::as_str) != Some("WindowKeyboard") => {
            return Ok(());
        }
        Some(i) => inputs[i] = entry,
        None => inputs.insert(0, entry),
    }
    let out = serde_json::to_string_pretty(&config).map_err(|e| Error::Settings(e.to_string()))?;
    crate::atomic::write(&w.path, out.as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::Format;
    use super::*;

    #[test]
    fn only_a_keyboard_player1_is_replaced() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join("Config.json");
        let w = ConfigWrite {
            path: path.clone(),
            format: Format::Whole,
            keys: vec![(
                String::new(),
                r#"{"player_index":"Player1","backend":"GamepadSDL3"}"#.into(),
            )],
            remove: Vec::new(),
        };
        ryujinx(&w).unwrap();
        assert!(!path.exists(), "Ryujinx makes the file");
        std::fs::write(
            &path,
            r#"{"version":73,"input_config":[{"player_index":"Player1","backend":"WindowKeyboard"}]}"#,
        )
        .unwrap();
        ryujinx(&w).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(v["input_config"][0]["backend"], "GamepadSDL3");
        assert_eq!(v["version"], 73);
        // The user's own pad stays.
        std::fs::write(
            &path,
            r#"{"input_config":[{"player_index":"Player1","backend":"GamepadSDL3","id":"mine"}]}"#,
        )
        .unwrap();
        ryujinx(&w).unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("mine"));
    }
}
