//! The editor on GPUI Kit's code-editor mode: tokens, marks and spacing.

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};

use super::marks::{Mark, MarkKind, MarkLayer};
use super::{SceneEditor, ViewMode};
use crate::config::{Config, KeymapConfig, Preset};

fn editor<'a>(cx: &'a mut TestAppContext, view: ViewMode, text: &str) -> (Entity<SceneEditor>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = Config { keymap: KeymapConfig { preset: Preset::Standard, ..Default::default() }, ..Default::default() };
        crate::app::init_with(config, None, cx);
    });
    let (editor, cx) = cx.add_window_view(|window, cx| SceneEditor::new(text, view, window, cx));
    editor.update_in(cx, |editor, window, cx| editor.focus(window, cx));
    cx.run_until_parked();
    (editor, cx)
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn cursor(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) -> usize {
    editor.read_with(cx, |e, cx| e.cursor(cx))
}

fn mark(range: std::ops::Range<usize>, kind: MarkKind) -> Mark {
    Mark { range, kind }
}

const TEXT: &str = "The ship came in on the evening tide, and nobody was waiting.\n\nShe did not ask which Hale he meant.\n";

#[gpui::test]
fn marks_get_a_gutter_icon_per_row(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, ViewMode::Source, TEXT);
    let second = TEXT.find("She").unwrap();
    editor.update(cx, |e, cx| {
        e.set_marks(MarkLayer::Annotations, vec![mark(4..8, MarkKind::Comment), mark(second..second + 3, MarkKind::Closed)], cx);
        e.set_marks(MarkLayer::Diagnostics, vec![mark(24..31, MarkKind::Spelling)], cx);
    });
    draw(cx);
    let painted = editor.read_with(cx, |e, _| e.painted_marks());
    assert_eq!(painted.iter().map(|(_, at)| *at).collect::<Vec<_>>(), vec![4, second], "{painted:?}");
}

#[gpui::test]
fn marks_show_beside_hidden_markers(cx: &mut TestAppContext) {
    let text = "Intro line.\n\nThe ship came in on the evening tide, and *nobody* was waiting. Mara stood on the quay.\n\nShe did not ask which Hale he meant.\n";
    let (editor, cx) = editor(cx, ViewMode::Preview, text);
    let on = text.find("on the").unwrap();
    let she = text.find("Hale").unwrap();
    editor.update(cx, |e, cx| e.set_marks(MarkLayer::Annotations, vec![mark(on..on + 2, MarkKind::Comment), mark(she..she + 4, MarkKind::Suggestion)], cx));
    draw(cx);
    let tokens = editor.read_with(cx, |e, cx| e.state.read(cx).tokens().len());
    assert!(tokens > 0, "markers are hidden");
    let painted = editor.read_with(cx, |e, _| e.painted_marks());
    assert_eq!(painted.iter().map(|(_, at)| *at).collect::<Vec<_>>(), vec![on, she], "{painted:?}");
}

#[gpui::test]
fn clicking_a_gutter_icon_moves_the_cursor_to_the_mark(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, ViewMode::Rendered, TEXT);
    let second = TEXT.find("Hale").unwrap();
    editor.update(cx, |e, cx| e.set_marks(MarkLayer::Diagnostics, vec![mark(second..second + 4, MarkKind::Grammar)], cx));
    draw(cx);
    let (bounds, at) = editor.read_with(cx, |e, _| e.painted_marks())[0];
    assert_eq!(at, second);
    // The gutter sits left of the text, outside it.
    let text = editor.read_with(cx, |e, cx| e.state.read(cx).range_to_bounds(&(second..second + 1))).unwrap();
    assert!(bounds.right() <= editor.read_with(cx, |e, cx| e.state.read(cx).range_to_bounds(&(0..0))).unwrap().left());
    assert!(bounds.top() < text.bottom() && text.top() < bounds.bottom(), "beside the mark's row");
    assert_eq!(cursor(&editor, cx), 0);
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(cursor(&editor, cx), second);
}

#[gpui::test]
fn marks_on_one_row_collapse_into_one_icon(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, ViewMode::Source, TEXT);
    editor.update(cx, |e, cx| {
        e.set_marks(MarkLayer::Diagnostics, vec![mark(9..13, MarkKind::Spelling), mark(14..16, MarkKind::Grammar)], cx);
        e.set_marks(MarkLayer::Annotations, vec![mark(20..24, MarkKind::Closed)], cx);
    });
    draw(cx);
    let painted = editor.read_with(cx, |e, _| e.painted_marks());
    assert_eq!(painted.len(), 1, "{painted:?}");
    assert_eq!(painted[0].1, 9, "a click goes to the first mark on the row");
    assert_eq!(editor.read_with(cx, |e, _| e.marks().len()), 3);
    // Setting a layer again replaces it.
    editor.update(cx, |e, cx| e.set_marks(MarkLayer::Diagnostics, Vec::new(), cx));
    assert_eq!(editor.read_with(cx, |e, _| e.marks()), vec![mark(20..24, MarkKind::Closed)]);
}

#[gpui::test]
fn clicking_a_ruler_tick_moves_the_cursor_to_the_mark(cx: &mut TestAppContext) {
    let long: String = (0..80).map(|i| format!("Paragraph {i} of the scene, long enough to read.\n\n")).collect();
    let (editor, cx) = editor(cx, ViewMode::Preview, &long);
    let target = long.find("Paragraph 60").unwrap();
    editor.update(cx, |e, cx| e.set_marks(MarkLayer::Annotations, vec![mark(target..target + 9, MarkKind::Comment)], cx));
    draw(cx);
    let ticks = editor.read_with(cx, |e, cx| e.state.read(cx).overview_ruler_marks());
    assert_eq!(ticks.len(), 1, "{ticks:?}");
    let (tick, at) = ticks[0];
    assert_eq!(at, target);
    cx.simulate_click(tick.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(cursor(&editor, cx), target);
}

fn line_of(text: &str, offset: usize) -> usize {
    text[..offset].matches('\n').count()
}

#[gpui::test]
fn tokens_hide_markers_in_editor_mode(cx: &mut TestAppContext) {
    let text = "A *bold* move.\n\n***\n\n> Quoted.[^1]\n\n[^1]: A note.\n";
    let (editor, cx) = editor(cx, ViewMode::Rendered, text);
    draw(cx);
    let tokens: Vec<String> =
        editor.read_with(cx, |e, cx| e.state.read(cx).tokens().iter().map(|t| text[t.range()].to_string()).collect());
    assert_eq!(tokens, ["*", "*", "***", "> ", "[^1]"]);
    // The cursor steps over a hidden marker in one keypress.
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(2..2, cx)));
    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    assert_eq!(cursor(&editor, cx), 3, "past the hidden `*`");
    // Source shows them all.
    editor.update(cx, |e, cx| e.set_view(ViewMode::Source, cx));
    assert!(editor.read_with(cx, |e, cx| e.state.read(cx).tokens().is_empty()));
}

#[gpui::test]
fn formatting_is_one_undo_step_in_editor_mode(cx: &mut TestAppContext) {
    let text = "A bold move.\n";
    let (editor, cx) = editor(cx, ViewMode::Rendered, text);
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(2..6, cx)));
    cx.dispatch_action(super::ToggleBold);
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), "A **bold** move.\n");
    assert_eq!(editor.read_with(cx, |e, cx| e.state.read(cx).tokens().len()), 2, "the new markers are hidden");
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), text);
}

#[gpui::test]
fn the_cursor_moves_through_spaced_lines(cx: &mut TestAppContext) {
    let text = "One line.\n***\nTwo lines.\n\nThree.\n";
    let (editor, cx) = editor(cx, ViewMode::Rendered, text);
    draw(cx);
    let spacers = editor.read_with(cx, |e, _| e.spacing.get().len());
    assert_eq!(spacers, 2, "space above and below the scene break");
    let mut lines = vec![line_of(text, cursor(&editor, cx))];
    for _ in 0..4 {
        cx.simulate_keystrokes("down");
        cx.run_until_parked();
        lines.push(line_of(text, cursor(&editor, cx)));
    }
    assert_eq!(lines, [0, 1, 2, 3, 4], "down stops on the scene break and the blank line");
    for _ in 0..4 {
        cx.simulate_keystrokes("up");
        cx.run_until_parked();
    }
    assert_eq!(line_of(text, cursor(&editor, cx)), 0);
    // Typing on the blank line works.
    let blank = text.find("\n\n").unwrap() + 1;
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(blank..blank, cx)));
    cx.simulate_input("New.");
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), "One line.\n***\nTwo lines.\nNew.\nThree.\n");
    // Source has no spacers.
    editor.update(cx, |e, cx| e.set_view(ViewMode::Source, cx));
    assert!(editor.read_with(cx, |e, _| e.spacing.get().is_empty()));
}
