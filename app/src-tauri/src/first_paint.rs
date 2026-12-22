//! The window's first frames in the theme's colours.
//!
//! WebKit needs about half a second before the page is drawn, and the page asks for the theme
//! only once its script runs. Until then the window was grey, then white, then light, and only
//! then dark. So the window is created here, not from tauri.conf.json: with the theme's
//! background, and with a script that puts the theme on `<html>` before the page is read. The
//! front end (uq.svelte.js) takes over from there and follows changes.

use serde_json::Value;
use tauri::window::Color;
use tauri::{App, Theme, WebviewWindow, WebviewWindowBuilder};

/// romforge's own `--bg`, light and dark (src/app.css).
const LIGHT: Color = Color(0xdc, 0xdc, 0xe3, 255);
const DARK: Color = Color(0x22, 0x22, 0x28, 255);
/// The colours of `tokens.json` the page uses.
const COLOURS: [&str; 12] = [
    "bg",
    "surface",
    "surface_alt",
    "overlay",
    "text",
    "text_muted",
    "accent",
    "accent_text",
    "border",
    "success",
    "warning",
    "error",
];

/// A `#rrggbb` or `#rrggbbaa` value; anything else is left out, so a broken or hostile tokens
/// file can't put anything into the script.
fn colour(value: &Value) -> Option<(&str, Color)> {
    let text = value.as_str()?;
    let hex = text.strip_prefix('#')?;
    if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let part = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some((text, Color(part(0)?, part(2)?, part(4)?, 255)))
}

/// uQ's tokens as far as the first frames need them.
struct Uq {
    background: Color,
    /// JavaScript that sets the colours on `r` (`<html>`), as `uq-tokens.js` does later.
    script: String,
}

fn uq(tokens: Option<&str>) -> Option<Uq> {
    let tokens: Value = serde_json::from_str(tokens?).ok()?;
    let variant = tokens
        .get("variant")?
        .as_str()
        .filter(|v| matches!(*v, "dark" | "light"))?;
    let colours = tokens.get("colors")?;
    let (_, background) = colour(colours.get("bg")?)?;
    let mut script = format!("r.setAttribute('data-uq-variant','{variant}');");
    for key in COLOURS {
        if let Some((text, _)) = colours.get(key).and_then(colour) {
            script += &format!("r.style.setProperty('--uq-{}','{text}');", key.replace('_', "-"));
        }
    }
    Some(Uq { background, script })
}

/// Creates the window of tauri.conf.json (`"create": false` there) and shows it.
pub fn create_window(app: &App) -> tauri::Result<WebviewWindow> {
    let config = &app.config().app.windows[0];
    let mut builder = WebviewWindowBuilder::from_config(app, config)?.visible(false);
    let uq = uq(crate::uq_tokens::uq_tokens().as_deref());
    if let Some(uq) = &uq {
        builder = builder
            .background_color(uq.background)
            .initialization_script(format!(
                "(()=>{{const r=document.documentElement;if(!r)return;{}\
             r.style.setProperty('--bg','var(--uq-bg)');}})();",
                uq.script
            ));
    }
    let window = builder.build()?;
    if uq.is_none() {
        let dark = matches!(window.theme(), Ok(Theme::Dark));
        window.set_background_color(Some(if dark { DARK } else { LIGHT }))?;
    }
    window.show()?;
    Ok(window)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_uqs_colours_and_only_real_ones() {
        let uq = uq(Some(
            r##"{"variant":"dark","colors":{"bg":"#1b1b1d","text_muted":"#a0a0a0ff",
            "accent":"red');alert(1);('"}}"##,
        ))
        .unwrap();
        assert_eq!(uq.background, Color(0x1b, 0x1b, 0x1d, 255));
        assert!(uq.script.contains("setAttribute('data-uq-variant','dark')"));
        assert!(uq.script.contains("'--uq-text-muted','#a0a0a0ff'"));
        assert!(!uq.script.contains("alert"));
    }

    #[test]
    fn nothing_without_usable_tokens() {
        for tokens in [
            None,
            Some("{"),
            Some(r##"{"variant":"dark","colors":{"bg":"blue"}}"##),
        ] {
            assert!(uq(tokens).is_none());
        }
    }
}
