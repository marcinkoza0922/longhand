//! Prose keys in the Standard keymap: Home and End by paragraph, Enter and
//! Tab without indentation. The modal keymaps' equivalents are tested in
//! `modal/tests.rs`.

use gpui::{Entity, TestAppContext, VisualTestContext};

use super::super::{SceneEditor, ProseKind};
use crate::config::{Config, KeymapConfig, Preset};

/// A paragraph long enough to wrap onto several rows, then another.
pub(crate) fn long_paragraph() -> String {
    let sentence = "The ship came in on the evening tide, and nobody on the quay was waiting for her. ";
    format!("{}\n\nShe did not ask which Hale he meant.\n", sentence.repeat(8).trim_end())
}

/// An editor in the Standard keymap with the cursor at the `|` in `marked`.
fn editor<'a>(cx: &'a mut TestAppContext, marked: &str) -> (Entity<SceneEditor>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = Config { keymap: KeymapConfig { preset: Preset::Standard, ..Default::default() }, ..Default::default() };
        crate::app::init_with(config, None, cx);
    });
    let at = marked.find('|').expect("a | marks the cursor");
    let text = marked.replacen('|', "", 1);
    let (editor, cx) = cx.add_window_view(|window, cx| SceneEditor::new(&text, ProseKind::PlainText, window, cx));
    editor.update_in(cx, |editor, window, cx| {
        editor.focus(window, cx);
        editor.state.update(cx, |s, cx| s.set_selected_range(at..at, cx));
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    (editor, cx)
}

fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

/// The text with the cursor marked `|`, or the selection `[...]`, its head
/// marked `|` inside or beside the brackets.
fn show(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) -> String {
    editor.read_with(cx, |editor, cx| {
        let text = editor.text(cx);
        let state = editor.state.read(cx);
        let range = state.selected_range();
        if range.is_empty() {
            return format!("{}|{}", &text[..range.start], &text[range.start..]);
        }
        let inner = &text[range.clone()];
        let inner = if state.is_selection_reversed() { format!("|{inner}") } else { format!("{inner}|") };
        format!("{}[{inner}]{}", &text[..range.start], &text[range.end..])
    })
}

/// The top of the visual row the offset is drawn on.
fn row_top(editor: &Entity<SceneEditor>, at: usize, cx: &mut VisualTestContext) -> gpui::Pixels {
    editor.read_with(cx, |e, cx| e.state.read(cx).range_to_bounds(&(at..at)).expect("laid out").top())
}

fn cursor(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) -> usize {
    editor.read_with(cx, |e, cx| e.cursor(cx))
}

#[gpui::test]
fn home_and_end_go_to_the_paragraph_ends_in_one_press(cx: &mut TestAppContext) {
    let text = long_paragraph();
    let end = text.find("\n\n").unwrap();
    // In the middle of a row well inside the paragraph.
    let mid = text.match_indices("nobody").nth(4).unwrap().0;
    let marked = format!("{}|{}", &text[..mid], &text[mid..]);
    let (editor, cx) = editor(cx, &marked);
    assert!(row_top(&editor, 0, cx) < row_top(&editor, mid, cx), "the cursor is on a later row");
    assert!(row_top(&editor, mid, cx) < row_top(&editor, end, cx), "and the paragraph goes on below it");

    keys(cx, "home");
    assert_eq!(cursor(&editor, cx), 0, "Home goes to the paragraph's start, not the row's");
    keys(cx, "end");
    assert_eq!(cursor(&editor, cx), end, "End goes to the paragraph's end, not the row's");
    keys(cx, "end");
    assert_eq!(cursor(&editor, cx), end, "a second press stays put");
    keys(cx, "home");
    assert_eq!(cursor(&editor, cx), 0);

    // Shift extends the selection the same way, from where it started.
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(mid..mid, cx)));
    keys(cx, "shift-home");
    assert_eq!(show(&editor, cx), format!("[|{}]{}", &text[..mid], &text[mid..]));
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(mid..mid, cx)));
    keys(cx, "shift-end");
    assert_eq!(show(&editor, cx), format!("{}[{}|]{}", &text[..mid], &text[mid..end], &text[end..]));
    // Home with a selection collapses it at the head's paragraph start.
    keys(cx, "home");
    assert_eq!(cursor(&editor, cx), 0);
}

#[gpui::test]
fn home_and_end_on_a_short_line(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "One.\n\nShort |line.\n\nThree.");
    keys(cx, "home");
    assert_eq!(show(&editor, cx), "One.\n\n|Short line.\n\nThree.");
    keys(cx, "end");
    assert_eq!(show(&editor, cx), "One.\n\nShort line.|\n\nThree.");
}

#[gpui::test]
fn enter_after_an_indented_line_adds_no_indentation(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "    An indented line.|\n");
    keys(cx, "enter");
    cx.simulate_input("Next");
    assert_eq!(show(&editor, cx), "    An indented line.\nNext|\n");
}

#[gpui::test]
fn enter_after_a_block_quote_adds_no_indentation(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, ">   A quoted line.|\n");
    keys(cx, "enter");
    assert_eq!(show(&editor, cx), ">   A quoted line.\n|\n", "no `> ` or spaces carried over");
}

#[gpui::test]
fn shift_enter_adds_no_indentation(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "\tA tabbed line.|\n");
    keys(cx, "shift-enter");
    assert_eq!(show(&editor, cx), "\tA tabbed line.\n|\n");
}

#[gpui::test]
fn enter_in_a_wrapped_paragraph_adds_no_indentation(cx: &mut TestAppContext) {
    // An indented paragraph that wraps: Enter on a later row.
    let text = format!("  {}", long_paragraph());
    let at = text.match_indices("nobody").nth(4).unwrap().0;
    let (editor, cx) = editor(cx, &format!("{}|{}", &text[..at], &text[at..]));
    keys(cx, "enter");
    assert_eq!(show(&editor, cx), format!("{}\n|{}", &text[..at], &text[at..]));
}

#[gpui::test]
fn enter_replaces_the_selection_and_undoes(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "  One |two three.\n");
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(6..10, cx)));
    keys(cx, "enter");
    assert_eq!(show(&editor, cx), "  One \n|three.\n");
    keys(cx, "ctrl-z");
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), "  One two three.\n");
}

#[gpui::test]
fn tab_and_the_indent_keys_do_nothing(cx: &mut TestAppContext) {
    let text = "  One line.\nTwo |line.\n";
    let (editor, cx) = editor(cx, text);
    for key in ["tab", "shift-tab", "ctrl-]", "ctrl-["] {
        keys(cx, key);
        assert_eq!(show(&editor, cx), text, "{key}");
    }
    // Not with a selection across lines either.
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(0..14, cx)));
    for key in ["tab", "shift-tab", "ctrl-]", "ctrl-["] {
        keys(cx, key);
        assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), "  One line.\nTwo line.\n", "{key}");
    }
}

#[gpui::test]
fn the_search_panel_keeps_its_keys(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "|The ship. The quay.\n");
    keys(cx, "ctrl-f");
    let text_focused = editor.update_in(cx, |e, window, cx| e.text_focused(window, cx));
    assert!(!text_focused, "the search field has focus");
    cx.simulate_input("quay");
    keys(cx, "home end enter tab");
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), "The ship. The quay.\n", "the text is untouched");
}

#[gpui::test]
fn prose_keys_act_at_every_cursor(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "  One |line.\n  Two line.\n");
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selections(vec![(6..6, false), (18..18, false)], cx)));
    keys(cx, "end");
    let cursors = |editor: &Entity<SceneEditor>, cx: &mut VisualTestContext| {
        editor.read_with(cx, |e, cx| e.state.read(cx).selections().into_iter().map(|(r, _)| r).collect::<Vec<_>>())
    };
    assert_eq!(cursors(&editor, cx), [11..11, 23..23]);
    keys(cx, "home");
    assert_eq!(cursors(&editor, cx), [0..0, 12..12]);
    keys(cx, "end enter");
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), "  One line.\n\n  Two line.\n\n");
}
