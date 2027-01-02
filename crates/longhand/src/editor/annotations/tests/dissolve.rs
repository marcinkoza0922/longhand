//! Suggestion decisions change the prose or status immediately, with a transient underline.

use std::time::Duration;

use super::*;

fn sample(editor: &Entity<ProseEditor>, cx: &mut VisualTestContext) -> Option<(Range<usize>, gpui::Hsla)> {
    editor.read_with(cx, |editor, cx| {
        let mark = editor.suggestion_dissolve_decoration(cx)?;
        Some((mark.range, mark.style.underline?.color?))
    })
}

fn motion(cx: &mut VisualTestContext, reduced: bool) {
    cx.update(|window, cx| {
        cx.set_reduce_motion(reduced);
        window.refresh();
    });
    draw(cx);
}

#[gpui::test]
fn acceptance_fades_only_the_replacement_underline(cx: &mut TestAppContext) {
    let (all, ids) = annotated(TEXT, vec![(suggestion("quay"), 14..21)]);
    let (editor, cx) = editor(cx, TEXT, all);
    motion(cx, false);
    set_cursor(&editor, cx, 16);
    cx.dispatch_action(AcceptSuggestion);
    cx.run_until_parked();
    assert_eq!(text(&editor, cx), "Mara left the quay. The tide was out.");
    assert_eq!(status_of(&editor, cx, &ids[0]), Status::Applied);
    let (range, first) = sample(&editor, cx).unwrap();
    assert_eq!(range, 14..18);
    draw(cx);
    assert!(cx.update(|window, _| window.painted_underlines().iter().any(|line| line.color == first)));
    cx.executor().advance_clock(Duration::from_millis(90));
    cx.run_until_parked();
    let (_, middle) = sample(&editor, cx).unwrap();
    assert!(middle.a > 0. && first.a > middle.a);
    draw(cx);
    assert!(cx.update(|window, _| window.painted_underlines().iter().any(|line| line.color == middle)));
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    assert!(sample(&editor, cx).is_none());
    assert!(styles_on(&editor, cx, 14..18).is_empty());
}

#[gpui::test]
fn rejection_fade_yields_to_typing_undo_and_reduced_motion(cx: &mut TestAppContext) {
    let (all, ids) = annotated(TEXT, vec![(suggestion("quay"), 14..21)]);
    let (editor, cx) = editor(cx, TEXT, all);
    motion(cx, false);
    set_cursor(&editor, cx, 16);
    cx.dispatch_action(RejectSuggestion);
    cx.run_until_parked();
    assert_eq!(status_of(&editor, cx, &ids[0]), Status::Rejected);
    assert_eq!(text(&editor, cx), TEXT);
    assert_eq!(sample(&editor, cx).unwrap().0, 14..21);
    undo(cx);
    assert!(sample(&editor, cx).is_none());
    assert_eq!(status_of(&editor, cx, &ids[0]), Status::Open);
    cx.dispatch_action(RejectSuggestion);
    cx.run_until_parked();
    assert!(sample(&editor, cx).is_some());
    cx.simulate_input("a");
    cx.run_until_parked();
    assert!(sample(&editor, cx).is_none());
    undo(cx);
    undo(cx);
    motion(cx, true);
    cx.dispatch_action(AcceptSuggestion);
    cx.run_until_parked();
    assert_eq!(status_of(&editor, cx, &ids[0]), Status::Applied);
    assert!(sample(&editor, cx).is_none());
}

#[gpui::test]
fn deletion_insertion_and_hidden_suggestions_leave_no_dissolve(cx: &mut TestAppContext) {
    for (range, replacement, hidden) in [(14..21, "", false), (14..14, "new ", false), (14..21, "quay", true)] {
        let (all, ids) = annotated(TEXT, vec![(suggestion(replacement), range)]);
        let mut app = cx.clone();
        let (editor, cx) = editor(&mut app, TEXT, all);
        motion(cx, false);
        if hidden {
            editor.update(cx, |editor, cx| {
                editor.set_mark_settings(crate::editor::MarkSettings {
                    hide_suggestions: true, ..Default::default()
                }, cx);
            });
        }
        editor.update_in(cx, |editor, window, cx| editor.apply_suggestion(&ids[0], window, cx));
        cx.run_until_parked();
        assert_eq!(status_of(&editor, cx, &ids[0]), Status::Applied);
        assert!(sample(&editor, cx).is_none());
    }
}

#[gpui::test]
fn rejecting_a_changed_passage_clears_without_a_dissolve(cx: &mut TestAppContext) {
    let (all, ids) = annotated(TEXT, vec![(suggestion("quay"), 14..21)]);
    let (editor, cx) = editor(cx, TEXT, all);
    motion(cx, false);
    set_cursor(&editor, cx, 17);
    cx.simulate_input("x");
    cx.run_until_parked();
    let edited = text(&editor, cx);
    cx.dispatch_action(RejectSuggestion);
    cx.run_until_parked();
    assert_eq!(status_of(&editor, cx, &ids[0]), Status::Rejected);
    assert_eq!(text(&editor, cx), edited);
    assert!(sample(&editor, cx).is_none());
}
