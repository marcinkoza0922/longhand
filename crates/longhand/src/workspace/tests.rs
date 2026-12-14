//! Tests for the workspace.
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
        assert_eq!(ws.open_scene_id().unwrap().as_str(), "untitled-scene-2");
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
        assert_eq!(ws.scene_editor().unwrap().read(cx).view(), ViewMode::Preview);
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

    workspace.update(cx, |ws, cx| ws.keep_open(cx));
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
    workspace.update_in(cx, |ws, window, cx| ws.reload_open(window, cx));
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
        assert_eq!(ws.open_scene_id().unwrap().as_str(), "untitled-scene-2");
        assert_eq!(ws.scene_editor().unwrap().read(cx).cursor(cx), 5);
        assert_eq!(ws.view_mode, ViewMode::Preview);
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
        assert_eq!(ws.open_scene_id().unwrap(), &new, "the open scene follows its new id");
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
    workspace.read_with(cx, |ws, _| assert_eq!(ws.open_scene_id().unwrap().as_str(), "dockside"));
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

#[gpui::test]
fn command_palette_runs_commands_and_remembers_them(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    workspace.read_with(cx, |ws, _| assert!(ws.show_binder));
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.run_until_parked();
    cx.simulate_input("tog bind");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| {
        assert!(!ws.show_binder, "the command ran");
        assert_eq!(ws.recent_commands, ["workspace::ToggleBinder"]);
    });

    // Focus is back in the editor.
    cx.simulate_input("Prose.");
    assert_eq!(editor_text(&workspace, cx), "Prose.");

    // The recent command comes first, so Enter runs it again.
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert!(ws.show_binder));
}

#[gpui::test]
fn scene_picker_opens_the_scene(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    workspace.update(cx, |ws, cx| {
        let id = Slug::new("untitled-scene").unwrap();
        ws.project.rename_scene(&id, "Dockside").unwrap();
        ws.refresh_binder(cx);
    });
    cx.simulate_keystrokes("ctrl-n");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.open_scene_id().unwrap().as_str(), "untitled-scene-2"));

    cx.simulate_keystrokes("ctrl-p");
    cx.run_until_parked();
    cx.simulate_input("dock");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.open_scene_id().unwrap().as_str(), "untitled-scene"));
    cx.simulate_input("Typed.");
    assert_eq!(editor_text(&workspace, cx), "Typed.", "the picked scene has focus");

    // Recent toggles back to the previous scene.
    cx.simulate_keystrokes("ctrl-r enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.open_scene_id().unwrap().as_str(), "untitled-scene-2"));
}

#[gpui::test]
fn entity_picker_reveals_the_entity_in_the_binder(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    fs::create_dir_all(root.join("bible/characters")).unwrap();
    fs::write(
        root.join("bible/characters/mara-voss.md"),
        "---\nid: mara-voss\ntype: character\nname: Mara Voss\naliases: [the Voss girl]\n---\n",
    )
    .unwrap();
    workspace.update(cx, |ws, cx| {
        ws.project = Project::open(&root).unwrap();
        ws.refresh_binder(cx);
    });
    cx.simulate_keystrokes("ctrl-shift-e");
    cx.run_until_parked();
    cx.simulate_input("voss girl");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        let selected = ws.binder.read(cx).selected_item().map(|i| i.id.clone());
        assert_eq!(selected.as_deref(), Some("entity:mara-voss"));
    });
}

#[gpui::test]
fn move_to_chapter_asks_which_chapter(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_keystrokes("ctrl-alt-n");
    cx.run_until_parked();
    workspace.update_in(cx, |ws, window, cx| ws.open_scene(Slug::new("untitled-scene").unwrap(), true, window, cx));
    cx.run_until_parked();

    // Through the palette, as a command that asks for its argument.
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.simulate_input("move scene to");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_input("chapter 2");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| {
        let chapters = &ws.project.structure.chapters;
        assert!(chapters[0].scenes.is_empty());
        assert_eq!(chapters[1].scenes.iter().map(|s| s.as_str()).collect::<Vec<_>>(), ["untitled-scene-2", "untitled-scene"]);
    });
}

#[gpui::test]
fn binder_filter_narrows_the_tree(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    workspace.update(cx, |ws, cx| {
        let id = Slug::new("untitled-scene").unwrap();
        ws.project.rename_scene(&id, "Dockside").unwrap();
        ws.project.create_scene(&ws.project.structure.chapters[0].id.clone(), "The Admiralty").unwrap();
        ws.refresh_binder(cx);
    });
    let visible = |workspace: &Entity<Workspace>, cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, cx| {
            let tree = ws.binder.read(cx);
            (0..).map_while(|ix| tree.entry(ix).map(|e| e.item().label.to_string())).collect::<Vec<_>>()
        })
    };
    assert!(visible(&workspace, cx).contains(&"The Admiralty".to_owned()));

    cx.simulate_keystrokes("ctrl-1 ctrl-f");
    cx.simulate_input("dock");
    cx.run_until_parked();
    assert_eq!(visible(&workspace, cx), ["Manuscript", "Chapter 1", "Dockside"]);

    // Enter goes to the results, and Enter again opens the scene.
    cx.simulate_keystrokes("enter enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.open_scene_id().unwrap().as_str(), "untitled-scene"));
    cx.simulate_input("Typed.");
    assert_eq!(editor_text(&workspace, cx), "Typed.", "the scene has focus");

    // Escape in the filter clears it.
    cx.simulate_keystrokes("ctrl-1 ctrl-f escape");
    cx.run_until_parked();
    assert!(visible(&workspace, cx).contains(&"The Admiralty".to_owned()));
}

#[gpui::test]
fn vim_keys_move_in_the_binder(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = crate::config::Config {
            keymap: crate::config::KeymapConfig { preset: crate::config::Preset::Vim, ..Default::default() },
            ..Default::default()
        };
        crate::app::init_with(config, None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    let selected = |workspace: &Entity<Workspace>, cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, cx| ws.binder.read(cx).selected_item().map(|i| i.id.to_string()))
    };
    cx.simulate_keystrokes("ctrl-1 g g");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("group:manuscript"));
    cx.simulate_keystrokes("j j");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("scene:untitled-scene"));
    cx.simulate_keystrokes("G");
    cx.run_until_parked();
    let last = workspace.read_with(cx, |ws, cx| {
        let tree = ws.binder.read(cx);
        (0..).map_while(|ix| tree.entry(ix).map(|e| e.item().id.to_string())).last()
    });
    assert_eq!(last.as_deref(), Some("view:progress"), "the views come last, Progress last");
    assert_eq!(selected(&workspace, cx), last);
    // Typing letters in the binder doesn't leak anywhere: k moves back up.
    cx.simulate_keystrokes("k");
    cx.run_until_parked();
    assert_ne!(selected(&workspace, cx), last);
}

#[gpui::test]
fn command_line_aliases_win(cx: &mut TestAppContext) {
    let (_dir, root, _workspace, cx) = setup_with_root(cx);
    cx.simulate_input("Unsaved.");
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.simulate_input(":w");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(fs::read_to_string(root.join(SCENE)).unwrap().ends_with("\nUnsaved."), ":w saved");
}

mod annotations;
mod bible;
mod diagnostics;
mod export;
mod external;
mod focus;
mod import;
mod manual;
mod records;
mod revision;
mod review;
mod story_inspector;
mod writing;
