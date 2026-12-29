//! Run with cargo nextest run -p longhand --run-ignored only harbor_timings
//! --no-capture. For db6621ac copy this module and its declaration to the
//! baseline editor tests and remove the enable_web block.

use super::*;
use std::time::Instant;

#[gpui::test]
#[ignore = "editor timing comparison"]
fn harbor_timings(cx: &mut TestAppContext) {
    let fixture = std::env::var("LH_FIXTURE").unwrap_or_else(|_| "links".into());
    let mut text = match fixture.as_str() {
        "plain" => "The ship came in on the tide.\n".repeat(256),
        "scene" => "The ship came in on the *tide*.\n".repeat(256),
        "links" => "[port](https://example.test/a)\n".repeat(40000),
        "adversarial" => format!(
            "[h]: https://example.test/{}\n\n{}",
            "a".repeat(8000),
            "[https://example.test/b][h]\n".repeat(40000)
        ),
        _ => panic!("Unknown fixture"),
    };
    text.truncate(1024 * 1024);
    let kind = if fixture == "plain" { ProseKind::PlainText } else { ProseKind::Formatted };
    let (editor, cx) = editor(cx, kind, &text);
    if fixture != "scene" {
        editor.update(cx, |e, cx| e.enable_web(None, cx));
    }
    cx.run_until_parked();
    draw(cx);
    for (first, second) in [("right", "left"), ("x", "backspace")] {
        let mut forward = Vec::new();
        let mut reverse = Vec::new();
        for _ in 0..9 {
            for (key, times) in [(first, &mut forward), (second, &mut reverse)] {
                let start = Instant::now();
                cx.simulate_keystrokes(key);
                cx.run_until_parked();
                draw(cx);
                times.push(start.elapsed());
            }
        }
        for (key, mut times) in [(first, forward), (second, reverse)] {
            times.sort();
            eprintln!("{fixture} {key}: {:?}", times.get(4).expect("nine samples"));
        }
    }
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), text);
    let mut times = Vec::new();
    let mut frames = Vec::new();
    for _ in 0..9 {
        let start = Instant::now();
        // simulate_keystrokes drains background tasks before returning.
        // Dispatch directly to time the first frame before that drain.
        cx.update(|window, cx| {
            window.dispatch_keystroke(gpui::Keystroke::parse("x").unwrap(), cx);
        });
        draw(cx);
        frames.push(start.elapsed());
        cx.run_until_parked();
        draw(cx);
        times.push(start.elapsed());
    }
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), format!("{}{text}", "x".repeat(9)));
    times.sort();
    frames.sort();
    eprintln!("{fixture} first frame: {:?}", frames.get(4).expect("nine samples"));
    eprintln!("{fixture} successive: {:?}", times.get(4).expect("nine samples"));
}
