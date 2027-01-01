//! The Events, Facts and Findings rows in the binder: clicking a group opens
//! its overview; clicking an individual Event or Fact opens its sheet directly.

use gpui::{Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext, VisualTestContext};
use longhand_core::issue::IssueKind;
use longhand_core::story::{Event, Fact};
use longhand_core::{Project, Slug};

use super::{init, open};
use crate::binder::{BinderRef, StoryView};
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A novel with two events, two facts and a finding, with Codex and Editorial expanded.
fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    for n in ["one", "two"] {
        project.create_record::<Event>(&format!("Event {n}")).unwrap();
        project.create_record::<Fact>(&format!("Fact {n}")).unwrap();
    }
    let scene = slug("untitled-scene");
    project.save_document_prose(&scene, "The tide was out.").unwrap();
    project.create_issue(IssueKind::Other, "The tide", "human", &[(scene, 0..16, String::new())], vec![]).unwrap();
    let root = project.root().to_path_buf();
    drop(project);
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    workspace.update(cx, |ws, cx| {
        ws.set_binder_tab(crate::ui_state::BinderTab::Codex, cx);
        for row in [event("one"), BinderRef::View(StoryView::Knowledge)] {
            ws.select_in_binder(&row, cx);
        }
    });
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(1200.)));
    cx.run_until_parked();
    (dir, workspace, cx)
}

fn event(n: &str) -> BinderRef {
    BinderRef::Entity(slug(&format!("event-{n}")))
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
    for (row, view) in [
        (BinderRef::View(StoryView::Timeline), StoryView::Timeline),
        (BinderRef::View(StoryView::Knowledge), StoryView::Knowledge),
    ] {
        click(&row, 1, cx);
        assert_eq!(open_target(&workspace, cx), Some(BinderRef::View(view)), "{row:?}");
        assert_eq!(selected(&workspace, cx).0, Some(row.id().to_string()), "the row clicked stays selected");
    }
    // With the keyboard too.
    workspace.update(cx, |ws, cx| ws.select_in_binder(&BinderRef::View(StoryView::Knowledge), cx));
    cx.simulate_keystrokes("ctrl-1 enter");
    cx.run_until_parked();
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::View(StoryView::Knowledge)));
}

#[gpui::test]
fn clicking_an_event_opens_its_codex_sheet(cx: &mut TestAppContext) {
    let (_dir, workspace, cx) = setup(cx);
    let row = event("two");
    click(&row, 1, cx);
    assert_eq!(open_target(&workspace, cx), Some(row));
}

#[gpui::test]
fn matrix_inspector_follows_the_scrubber_and_order_on_the_same_fact(cx: &mut TestAppContext) {
    use crate::inspector::Subject;
    use longhand_core::story::records::{Anchor, Change, CharacterStates, KnowledgeState, READER};

    let (_dir, workspace, cx) = setup(cx);
    workspace.update_in(cx, |ws, window, cx| {
        let mut fact = ws.project.record::<Fact>(&slug("fact-one")).unwrap().clone();
        fact.states = vec![CharacterStates {
            who: READER.into(),
            changes: vec![
                Change::new(KnowledgeState::Suspects, Anchor::Start),
                Change::new(KnowledgeState::Knows, Anchor::Scene(slug("untitled-scene"))),
                Change::new(KnowledgeState::Forgot, Anchor::Scene(slug("untitled-scene"))),
            ],
            extra: Default::default(),
        }];
        ws.project.save_record(fact).unwrap();
        ws.set_inspector_shown(true, window, cx);
        ws.open_view(StoryView::Knowledge, true, window, cx);
    });
    // The undated scene is unplaced in story order. The last change at
    // that scene wins in reading order (docs/spec/story.md#story-010).
    for (keys, expected) in [
        ("home", "suspects"), ("end", "forgot"), ("o", "suspects"), ("o end", "forgot"),
    ] {
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
        workspace.read_with(cx, |ws, cx| {
            let Subject::Record(fact) = ws.inspector.read(cx).subject() else { panic!("fact inspector") };
            assert_eq!(fact.details[1].1[0].label, format!("The reader ({expected})"), "{keys}");
        });
    }
}

#[gpui::test]
fn the_binder_follows_the_selection_in_the_view(cx: &mut TestAppContext) {
    let (_dir, workspace, cx) = setup(cx);
    click(&BinderRef::View(StoryView::Knowledge), 1, cx);
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    let two = BinderRef::Fact(slug("fact-two"));
    assert_eq!(selected(&workspace, cx).1, Some(two));

    // A scene in the timeline isn't opened by it.
    click(&BinderRef::View(StoryView::Timeline), 1, cx);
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
