//! Milestone 23 in the project window. Check the disk as well as the view.

use std::fs;

use gpui::{TestAppContext, VisualTestContext};
use gpui_kit::component::WindowExt as _;
use longhand_core::Slug;
use longhand_core::note::NotePath;
use longhand_core::structure::STRUCTURE_FILE;

use super::{SCENE, editor_text, head_summary, select, setup_with_root};
use crate::binder::BinderRef;
use crate::workspace::{SendSelectionToNotes, binder_undo::UndoBinder};

fn keys(cx: &mut VisualTestContext, sequence: &str) {
    cx.simulate_keystrokes(sequence);
    cx.run_until_parked();
}

#[gpui::test]
fn quick_note_keeps_the_page_and_the_draft(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let inbox = root.join("notes/Inbox.md");
    cx.simulate_input("First light.");
    keys(cx, "ctrl-alt-z");
    keys(cx, "ctrl-shift-j");
    assert!(cx.update(|window, cx| window.has_active_dialog(cx)));
    cx.simulate_input("A new");
    keys(cx, "escape");
    assert!(!inbox.exists());
    keys(cx, "ctrl-shift-j");
    cx.simulate_input(" idea");
    keys(cx, "ctrl-enter");
    assert_eq!(editor_text(&workspace, cx), "First light.");
    let entry = fs::read_to_string(&inbox).unwrap();
    assert!(entry.contains(" — Untitled scene\n\nA new idea"), "{entry}");
    assert!(workspace.read_with(cx, |ws, _| ws.focus_mode.is_some()));
    select(&workspace, 0..5, cx);
    cx.dispatch_action(SendSelectionToNotes);
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "First light.");
    let both = fs::read_to_string(&inbox).unwrap();
    assert!(both.starts_with(&entry) && both.ends_with("\nFirst\n"), "{both}");
    assert_eq!(both.matches("## ").count(), 2);
}

#[gpui::test]
fn an_open_inbox_keeps_edits_and_gets_the_new_entry(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    workspace.update_in(cx, |ws, window, cx| {
        let path = ws.project.create_note(None, "Inbox", None).unwrap();
        ws.open_note(path, true, window, cx);
    });
    cx.run_until_parked();
    cx.simulate_input("In progress.");
    keys(cx, "ctrl-shift-j");
    cx.simulate_input("New idea.");
    keys(cx, "ctrl-enter");
    keys(cx, "ctrl-s");
    let text = fs::read_to_string(root.join("notes/Inbox.md")).unwrap();
    assert!(text.starts_with("In progress.") && text.ends_with("New idea.\n"), "{text}");
    workspace.read_with(cx, |ws, cx| assert_eq!(ws.prose_editor(cx).unwrap().read(cx).text(cx), text));
}

#[gpui::test]
fn binder_undo_walks_moves_and_deletion_in_order(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    keys(cx, "ctrl-n enter");
    cx.simulate_input("The lighthouse.");
    keys(cx, "ctrl-1");
    let scene = root.join("manuscript/scenes/untitled-scene-2.html");
    let order = root.join(STRUCTURE_FILE);
    let first = fs::read(&order).unwrap();
    keys(cx, "alt-up");
    let moved = fs::read(&order).unwrap();
    assert_ne!(first, moved);
    keys(cx, "delete");
    assert!(cx.update(|window, cx| window.has_active_dialog(cx)));
    assert!(scene.exists());
    keys(cx, "enter");
    assert!(!scene.exists());
    keys(cx, "ctrl-z");
    workspace.read_with(cx, |ws, _| assert_eq!(ws.binder_undo.len(), 1, "{:?}", ws.notice));
    assert_eq!(fs::read(&order).unwrap(), moved);
    assert!(fs::read_to_string(&scene).unwrap().contains("The lighthouse.</p>"));
    assert!(head_summary(&root).starts_with("Undid"));
    keys(cx, "ctrl-z");
    assert_eq!(fs::read(&order).unwrap(), first);
    workspace.read_with(cx, |ws, _| assert!(ws.binder_undo.is_empty()));
}

#[gpui::test]
fn a_reused_path_blocks_the_whole_restore(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let scene = root.join(SCENE);
    let order = root.join(STRUCTURE_FILE);
    let original = fs::read(&scene).unwrap();
    let before = fs::read(&order).unwrap();
    workspace.update(cx, |ws, cx| ws.delete_document(&Slug::new("untitled-scene").unwrap(), cx));
    let after = fs::read(&order).unwrap();
    fs::write(&scene, "My replacement").unwrap();
    workspace.update_in(cx, |ws, w, cx| ws.on_undo_binder(&UndoBinder, w, cx));
    assert_eq!(fs::read_to_string(&scene).unwrap(), "My replacement");
    assert_eq!(fs::read(&order).unwrap(), after);
    workspace.read_with(cx, |ws, _| assert!(ws.notice.as_ref().unwrap().contains("changed")));

    // docs/spec/workspace.md#ui-008: a failed restore stays available for retry.
    fs::remove_file(&scene).unwrap();
    workspace.update_in(cx, |ws, w, cx| ws.on_undo_binder(&UndoBinder, w, cx));
    cx.run_until_parked();
    assert_eq!(fs::read(&scene).unwrap(), original);
    assert_eq!(fs::read(&order).unwrap(), before);
    workspace.read_with(cx, |ws, _| {
        assert!(ws.binder_undo.is_empty());
        assert!(ws.project.document(&Slug::new("untitled-scene").unwrap()).is_some());
    });
}

#[gpui::test]
fn notes_return_to_their_exact_paths_including_empty_folders(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let folder = NotePath::new("Ideas").unwrap();
    workspace.update(cx, |ws, cx| {
        ws.project.create_note_folder(None, "Ideas").unwrap();
        ws.project.create_note_folder(Some(&folder), "Empty").unwrap();
        ws.project.create_note(Some(&folder), "Map", None).unwrap();
        let path = ws.project.create_note(None, "Map", None).unwrap();
        ws.project.save_note(&path, None, "An island").unwrap();
        ws.move_note_into(&path, Some(&folder), cx);
        ws.delete_note(&folder, cx);
    });
    assert!(!root.join("notes/Ideas").exists());
    workspace.update_in(cx, |ws, w, cx| ws.on_undo_binder(&UndoBinder, w, cx));
    assert!(root.join("notes/Ideas/Empty").is_dir());
    assert_eq!(fs::read_to_string(root.join("notes/Ideas/Map 2.md")).unwrap(), "An island");
    workspace.update_in(cx, |ws, w, cx| ws.on_undo_binder(&UndoBinder, w, cx));
    assert_eq!(fs::read_to_string(root.join("notes/Map.md")).unwrap(), "An island");
    assert!(root.join("notes/Ideas/Map.md").exists());
    assert!(!root.join("notes/Ideas/Map 2.md").exists());
    workspace.read_with(cx, |ws, _| assert!(ws.exists(&BinderRef::NoteFolder(folder))));
}

#[gpui::test]
fn undo_restores_a_subtype_and_a_move_out_of_the_codex(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    let id = workspace.update_in(cx, |ws, w, cx| {
        let kind = Slug::new("character").unwrap();
        let id = ws.project.create_entity(&kind, "Mara").unwrap();
        ws.move_to_type(&id, Slug::new("character-main").unwrap(), w, cx);
        id
    });
    workspace.update_in(cx, |ws, w, cx| ws.move_to_notes(&id, None, w, cx));
    cx.run_until_parked();
    workspace.update_in(cx, |ws, w, cx| {
        assert!(ws.project.entity(&id).is_none());
        ws.on_undo_binder(&UndoBinder, w, cx);
        assert_eq!(ws.project.entity(&id).unwrap().meta().kind, Slug::new("character-main").unwrap());
        ws.on_undo_binder(&UndoBinder, w, cx);
        assert_eq!(ws.project.entity(&id).unwrap().meta().kind, Slug::new("character").unwrap());
    });
}

#[gpui::test]
fn the_undo_button_brings_back_the_scene_with_its_annotations(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Clouds gathered.");
    select(&ws, 0..6, cx);
    keys(cx, "ctrl-alt-m");
    cx.simulate_input("Which direction?");
    keys(cx, "ctrl-enter");
    keys(cx, "ctrl-s");
    let file = root.join("annotations/untitled-scene.jsonl");
    let saved = fs::read(&file).unwrap();
    keys(cx, "ctrl-1");
    keys(cx, "delete");
    assert_eq!(fs::read(&file).unwrap(), saved);
    keys(cx, "enter");
    assert!(!file.exists());
    let button = cx.debug_bounds("undo-binder").unwrap();
    cx.simulate_click(button.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(fs::read(&file).unwrap(), saved);
    assert!(fs::read_to_string(root.join(SCENE)).unwrap().contains("Clouds gathered.</p>"));
    assert!(cx.debug_bounds("undo-binder").is_none());
}

#[gpui::test]
fn an_ignored_scene_cannot_be_deleted_without_a_snapshot(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    fs::write(root.join(".gitignore"), format!("{SCENE}\n")).unwrap();
    cx.simulate_input("This must survive.");
    keys(cx, "ctrl-1");
    keys(cx, "delete enter");
    assert!(fs::read_to_string(root.join(SCENE)).unwrap().contains("This must survive.</p>"));
    ws.read_with(cx, |ws, _| {
        assert!(ws.binder_undo.is_empty());
        assert!(ws.notice.as_deref().unwrap().contains("snapshot"));
    });
}
