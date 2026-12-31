//! Exercise reversible groups at different UTF-8 offsets in the formatted editor.

use super::{ProseKind, TestAppContext, editor};
use crate::editor::ToggleBold;

#[gpui::test]
fn undo_and_redo_restore_every_intermediate_document(cx: &mut TestAppContext) {
    let words = ["Mara", "café", "海", "e\u{301}lan", "waves", "Łódź"];
    let initial = words.join(" ");
    let (editor, cx) = editor(cx, ProseKind::Formatted, &initial);
    for start in 0..words.len() {
        let mut history = vec![initial.clone()];
        for index in 0..words.len() {
            let word = words[(start + index) % words.len()];
            let mut expected = history.last().unwrap().clone();
            let at = expected.find(word).unwrap();
            let range = at..at + word.len();
            editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(range.clone(), cx)));
            if index % 2 == 0 {
                cx.dispatch_action(ToggleBold);
                expected.replace_range(range, &format!("**{word}**"));
            } else {
                cx.simulate_input("x");
                expected.replace_range(range, "x");
            }
            cx.run_until_parked();
            assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), expected);
            history.push(expected);
        }
        for key in ["ctrl-z", "ctrl-y", "ctrl-z"] {
            for step in 1..history.len() {
                cx.simulate_keystrokes(key);
                cx.run_until_parked();
                let expected = if key == "ctrl-y" { step } else { words.len() - step };
                assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), history[expected], "{key} {step}");
            }
        }
    }
}
