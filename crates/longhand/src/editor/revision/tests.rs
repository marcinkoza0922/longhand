//! Revision passes in the editor: marking typing, deleting, pasting and
//! the editor's own edits; undo and redo; accept and revert; drawing;
//! moving between marks.

use gpui::{ClipboardItem, Entity, TestAppContext, VisualTestContext};
use longhand_core::annotation::{Annotation, SceneAnnotations};

use super::super::annotations::{ApplySuggestion, RejectSuggestion};
use super::super::links::Target;
use super::super::marks::MarkKind;
use super::super::{SceneEditor, ToggleItalic, ProseKind};
use super::{NextRevisionMark, PassInfo, PreviousRevisionMark, RevertRevisionMark};
use crate::config::{Config, KeymapConfig, Preset};

const TEXT: &str = "Nobody was waiting. The tide was out.";

fn passes() -> Vec<PassInfo> {
    vec![
        PassInfo { id: "dialogue".into(), name: "Pass 2 – dialogue".into(), color: "thread-3".into() },
        PassInfo { id: "pacing".into(), name: "Pacing".into(), color: "thread-5".into() },
    ]
}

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
        editor.set_revision_passes(passes(), cx);
        editor.set_revision_pass(Some("dialogue".into()), cx);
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

fn mark_ids(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) -> Vec<String> {
    editor.read_with(cx, |e, _| {
        e.annotations().iter().filter(|(a, _)| a.is_revision()).map(|(a, _)| a.id.clone()).collect()
    })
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
fn typing_in_a_pass_is_marked_and_drawn(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, TEXT);
    set_cursor(&editor, cx, 19);
    cx.simulate_input(" Not one.");
    assert_eq!(text(&editor, cx), "Nobody was waiting. Not one. The tide was out.");
    assert_eq!(marks(&editor, cx), vec![mark(" Not one.", "")]);

    // Underlined in the pass's color, with a gutter mark of its kind.
    let decorations = editor.read_with(cx, |e, cx| e.decorations(cx));
    let underline =
        decorations.iter().find(|d| d.range == (19..28)).and_then(|d| d.style.underline).expect("underlined");
    let color = cx.update(|_, cx| super::pass_color("thread-3", cx));
    assert_eq!(underline.color, Some(color.opacity(0.9)));
    let gutter = editor.read_with(cx, |e, _| e.marks());
    assert_eq!(gutter.len(), 1);
    assert_eq!((gutter[0].range.clone(), gutter[0].kind), (19..28, MarkKind::Revision(color)));
}

#[gpui::test]
fn without_a_pass_nothing_is_marked(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, TEXT);
    editor.update(cx, |e, cx| e.set_revision_pass(None, cx));
    set_cursor(&editor, cx, 0);
    cx.simulate_input("So. ");
    assert!(marks(&editor, cx).is_empty());
}

#[gpui::test]
fn deleting_leaves_an_empty_mark_drawn_as_a_caret(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, TEXT);
    select(&editor, cx, 6..10);
    cx.simulate_keystrokes("backspace");
    assert_eq!(text(&editor, cx), "Nobody waiting. The tide was out.");
    assert_eq!(marks(&editor, cx), vec![mark("", " was")]);
    let points =
        editor.read_with(cx, |e, cx| e.render_caret_marks(cx).points.iter().map(|(at, _)| *at).collect::<Vec<_>>());
    assert_eq!(points, vec![6]);
    // Backspacing on, into the text before it, extends it.
    set_cursor(&editor, cx, 6);
    cx.simulate_keystrokes("backspace backspace");
    assert_eq!(marks(&editor, cx), vec![mark("", "dy was")]);
    // Typing there fills it.
    cx.simulate_input("ne is");
    assert_eq!(text(&editor, cx), "Nobone is waiting. The tide was out.");
    assert_eq!(marks(&editor, cx), vec![mark("ne is", "dy was")]);
}

#[gpui::test]
fn pasting_and_the_editors_own_edits_are_marked(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, TEXT);
    select(&editor, cx, 24..28);
    cx.write_to_clipboard(ClipboardItem::new_string("sea".into()));
    cx.dispatch_action(gpui_kit::component::input::Paste);
    cx.run_until_parked();
    assert_eq!(text(&editor, cx), "Nobody was waiting. The sea was out.");
    assert_eq!(marks(&editor, cx), vec![mark("sea", "tide")]);

    // Formatting goes through the editor's own edits: marked too, with the
    // right original even though the editor holds the new text first.
    select(&editor, cx, 0..6);
    cx.dispatch_action(ToggleItalic);
    cx.run_until_parked();
    assert_eq!(text(&editor, cx), "*Nobody* was waiting. The sea was out.");
    assert_eq!(marks(&editor, cx), vec![mark("*Nobody*", "Nobody"), mark("sea", "tide")]);
}

#[gpui::test]
fn helix_changes_are_marked(cx: &mut TestAppContext) {
    let (editor, cx) = editor_with(cx, TEXT, SceneAnnotations::default(), Preset::Helix);
    set_cursor(&editor, cx, 0);
    // Select the word (and its space) and change it: deleted, then typed.
    cx.simulate_keystrokes("w c");
    cx.simulate_input("Somebody ");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(text(&editor, cx), "Somebody was waiting. The tide was out.");
    assert_eq!(marks(&editor, cx), vec![mark("Somebody ", "Nobody ")]);
}

#[gpui::test]
fn an_edit_and_its_mark_are_one_undo_step(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, TEXT);
    set_cursor(&editor, cx, 19);
    cx.simulate_input(" Not one.");
    select(&editor, cx, 33..37);
    cx.simulate_keystrokes("backspace");
    assert_eq!(marks(&editor, cx), vec![mark(" Not one.", ""), mark("", "tide")]);

    undo(cx);
    assert_eq!(text(&editor, cx), "Nobody was waiting. Not one. The tide was out.");
    assert_eq!(marks(&editor, cx), vec![mark(" Not one.", "")], "the deletion's mark went with it");
    undo(cx);
    assert_eq!(text(&editor, cx), TEXT);
    assert!(marks(&editor, cx).is_empty(), "the typing's too");
    assert!(editor.read_with(cx, |e, _| e.annotations().is_empty()), "and nothing is left in the file");

    redo(cx);
    assert_eq!(marks(&editor, cx), vec![mark(" Not one.", "")]);
    redo(cx);
    assert_eq!(text(&editor, cx), "Nobody was waiting. Not one. The  was out.");
    assert_eq!(marks(&editor, cx), vec![mark(" Not one.", ""), mark("", "tide")]);
}

#[gpui::test]
fn undoing_an_edit_that_extended_a_mark_restores_it(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, TEXT);
    select(&editor, cx, 24..28);
    cx.simulate_input("sea");
    // A separate step: a deletion that runs into the mark from before it.
    select(&editor, cx, 19..24);
    cx.simulate_keystrokes("backspace");
    assert_eq!(text(&editor, cx), "Nobody was waiting.sea was out.");
    assert_eq!(marks(&editor, cx), vec![mark("sea", " The tide")]);
    undo(cx);
    assert_eq!(marks(&editor, cx), vec![mark("sea", "tide")]);
    // Undo with a pass active is not marked as an edit. (Typing over a
    // selection is two steps: the first letter replaces it.)
    undo(cx);
    assert_eq!(marks(&editor, cx), vec![mark("s", "tide")]);
    undo(cx);
    assert_eq!(text(&editor, cx), TEXT);
    assert!(marks(&editor, cx).is_empty());
}

#[gpui::test]
fn accept_and_revert_on_the_suggestion_keys(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, TEXT);
    select(&editor, cx, 0..18);
    cx.simulate_input("Nobody came");
    select(&editor, cx, 17..21);
    cx.simulate_input("sea");
    assert_eq!(text(&editor, cx), "Nobody came. The sea was out.");
    assert_eq!(marks(&editor, cx).len(), 2);

    // Accept (Apply's key) on the first: the text stays, the mark goes.
    set_cursor(&editor, cx, 3);
    cx.simulate_keystrokes("ctrl-alt-a");
    cx.run_until_parked();
    assert_eq!(marks(&editor, cx), vec![mark("sea", "tide")]);
    assert_eq!(text(&editor, cx), "Nobody came. The sea was out.");

    // Revert (Reject's key) on the second: the original is back, unmarked,
    // though the pass is active.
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
    let (editor, cx) = editor(cx, TEXT);
    select(&editor, cx, 6..10);
    cx.simulate_keystrokes("backspace");
    set_cursor(&editor, cx, 6);
    cx.dispatch_action(RevertRevisionMark);
    cx.run_until_parked();
    assert_eq!(text(&editor, cx), TEXT);
    assert!(marks(&editor, cx).is_empty());
}

#[gpui::test]
fn next_and_previous_mark_and_its_card(cx: &mut TestAppContext) {
    let mut all = SceneAnnotations::default();
    let first = all.add(Annotation::revision("dialogue", "No one"), Some(0..6), TEXT);
    let second = all.add(Annotation::revision("pacing", " high"), Some(28..28), TEXT);
    let (editor, cx) = editor_with(cx, TEXT, all, Preset::Standard);
    set_cursor(&editor, cx, 10);
    cx.simulate_keystrokes("ctrl-alt-]");
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, cx| e.cursor(cx)), 28);
    assert_eq!(
        editor.read_with(cx, |e, _| e.shown_card().cloned()),
        Some(Target::Annotation { range: 28..28, id: second.clone() })
    );
    draw(cx);
    assert!(cx.debug_bounds("annotation-card").is_some(), "the card is drawn");
    assert!(cx.debug_bounds("revision-accept").is_some() && cx.debug_bounds("revision-revert").is_some());
    cx.dispatch_action(NextRevisionMark);
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, cx| e.cursor(cx)), 0, "wraps around");
    cx.simulate_keystrokes("ctrl-alt-[");
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, cx| e.cursor(cx)), 28);
    cx.dispatch_action(PreviousRevisionMark);
    cx.run_until_parked();
    assert_eq!(
        editor.read_with(cx, |e, _| e.shown_card().cloned()),
        Some(Target::Annotation { range: 0..6, id: first.clone() })
    );
    // With the card shown, Apply's key accepts the mark it shows.
    cx.dispatch_action(ApplySuggestion);
    cx.run_until_parked();
    assert_eq!(mark_ids(&editor, cx), vec![second]);
    let _ = RejectSuggestion;
}

#[gpui::test]
fn helix_keys_move_between_marks(cx: &mut TestAppContext) {
    let mut all = SceneAnnotations::default();
    all.add(Annotation::revision("dialogue", "No one"), Some(0..6), TEXT);
    all.add(Annotation::revision("dialogue", "sea"), Some(24..28), TEXT);
    let (editor, cx) = editor_with(cx, TEXT, all, Preset::Helix);
    set_cursor(&editor, cx, 10);
    cx.simulate_keystrokes("escape ] v");
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, cx| e.cursor(cx)), 24);
    cx.simulate_keystrokes("[ v");
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, cx| e.cursor(cx)), 0);
}

#[gpui::test]
fn hidden_marks_are_still_made_but_not_drawn(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, TEXT);
    editor.update(cx, |e, cx| e.set_mark_settings(crate::editor::MarkSettings { clean_page: true, ..Default::default() }, cx));
    set_cursor(&editor, cx, 0);
    cx.simulate_input("So. ");
    assert_eq!(marks(&editor, cx), vec![mark("So. ", "")]);
    assert!(editor.read_with(cx, |e, _| e.marks()).is_empty(), "no gutter marks");
    let underlined = editor.read_with(cx, |e, cx| e.decorations(cx).iter().any(|d| d.style.underline.is_some()));
    assert!(!underlined);
    // The suggestion keys don't act on marks you can't see.
    set_cursor(&editor, cx, 1);
    cx.dispatch_action(ApplySuggestion);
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
