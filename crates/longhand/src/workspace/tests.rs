use std::fs;
use std::path::{Path, PathBuf};

use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use longhand_core::{Project, Slug};

// Not `use super::*`: that would import GPUI's `test` attribute through
// `gpui_kit::*`, and `#[gpui::test]` expands to a plain `#[test]`.
use super::{AUTOSAVE_DELAY, IDLE_COMMIT_DELAY, SaveState, Workspace};
use crate::editor::ViewMode;
use crate::ui_state::UiStateStore;

const SCENE: &str = "manuscript/scenes/untitled-scene.md";

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init(cx);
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
    workspace.read_with(cx, |ws, cx| ws.open.as_ref().unwrap().editor.read(cx).text(cx))
}

fn token_count(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> usize {
    workspace.read_with(cx, |ws, cx| ws.open.as_ref().unwrap().editor.read(cx).state().read(cx).tokens().len())
}

fn select(workspace: &Entity<Workspace>, range: std::ops::Range<usize>, cx: &mut VisualTestContext) {
    workspace.update(cx, |ws, cx| {
        let editor = ws.open.as_ref().unwrap().editor.clone();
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
    workspace.read_with(cx, |ws, _| assert!(matches!(ws.save_state, SaveState::Pending)));

    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    let text = fs::read_to_string(&scene).unwrap();
    assert!(text.starts_with("---\nid: untitled-scene\n"), "frontmatter kept: {text}");
    assert!(text.ends_with("\nThe ship came in."), "prose saved: {text}");
    workspace.read_with(cx, |ws, _| assert!(matches!(ws.save_state, SaveState::Saved)));
}

#[gpui::test]
fn new_scene_shortcut_creates_and_opens_a_scene(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    cx.simulate_keystrokes("ctrl-n");
    cx.run_until_parked();
    assert!(root.join("manuscript/scenes/untitled-scene-2.md").is_file());
    workspace.read_with(cx, |ws, cx| {
        assert_eq!(ws.open.as_ref().unwrap().id.as_str(), "untitled-scene-2");
        assert_eq!(ws.project.structure.chapters[0].scenes.len(), 2);
        let selected = ws.binder.read(cx).selected_item().map(|i| i.id.clone());
        assert_eq!(selected.as_deref(), Some("scene:untitled-scene-2"));
    });

    // Typing goes to the new scene.
    cx.simulate_input("Second.");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let text = fs::read_to_string(root.join("manuscript/scenes/untitled-scene-2.md")).unwrap();
    assert!(text.ends_with("\nSecond."), "{text}");
}

#[gpui::test]
fn three_views_hide_markers_differently(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_input("A *quiet* day.\n\nNext.");
    cx.run_until_parked();
    assert_eq!(token_count(&workspace, cx), 0, "source shows every marker");

    cx.simulate_keystrokes("ctrl-e");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        assert_eq!(ws.view_mode, ViewMode::Preview);
        assert_eq!(ws.open.as_ref().unwrap().editor.read(cx).view(), ViewMode::Preview);
    });
    assert_eq!(token_count(&workspace, cx), 2, "preview hides markers away from the cursor");

    select(&workspace, 3..3, cx);
    assert_eq!(token_count(&workspace, cx), 0, "preview shows markers on the cursor's line");

    cx.simulate_keystrokes("ctrl-e");
    cx.run_until_parked();
    assert_eq!(token_count(&workspace, cx), 2, "rendered hides markers everywhere");

    cx.simulate_keystrokes("ctrl-e");
    cx.run_until_parked();
    assert_eq!(token_count(&workspace, cx), 0);
    assert_eq!(editor_text(&workspace, cx), "A *quiet* day.\n\nNext.", "views never change the text");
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
    workspace.read_with(cx, |ws, _| assert!(matches!(ws.save_state, SaveState::Saved)));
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

    let theirs = "---\nid: untitled-scene\ntitle: Untitled scene\n---\n\nTheirs.\n";
    fs::write(&scene, theirs).unwrap();
    cx.simulate_input(" More.");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert!(matches!(ws.save_state, SaveState::Conflict)));
    assert_eq!(fs::read_to_string(&scene).unwrap(), theirs);

    // Autosave stays paused; the writer chooses.
    cx.simulate_input(" Even more.");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(&scene).unwrap(), theirs);

    workspace.update(cx, |ws, cx| ws.keep_open_scene(cx));
    assert!(fs::read_to_string(&scene).unwrap().ends_with("\nMine. More. Even more."));
    workspace.read_with(cx, |ws, _| assert!(matches!(ws.save_state, SaveState::Saved)));
}

#[gpui::test]
fn reload_takes_the_version_on_disk(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    cx.simulate_input("Mine.");
    cx.simulate_keystrokes("ctrl-s");
    fs::write(root.join(SCENE), "---\nid: untitled-scene\ntitle: Untitled scene\n---\n\nTheirs.\n").unwrap();
    cx.simulate_input(" More.");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    workspace.update_in(cx, |ws, window, cx| ws.reload_open_scene(window, cx));
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Theirs.\n");
    workspace.read_with(cx, |ws, _| assert!(matches!(ws.save_state, SaveState::Saved)));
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
        let open = ws.open.as_ref().unwrap();
        assert_eq!(open.id.as_str(), "untitled-scene-2");
        assert_eq!(open.editor.read(cx).cursor(cx), 5);
        assert_eq!(ws.view_mode, ViewMode::Preview);
    });
    // Leaving also committed.
    assert_eq!(head_summary(&root), "Added scene untitled-scene-2; reorganized the manuscript");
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
        assert_eq!(counts.chapter, Some(5));
        assert_eq!(counts.manuscript, 5);
        assert_eq!(counts.by_item.get("chapter:chapter-1"), Some(&5));
    });
}

#[gpui::test]
fn binder_keys_reorder_scenes(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    cx.simulate_keystrokes("ctrl-n");
    cx.simulate_keystrokes("ctrl-1");
    cx.run_until_parked();
    cx.simulate_keystrokes("alt-up");
    cx.run_until_parked();
    let first = Slug::new("untitled-scene-2").unwrap();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.project.structure.chapters[0].scenes[0], first));
    let reopened = Project::open(&root).unwrap();
    assert_eq!(reopened.structure.chapters[0].scenes[0], first);

    // Structure keys don't fire while writing.
    cx.simulate_keystrokes("ctrl-2 alt-down");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.project.structure.chapters[0].scenes[0], first));
}

#[gpui::test]
fn renaming_and_changing_ids(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    cx.simulate_input("Prose.");
    let (old, new) = (Slug::new("untitled-scene").unwrap(), Slug::new("dockside").unwrap());
    workspace.update(cx, |ws, cx| {
        ws.project.rename_scene(&old, "Dockside").unwrap();
        ws.change_scene_id(&old, &new, cx).unwrap();
    });
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        assert_eq!(ws.open.as_ref().unwrap().id, new, "the open scene follows its new id");
        let selected = ws.binder.read(cx).selected_item().map(|i| i.id.clone());
        assert_eq!(selected.as_deref(), Some("scene:dockside"));
    });
    let text = fs::read_to_string(root.join("manuscript/scenes/dockside.md")).unwrap();
    assert!(text.contains("title: Dockside") && text.ends_with("\nProse."), "{text}");

    // Typing keeps saving to the renamed file.
    cx.simulate_input(" More.");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let text = fs::read_to_string(root.join("manuscript/scenes/dockside.md")).unwrap();
    assert!(text.ends_with("\nProse. More."), "{text}");
}

/// A workspace in a window with GPUI Kit's `Root`, which dialogs need.
fn setup_with_root(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    cx.update(|cx| cx.set_reduce_motion(true));
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let root = project.root().to_path_buf();
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let (_, cx) = cx.add_window_view({
        let slot = slot.clone();
        move |window, cx| {
            let ws = cx.new(|cx| Workspace::with_ui_state(project, UiStateStore::none(), window, cx));
            *slot.borrow_mut() = Some(ws.clone());
            gpui_kit::base::Root::new(ws, window, cx)
        }
    });
    cx.run_until_parked();
    let workspace = slot.borrow_mut().take().unwrap();
    (dir, root, workspace, cx)
}

#[gpui::test]
fn rename_dialog_renames_the_open_scene(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    cx.simulate_keystrokes("f2");
    cx.run_until_parked();
    // The current title is selected, so typing replaces it.
    cx.simulate_input("Dockside");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| {
        let id = Slug::new("untitled-scene").unwrap();
        assert_eq!(ws.project.scene(&id).unwrap().meta().title, "Dockside");
        assert!(ws.notice.is_none(), "{:?}", ws.notice);
    });
    let text = fs::read_to_string(root.join(SCENE)).unwrap();
    assert!(text.contains("title: Dockside"), "{text}");

    // Focus is back in the editor: typing goes to the scene, not a dialog.
    cx.simulate_input("Prose.");
    assert_eq!(editor_text(&workspace, cx), "Prose.");
}

#[gpui::test]
fn change_id_dialog_rejects_invalid_ids(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    cx.simulate_keystrokes("shift-f2");
    cx.run_until_parked();
    cx.simulate_input("Not Valid");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert!(ws.notice.as_deref().unwrap_or("").contains("invalid id")));
    assert!(root.join(SCENE).is_file());

    cx.simulate_keystrokes("shift-f2");
    cx.run_until_parked();
    cx.simulate_input("dockside");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(root.join("manuscript/scenes/dockside.md").is_file());
    workspace.read_with(cx, |ws, _| assert_eq!(ws.open.as_ref().unwrap().id.as_str(), "dockside"));
}

#[gpui::test]
fn deleting_a_scene_asks_and_commits_first(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    cx.simulate_keystrokes("ctrl-n");
    cx.simulate_input("Doomed prose.");
    cx.simulate_keystrokes("ctrl-1");
    cx.run_until_parked();
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    assert!(root.join("manuscript/scenes/untitled-scene-2.md").is_file(), "deleted without asking");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!root.join("manuscript/scenes/untitled-scene-2.md").exists());
    workspace.read_with(cx, |ws, _| {
        assert!(ws.open.is_none());
        assert_eq!(ws.project.structure.chapters[0].scenes.len(), 1);
    });
    // The snapshot taken before deleting has the prose.
    let repo = gix::open(&root).unwrap();
    let commit = repo.head_commit().unwrap();
    let tree = commit.tree().unwrap();
    let entry = tree.lookup_entry_by_path("manuscript/scenes/untitled-scene-2.md").unwrap().unwrap();
    let blob = entry.object().unwrap();
    assert!(String::from_utf8_lossy(&blob.data).ends_with("Doomed prose."));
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
    assert!(message.contains("M manuscript/scenes/untitled-scene.md"), "{message}");
    workspace.read_with(cx, |ws, _| assert!(matches!(&ws.commit_state, super::CommitState::Done(s) if s == "Before the rewrite")));
}
