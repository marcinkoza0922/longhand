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
        assert_eq!(table.total_rows, 4);
        assert_eq!(table.rows[0].source_count, 2);
    });
    press("dataset-open-0", cx);
    press("dataset-source", cx);
    cx.simulate_input("Scenes");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    dialog.update(cx, |d, cx| {
        assert_eq!(d.result.as_ref().unwrap().as_ref().unwrap().total_rows, 4);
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
        assert_eq!(ws.open_document_id(), Some(&scene));
        assert_eq!(ws.annotated_editor(cx).unwrap().read(cx).selection(cx), expected);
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
    press("dataset-source", cx);
    cx.simulate_input("Scenes");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("custom-chart").is_some(), "reselecting Scenes keeps the chart");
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

#[gpui::test]
fn reselecting_a_dataset_keeps_groups_but_changing_entry_type_resets_them(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let p = sample::create(dir.path()).unwrap();
    let (ws, cx) = open_with_root(cx, p.root(), UiStateStore::none());
    cx.simulate_resize(size(px(1280.), px(900.)));
    cx.dispatch_action(super::NewView);
    cx.run_until_parked();
    let dialog = ws.read_with(cx, |ws, _| ws.story_doc.datasets.as_ref().unwrap().upgrade().unwrap());
    let choose = |button, name: &str, cx: &mut VisualTestContext| {
        press(button, cx);
        cx.simulate_input(name);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
    };
    choose("dataset-group", "Chapter", cx);
    choose("dataset-source", "Scenes", cx);
    dialog.read_with(cx, |d, _| {
        assert_eq!(d.result.as_ref().unwrap().as_ref().unwrap().total_rows, 4);
        assert_eq!(d.query.group_by, ["chapter"]);
    });
    choose("dataset-source", "Codex · Character", cx);
    choose("dataset-group", "Name", cx);
    choose("dataset-source", "Codex · Character", cx);
    dialog.read_with(cx, |d, _| {
        assert_eq!(d.query.entry_type, Some(Slug::new("character").unwrap()));
        assert_eq!(d.query.group_by, ["name"]);
    });
    choose("dataset-source", "Codex · Location", cx);
    dialog.read_with(cx, |d, _| {
        assert_eq!(d.query.entry_type, Some(Slug::new("location").unwrap()));
        assert!(d.query.group_by.is_empty());
    });
}

#[gpui::test]
fn grouped_columns_offer_only_group_keys_and_keep_the_measure(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let p = sample::create(dir.path()).unwrap();
    let (ws, cx) = open_with_root(cx, p.root(), UiStateStore::none());
    cx.simulate_resize(size(px(1280.), px(900.)));
    cx.dispatch_action(OpenDatasets);
    cx.run_until_parked();
    let dialog = ws.read_with(cx, |ws, _| ws.story_doc.datasets.as_ref().unwrap().upgrade().unwrap());
    for field in ["POV", "Status"] {
        press("dataset-group", cx);
        cx.simulate_input(field);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
    }
    press("dataset-columns", cx);
    assert!(cx.debug_bounds("planning-choice-Title").is_none());
    press("planning-choice-Status", cx);
    press("planning-choice-POV", cx);
    dialog.read_with(cx, |d, _| {
        let table = d.result.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(d.query.columns, ["pov"], "the last group key stays checked");
        assert_eq!(table.columns.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(), ["pov", "value"]);
    });
    press("planning-choice-Show all columns", cx);
    dialog.read_with(cx, |d, _| {
        let table = d.result.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(table.columns.len(), 3);
        assert!(d.query.columns.is_empty());
    });
}

#[gpui::test]
fn dataset_columns_change_one_at_a_time_after_show_all(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let p = sample::create(dir.path()).unwrap();
    let (ws, cx) = open_with_root(cx, p.root(), UiStateStore::none());
    cx.simulate_resize(size(px(1280.), px(900.)));
    cx.dispatch_action(OpenDatasets);
    cx.run_until_parked();
    let dialog = ws.read_with(cx, |ws, _| ws.story_doc.datasets.as_ref().unwrap().upgrade().unwrap());
    press("dataset-columns", cx);
    cx.simulate_input("show all");
    cx.run_until_parked();
    assert!(cx.debug_bounds("planning-choice-Show all columns").is_some());
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let count = dialog.read_with(cx, |d, _| {
        assert!(d.query.columns.is_empty());
        d.result.as_ref().unwrap().as_ref().unwrap().columns.len()
    });
    cx.simulate_input("pov");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    dialog.read_with(cx, |d, _| {
        assert!(d.columns_menu.is_some());
        assert_eq!(d.query.columns.len(), count - 1);
        assert!(!d.query.columns.iter().any(|key| key == "pov"));
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("dataset-rows").is_some());
    assert!(cx.debug_bounds("planning-dropdown").is_none());
}
