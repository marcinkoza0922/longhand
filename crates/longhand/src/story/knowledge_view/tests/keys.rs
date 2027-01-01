//! Moving between cells with the keys, setting a state from the menu at
//! a scene, the start or an event, and opening the fact and the character.

use std::fs;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::story::Fact;
use longhand_core::story::knowledge::Step;
use longhand_core::story::records::{Anchor, Change, KnowledgeState, READER};
use longhand_core::Project;

use super::super::{KnowledgeView, Selection};
use super::{CURSE, RING, drawn, fixture, keys, setup, slug, state, step};
use crate::binder::BinderRef;
use crate::story::StoryEvent;

use KnowledgeState::*;

#[gpui::test]
fn narrow_grid_keeps_an_entire_character_column(cx: &mut TestAppContext) {
    use gpui::{px, size};
    let (s, cx) = setup(cx);
    keys(cx, "right");
    for width in [340., 300., 436.] {
        cx.simulate_resize(size(px(width), px(640.)));
        cx.run_until_parked();
        let grid = cx.debug_bounds("knowledge-grid").unwrap();
        let selected = cx.debug_bounds("knowledge-cell-0-1").unwrap();
        assert!(selected.left() >= grid.left() && selected.right() <= grid.right(), "{selected:?} in {grid:?}");
        for (key, id) in [("left", "knowledge-cell-0-0"), ("right", "knowledge-cell-0-1")] {
            keys(cx, key);
            let grid = cx.debug_bounds("knowledge-grid").unwrap();
            let cell = cx.debug_bounds(id).unwrap();
            assert!(cell.left() >= grid.left() && cell.right() <= grid.right(), "{cell:?} in {grid:?}");
        }
        keys(cx, "left");
        assert_eq!(s.view.read_with(cx, |v, _| v.selection.col), Some(0));
        keys(cx, "right");
    }
}

#[gpui::test]
fn arrows_move_between_cells(cx: &mut TestAppContext) {
    let (s, cx) = setup(cx);
    let selection = |view: &Entity<KnowledgeView>, cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.selection);
    assert_eq!(selection(&s.view, cx), Selection { row: 0, col: Some(0) });
    keys(cx, "right right right");
    assert_eq!(selection(&s.view, cx), Selection { row: 0, col: Some(2) }, "stops at the reader");
    keys(cx, "down down");
    assert_eq!(selection(&s.view, cx), Selection { row: 1, col: Some(2) });
    keys(cx, "left left left");
    assert_eq!(selection(&s.view, cx), Selection { row: 1, col: None }, "the fact itself");
    keys(cx, "left up");
    assert_eq!(selection(&s.view, cx), Selection { row: 0, col: None });
    let selected: Vec<_> = (s.events.borrow().iter())
        .filter_map(|e| match e {
            StoryEvent::Selected(item) => Some(item.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(selected, [Some(BinderRef::Fact(slug(CURSE))), Some(BinderRef::Fact(slug(RING)))]);
}

#[gpui::test]
fn vim_keys_move_between_cells(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = crate::config::Config {
            keymap: crate::config::KeymapConfig { preset: crate::config::Preset::Vim, ..Default::default() },
            ..Default::default()
        };
        crate::app::init_with(config, None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let project = Project::open(fixture(dir.path())).unwrap();
    let (view, cx) = cx.add_window_view(|window, cx| KnowledgeView::new(&project, window, cx));
    cx.update(|window, cx| view.update(cx, |v, cx| v.focus(window, cx)));
    keys(cx, "l j");
    assert_eq!(view.read_with(cx, |v, _| v.selection), Selection { row: 1, col: Some(1) });
    keys(cx, "h h k");
    assert_eq!(view.read_with(cx, |v, _| v.selection), Selection { row: 0, col: None });
    keys(cx, "G");
    assert_eq!(view.read_with(cx, |v, _| v.selection.row), 1);
    keys(cx, "g g");
    assert_eq!(view.read_with(cx, |v, _| v.selection.row), 0);
}

#[gpui::test]
fn setting_a_state_from_the_menu(cx: &mut TestAppContext) {
    let (mut s, cx) = setup(cx);
    // Ana at One: unaware. The menu opens at her state.
    keys(cx, "home ] enter");
    assert_eq!(s.view.read_with(cx, |v, _| v.menu), Some(0));
    assert!(drawn(cx, "knowledge-menu".into()));
    assert!(!drawn(cx, "knowledge-menu-5".into()), "nothing to remove: no change at One");
    keys(cx, "down down enter");
    assert_eq!(s.view.read_with(cx, |v, _| v.menu), None);
    let saved = s.save(cx);
    assert_eq!(saved.len(), 1);
    let ana = &saved[0].states[0];
    assert_eq!(ana.who, "ana");
    assert_eq!(ana.changes[1], Change::new(Knows, Anchor::Scene(slug("one"))), "after the start, before Two");
    assert_eq!(ana.changes.len(), 5);
    assert_eq!(state(&s.view, RING, "ana", cx), Knows);
    let file = fs::read_to_string(s.project.record_path::<Fact>(&slug(RING))).unwrap();
    assert!(file.contains(r#"{ state = "knows", at_scene = "one" }"#), "{file}");

    // At Two her change is replaced, keeping its anchor and source; her
    // belief goes with a state that has none.
    keys(cx, "]");
    keys(cx, "enter");
    assert!(drawn(cx, "knowledge-menu-5".into()), "her change at Two can be removed");
    keys(cx, "escape");
    assert_eq!(s.view.read_with(cx, |v, _| v.menu), None, "Escape closes the menu");
    keys(cx, "5");
    let saved = s.save(cx);
    let change = &saved[0].states[0].changes[2];
    assert_eq!((change.state, change.anchor()), (Forgot, Some(Anchor::Scene(slug("two")))));
    assert_eq!((change.belief.as_deref(), change.source.as_deref()), (None, Some("ben")));

    // Removing it.
    keys(cx, "delete");
    let saved = s.save(cx);
    assert_eq!(saved[0].states[0].changes.len(), 4);
    assert_eq!(state(&s.view, RING, "ana", cx), Knows, "her change at One is in effect");
}

#[gpui::test]
fn setting_a_state_at_the_start_and_at_an_event(cx: &mut TestAppContext) {
    let (mut s, cx) = setup(cx);
    // Ana has no states for the curse: she gets her own, at the start.
    keys(cx, "home down 2");
    let saved = s.save(cx);
    let ana = saved[0].states.iter().find(|st| st.who == "ana").unwrap();
    assert_eq!(ana.changes, [Change::new(Suspects, Anchor::Start)]);
    assert_eq!(saved[0].states.last().unwrap().who, "ana", "the curse has no reader");

    // In story order, at Secret: anchored to the event.
    keys(cx, "o home ] ] up 3");
    assert_eq!(step(&s.view, cx), Step::Event(slug("secret")));
    let saved = s.save(cx);
    let ana = &saved[0].states[0];
    assert_eq!(ana.changes[2], Change::new(Knows, Anchor::Event(slug("secret"))));
    // The reader's new states go last.
    keys(cx, "down right right 2");
    let saved = s.save(cx);
    assert_eq!(saved[0].id, slug(CURSE));
    assert_eq!(saved[0].states.iter().map(|st| st.who.as_str()).collect::<Vec<_>>(), ["ben", "ana", READER]);

    // The state already in effect changes nothing.
    keys(cx, "left 4");
    assert!(s.save(cx).is_empty());
}

#[gpui::test]
fn opening_the_fact_and_the_character(cx: &mut TestAppContext) {
    let (s, cx) = setup(cx);
    keys(cx, "ctrl-enter");
    keys(cx, "f12");
    keys(cx, "left enter");
    assert_eq!(s.view.read_with(cx, |v, _| v.menu), None, "Enter on a fact opens no menu");
    keys(cx, "right right right f12");
    assert_eq!(
        s.opened(),
        [BinderRef::Fact(slug(RING)), BinderRef::Entity(slug("ana")), BinderRef::Fact(slug(RING))],
        "the reader has no entity to open"
    );
}


#[gpui::test]
fn responsive_matrix_reserves_the_selected_row(cx: &mut TestAppContext) {
    use gpui::{px, size};
    let (_fixture, cx) = setup(cx);
    cx.simulate_resize(size(px(340.), px(244.)));
    keys(cx, "down right");
    let grid = cx.debug_bounds("knowledge-grid").unwrap();
    let cell = cx.debug_bounds("knowledge-cell-1-1").unwrap();
    assert!(grid.top() <= cell.top() && grid.bottom() >= cell.bottom(), "{cell:?} in {grid:?}");
    let legend = cx.debug_bounds("knowledge-legend").unwrap().center();
    cx.simulate_click(legend, gpui::Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("knowledge-symbols").is_some());
    assert_eq!(cx.debug_bounds("knowledge-grid").unwrap(), grid);
}
