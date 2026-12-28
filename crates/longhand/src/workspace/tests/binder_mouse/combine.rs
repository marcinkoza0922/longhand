//! Combining binder rows with the mouse and undoing with the keyboard.

use super::*;
use longhand_core::scene::SceneStatus;

#[gpui::test]
fn status_is_chosen_once_and_conflicts_still_allow_grouping(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    workspace.update(cx, |ws, _| {
        let mut meta = ws.project.scene(&slug("a2")).unwrap().meta().clone();
        meta.status = SceneStatus::Final;
        ws.project.set_scene_meta(meta).unwrap();
    });
    drag_and_drop("scene:a2", "scene:a1", 0.5, cx);
    click("combine-Append", cx);
    assert_eq!(rows(cx), ["Draft", "Final"]);
    assert!(root.join("manuscript/scenes/a2.html").exists());
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| {
        assert_eq!(ws.project.scene(&slug("a1")).unwrap().meta().status, SceneStatus::Final);
    });
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    workspace.update(cx, |ws, _| {
        for (id, pov) in [("a1", "mara"), ("a2", "tobin")] {
            let mut meta = ws.project.scene(&slug(id)).unwrap().meta().clone();
            meta.pov = Some(slug(pov));
            ws.project.set_scene_meta(meta).unwrap();
        }
    });
    drag_and_drop("scene:a2", "scene:a1", 0.5, cx);
    assert!(cx.debug_bounds("combine-Append").is_none());
    assert!(cx.debug_bounds("combine-Prepend").is_none());
    click("combine-Create folder", cx);
    assert!(manuscript(&workspace, cx).contains("a1(a1 a2)"));
}

#[gpui::test]
fn combining_documents_and_grouping_are_single_binder_undo_steps(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    for action in ["combine-Prepend", "combine-Append", "combine-Create folder"] {
        let end = drag("scene:a2", "scene:a1", 0.5, cx);
        assert!(cx.debug_bounds("binder-drop-combine").is_some());
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        click(action, cx);
        let text = std::fs::read_to_string(root.join("manuscript/scenes/a1.html")).unwrap();
        if action == "combine-Create folder" {
            assert!(manuscript(&workspace, cx).contains("a1(a1 a2)"));
        } else {
            assert_eq!(text.find("Text of a2.") < text.find("Text of a1."), action == "combine-Prepend");
            assert!(!root.join("manuscript/scenes/a2.html").exists());
        }
        cx.simulate_keystrokes("ctrl-z");
        cx.run_until_parked();
        assert_eq!(manuscript(&workspace, cx), AS_MADE);
        assert!(root.join("manuscript/scenes/a2.html").exists());
    }
}

#[gpui::test]
fn only_flat_folders_offer_consolidation(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    for (row, offered) in [("section:one", false), ("section:alpha", true)] {
        let at = in_row(row, 0.5, cx);
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(cx.debug_bounds("menu-item-Consolidate folder…").is_some(), offered);
        if !offered {
            cx.simulate_keystrokes("escape");
            cx.run_until_parked();
        }
    }
    click("menu-item-Consolidate folder…", cx);
    click("combine-Consolidate", cx);
    assert!(!root.join("manuscript/scenes/a2.html").exists());
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(manuscript(&workspace, cx), AS_MADE);
}

#[gpui::test]
fn note_combinations_restore_the_original_folders(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    click("binder-tab-notes", cx);
    for action in ["combine-Append", "combine-Create folder"] {
        expand(&workspace, "note-folder:Act two", cx);
        drag_and_drop("note:Ideas.md", "note:Act two/Flood.md", 0.5, cx);
        click(action, cx);
        assert!(!root.join("notes/Ideas.md").exists());
        cx.simulate_keystrokes("ctrl-z");
        cx.run_until_parked();
        assert!(root.join("notes/Ideas.md").is_file());
        assert!(root.join("notes/Act two/Flood.md").is_file());
        assert!(!root.join("notes/Act two/Flood").exists());
    }
    let at = in_row("note-folder:Act two", 0.5, cx);
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
    click("menu-item-Consolidate folder…", cx);
    click("combine-Consolidate", cx);
    assert!(root.join("notes/Act two.md").is_file());
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert!(root.join("notes/Act two/Flood.md").is_file());
    assert!(!root.join("notes/Act two.md").exists());
}

#[gpui::test]
fn web_pages_allow_grouping_but_disable_combining_and_consolidation(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    let file = root.join("notes/Act two/Flood.md");
    let raw = "```longhand-web-v1\n{\"url\":\"https://example.test\"}\n```\nMap";
    std::fs::write(&file, raw).unwrap();
    ws.update(cx, |ws, _| ws.project.reload_note(&NotePath::new("Act two/Flood.md").unwrap()).unwrap());
    click("binder-tab-notes", cx);
    expand(&ws, "note-folder:Act two", cx);
    for row in ["note:Act two/Flood.md", "note-folder:Act two"] {
        let at = in_row(row, 0.5, cx);
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        cx.run_until_parked();
        for action in ["menu-item-Template…", "menu-item-Move to Codex…", "menu-item-Consolidate folder…"] {
            assert!(cx.debug_bounds(action).is_none());
        }
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
    }
    drag_and_drop("note:Ideas.md", "note:Act two/Flood.md", 0.5, cx);
    assert!(cx.debug_bounds("combine-Append").is_none());
    assert!(cx.debug_bounds("combine-Prepend").is_none());
    click("combine-Create folder", cx);
    assert_eq!(std::fs::read_to_string(root.join("notes/Act two/Flood/Flood.md")).unwrap(), raw);
}
