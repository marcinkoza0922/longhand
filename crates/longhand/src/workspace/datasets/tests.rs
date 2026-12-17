//! Open the table from the workspace, group saved rows and follow an occurrence.

use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};
use longhand_core::{
    Slug,
    dataset::{Query, Source},
    sample,
};

use super::OpenDatasets;
use crate::ui_state::UiStateStore;
use crate::workspace::tests::{init, open_with_root};

fn press(selector: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("missing {selector}"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

#[gpui::test]
fn saved_table_has_group_controls_and_opens_the_linked_words(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let p = sample::create(dir.path()).unwrap();
    let (ws, cx) = open_with_root(cx, p.root(), UiStateStore::none());
    cx.simulate_resize(size(px(1280.), px(900.)));
    cx.dispatch_action(OpenDatasets);
    cx.run_until_parked();
    let dialog = ws.read_with(cx, |ws, _| ws.story_doc.datasets.as_ref().unwrap().upgrade().unwrap());
    assert!(cx.debug_bounds("dataset-rows").is_some());
    press("dataset-group", cx);
    cx.simulate_input("chapter");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    dialog.read_with(cx, |d, _| {
        let table = d.result.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(table.total_rows, 2);
        assert_eq!(table.rows[0].source_count, 2);
    });
    press("dataset-open-0", cx);
    dialog.update(cx, |d, cx| {
        assert_eq!(d.detail, Some(0));
        d.query = Query { source: Source::Mentions, ..Query::default() };
        d.changed(cx);
    });
    cx.run_until_parked();
    let (scene, expected) = dialog.read_with(cx, |d, _| {
        let table = d.result.as_ref().unwrap().as_ref().unwrap();
        let link = &table.rows[0].sources[0];
        (link.scene.clone().unwrap(), link.passage.clone().unwrap())
    });
    press("dataset-open-0", cx);
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.open_scene_id(), Some(&scene));
        assert_eq!(ws.annotated_editor().unwrap().read(cx).selection(cx), expected);
        assert_eq!(scene, Slug::new("untitled-scene").unwrap());
    });
}

#[gpui::test]
fn chart_preview_table_drill_down_and_back(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let p = sample::create(dir.path()).unwrap();
    let (ws, cx) = open_with_root(cx, p.root(), UiStateStore::none());
    cx.simulate_resize(size(px(1280.), px(900.)));
    cx.dispatch_action(super::NewView);
    cx.run_until_parked();
    let dialog = ws.read_with(cx, |ws, _| ws.story_doc.datasets.as_ref().unwrap().upgrade().unwrap());
    assert!(cx.debug_bounds("view-chart").is_some());
    press("view-chart", cx);
    cx.simulate_input("line");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_input("start_words");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_input("words");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    dialog.read_with(cx, |b, _| {
        let d = b.custom.as_ref().unwrap();
        assert!(d.image.is_some(), "{:?} {:?}", d.view, b.result);
    });
    assert!(cx.debug_bounds("custom-chart").is_some());
    press("view-save", cx);
    cx.simulate_input("Scene lengths");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(p.view_text(&Slug::new("scene-lengths").unwrap()).unwrap().is_some());
    press("view-toggle", cx);
    press("dataset-open-1", cx);
    ws.read_with(cx, |ws, _| assert!(ws.can_resume_view()));
    cx.dispatch_action(crate::workspace::Back);
    cx.run_until_parked();
    assert!(cx.debug_bounds("dataset-rows").is_some());
    dialog.read_with(cx, |b, _| assert_eq!(b.custom.as_ref().unwrap().selected, Some(1)));
    press("dataset-close", cx);
    assert!(cx.debug_bounds("dataset-rows").is_none());
    ws.update_in(cx, |ws, w, cx| ws.on_custom_views(&super::CustomViews, w, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let reopened = ws.read_with(cx, |ws, _| ws.story_doc.datasets.as_ref().unwrap().upgrade().unwrap());
    assert_ne!(reopened.entity_id(), dialog.entity_id());
    reopened.read_with(cx, |b, _| assert_eq!(b.custom.as_ref().unwrap().selected, Some(1)));
}
