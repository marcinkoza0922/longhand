//! `LONGHAND_KEYS`, a debugging aid for screenshots (`cargo xtask shot
//! --keys`), where nothing can type: keys pressed once the window has
//! settled, in a project or on the welcome screen.

use gpui_kit::*;

/// With `LONGHAND_KEYS` set, press those keys once the window has settled
/// (in a project, after `LONGHAND_SHOW_ANNOTATION`'s card). Keystrokes are
/// separated by spaces, as in tests (`ctrl-alt-m enter`); text in double
/// quotes is typed as it is, a `\n` in it pressing Enter, `\"` typing a quote.
pub fn press(window: &mut Window, cx: &mut App) {
    let Some(script) = std::env::var("LONGHAND_KEYS").ok().filter(|k| !k.trim().is_empty()) else { return };
    let os = cx.platform_info().os;
    let keys: Vec<Keystroke> = keystrokes(&script)
        .into_iter()
        .filter_map(|key| match Keystroke::parse_with_os(&key, os) {
            Ok(key) => Some(key),
            Err(e) => {
                eprintln!("LONGHAND_KEYS: {key:?}: {e}");
                None
            }
        })
        .collect();
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(1000)).await;
            for key in keys {
                // A frame between keys, so a dialog a key opens is drawn
                // and focused before the next one.
                cx.background_executor().timer(std::time::Duration::from_millis(60)).await;
                if cx.update(|window, cx| window.dispatch_keystroke(key, cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
}

/// `LONGHAND_KEYS`'s keystrokes: words separated by spaces, and the
/// characters of text in double quotes (`\n` for Enter).
fn keystrokes(script: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut chars = script.chars().peekable();
    let mut key = String::new();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' => quoted = false,
                // `\n` presses Enter; `\"` and `\\` type themselves.
                '\\' if chars.next_if_eq(&'n').is_some() => keys.push("enter".into()),
                '\\' if chars.peek().is_some_and(|&c| c == '"' || c == '\\') => {
                    keys.push(chars.next().expect("peeked").to_string())
                }
                c => keys.push(c.to_string()),
            }
        } else if c == '"' || c.is_whitespace() {
            if !key.is_empty() {
                keys.push(std::mem::take(&mut key));
            }
            quoted = c == '"';
        } else {
            key.push(c);
        }
    }
    if !key.is_empty() {
        keys.push(key);
    }
    keys
}

#[cfg(test)]
mod tests {
    #[test]
    fn keystrokes_split_keys_and_text() {
        let keys = super::keystrokes(r#"ctrl-alt-m "a b\nc" ctrl-enter"#);
        assert_eq!(keys, ["ctrl-alt-m", "a", " ", "b", "enter", "c", "ctrl-enter"]);
        let keys = super::keystrokes(r#""\"Hi\" \\" escape"#);
        assert_eq!(keys, ["\"", "H", "i", "\"", " ", "\\", "escape"]);
    }
}
