//! Views (Timeline, Knowledge, Threads, Findings, Progress): keyboard
//! shortcuts, keeping state while another document is shown, and startup.

use std::path::PathBuf;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::finding::FindingKind;
use longhand_core::manifest::StartupOpen;
use longhand_core::{Project, Slug};

use super::{init, open_with_root};
use crate::binder::{self, BinderRef, ManuscriptView, StoryView};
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

#[gpui::test]
fn every_view_has_its_key(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    for (key, expected) in [
        ("t", BinderRef::View(StoryView::Timeline)),
        ("k", BinderRef::View(StoryView::Knowledge)),
        ("g", BinderRef::Manuscript(ManuscriptView::Threads)),
        ("f", BinderRef::View(StoryView::Findings)),
        ("p", BinderRef::View(StoryView::Progress)),
    ] {
        run(cx, &format!("ctrl-alt-v {key}"));
        assert_eq!(open_target(&workspace, cx), Some(expected));
    }
}

#[gpui::test]
fn events_timeline_and_knowledge_live_under_codex_and_findings_under_editorial(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    workspace.read_with(cx, |ws, _| {
        let roots = binder::items(&ws.project, "", &Default::default(), false);
        assert!(roots.iter().all(|r| r.id.as_ref() != "story:"), "Story Tools is removed");
        let codex = roots.iter().find(|r| r.id == binder::CODEX.id()).expect("Codex row");
        assert!(
            codex.children.iter().any(|c| c.id == BinderRef::EntityType(slug("event")).id()),
            "Events Codex type always shown under Codex"
        );
        assert!(
            codex.children.iter().any(|c| c.id == BinderRef::View(StoryView::Timeline).id()),
            "Timeline always shown under Codex"
        );
        assert!(
            codex.children.iter().any(|c| c.id == BinderRef::View(StoryView::Knowledge).id()),
            "Knowledge Matrix always shown under Codex"
        );
        let editorial = roots.iter().find(|r| r.id == binder::EDITORIAL.id()).expect("Editorial row");
        assert!(
            editorial.children.iter().any(|c| c.id == BinderRef::View(StoryView::Findings).id()),
            "Findings lives under Editorial"
        );
    });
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

#[gpui::test]
fn the_app_can_start_with_the_findings(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| cx.global_mut::<crate::config::Config>().startup.open = StartupOpen::Findings);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let (workspace, cx) = open_with_root(cx, &root, UiStateStore::none());
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::View(StoryView::Findings)));
}
