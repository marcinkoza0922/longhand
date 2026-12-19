//! What the cells show: at each step in reading and story order, across
//! a switch of order, with unplaced changes and dramatic irony marked, and
//! only the cells in sight drawn.

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::story::Fact;
use longhand_core::story::knowledge::{Order, Step};
use longhand_core::story::records::{Anchor, Change, KnowledgeState, READER};
use longhand_core::Project;

use super::super::KnowledgeView;
use super::super::model::Placement;
use super::{CURSE, RING, drawn, fixture, init, keys, setup, slug, step, walk};
use crate::story::StoryEvent;

use KnowledgeState::*;

#[gpui::test]
fn columns_and_rows(cx: &mut TestAppContext) {
    let (s, cx) = setup(cx);
    s.view.read_with(cx, |v, _| {
        let names: Vec<&str> = v.matrix.characters.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Ana", "Ben", "Reader"], "by name, the reader last");
        let facts: Vec<&str> = v.matrix.facts.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(facts, [RING, CURSE]);
        // A new view shows the end of the story.
        assert_eq!((v.order, v.step), (Order::Reading, 3));
    });
    assert!(drawn(cx, "knowledge-fact-1".into()));
    assert!(drawn(cx, "knowledge-cell-1-2".into()), "the reader's column");
}

#[gpui::test]
fn cells_at_each_step_in_reading_order(cx: &mut TestAppContext) {
    let (s, cx) = setup(cx);
    // At Party, so at Three, which depicts it; Rumour is never placed.
    assert_eq!(walk(&s.view, RING, "ana", cx), [Unaware, Unaware, Suspects, Knows]);
    assert_eq!(walk(&s.view, RING, "ben", cx), [Knows; 4]);
    assert_eq!(walk(&s.view, RING, READER, cx), [Unaware, Unaware, Knows, Knows]);
    // Secret is depicted nowhere: never placed in reading order.
    assert_eq!(walk(&s.view, CURSE, "ben", cx), [Unaware; 4]);
    assert_eq!(step(&s.view, cx), Step::Scene(slug("three")));
    keys(cx, "]");
    assert_eq!(step(&s.view, cx), Step::Scene(slug("three")), "] stops at the end");
}

#[gpui::test]
fn cells_at_each_step_in_story_order(cx: &mut TestAppContext) {
    let (s, cx) = setup(cx);
    keys(cx, "o");
    assert_eq!(s.view.read_with(cx, |v, _| v.order), Order::Story);
    let steps: Vec<Step> = s.view.read_with(cx, |v, _| v.matrix.order(Order::Story).knowledge.steps.clone());
    let scene = |id| Step::Scene(slug(id));
    let event = |id| Step::Event(slug(id));
    assert_eq!(steps, [Step::Start, scene("two"), event("secret"), scene("one"), scene("three"), event("party")]);
    assert_eq!(walk(&s.view, RING, "ana", cx), [Unaware, Suspects, Suspects, Suspects, Suspects, Knows]);
    assert_eq!(walk(&s.view, RING, READER, cx), [Unaware, Knows, Knows, Knows, Knows, Knows]);
    assert_eq!(
        walk(&s.view, CURSE, "ben", cx),
        [Unaware, Unaware, BelievesFalse, BelievesFalse, BelievesFalse, BelievesFalse]
    );
    keys(cx, "[");
    assert_eq!(step(&s.view, cx), scene("three"));
}

#[gpui::test]
fn switching_order_keeps_the_scene(cx: &mut TestAppContext) {
    let (s, cx) = setup(cx);
    keys(cx, "home ]");
    assert_eq!(step(&s.view, cx), Step::Scene(slug("one")));
    keys(cx, "o");
    assert_eq!(step(&s.view, cx), Step::Scene(slug("one")));
    assert_eq!(s.view.read_with(cx, |v, _| v.step), 3, "One is the third step in story order");
    // From an event, back in reading order: kept at its place, as
    // reading order has no events.
    keys(cx, "home ] ]");
    assert_eq!(step(&s.view, cx), Step::Event(slug("secret")));
    keys(cx, "o");
    assert_eq!(s.view.read_with(cx, |v, _| (v.order, v.step)), (Order::Reading, 2));
    let changes = s.events.borrow().iter().filter(|e| matches!(e, StoryEvent::StateChanged)).count();
    assert!(changes >= 4, "order and step changes are remembered");
}

#[gpui::test]
fn unplaced_changes_are_marked(cx: &mut TestAppContext) {
    let (s, cx) = setup(cx);
    let unplaced = |view: &Entity<KnowledgeView>, row, col, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.matrix.cell(v.order, row, col, v.step).unplaced)
    };
    // Ana's change at Rumour (undated, depicted nowhere); Ben's at Secret
    // (depicted nowhere) only in reading order.
    assert_eq!(unplaced(&s.view, 0, 0, cx), 1);
    assert_eq!(unplaced(&s.view, 1, 1, cx), 1);
    assert!(drawn(cx, "knowledge-unplaced-0-0".into()));
    assert!(drawn(cx, "knowledge-unplaced-1-1".into()));
    assert!(!drawn(cx, "knowledge-unplaced-0-1".into()));
    keys(cx, "o");
    assert_eq!(unplaced(&s.view, 0, 0, cx), 1);
    assert_eq!(unplaced(&s.view, 1, 1, cx), 0);
    assert!(drawn(cx, "knowledge-unplaced-0-0".into()));
    assert!(!drawn(cx, "knowledge-unplaced-1-1".into()));
    // The history says why.
    s.view.read_with(cx, |v, _| {
        let row = v.matrix.fact_index(&slug(RING)).unwrap();
        let why = v.matrix.placement(Order::Story, row, "ana", 3);
        assert_eq!(why, Placement::Unplaced("the event has no story time".into()));
        let why = v.matrix.placement(Order::Reading, 1, "ben", 0);
        assert_eq!(why, Placement::Unplaced("no scene in the manuscript depicts the event".into()));
        assert_eq!(v.matrix.placement(Order::Reading, row, "ana", 2), Placement::At(3));
    });
}

#[gpui::test]
fn dramatic_irony_is_outlined(cx: &mut TestAppContext) {
    let (_s, cx) = setup(cx);
    // At Two the reader knows; Ana only suspects.
    keys(cx, "home ] ]");
    assert!(drawn(cx, "knowledge-irony-0-0".into()));
    assert!(!drawn(cx, "knowledge-irony-0-1".into()), "Ben knows");
    assert!(!drawn(cx, "knowledge-irony-0-2".into()), "not the reader's own cell");
    assert!(!drawn(cx, "knowledge-irony-1-0".into()), "Ana has no states for the curse");
    // At One the reader doesn't know yet; at Three Ana knows too.
    keys(cx, "[");
    assert!(!drawn(cx, "knowledge-irony-0-0".into()));
    keys(cx, "end");
    assert!(!drawn(cx, "knowledge-irony-0-0".into()));
}


#[gpui::test]
fn a_large_grid_draws_what_is_in_sight(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::open(fixture(dir.path())).unwrap();
    for n in 0..300 {
        let mut fact = <Fact as longhand_core::story::StoryRecord>::new(slug(&format!("fact-{n:03}")), "A fact.");
        for who in (0..40).map(|c| format!("person-{c:02}")).chain([READER.to_owned()]) {
            fact.states.push(longhand_core::story::records::CharacterStates {
                who,
                changes: vec![Change::new(if n % 2 == 0 { Knows } else { Suspects }, Anchor::Start)],
                extra: toml::Table::new(),
            });
        }
        project.overwrite_record(fact).unwrap();
    }
    let mut state = toml::Table::new();
    state.insert("fact".into(), "fact-250".into());
    state.insert("who".into(), "person-30".into());
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut v = KnowledgeView::new(&project, window, cx);
        v.restore_view_state(&state, cx);
        v
    });
    cx.run_until_parked();
    // The view asked for the next frame (the test platform has no frame
    // source, so draw it): the restored selection is scrolled into sight,
    // and only what's around it is drawn.
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let (row, col) = view.read_with(cx, |v, _| (v.selection.row, v.selection.col.unwrap()));
    assert_eq!(view.read_with(cx, |v, _| v.selected_fact().unwrap().id.clone()), slug("fact-250"));
    assert!(drawn(cx, format!("knowledge-cell-{row}-{col}")));
    assert!(drawn(cx, format!("knowledge-fact-{row}")));
    assert!(!drawn(cx, "knowledge-cell-0-0".into()));
    assert!(!drawn(cx, "knowledge-fact-0".into()));
    // The reader's column stays in sight.
    let reader = view.read_with(cx, |v, _| v.matrix.characters.len() - 1);
    assert!(drawn(cx, format!("knowledge-cell-{row}-{reader}")));
    // Moving off the bottom of what's shown scrolls.
    cx.update(|window, cx| view.update(cx, |v, cx| v.focus(window, cx)));
    keys(cx, "ctrl-end");
    assert!(drawn(cx, format!("knowledge-fact-{}", 301)));
    assert!(!drawn(cx, format!("knowledge-fact-{row}")));

    // The grid's scrollbars stay pinned to the grid viewport edges when
    // scrolled on both axes rather than scrolling away with the cells:
    // clicking the top of the vertical track (right edge) and the left of the
    // horizontal track (bottom edge) scrolls back toward the origin.
    let grid_bounds = cx.debug_bounds("knowledge-grid").unwrap();
    let scrolled = view.read_with(cx, |v, _| v.grid_scroll.offset());
    assert!(scrolled.x < gpui::px(0.) && scrolled.y < gpui::px(0.));
    let v_track_top = gpui::point(grid_bounds.right() - gpui::px(4.), grid_bounds.top() + gpui::px(12.));
    cx.simulate_mouse_down(v_track_top, gpui::MouseButton::Left, gpui::Modifiers::none());
    cx.simulate_mouse_up(v_track_top, gpui::MouseButton::Left, gpui::Modifiers::none());
    cx.run_until_parked();
    let after_v = view.read_with(cx, |v, _| v.grid_scroll.offset());
    assert!(after_v.y > scrolled.y, "vertical scrollbar track at right edge scrolled up: {after_v:?} vs {scrolled:?}");
    let h_track_left = gpui::point(grid_bounds.left() + gpui::px(12.), grid_bounds.bottom() - gpui::px(4.));
    cx.simulate_mouse_down(h_track_left, gpui::MouseButton::Left, gpui::Modifiers::none());
    cx.simulate_mouse_up(h_track_left, gpui::MouseButton::Left, gpui::Modifiers::none());
    cx.run_until_parked();
    let after_h = view.read_with(cx, |v, _| v.grid_scroll.offset());
    assert!(after_h.x > after_v.x, "horizontal scrollbar track at bottom edge scrolled left: {after_h:?} vs {after_v:?}");
}
