//! The rows under the binder's Story row: a click on one opens the view
//! that shows it.

use gpui::{Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext, VisualTestContext};
use longhand_core::finding::FindingKind;
use longhand_core::story::{Event, Fact, Thread};
use longhand_core::{Project, Slug};

use super::{init, open};
use crate::binder::{self, BinderRef, StoryView};
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A novel with two of each story record, its Story row expanded.
fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    for n in ["one", "two"] {
        project.create_record::<Event>(&format!("Event {n}")).unwrap();
        project.create_record::<Fact>(&format!("Fact {n}")).unwrap();
        project.create_record::<Thread>(&format!("Thread {n}")).unwrap();
    }
    let scene = slug("untitled-scene");
    project.save_scene_prose(&scene, "The tide was out.").unwrap();
    project.create_finding(FindingKind::Other, "The tide", "human", &[(scene, 0..16, String::new())], vec![]).unwrap();
    let root = project.root().to_path_buf();
    drop(project);
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    workspace.update(cx, |ws, cx| {
        for row in [event("one"), BinderRef::Fact(slug("fact-one")), thread("one"), finding()] {
            ws.select_in_binder(&row, cx);
        }
        ws.select_in_binder(&binder::MANUSCRIPT, cx);
    });
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(1200.)));
    cx.run_until_parked();
    (dir, workspace, cx)
}

fn event(n: &str) -> BinderRef {
    BinderRef::Event(slug(&format!("event-{n}")))
}

fn thread(n: &str) -> BinderRef {
    BinderRef::Thread(slug(&format!("thread-{n}")))
}

fn finding() -> BinderRef {
    BinderRef::Finding(slug("the-tide"))
}

/// Click a row's name, `count` times in a row.
fn click(row: &BinderRef, count: usize, cx: &mut VisualTestContext) {
    for click_count in 1..=count {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let selector: &'static str = format!("binder-{}", row.id()).leak();
        let position = cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is drawn")).center();
        let (button, modifiers) = (MouseButton::Left, Modifiers::none());
        cx.simulate_event(MouseDownEvent { position, modifiers, button, click_count, first_mouse: false });
        cx.simulate_event(MouseUpEvent { position, modifiers, button, click_count });
        cx.run_until_parked();
    }
}

fn open_target(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<BinderRef> {
    workspace.read_with(cx, |ws, _| ws.pane.open.as_ref().map(|open| open.target.clone()))
}

/// What the binder has selected, and the inspector shows.
fn selected(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> (Option<String>, Option<BinderRef>) {
    workspace.read_with(cx, |ws, cx| {
        (ws.binder.read(cx).selected_item().map(|item| item.id.to_string()), ws.pane.story_selection.clone())
    })
}

#[gpui::test]
fn a_group_opens_its_view(cx: &mut TestAppContext) {
    let (_dir, workspace, cx) = setup(cx);
    for (group, view) in [
        (binder::EVENTS, StoryView::Timeline),
        (binder::FACTS, StoryView::Knowledge),
        (binder::THREADS, StoryView::Threads),
        (binder::FINDINGS, StoryView::Findings),
    ] {
        click(&group, 1, cx);
        assert_eq!(open_target(&workspace, cx), Some(BinderRef::View(view)), "{group:?}");
        assert_eq!(selected(&workspace, cx).0, Some(group.id().to_string()), "the row clicked stays selected");
    }
    // With the keyboard too.
    workspace.update(cx, |ws, cx| ws.select_in_binder(&binder::FACTS, cx));
    cx.simulate_keystrokes("ctrl-1 enter");
    cx.run_until_parked();
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::View(StoryView::Knowledge)));
}

#[gpui::test]
fn a_record_opens_its_view_with_it_selected(cx: &mut TestAppContext) {
    let (_dir, workspace, cx) = setup(cx);
    for (row, view) in [
        (event("two"), StoryView::Timeline),
        (BinderRef::Fact(slug("fact-two")), StoryView::Knowledge),
        (thread("two"), StoryView::Threads),
        (finding(), StoryView::Findings),
        // And back, to a view that was kept.
        (event("one"), StoryView::Timeline),
    ] {
        click(&row, 1, cx);
        assert_eq!(open_target(&workspace, cx), Some(BinderRef::View(view)), "{row:?}");
        assert_eq!(selected(&workspace, cx), (Some(row.id().to_string()), Some(row.clone())));
    }
}

#[gpui::test]
fn an_event_shows_whatever_the_timelines_order(cx: &mut TestAppContext) {
    let (_dir, workspace, cx) = setup(cx);
    click(&event("one"), 1, cx);
    // Through the orders: not all of them list events.
    for _ in 0..3 {
        cx.simulate_keystrokes("o");
        cx.run_until_parked();
        click(&event("two"), 1, cx);
        assert_eq!(selected(&workspace, cx).1, Some(event("two")));
    }
}

#[gpui::test]
fn a_double_click_opens_the_records_sheet(cx: &mut TestAppContext) {
    let (_dir, workspace, cx) = setup(cx);
    for row in [event("two"), BinderRef::Fact(slug("fact-two")), thread("two")] {
        click(&row, 2, cx);
        assert_eq!(open_target(&workspace, cx), Some(row));
    }
}

#[gpui::test]
fn the_binder_follows_the_selection_in_the_view(cx: &mut TestAppContext) {
    let (_dir, workspace, cx) = setup(cx);
    click(&BinderRef::Fact(slug("fact-one")), 1, cx);
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    let two = BinderRef::Fact(slug("fact-two"));
    assert_eq!(selected(&workspace, cx), (Some(two.id().to_string()), Some(two)));

    // A scene in the timeline isn't opened by it.
    click(&event("one"), 1, cx);
    cx.simulate_keystrokes("home");
    cx.run_until_parked();
    cx.simulate_keystrokes("end");
    cx.run_until_parked();
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::View(StoryView::Timeline)));
}

#[gpui::test]
fn the_gear_is_beside_the_title(cx: &mut TestAppContext) {
    let (_dir, _workspace, cx) = setup(cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let (title, gear) = (cx.debug_bounds("binder-title").unwrap(), cx.debug_bounds("binder-novel-settings").unwrap());
    let hide = cx.debug_bounds("binder-hide").unwrap();
    let gap = f32::from(gear.left() - title.right());
    assert!((0. ..=8.).contains(&gap), "the gear is {gap} px from the title");
    assert!(f32::from(hide.left() - gear.right()) > 50., "the hide button stays at the right");
}
