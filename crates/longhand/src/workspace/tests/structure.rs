//! Structure actions: new scenes, reordering, renaming, changing IDs,
//! deleting and moving scenes between chapters.

use std::fs;

use gpui::TestAppContext;
use gpui_kit::component::WindowExt as _;
use longhand_core::{Project, Slug};

use super::{SCENE, editor_text, setup, setup_with_root};

#[gpui::test]
fn new_scene_shortcut_creates_and_opens_a_scene(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    cx.simulate_keystrokes("ctrl-n");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(root.join("manuscript/scenes/untitled-scene-2.html").is_file());
    workspace.read_with(cx, |ws, cx| {
        assert_eq!(ws.open_document_id().unwrap().as_str(), "untitled-scene-2");
        assert_eq!(ws.project.structure.documents().count(), 2);
        let selected = ws.binder.read(cx).selected_item().map(|i| i.id.clone());
        assert_eq!(selected.as_deref(), Some("scene:untitled-scene-2"));
    });

    // Typing goes to the new scene.
    cx.simulate_input("Second.");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let text = fs::read_to_string(root.join("manuscript/scenes/untitled-scene-2.html")).unwrap();
    assert!(text.contains("Second.</p>"), "{text}");
}

#[gpui::test]
fn binder_keys_reorder_scenes(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    cx.simulate_keystrokes("ctrl-n");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-1");
    cx.run_until_parked();
    cx.simulate_keystrokes("alt-up");
    cx.run_until_parked();
    let first = Slug::new("untitled-scene-2").unwrap();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.project.structure.documents().next(), Some(&first)));
    let reopened = Project::open(&root).unwrap();
    assert_eq!(reopened.structure.documents().next(), Some(&first));

    // Structure keys don't fire while writing.
    cx.simulate_keystrokes("ctrl-2 alt-down");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.project.structure.documents().next(), Some(&first)));
}

#[gpui::test]
fn renaming_and_changing_ids(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    cx.simulate_input("Prose.");
    let (old, new) = (Slug::new("untitled-scene").unwrap(), Slug::new("dockside").unwrap());
    workspace.update(cx, |ws, cx| {
        ws.project.rename_document(&old, "Dockside").unwrap();
        ws.change_document_id(&old, &new, cx).unwrap();
    });
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        assert_eq!(ws.open_document_id().unwrap(), &new, "the open scene follows its new id");
        let selected = ws.binder.read(cx).selected_item().map(|i| i.id.clone());
        assert_eq!(selected.as_deref(), Some("scene:dockside"));
    });
    let text = fs::read_to_string(root.join("manuscript/scenes/dockside.html")).unwrap();
    assert!(text.contains("title: Dockside") && text.contains("Prose.</p>"), "{text}");

    // Typing keeps saving to the renamed file.
    cx.simulate_input(" More.");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let text = fs::read_to_string(root.join("manuscript/scenes/dockside.html")).unwrap();
    assert!(text.contains("Prose. More.</p>"), "{text}");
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
        assert_eq!(ws.project.document(&id).unwrap().meta().title, "Dockside");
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
    assert!(root.join("manuscript/scenes/dockside.html").is_file());
    workspace.read_with(cx, |ws, _| assert_eq!(ws.open_document_id().unwrap().as_str(), "dockside"));
}

#[gpui::test]
fn deleting_a_scene_waits_for_confirmation_then_commits_before_removal(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let path = "manuscript/scenes/untitled-scene-2.html";
    cx.simulate_keystrokes("ctrl-n");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_input("Doomed prose.");
    cx.simulate_keystrokes("ctrl-1");
    cx.run_until_parked();
    let order = fs::read(root.join(longhand_core::structure::STRUCTURE_FILE)).unwrap();
    let head = longhand_core::vcs::history::head_id(&root).unwrap();
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    assert!(cx.update(|window, cx| window.has_active_dialog(cx)));
    assert!(root.join(path).exists());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!cx.update(|window, cx| window.has_active_dialog(cx)));
    assert_eq!(editor_text(&workspace, cx), "Doomed prose.");
    assert_eq!(fs::read(root.join(longhand_core::structure::STRUCTURE_FILE)).unwrap(), order);
    assert_eq!(longhand_core::vcs::history::head_id(&root).unwrap(), head);
    workspace.read_with(cx, |ws, _| assert!(ws.binder_undo.is_empty()));

    cx.simulate_keystrokes("delete enter");
    cx.run_until_parked();
    assert!(!cx.update(|window, cx| window.has_active_dialog(cx)));
    assert!(!root.join(path).exists());
    workspace.read_with(cx, |ws, _| {
        assert!(ws.pane.open.is_none());
        assert_eq!(ws.project.structure.documents().count(), 1);
    });
    // The snapshot taken before deleting has the prose.
    let repo = gix::open(&root).unwrap();
    let commit = repo.head_commit().unwrap();
    let tree = commit.tree().unwrap();
    let entry = tree.lookup_entry_by_path(path).unwrap().unwrap();
    let blob = entry.object().unwrap();
    assert!(String::from_utf8_lossy(&blob.data).contains("Doomed prose.</p>"));
}

#[gpui::test]
fn move_to_chapter_asks_which_chapter(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.dispatch_action(crate::workspace::NewSection);
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.update_in(cx, |ws, window, cx| ws.open_document(Slug::new("untitled-scene").unwrap(), true, window, cx));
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
        let chapters: Vec<_> = ws.project.chapters().collect();
        assert_eq!(ws.project.structure.documents_in(&chapters[0].id).count(), 0);
        assert_eq!(
            ws.project.structure.documents_in(&chapters[1].id).map(|s| s.as_str()).collect::<Vec<_>>(),
            ["untitled-scene-2", "untitled-scene"]
        );
    });
}
