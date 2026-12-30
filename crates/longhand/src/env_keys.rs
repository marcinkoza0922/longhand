//! `LONGHAND_KEYS`, a debugging aid for screenshots (`cargo xtask shot
//! --keys`), where nothing can type or click: keys pressed, and the pointer
//! used, once the window has settled, in a project or on the welcome screen.
//! `LONGHAND_HOVER` (`--hover`) then puts the pointer somewhere, to see what
//! lights up.

use gpui_kit::*;

/// With `LONGHAND_KEYS` set, press those keys once the window has settled
/// (in a project, after `LONGHAND_SHOW_ANNOTATION`'s card). Keystrokes are
/// separated by spaces, as in tests (`ctrl-alt-m enter`); text in double
/// quotes is typed as it is, a `\n` in it pressing Enter, `\"` typing a quote.
/// The pointer's steps are words too ([`Step::parse`]).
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
    let steps: Vec<Step> = keystrokes(&script)
        .into_iter()
        .filter_map(|word| match Step::parse(&word, os) {
            Ok(step) => Some(step),
            Err(e) => {
                eprintln!("LONGHAND_KEYS: {word:?}: {e}");
                None
            }
        })
        .collect();
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(std::time::Duration::from_millis(1000)).await;
            let mut held = None;
            for step in steps {
                // A frame between keys, so a dialog a key opens is drawn
                // and focused before the next one.
                cx.background_executor().timer(std::time::Duration::from_millis(60)).await;
                if cx.update(|window, cx| step.run(&mut held, window, cx)).is_err() {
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

/// One thing `LONGHAND_KEYS` does.
pub(crate) enum Step {
    Key(Keystroke),
    /// `move:X,Y`: with the button held since `press:`, a drag.
    Move(Point<Pixels>),
    /// `press:X,Y`.
    Press(Point<Pixels>, MouseButton),
    /// `release:X,Y`.
    Release(Point<Pixels>),
    /// `click:X,Y` and `right-click:X,Y`.
    Click(Point<Pixels>, MouseButton),
}

impl Step {
    fn parse(word: &str, os: OperatingSystem) -> Result<Self, String> {
        let Some((what, at)) = word.split_once(':').filter(|(what, _)| !what.is_empty()) else {
            return Keystroke::parse_with_os(word, os).map(Self::Key).map_err(|e| e.to_string());
        };
        let at = parse_position(at).ok_or("a place is X,Y")?;
        match what {
            "move" => Ok(Self::Move(at)),
            "press" => Ok(Self::Press(at, MouseButton::Left)),
            "release" => Ok(Self::Release(at)),
            "click" => Ok(Self::Click(at, MouseButton::Left)),
            "right-click" => Ok(Self::Click(at, MouseButton::Right)),
            other => Err(format!("{other:?} isn't move, press, release, click or right-click")),
        }
    }

    /// `held` is the button pressed and not let go yet.
    pub(crate) fn run(self, held: &mut Option<MouseButton>, window: &mut Window, cx: &mut App) {
        match self {
            Self::Key(key) => {
                // dispatch_keystroke sends the down event and any text.
                // Focused buttons complete a keyboard click on release.
                window.dispatch_keystroke(key.clone(), cx);
                window.dispatch_event(KeyUpEvent { keystroke: key }.to_platform_input(), cx);
            }
            Self::Move(position) => {
                let moved = MouseMoveEvent { position, pressed_button: *held, ..Default::default() };
                window.dispatch_event(moved.to_platform_input(), cx);
            }
            Self::Press(position, button) => {
                *held = Some(button);
                let down = MouseDownEvent { position, button, click_count: 1, ..Default::default() };
                window.dispatch_event(down.to_platform_input(), cx);
            }
            Self::Release(position) => {
                let button = held.take().unwrap_or_default();
                let up = MouseUpEvent { position, button, click_count: 1, ..Default::default() };
                window.dispatch_event(up.to_platform_input(), cx);
            }
            Self::Click(position, button) => {
                Self::Move(position).run(held, window, cx);
                Self::Press(position, button).run(held, window, cx);
                Self::Release(position).run(held, window, cx);
            }
        }
    }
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
    fn steps_are_keys_or_the_pointers() {
        use super::Step;
        let parse = |word| Step::parse(word, super::OperatingSystem::Linux);
        assert!(matches!(parse("ctrl-e"), Ok(Step::Key(_))));
        assert!(matches!(parse(":"), Ok(Step::Key(_))), "a typed colon");
        assert!(matches!(parse("move:4,5"), Ok(Step::Move(_))));
        assert!(matches!(parse("right-click:4,5"), Ok(Step::Click(_, super::MouseButton::Right))));
        assert!(parse("click:4").is_err());
        assert!(parse("wave:4,5").is_err());
    }

    #[test]
    fn keystrokes_split_keys_and_text() {
        let keys = super::keystrokes(r#"ctrl-alt-m "a b\nc" ctrl-enter"#);
        assert_eq!(keys, ["ctrl-alt-m", "a", " ", "b", "enter", "c", "ctrl-enter"]);
        let keys = super::keystrokes(r#""\"Hi\" \\" escape"#);
        assert_eq!(keys, ["\"", "H", "i", "\"", " ", "\\", "escape"]);
    }
}
