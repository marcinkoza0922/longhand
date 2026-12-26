//! Retained marks in the editor, including undo, drawing and decisions.

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::annotation::{Annotation, SceneAnnotations};

use super::super::annotations::{AcceptSuggestion};
use super::super::marks::MarkKind;
use super::super::links::Target;
use super::super::{SceneEditor, ProseKind};
use super::RevertRevisionMark;
use crate::config::{Config, KeymapConfig, Preset};

const TEXT: &str = "Nobody was waiting. The tide was out.";

fn editor_with<'a>(
    cx: &'a mut TestAppContext,
    text: &str,
    annotations: SceneAnnotations,
    preset: Preset,
) -> (Entity<SceneEditor>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = Config { keymap: KeymapConfig { preset, ..Default::default() }, ..Default::default() };
        crate::app::init_with(config, None, cx);
    });
    let (editor, cx) = cx.add_window_view(|window, cx| SceneEditor::new(text, ProseKind::PlainText, window, cx));
    editor.update_in(cx, |editor, window, cx| {
        editor.focus(window, cx);
        editor.set_annotations(annotations, cx);
    });
    cx.run_until_parked();
    (editor, cx)
}

fn editor<'a>(cx: &'a mut TestAppContext, text: &str) -> (Entity<SceneEditor>, &'a mut VisualTestContext) {
    editor_with(cx, text, SceneAnnotations::default(), Preset::Standard)
}

fn text(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) -> String {
    editor.read_with(cx, |e, cx| e.text(cx))
}

fn set_cursor(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext, at: usize) {
    select(editor, cx, at..at);
}

fn select(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext, range: std::ops::Range<usize>) {
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(range, cx)));
    cx.run_until_parked();
}

/// Every revision mark as (its text now, its original, its pass), in text order.
fn marks(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) -> Vec<(String, String, String)> {
    editor.read_with(cx, |e, cx| {
        let text = e.text(cx);
        let mut marks: Vec<_> = (e.annotations().iter())
            .filter(|(a, _)| a.is_revision())
            .map(|(a, r)| {
                let r = r.cloned().expect("placed");
                (
                    r.start,
                    text[r].to_owned(),
                    a.original.clone().unwrap_or_default(),
                    a.pass.clone().unwrap_or_default(),
                )
            })
            .collect();
        marks.sort();
        marks.into_iter().map(|(_, now, original, pass)| (now, original, pass)).collect()
    })
}

fn mark(now: &str, original: &str) -> (String, String, String) {
    (now.into(), original.into(), "dialogue".into())
}

fn undo(cx: &mut VisualTestContext) {
    cx.dispatch_action(gpui_kit::component::input::Undo);
    cx.run_until_parked();
}

fn redo(cx: &mut VisualTestContext) {
    cx.dispatch_action(gpui_kit::component::input::Redo);
    cx.run_until_parked();
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn ordinary_typing_creates_no_marks(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, TEXT);
    set_cursor(&editor, cx, 0);
    cx.simulate_input("So. ");
    assert!(marks(&editor, cx).is_empty());
}

#[gpui::test]
fn accept_and_revert_on_the_suggestion_keys(cx: &mut TestAppContext) {
    let prose = "Nobody came. The sea was out.";
    let mut notes = SceneAnnotations::default();
    notes.add(Annotation::revision("dialogue", "obody was waiting"), Some(1..11), prose);
    notes.add(Annotation::revision("dialogue", "tide"), Some(17..20), prose);
    let (editor, cx) = editor_with(cx, prose, notes, Preset::Standard);
    assert_eq!(text(&editor, cx), "Nobody came. The sea was out.");
    assert_eq!(marks(&editor, cx).len(), 2);

    // Accept (Apply's key) on the first: the text stays, the mark goes.
    set_cursor(&editor, cx, 3);
    cx.simulate_keystrokes("ctrl-alt-a");
    cx.run_until_parked();
    assert_eq!(marks(&editor, cx), vec![mark("sea", "tide")]);
    assert_eq!(text(&editor, cx), "Nobody came. The sea was out.");

    // Revert (Reject's key) on the second: the original is back, unmarked,
    set_cursor(&editor, cx, 18);
    cx.simulate_keystrokes("ctrl-alt-x");
    cx.run_until_parked();
    assert_eq!(text(&editor, cx), "Nobody came. The tide was out.");
    assert!(marks(&editor, cx).is_empty());
    assert!(editor.read_with(cx, |e, _| e.annotations().is_empty()), "accepted and reverted marks leave the file");

    // Undo puts back the revert (text and mark), then the accept.
    undo(cx);
    assert_eq!(text(&editor, cx), "Nobody came. The sea was out.");
    assert_eq!(marks(&editor, cx), vec![mark("sea", "tide")]);
    undo(cx);
    // (The first letter typed over the selection was the same: the mark
    // starts after it.)
    assert_eq!(marks(&editor, cx), vec![mark("obody came", "obody was waiting"), mark("sea", "tide")]);
    redo(cx);
    redo(cx);
    assert_eq!(text(&editor, cx), "Nobody came. The tide was out.");
    assert!(marks(&editor, cx).is_empty());
}

#[gpui::test]
fn reverting_an_empty_mark_puts_the_deleted_text_back(cx: &mut TestAppContext) {
    let prose = "Nobody waiting. The tide was out.";
    let mut notes = SceneAnnotations::default();
    notes.add(Annotation::revision("dialogue", " was"), Some(6..6), prose);
    let (editor, cx) = editor_with(cx, prose, notes, Preset::Standard);
    set_cursor(&editor, cx, 6);
    cx.dispatch_action(RevertRevisionMark);
    cx.run_until_parked();
    assert_eq!(text(&editor, cx), TEXT);
    assert!(marks(&editor, cx).is_empty());
}

#[gpui::test]
fn hidden_marks_are_retained(cx: &mut TestAppContext) {
    let mut notes = SceneAnnotations::default();
    notes.add(Annotation::revision("dialogue", ""), Some(0..4), "So. ");
    let (editor, cx) = editor_with(cx, "So. ", notes, Preset::Standard);
    editor.update(cx, |e, cx| e.set_mark_settings(crate::editor::MarkSettings { clean_page: true, ..Default::default() }, cx));
    set_cursor(&editor, cx, 0);
    assert_eq!(marks(&editor, cx), vec![mark("So. ", "")]);
    assert!(editor.read_with(cx, |e, _| e.marks()).is_empty(), "no gutter marks");
    let underlined = editor.read_with(cx, |e, cx| e.decorations(cx).iter().any(|d| d.style.underline.is_some()));
    assert!(!underlined);
    // The suggestion keys don't act on marks you can't see.
    set_cursor(&editor, cx, 1);
    cx.dispatch_action(AcceptSuggestion);
    cx.run_until_parked();
    assert_eq!(marks(&editor, cx).len(), 1);
    editor.update(cx, |e, cx| e.set_mark_settings(Default::default(), cx));
    assert_eq!(editor.read_with(cx, |e, _| e.marks()).len(), 1);
}

#[gpui::test]
fn a_mark_of_a_deleted_pass_is_drawn_muted(cx: &mut TestAppContext) {
    let mut all = SceneAnnotations::default();
    all.add(Annotation::revision("gone", "x"), Some(0..6), TEXT);
    let (editor, cx) = editor_with(cx, TEXT, all, Preset::Standard);
    let muted = cx.update(|_, cx| gpui_kit::component::ActiveTheme::theme(cx).muted_foreground);
    let gutter = editor.read_with(cx, |e, _| e.marks());
    assert_eq!(gutter[0].kind, MarkKind::Revision(muted));
}

#[gpui::test]
fn hovering_an_empty_mark_shows_its_card(cx: &mut TestAppContext) {
    use gpui::Modifiers;

    use super::super::links::HOVER_DELAY;

    let mut all = SceneAnnotations::default();
    let id = all.add(Annotation::revision("dialogue", " tide"), Some(23..23), TEXT);
    let (editor, cx) = editor_with(cx, TEXT, all, Preset::Standard);
    draw(cx);
    let caret = editor.read_with(cx, |e, cx| e.state.read(cx).range_to_bounds(&(23..23))).unwrap();
    // Well inside the word before it: not the mark.
    let word = editor.read_with(cx, |e, cx| e.state.read(cx).range_to_bounds(&(20..21))).unwrap();
    cx.simulate_mouse_move(word.center(), None, Modifiers::none());
    cx.executor().advance_clock(HOVER_DELAY * 2);
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, _| e.shown_card().cloned()), None);
    cx.simulate_mouse_move(caret.center(), None, Modifiers::none());
    cx.executor().advance_clock(HOVER_DELAY * 2);
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, _| e.shown_card().cloned()), Some(Target::Annotation { range: 23..23, id }));
    draw(cx);
    assert!(cx.debug_bounds("revision-revert").is_some());
}
