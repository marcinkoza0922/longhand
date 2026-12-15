//! `LONGHAND_KEYS`, a debugging aid for screenshots (`cargo xtask shot
//! --keys`), where nothing can type: keys pressed once the window has
//! settled, in a project or on the welcome screen. `LONGHAND_HOVER`
//! (`--hover`) then puts the pointer somewhere, to see what lights up.

use gpui_kit::*;

/// With `LONGHAND_KEYS` set, press those keys once the window has settled
/// (in a project, after `LONGHAND_SHOW_ANNOTATION`'s card). Keystrokes are
/// separated by spaces, as in tests (`ctrl-alt-m enter`); text in double
/// quotes is typed as it is, a `\n` in it pressing Enter, `\"` typing a quote.
pub fn press(window: &mut Window, cx: &mut App) {
    let script = std::env::var("LONGHAND_KEYS").unwrap_or_default();
    let hover = std::env::var("LONGHAND_HOVER").ok().and_then(|at| {
        let position = parse_position(&at);
        if position.is_none() {
            eprintln!("LONGHAND_HOVER: {at:?} isn't X,Y");
        }
        position
    });
    if script.trim().is_empty() && hover.is_none() {
        return;
    }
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
            if let Some(position) = hover {
                let moved = MouseMoveEvent { position, ..Default::default() };
                // Failing is the window having closed.
                cx.update(|window, cx| window.dispatch_event(moved.to_platform_input(), cx)).ok();
            }
        })
        .detach();
}

/// `LONGHAND_HOVER`'s place in the window, `X,Y` in pixels.
fn parse_position(at: &str) -> Option<Point<Pixels>> {
    let (x, y) = at.split_once(',')?;
    Some(point(px(x.trim().parse().ok()?), px(y.trim().parse().ok()?)))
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
    fn a_position_is_two_numbers() {
        let at = super::parse_position("40, 15.5").unwrap();
        assert_eq!((f32::from(at.x), f32::from(at.y)), (40., 15.5));
        assert!(super::parse_position("40").is_none());
        assert!(super::parse_position("a,b").is_none());
    }

    #[test]
    fn keystrokes_split_keys_and_text() {
        let keys = super::keystrokes(r#"ctrl-alt-m "a b\nc" ctrl-enter"#);
        assert_eq!(keys, ["ctrl-alt-m", "a", " ", "b", "enter", "c", "ctrl-enter"]);
        let keys = super::keystrokes(r#""\"Hi\" \\" escape"#);
        assert_eq!(keys, ["\"", "H", "i", "\"", " ", "\\", "escape"]);
    }
}
