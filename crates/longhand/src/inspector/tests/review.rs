//! Keyboard and pointer access to Review across document changes.
use super::*;
use crate::inspector::AnnotationList;
use longhand_core::{
    annotation::{Annotation, Kind, SceneAnnotations, Status},
    review::ReviewKey,
};

// The short line identifies the passage. Only the open item gets a
// full-height accent (docs/spec/review.md#review-001).
#[gpui::test]
fn quote_line_tracks_the_passage_and_yields_to_the_open_item(cx: &mut TestAppContext) {
    let (inspector, cx, _) = setup(cx, Subject::Scene(scene("quay", "Quay")));
    let mut notes = SceneAnnotations::default();
    let mut comment = Annotation::new(Kind::Comment, "reader");
    comment.body = "Who is here?\nIs the boat still at the quay?".into();
    notes.add(comment, Some(0..4), "Here we are.");
    notes.add(Annotation::new(Kind::Comment, "reader"), Some(5..7), "Here we are.");
    let mut list = AnnotationList::new(&notes, "Here we are.");
    list.open[0].id = "note".into();
    click(cx, "inspector-tab-review");
    inspector.update(cx, |i, cx| i.set_annotations(Some(list.clone()), cx));
    redraw(cx);
    let quote = cx.debug_bounds("annotation-note-quote").unwrap();
    let line = cx.debug_bounds("annotation-note-quote-line").unwrap();
    let badge = cx.debug_bounds("review-Comments").unwrap();
    let label = cx.debug_bounds("review-Comments-label").unwrap();
    let body = cx.debug_bounds("annotation-note-body").unwrap();
    let separator = cx.debug_bounds("review-separator").unwrap();
    assert_eq!(line.center().x, badge.center().x);
    assert_eq!(separator.left(), badge.center().x);
    assert_eq!(quote.left(), label.left());
    assert_eq!(body.left(), label.left());
    assert_eq!(line.top(), quote.top());
    assert_eq!(line.bottom(), quote.bottom());
    assert!(line.size.height > gpui::px(0.));
    assert!(line.bottom() < cx.debug_bounds("annotation-note").unwrap().bottom());

    click(cx, "annotation-note");
    redraw(cx);
    assert_eq!(cx.debug_bounds("review-detail").unwrap().left(), label.left());
    assert!(cx.debug_bounds("annotation-note-quote-line").is_none());
    assert_eq!(cx.debug_bounds("annotation-note-quote").unwrap(), quote);
    click(cx, "annotation-note-quote");
    redraw(cx);
    assert_eq!(cx.debug_bounds("annotation-note-quote-line"), Some(line));

    list.open[0].excerpt.clear();
    inspector.update(cx, |i, cx| i.set_annotations(Some(list), cx));
    redraw(cx);
    assert!(cx.debug_bounds("annotation-note").is_some());
    assert!(cx.debug_bounds("annotation-note-quote-line").is_none());
    assert_eq!(cx.debug_bounds("annotation-note-body").unwrap().left(), label.left());
}

#[gpui::test]
fn folds_are_independent_and_reveal_opens_one_detail(cx: &mut TestAppContext) {
    let (inspector, cx, events) = setup(cx, Subject::Scene(scene("quay", "Quay")));
    let mut notes = SceneAnnotations::default();
    let mark = |kind| Annotation::new(kind, "reader");
    let text = "Here we are.";
    notes.add(mark(Kind::Comment), Some(0..4), text);
    notes.add(mark(Kind::Suggestion), Some(5..7), text);
    let closed = notes.add(mark(Kind::Comment), Some(8..11), text);
    notes.set_status(&closed, Status::Resolved);
    let mut list = AnnotationList::new(&notes, text);
    list.open[0].id = "comment".into();
    list.open[1].id = "suggestion".into();
    list.closed[0].id = "closed".into();
    let refresh = |cx: &mut VisualTestContext| {
        inspector.update(cx, |i, cx| i.set_annotations(Some(list.clone()), cx));
        redraw(cx);
    };
    click(cx, "inspector-tab-review");
    refresh(cx);
    assert!(cx.debug_bounds("annotation-closed").is_none());
    focus_inspector(&inspector, cx);
    press(cx, "enter");
    redraw(cx);
    assert!(cx.debug_bounds("annotation-comment").is_none());
    assert!(cx.debug_bounds("annotation-suggestion").is_some());
    click(cx, "review-Suggestions");
    redraw(cx);
    assert!(cx.debug_bounds("annotation-suggestion").is_none());
    click(cx, "inspector-tab-story");
    click(cx, "inspector-tab-review");
    refresh(cx);
    assert!(cx.debug_bounds("annotation-comment").is_none());
    inspector.update(cx, |i, cx| {
        i.reveal_review(&ReviewKey::Scene(slug("quay"), "comment".into()), cx)
    });
    redraw(cx);
    assert!(cx.debug_bounds("annotation-comment").is_some());
    assert!(cx.debug_bounds("annotation-suggestion").is_none());
    click(cx, "review-Suggestions");
    redraw(cx);
    let point = cx.debug_bounds("annotation-suggestion").unwrap().center();
    cx.simulate_click(point, Modifiers::none());
    redraw(cx);
    assert!(cx.debug_bounds("review-detail").is_some());
    assert!(matches!(
        last_event(&events),
        InspectorEvent::RevealAnnotation(id) if id == "suggestion"
    ));
    show(&inspector, Subject::Scene(scene("other", "Other")), cx);
    inspector.update(cx, |i, cx| i.set_annotations(None, cx));
    redraw(cx);
    assert!(cx.debug_bounds("review-Comments").is_none());
    assert!(cx.debug_bounds("review-detail").is_none());
    show(&inspector, Subject::Scene(scene("quay", "Quay")), cx);
    refresh(cx);
    assert!(cx.debug_bounds("annotation-closed").is_none());
    assert!(cx.debug_bounds("annotation-comment").is_some());
}
