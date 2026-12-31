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
fn matrix_requires_confirmation_to_create_a_fact_and_reuses_it(cx: &mut TestAppContext) {
    use gpui_kit::component::WindowExt as _;
    use longhand_core::story::Fact;
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    workspace.update(cx, |ws, _| {
        let mara = ws.project.create_entity(&longhand_core::Slug::new("character").unwrap(), "Mara").unwrap();
        let mut meta = ws.project.entity(&mara).unwrap().meta().clone();
        meta.aliases = vec!["The Ghost".into()];
        ws.project.save_entity(meta, "").unwrap();
        ws.project.create_entity(&longhand_core::Slug::new("event").unwrap(), "The Storm").unwrap();
    });
    let files = root.join("codex/facts");
    let file_count = || files.read_dir().unwrap().count();
    let before = file_count();
    open_target(&workspace, BinderRef::View(StoryView::Knowledge), cx);
    press("empty-workspace::TrackCodexFact", cx);
    let rows = testing::rows(cx);
    assert!(rows.iter().any(|r| r.starts_with("Create fact") && r.contains("The Ghost")), "{rows:?}");
    assert!(rows.iter().any(|r| r.starts_with("Create fact") && r.contains("The Storm occurred")), "{rows:?}");
    answer("Ghost", cx);
    assert!(cx.update(|w, cx| w.has_active_dialog(cx)));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, _| ws.project.records::<Fact>().is_empty()));
    assert_eq!(file_count(), before);

    press("empty-workspace::TrackCodexFact", cx);
    answer("Storm", cx);
    assert!(workspace.read_with(cx, |ws, _| ws.project.records::<Fact>().is_empty()));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let selected = workspace.read_with(cx, |ws, _| ws.pane.story_selection.clone());
    assert!(matches!(selected, Some(BinderRef::Fact(_))));
    assert_eq!(file_count(), before + 1);
    press("knowledge-select-fact", cx);
    assert!(testing::rows(cx).iter().any(|r| r.contains("The Storm occurred") && !r.starts_with("Create fact")));
    answer("Storm", cx);
    assert!(!cx.update(|w, cx| w.has_active_dialog(cx)));
    assert_eq!(workspace.read_with(cx, |ws, _| ws.pane.story_selection.clone()), selected);
    assert_eq!(file_count(), before + 1);
    // Stays in Knowledge Matrix with that fact selected; Add character button adds a character and sets knowledge.
    press("knowledge-grid-add-character", cx);
    let char_rows = testing::rows(cx);
    assert!(char_rows.iter().any(|r| r == "Mara"), "{char_rows:?}");
    assert!(char_rows.iter().any(|r| r == "Reader"), "{char_rows:?}");
    cx.simulate_input("Mara");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    // Knowledge state dialog opens (defaults to Knows); click Save to add Mara to the matrix.
    press("knowledge-save", cx);
    assert!(cx.debug_bounds("knowledge-cell-0-0").is_some(), "Mara's cell appears in the matrix");
}

#[gpui::test]
fn a_pending_matrix_confirmation_cannot_save_a_changed_alias(cx: &mut TestAppContext) {
    use longhand_core::story::Fact;
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    let mut meta = workspace.update(cx, |ws, _| {
        let id = ws.project.create_entity(&longhand_core::Slug::new("character").unwrap(), "Mara").unwrap();
        let mut meta = ws.project.entity(&id).unwrap().meta().clone();
        meta.aliases = vec!["The Ghost".into()];
        ws.project.save_entity(meta.clone(), "").unwrap();
        meta
    });
    cx.dispatch_action(crate::workspace::TrackCodexFact);
    cx.run_until_parked();
    answer("Ghost", cx);
    workspace.update(cx, |ws, _| {
        meta.aliases = vec!["The Sparrow".into()];
        ws.project.save_entity(meta, "").unwrap();
    });
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| {
        assert!(ws.project.records::<Fact>().is_empty());
        assert!(ws.notice.as_deref().is_some_and(|n| n.contains("Codex entry changed")));
    });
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

/// Report an issue from the source passage after checking the empty Issues page.
#[gpui::test]
fn a_first_finding_starts_with_its_scene(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("The gun was in the drawer.");
    open_view(&workspace, StoryView::Issues, cx);
    cx.update(|window,cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    assert!(cx.debug_bounds("new-finding").is_none());
    cx.simulate_keystrokes("alt-left");
    cx.run_until_parked();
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
