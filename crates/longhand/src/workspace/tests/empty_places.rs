//! What a place shows while it has nothing: what it is for, and buttons that
//! start it (`docs/design/ui/README.md#empty-places`).

use gpui::{Entity, TestAppContext, VisualTestContext};

use super::{select, setup_with_root};
use crate::binder::{BinderRef, ManuscriptView, StoryView};
use crate::picker::testing;
use crate::workspace::{Doc, Workspace};

fn press(selector: &'static str, cx: &mut VisualTestContext) {
    cx.run_until_parked();
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("no {selector}"));
    cx.simulate_click(bounds.center(), gpui::Modifiers::default());
    cx.run_until_parked();
}

fn open_target(workspace: &Entity<Workspace>, target: BinderRef, cx: &mut VisualTestContext) {
    workspace.update_in(cx, |ws, window, cx| ws.open_item(target, true, window, cx));
    cx.run_until_parked();
}

fn open_view(workspace: &Entity<Workspace>, view: StoryView, cx: &mut VisualTestContext) {
    open_target(workspace, BinderRef::View(view), cx);
}

fn answer(text: &str, cx: &mut VisualTestContext) {
    cx.simulate_input(text);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

#[gpui::test]
fn an_empty_view_makes_its_first_record(cx: &mut TestAppContext) {
    for (target, button, name, made) in [
        (BinderRef::View(StoryView::Timeline), "empty-workspace::NewEvent", "Arrival", "entity:arrival"),
        (
            BinderRef::View(StoryView::Knowledge),
            "empty-workspace::NewFact",
            "Hale is Mara's father",
            "fact:hale-is-maras-father",
        ),
        (BinderRef::Manuscript(ManuscriptView::Threads), "empty-workspace::NewThread", "Smugglers", "thread:smugglers"),
    ] {
        let (_dir, _root, workspace, cx) = setup_with_root(cx);
        open_target(&workspace, target, cx);
        press(button, cx);
        answer(name, cx);
        let open = workspace.read_with(cx, |ws, _| ws.pane.open.as_ref().unwrap().target.id().to_string());
        assert_eq!(open, made);
    }
}

#[gpui::test]
fn an_empty_place_leads_to_its_part_of_the_manual(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    open_target(&workspace, BinderRef::View(StoryView::Timeline), cx);
    press("empty-manual-story.md#the-timeline", cx);
    workspace.read_with(cx, |ws, _| {
        assert!(matches!(ws.pane.open.as_ref().map(|open| &open.doc), Some(Doc::Manual(_))));
    });
}

/// From the Findings view there is no text to go by: it asks for the scene,
/// and says what to do there.
#[gpui::test]
fn a_first_finding_starts_with_its_scene(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("The gun was in the drawer.");
    open_view(&workspace, StoryView::Findings, cx);
    press("empty-workspace::NewFinding", cx);
    assert_eq!(testing::rows(cx), ["The gun was in the drawer."]);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| {
        let (said, _) = ws.info.clone().expect("what to do next");
        assert!(said.starts_with("Select the text the finding is about"), "{said}");
    });
    select(&workspace, 4..7, cx);
    cx.dispatch_action(crate::workspace::NewFinding);
    cx.run_until_parked();
    answer("loose", cx);
    cx.simulate_input("Where did it come from?");
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.project.findings().len(), 1));
}

#[gpui::test]
fn the_timeline_says_how_to_date_things_above_the_list(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    open_view(&workspace, StoryView::Timeline, cx);
    let button = cx.debug_bounds("empty-workspace::NewEvent").expect("the empty place's button");
    let row = cx.debug_bounds("timeline-row-1").expect("the undated scene");
    assert!(button.bottom() <= row.top(), "{button:?} is above {row:?}");
}
