//! Tests for the workspace.
use std::fs;
use std::path::{Path, PathBuf};

use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use longhand_core::Project;

// Not `use super::*`: that would import GPUI's `test` attribute through
// `gpui_kit::*`, and `#[gpui::test]` expands to a plain `#[test]`.
use super::{AUTOSAVE_DELAY, IDLE_COMMIT_DELAY, SaveState, Workspace};
use crate::editor::ViewMode;
use crate::ui_state::UiStateStore;

const SCENE: &str = "manuscript/scenes/untitled-scene.html";

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
    });
}

fn open<'a>(
    cx: &'a mut TestAppContext,
    root: &Path,
    store: UiStateStore,
) -> (Entity<Workspace>, &'a mut VisualTestContext) {
    let project = Project::open(root).unwrap();
    let (workspace, cx) =
        cx.add_window_view(|window, cx| Workspace::with_ui_state(project, store, window, cx));
    cx.run_until_parked();
    (workspace, cx)
}

fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    (dir, root, workspace, cx)
}

fn editor_text(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    workspace.read_with(cx, |ws, cx| ws.scene_editor().unwrap().read(cx).text(cx))
}

fn token_count(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> usize {
    workspace.read_with(cx, |ws, cx| ws.scene_editor().unwrap().read(cx).state().read(cx).tokens().len())
}

fn select(workspace: &Entity<Workspace>, range: std::ops::Range<usize>, cx: &mut VisualTestContext) {
    workspace.update(cx, |ws, cx| {
        let editor = ws.scene_editor().unwrap().clone();
        editor.update(cx, |editor, cx| editor.state().update(cx, |s, cx| s.set_selected_range(range, cx)));
    });
    cx.run_until_parked();
}

fn head_summary(root: &Path) -> String {
    let repo = gix::open(root).unwrap();
    repo.head_commit().unwrap().message().unwrap().summary().to_string()
}

#[gpui::test]
fn typing_autosaves_after_a_pause(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let scene = root.join(SCENE);

    cx.simulate_input("The ship came in.");
    cx.run_until_parked();
    assert!(!fs::read_to_string(&scene).unwrap().contains("The ship"), "saved before the pause");
    workspace.read_with(cx, |ws, _| assert!(matches!(ws.pane.save_state, SaveState::Pending)));

    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    let text = fs::read_to_string(&scene).unwrap();
    assert!(text.contains("<template id=\"longhand\">id: untitled-scene\n"), "scene details kept: {text}");
    assert!(text.contains("The ship came in.</p>"), "prose saved: {text}");
    workspace.read_with(cx, |ws, _| assert!(matches!(ws.pane.save_state, SaveState::Saved)));
}

#[gpui::test]
fn three_views_hide_markers_differently(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_input("A *quiet* day.\n\nNext.");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        assert_eq!(ws.view_mode, ViewMode::Rendered, "a new novel starts in rendered");
        assert_eq!(ws.scene_editor().unwrap().read(cx).view(), ViewMode::Rendered);
    });
    select(&workspace, 3..3, cx);
    assert_eq!(token_count(&workspace, cx), 2, "rendered hides markers everywhere");

    cx.simulate_keystrokes("ctrl-e");
    cx.run_until_parked();
    assert_eq!(token_count(&workspace, cx), 0, "source shows every marker");

    cx.simulate_keystrokes("ctrl-e");
    cx.run_until_parked();
    assert_eq!(token_count(&workspace, cx), 0, "preview shows markers on the cursor's line");
    select(&workspace, 17..17, cx);
    assert_eq!(token_count(&workspace, cx), 2, "preview hides markers away from the cursor");
    assert_eq!(editor_text(&workspace, cx), "A *quiet* day.\n\nNext.", "views never change the text");
}

#[gpui::test]
fn scene_paragraph_and_line_breaks_survive_saving(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("Wait.");
    cx.simulate_keystrokes("enter");
    cx.simulate_input("Why?");
    cx.simulate_keystrokes("shift-enter");
    cx.simulate_input("The light.");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let html = fs::read_to_string(root.join(SCENE)).unwrap();
    assert!(html.contains("<p>Wait.</p>\n<p>Why?<br/>The light.</p>"), "{html}");
    let reopened = Project::open(root).unwrap();
    let id = reopened.structure.scenes().next().unwrap();
    assert_eq!(reopened.scene(id).unwrap().prose(), editor_text(&workspace, cx));
}

#[gpui::test]
fn formatting_shortcuts_are_one_undo_step(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_input("A quiet day.");
    cx.run_until_parked();
    select(&workspace, 2..7, cx);
    cx.simulate_keystrokes("ctrl-i");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "A *quiet* day.");

    cx.simulate_keystrokes("ctrl-b");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "A ***quiet*** day.");

    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "A *quiet* day.");

    // Formatting autosaves like typing.
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert!(matches!(ws.pane.save_state, SaveState::Saved)));
}

#[gpui::test]
fn commits_after_idle_time(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    assert_eq!(head_summary(&root), "Created project");
    cx.simulate_input("The ship came in.");
    cx.executor().advance_clock(IDLE_COMMIT_DELAY / 2);
    cx.run_until_parked();
    assert_eq!(head_summary(&root), "Created project", "too early");

    cx.executor().advance_clock(IDLE_COMMIT_DELAY);
    cx.run_until_parked();
    assert_eq!(head_summary(&root), "Edited scene untitled-scene");
    workspace.read_with(cx, |ws, _| assert!(ws.held_back.is_empty()));
}

#[gpui::test]
fn external_changes_are_never_overwritten(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let scene = root.join(SCENE);
    cx.simulate_input("Mine.");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();

    let theirs = "<html><head><template id='longhand'>id: untitled-scene\ntitle: Untitled scene\n</template></head><body><p>Theirs.\n</p></body></html>";
    fs::write(&scene, theirs).unwrap();
    cx.simulate_input(" More.");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert!(matches!(ws.pane.save_state, SaveState::Conflict)));
    assert_eq!(fs::read_to_string(&scene).unwrap(), theirs);

    // Autosave stays paused; the writer chooses.
    cx.simulate_input(" Even more.");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(&scene).unwrap(), theirs);

    workspace.update(cx, |ws, cx| ws.keep_open(cx));
    assert!(fs::read_to_string(&scene).unwrap().contains("Mine. More. Even more.</p>"));
    workspace.read_with(cx, |ws, _| assert!(matches!(ws.pane.save_state, SaveState::Saved)));
}

#[gpui::test]
fn reload_takes_the_version_on_disk(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    cx.simulate_input("Mine.");
    cx.simulate_keystrokes("ctrl-s");
    fs::write(root.join(SCENE), "<html><head><template id='longhand'>id: untitled-scene\ntitle: Untitled scene\n</template></head><body><p>Theirs.\n</p></body></html>").unwrap();
    cx.simulate_input(" More.");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    workspace.update_in(cx, |ws, window, cx| ws.reload_open(window, cx));
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Theirs.\n");
    workspace.read_with(cx, |ws, _| assert!(matches!(ws.pane.save_state, SaveState::Saved)));
}

#[gpui::test]
fn restores_scene_cursor_and_view(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let state = dir.path().join("state/ui.toml");
    {
        let (workspace, cx) = open(cx, &root, UiStateStore::at(state.clone()));
        cx.simulate_keystrokes("ctrl-n");
        cx.simulate_input("Hello there, world.");
        cx.simulate_keystrokes("ctrl-e");
        cx.run_until_parked();
        select(&workspace, 5..5, cx);
        workspace.update(cx, |ws, cx| ws.shutdown(cx));
    }
    let (workspace, cx) = open(cx, &root, UiStateStore::at(state));
    workspace.read_with(cx, |ws, cx| {
        assert_eq!(ws.open_scene_id().unwrap().as_str(), "untitled-scene-2");
        assert_eq!(ws.scene_editor().unwrap().read(cx).cursor(cx), 5);
        assert_eq!(ws.view_mode, ViewMode::Source);
    });
    // Leaving also ended the writing session and committed.
    assert_eq!(
        head_summary(&root),
        "Added scene untitled-scene-2; reorganized the manuscript; recorded writing sessions"
    );
}

#[gpui::test]
fn word_counts_are_live(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_input("One two three.");
    cx.simulate_keystrokes("ctrl-n");
    cx.simulate_input("Four five.");
    cx.run_until_parked();
    select(&workspace, 0..4, cx);
    workspace.read_with(cx, |ws, cx| {
        let counts = ws.word_counts(cx);
        assert_eq!(counts.selection, 1);
        assert_eq!(counts.scene, Some(2));
        assert_eq!(counts.chapter, Some(("Chapter".to_owned(), 5)));
        assert_eq!(counts.manuscript, 5);
        assert_eq!(counts.by_item.get("section:chapter-1"), Some(&5));
    });
}

/// A workspace in a window with GPUI Kit's `Root`, which dialogs need.
fn setup_with_root(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let (workspace, cx) = open_with_root(cx, &root, UiStateStore::none());
    (dir, root, workspace, cx)
}

/// Open a project in a window with GPUI Kit's root view, which dialogs need.
fn open_with_root<'a>(
    cx: &'a mut TestAppContext,
    root: &Path,
    store: UiStateStore,
) -> (Entity<Workspace>, &'a mut VisualTestContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let project = Project::open(root).unwrap();
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let (_, cx) = cx.add_window_view({
        let slot = slot.clone();
        move |window, cx| {
            let ws = cx.new(|cx| Workspace::with_ui_state(project, store, window, cx));
            *slot.borrow_mut() = Some(ws.clone());
            gpui_kit::base::Root::new(ws, window, cx)
        }
    });
    cx.run_until_parked();
    let workspace = slot.borrow_mut().take().unwrap();
    (workspace, cx)
}

#[gpui::test]
fn checkpoint_commits_with_the_writers_message(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("Draft one.");
    cx.simulate_keystrokes("ctrl-alt-s");
    cx.run_until_parked();
    cx.simulate_input("Before the rewrite");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(head_summary(&root), "Before the rewrite");
    let repo = gix::open(&root).unwrap();
    let message = repo.head_commit().unwrap().message_raw().unwrap().to_string();
    assert!(message.contains("M manuscript/scenes/untitled-scene.html"), "{message}");
    workspace.read_with(cx, |ws, _| assert!(matches!(&ws.commit_state, super::CommitState::Done(s) if s == "Before the rewrite")));
}

mod annotations;
mod codex;
mod binder;
mod binder_mouse;
mod commands;
mod commit_first;
mod dates;
mod deleting;
mod diagnostics;
mod export;
mod external;
mod findings;
mod focus;
mod empty_places;
mod empty_types;
mod history;
mod import;
mod inspector_rail;
mod kept;
mod layout;
mod leaving;
mod making;
mod manual;
mod manuscript;
mod notes;
mod palette;
mod novel_settings;
mod page;
mod panels;
mod panes;
mod places;
mod records;
mod reliability;
mod returning;
mod remote;
mod research;
mod revision;
mod revision_progress;
mod search;
mod rename;
mod sections;
mod series;
mod review;
mod settings;
mod split_merge;
mod snapshots;
mod status_bar;
mod story_doc;
mod story_inspector;
mod story_rows;
mod structure;
mod quality;
mod writing;
mod zoom;
mod templates;
