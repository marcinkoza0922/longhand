//! Metadata feedback follows only the changed controls across connected views.

use std::time::Duration;

use gpui::TestAppContext;
use longhand_core::scene::{DocumentMeta, DocumentStatus, narrator_slug};

use super::*;
use crate::inspector::InspectorEvent;
use crate::story::StoryEvent;
use crate::workspace::Doc;

fn outline(cx: &mut TestAppContext) -> Novel<'_> {
    init(cx);
    let mut book = start(cx, &[("harbour", "Three words here.")]);
    book.cx.simulate_resize(size(px(2100.), px(1050.)));
    book.keys("ctrl-alt-v o c escape");
    book.click("outline-untitled-scene-title");
    book.workspace.update_in(book.cx, |ws, window, cx| ws.set_inspector_shown(true, window, cx));
    book.cx.run_until_parked();
    book.click("inspector-tab-details");
    book
}

fn inspected(book: &mut Novel<'_>) -> DocumentMeta {
    book.workspace.read_with(book.cx, |ws, cx| ws.inspector.read(cx).document_meta().unwrap().clone())
}

fn inspector_edit(book: &mut Novel<'_>, meta: &DocumentMeta) {
    let inspector = book.workspace.read_with(book.cx, |ws, _| ws.inspector.clone());
    inspector.update(book.cx, |_, cx| cx.emit(InspectorEvent::DocumentMetaChanged(meta.clone())));
    book.cx.run_until_parked();
}

fn advance(book: &mut Novel<'_>, ms: u64) {
    book.cx.executor().advance_clock(Duration::from_millis(ms));
    book.cx.run_until_parked();
}

#[gpui::test]
fn inspector_status_and_pov_tint_only_their_outline_cells(cx: &mut TestAppContext) {
    let mut book = outline(cx);
    let mut meta = inspected(&mut book);
    assert_eq!(meta.id, slug("untitled-scene"));
    let status = "metadata-change-outline-untitled-scene-status";
    let pov = "metadata-change-outline-untitled-scene-pov";
    assert!(!book.drawn(status));
    meta.status = DocumentStatus::Revised;
    meta.pov = Some(narrator_slug());
    inspector_edit(&mut book, &meta);
    for (cue, cell) in [(status, "outline-untitled-scene-status"), (pov, "outline-untitled-scene-pov")] {
        let cue = book.cx.debug_bounds(cue).unwrap();
        let cell = book.cx.debug_bounds(cell).unwrap();
        assert!(cell.contains(&cue.center()));
        assert!(cue.size.height <= cell.size.height);
    }
    assert!(!book.drawn("metadata-change-outline-untitled-scene-threads"));
    assert_eq!(book.selected(), Some(scene("untitled-scene")));
    advance(&mut book, 150);
    assert!(book.drawn(status));
    // A duplicate event cannot restart the hold under reduced motion.
    inspector_edit(&mut book, &meta);
    advance(&mut book, 170);
    assert!(!book.drawn(status));
    assert!(!book.drawn(pov));
}

#[gpui::test]
fn a_time_draft_cues_outline_only_after_commit(cx: &mut TestAppContext) {
    let mut book = outline(cx);
    book.click("outline-untitled-scene-title");
    book.pick("c", "Show all columns");
    let chooser = book.cx.debug_bounds("scene-time-choose").unwrap();
    book.cx.simulate_click(point(chooser.left() - px(25.), chooser.center().y), Modifiers::none());
    book.keys("ctrl-a");
    book.type_text("1200");
    let cue = "metadata-change-outline-untitled-scene-time";
    assert!(inspected(&mut book).time.is_none());
    assert!(!book.drawn(cue));
    book.keys("enter");
    assert!(inspected(&mut book).time.is_some());
    let cue = book.cx.debug_bounds(cue).unwrap();
    let cell = book.cx.debug_bounds("outline-untitled-scene-time").unwrap();
    assert!(cell.contains(&cue.center()));
}

#[gpui::test]
fn planning_status_change_is_local_to_the_inspector_and_peer_card(cx: &mut TestAppContext) {
    let mut book = outline(cx);
    book.workspace.update_in(book.cx, |ws, window, cx| {
        ws.open_to_side(BinderRef::Manuscript(ManuscriptView::Corkboard), window, cx);
    });
    book.cx.run_until_parked();
    book.click("drill-chapter-1");
    book.click("corkboard-display");
    book.click("planning-choice-Show scene metadata");
    book.keys("escape");
    book.click("outline-untitled-scene-title");
    let mut meta = inspected(&mut book);
    assert_eq!(meta.id, slug("untitled-scene"));
    let peer = book.cx.debug_bounds("card-untitled-scene").unwrap();
    let outline = book.workspace.read_with(book.cx, |ws, _| match &ws.pane.open.as_ref().unwrap().doc {
        Doc::Manuscript(crate::manuscript::ManuscriptDoc::Outline(view)) => view.clone(),
        _ => panic!("the Outline leads"),
    });
    meta.status = DocumentStatus::Revised;
    outline.update(book.cx, |_, cx| cx.emit(StoryEvent::DocumentMeta(Box::new(meta))));
    book.cx.run_until_parked();
    assert_eq!(inspected(&mut book).status, DocumentStatus::Revised);
    assert_eq!(book.cx.debug_bounds("card-untitled-scene"), Some(peer));
    assert_eq!(book.selected(), Some(scene("untitled-scene")));
    assert!(!book.drawn("metadata-change-outline-untitled-scene-status"));
    let chip = book.cx.debug_bounds("card-status-untitled-scene").unwrap();
    let cue = book.cx.debug_bounds("metadata-change-card-untitled-scene-status").unwrap();
    assert!(chip.contains(&cue.center()));
    assert!(book.drawn("metadata-change-inspector-untitled-scene-status"));
    assert!(!book.drawn("metadata-change-card-untitled-scene-pov"));
}
