//! The mark under the pointer, the preview and the jump must agree.

use super::{Hover, Mark, ProseEditor};
use crate::editor::marks::{MarkKind, MarkLayer};
use crate::editor::{MarkSettings, ProseKind};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind, DocumentAnnotations, Status};
use longhand_core::language::{Diagnostic, DiagnosticKind};
use std::time::Duration;

fn editor<'a>(cx: &'a mut TestAppContext, text: &str) -> (Entity<ProseEditor>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(Default::default(), None, cx);
    });
    let (editor, cx) = cx.add_window_view(|window, cx| ProseEditor::new(text, ProseKind::Formatted, window, cx));
    editor.update_in(cx, |editor, window, cx| editor.focus(window, cx));
    cx.run_until_parked();
    (editor, cx)
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn hover(cx: &mut VisualTestContext, target: &'static str) {
    let point = cx.debug_bounds(target).expect(target).center();
    cx.simulate_mouse_move(point, None, Modifiers::none());
    cx.run_until_parked();
    draw(cx);
}

#[gpui::test]
fn overlapping_marks_share_a_preview_and_jump_to_the_quoted_passage(cx: &mut TestAppContext) {
    let text = "Then *nobody* was waiting.\n\nShe stood alone.";
    let (editor, cx) = editor(cx, text);
    let mut notes = DocumentAnnotations::default();
    let mut closed = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
    closed.status = Status::Resolved;
    notes.add(closed, Some(0..4), text);
    let mut comment = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
    comment.body = "Where is the harbourmaster?".into();
    notes.add(comment, Some(5..17), text);
    notes.add(Annotation::new(Kind::Suggestion, AUTHOR_HUMAN), Some(18..25), text);
    editor.update(cx, |e, cx| {
        e.set_annotations(notes, cx);
        e.set_marks(
            MarkLayer::Diagnostics,
            vec![Mark {
                range: 5..17,
                kind: MarkKind::Grammar,
            }],
            cx,
        );
    });
    draw(cx);
    assert!(cx.debug_bounds("ruler-tick-1").is_none());
    hover(cx, "mark-0");
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    draw(cx);
    assert!(cx.debug_bounds("annotation-card").is_some());
    editor.read_with(cx, |scene, cx| {
        assert_eq!(scene.marks.highlight.get_ranges(cx), vec![5..17]);
        assert_eq!(scene.cursor(cx), 0);
        let target = scene.marks.hovered.as_ref().unwrap();
        assert_eq!(scene.preview(target).unwrap().detail, "Where is the harbourmaster?");
    });
    hover(cx, "ruler-tick-0");
    editor.read_with(cx, |scene, cx| {
        let target = scene.marks.hovered.as_ref().expect("pointer hit the ruler");
        assert!(matches!(target, Hover::Ruler { .. }));
        let preview = scene.preview(target).unwrap();
        assert_eq!(preview.title, "Comment");
        assert_eq!(
            preview.counts.as_deref(),
            Some("1 comment · 1 suggestion · 1 grammar issue · 1 closed annotation")
        );
        assert_eq!(preview.quote, "nobody was");
        assert_eq!(preview.detail, "Where is the harbourmaster?");
        assert_eq!(scene.marks.highlight.get_ranges(cx), vec![5..17]);
        assert_eq!(scene.cursor(cx), 0);
    });
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    draw(cx);
    assert!(cx.debug_bounds("ruler-preview").is_some());
    let at = cx.debug_bounds("ruler-tick-0").unwrap().center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    editor.read_with(cx, |scene, cx| assert_eq!(scene.cursor(cx), 5));
}

#[gpui::test]
fn grouped_comments_jump_to_the_first_passage(cx: &mut TestAppContext) {
    let text = "The ship sailed.";
    let (editor, cx) = editor(cx, text);
    let mut notes = DocumentAnnotations::default();
    for range in [9..15, 4..8] {
        notes.add(Annotation::new(Kind::Comment, AUTHOR_HUMAN), Some(range), text);
    }
    editor.update(cx, |e, cx| e.set_annotations(notes, cx));
    draw(cx);
    hover(cx, "mark-4");
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    draw(cx);
    assert!(cx.debug_bounds("gutter-list").is_some());
    editor.read_with(cx, |e, cx| {
        assert_eq!(e.marks.highlight.get_ranges(cx), vec![4..8, 9..15]);
        assert_eq!(e.cursor(cx), 0);
    });
    let point = cx.debug_bounds("mark-4").unwrap().center();
    cx.simulate_click(point, Modifiers::none());
    cx.run_until_parked();
    editor.read_with(cx, |e, cx| assert_eq!(e.cursor(cx), 4));
}

#[gpui::test]
fn gutter_and_ruler_follow_wrapping_and_clear_on_leave(cx: &mut TestAppContext) {
    let text = format!("First {}last.", "another word ".repeat(82));
    let (editor, cx) = editor(cx, &text);
    let last = text.find("last").unwrap();
    editor.update(cx, |e, cx| {
        e.set_marks(
            MarkLayer::Annotations,
            vec![
                Mark {
                    range: 1..4,
                    kind: MarkKind::Comment,
                },
                Mark {
                    range: last..last + 4,
                    kind: MarkKind::Suggestion,
                },
            ],
            cx,
        );
    });
    draw(cx);
    let top = cx.debug_bounds("ruler-tick-0").unwrap();
    let bottom = cx.debug_bounds("ruler-tick-1").unwrap();
    assert!(top.bottom() < bottom.top());
    hover(cx, "mark-1");
    editor.read_with(cx, |e, cx| {
        assert!(matches!(e.marks.hovered, Some(Hover::Gutter(_))));
        assert_eq!(e.marks.highlight.get_ranges(cx), vec![1..4]);
    });
    hover(cx, "ruler-tick-1");
    editor.read_with(cx, |e, cx| assert_eq!(e.marks.highlight.get_ranges(cx), vec![last..last + 4]));
    cx.simulate_mouse_move(point(px(10.), px(10.)), None, Modifiers::none());
    cx.run_until_parked();
    editor.read_with(cx, |e, cx| {
        assert!(e.marks.hovered.is_none());
        assert!(e.marks.highlight.get_ranges(cx).is_empty());
    });
    hover(cx, "ruler-tick-0");
    editor.update(cx, |e, cx| e.set_mark_settings(MarkSettings::quiet(), cx));
    draw(cx);
    assert!(cx.debug_bounds("mark-ruler").is_none());
    editor.read_with(cx, |e, cx| assert!(e.marks.highlight.get_ranges(cx).is_empty()));
}

#[gpui::test]
fn inline_editors_keep_language_ticks_and_jump_to_the_issue(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "She saw teh ship.");
    editor.update(cx, |e, cx| {
        e.set_inline_document(true);
        e.diagnostics.diagnostics.push(Diagnostic {
            range: 8..11,
            kind: DiagnosticKind::Spelling,
            rule: "Typo".into(),
            message: "Did you mean “the”?".into(),
            fixes: Vec::new(),
        });
        e.sync_diagnostic_marks(cx);
    });
    cx.run_until_parked();
    draw(cx);
    hover(cx, "ruler-tick-0");
    editor.read_with(cx, |e, _| {
        let preview = e.preview(e.marks.hovered.as_ref().unwrap()).unwrap();
        assert_eq!(preview.title, "Spelling");
        assert_eq!(preview.quote, "teh");
        assert_eq!(preview.detail, "Did you mean “the”?");
        assert!(preview.counts.is_none());
    });
    let tick = cx.debug_bounds("ruler-tick-0").unwrap();
    cx.simulate_click(tick.center(), Modifiers::none());
    cx.run_until_parked();
    editor.read_with(cx, |e, cx| assert_eq!(e.cursor(cx), 8));
}
