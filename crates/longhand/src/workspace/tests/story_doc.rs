//! Story Tools: its dropdown, the binder row, and what each
//! view keeps while another is shown.

use std::path::PathBuf;

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use longhand_core::finding::FindingKind;
use longhand_core::manifest::StartupOpen;
use longhand_core::{Project, Slug};

use super::{init, open_with_root};
use crate::binder::{self, BinderRef, StoryView};
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A scene and two open findings about it.
fn project(dir: &tempfile::TempDir) -> PathBuf {
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let scene = slug("untitled-scene");
    project.save_scene_prose(&scene, "The tide was out. She left.").unwrap();
    for (summary, range) in [("The tide", 0..16), ("She leaves", 18..26)] {
        let passages = [(scene.clone(), range, String::new())];
        project.create_finding(FindingKind::Other, summary, "human", &passages, vec![]).unwrap();
    }
    project.root().to_path_buf()
}

fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let (workspace, cx) = open_with_root(cx, &root, UiStateStore::none());
    (dir, root, workspace, cx)
}

fn open_target(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<BinderRef> {
    workspace.read_with(cx, |ws, _| ws.pane.open.as_ref().map(|open| open.target.clone()))
}

fn run(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn dropdown_open(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> bool {
    workspace.read_with(cx, |ws, cx| {
        let Some(BinderRef::View(view)) = ws.pane.target() else { return false };
        ws.story_doc.views.switcher(*view).is_some_and(|switcher| switcher.read(cx).is_open(cx))
    })
}

#[gpui::test]
fn story_tools_is_findable_by_name_and_by_view(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    workspace.read_with(cx, |ws, _| {
        for query in ["Story", "Story Tools", "Timeline", "Progress"] {
            let roots = binder::items(&ws.project, query, &Default::default(), false);
            let row = roots.iter().find(|row| row.id.as_ref() == "story:").unwrap();
            assert_eq!(row.label.as_ref(), "Story Tools");
        }
    });
    run(cx, "ctrl-t");
    cx.simulate_input("story");
    cx.run_until_parked();
    let rows = crate::picker::testing::rows(cx);
    for view in StoryView::ALL {
        assert!(rows.contains(&format!("Story Tools › {}", view.label())));
    }
    cx.simulate_input(" tools timeline");
    run(cx, "enter");
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::View(StoryView::Timeline)));
    run(cx, "ctrl-alt-v p");
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::View(StoryView::Progress)));
    run(cx, "ctrl-r");
    let recent = crate::picker::testing::rows(cx);
    assert!(recent.contains(&"Story Tools › Timeline".to_owned()), "{recent:?}");
    run(cx, "enter");
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::View(StoryView::Timeline)));
}

#[gpui::test]
fn every_view_has_its_key(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    for (key, view) in [
        ("t", StoryView::Timeline),
        ("k", StoryView::Knowledge),
        ("g", StoryView::Threads),
        ("f", StoryView::Findings),
        ("p", StoryView::Progress),
    ] {
        run(cx, &format!("ctrl-alt-v {key}"));
        assert_eq!(open_target(&workspace, cx), Some(BinderRef::View(view)));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("story-switcher").is_some(), "{view:?} has the dropdown in its header");
        let selected = workspace.read_with(cx, |ws, cx| ws.binder.read(cx).selected_item().map(|i| i.id.to_string()));
        assert_eq!(selected.as_deref(), Some("story:"));
    }
}

#[gpui::test]
fn the_dropdown_switches_by_typing(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    // From a scene: the Story document opens, then its dropdown.
    run(cx, "ctrl-alt-v v");
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::View(StoryView::Timeline)));
    assert!(dropdown_open(&workspace, cx));
    cx.simulate_input("find");
    cx.run_until_parked();
    run(cx, "enter");
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::View(StoryView::Findings)));
    assert!(!dropdown_open(&workspace, cx));
    // The keyboard is in the view picked.
    run(cx, "down s");
    let state = workspace.read_with(cx, |ws, cx| ws.current_view_states(cx)["findings"].clone());
    assert_eq!(state["status"].as_str(), Some("dismissed"));

    // Escape closes it and goes back to the view.
    run(cx, "ctrl-alt-v v");
    assert!(dropdown_open(&workspace, cx));
    run(cx, "escape");
    assert!(!dropdown_open(&workspace, cx));
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::View(StoryView::Findings)));
    run(cx, "s");
    let state = workspace.read_with(cx, |ws, cx| ws.current_view_states(cx)["findings"].clone());
    assert_eq!(state["status"].as_str(), Some("resolved"));
}

#[gpui::test]
fn views_are_kept_while_another_document_is_shown(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    let selected = |workspace: &Entity<Workspace>, cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, _| ws.pane.story_selection.clone())
    };
    run(cx, "ctrl-alt-v f");
    run(cx, "down");
    let second = selected(&workspace, cx);
    assert_eq!(second, Some(BinderRef::Finding(slug("she-leaves"))));
    run(cx, "ctrl-alt-v p");
    workspace.update_in(cx, |ws, window, cx| ws.open_scene(slug("untitled-scene"), true, window, cx));
    // Something new meanwhile.
    workspace.update(cx, |ws, cx| {
        let passages = [(slug("untitled-scene"), 4..8, String::new())];
        ws.project.create_finding(FindingKind::Other, "New one", "human", &passages, vec![]).unwrap();
        ws.story_changed(cx);
    });
    run(cx, "ctrl-alt-v f");
    assert_eq!(selected(&workspace, cx), second, "the selection is where it was");
    run(cx, "up");
    assert_eq!(selected(&workspace, cx), Some(BinderRef::Finding(slug("new-one"))), "and the list is up to date");
}

/// Where a binder row is drawn.
fn row(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> gpui::Bounds<gpui::Pixels> {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let _ = workspace;
    cx.debug_bounds("binder-story:").expect("the Story row is drawn")
}

#[gpui::test]
fn the_story_row_opens_by_name_and_expands_by_chevron(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    let expanded = |workspace: &Entity<Workspace>, cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, cx| ws.binder.read(cx).index_of(&binder::FINDINGS.id()).is_some())
    };
    run(cx, "ctrl-alt-v k");
    workspace.update_in(cx, |ws, window, cx| ws.open_scene(slug("untitled-scene"), true, window, cx));
    cx.run_until_parked();

    let name = row(&workspace, cx);
    cx.simulate_click(name.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::View(StoryView::Knowledge)), "the view shown last");
    assert!(!expanded(&workspace, cx), "a click on the name doesn't expand");

    let name = row(&workspace, cx);
    cx.simulate_click(point(name.left() - px(8.), name.center().y), Modifiers::none());
    cx.run_until_parked();
    assert!(expanded(&workspace, cx), "the chevron does");
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::View(StoryView::Knowledge)));
}

#[gpui::test]
fn the_last_view_is_remembered(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let store = UiStateStore::at(dir.path().join("ui.toml"));
    {
        let (workspace, cx) = open_with_root(cx, &root, store.clone());
        run(cx, "ctrl-alt-v g");
        workspace.update_in(cx, |ws, window, cx| ws.open_scene(slug("untitled-scene"), true, window, cx));
        cx.run_until_parked();
    }
    let (workspace, cx) = open_with_root(cx, &root, store);
    workspace.update_in(cx, |ws, window, cx| ws.open_item(BinderRef::Story, true, window, cx));
    cx.run_until_parked();
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::View(StoryView::Threads)));
}

#[gpui::test]
fn the_app_can_start_with_the_findings(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| cx.global_mut::<crate::config::Config>().startup.open = StartupOpen::Findings);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let (workspace, cx) = open_with_root(cx, &root, UiStateStore::none());
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::View(StoryView::Findings)));
}
