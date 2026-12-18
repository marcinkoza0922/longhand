//! The binder: filtering it and moving through it with Vim keys.

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::{Project, Slug};

use super::super::Workspace;
use super::{editor_text, open, setup};
use crate::ui_state::UiStateStore;

#[gpui::test]
fn a_group_or_empty_filter_cannot_delete_the_open_scene(cx: &mut TestAppContext) {
    use crate::workspace::{ChangeItemId, DeleteItem, RenameItem};

    let (_dir, root, workspace, cx) = setup(cx);
    let before = std::fs::read(root.join("manuscript/structure.toml")).unwrap();
    for keys in ["ctrl-1 home delete", "end up delete", "ctrl-f z z z z z z z z enter delete"] {
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
        workspace.update_in(cx, |ws, window, cx| {
            assert!(ws.target(cx).is_none(), "{keys}");
            ws.on_delete(&DeleteItem, window, cx);
            ws.on_rename(&RenameItem, window, cx);
            ws.on_change_id(&ChangeItemId, window, cx);
            assert!(ws.binder_undo.is_empty());
            assert_eq!(ws.open_scene_id().unwrap().as_str(), "untitled-scene");
        });
        assert_eq!(std::fs::read(root.join("manuscript/structure.toml")).unwrap(), before);
        assert!(root.join(super::SCENE).exists());
    }
    assert!(cx.debug_bounds("clear-binder-filter").is_some());
    cx.simulate_input("y");
    workspace.read_with(cx, |ws, cx| assert!(ws.binder_filter.read(cx).value().ends_with('y')));
}

#[gpui::test]
fn a_filtered_undo_offers_to_reveal_the_restored_scene(cx: &mut TestAppContext) {
    use crate::workspace::binder_undo::UndoBinder;

    let (_dir, root, workspace, cx) = super::setup_with_root(cx);
    cx.simulate_keystrokes("ctrl-1 delete enter");
    cx.run_until_parked();
    assert!(!root.join(super::SCENE).exists());
    cx.simulate_keystrokes("ctrl-1 ctrl-f z z z z z z z z");
    cx.run_until_parked();
    workspace.update_in(cx, |ws, window, cx| ws.on_undo_binder(&UndoBinder, window, cx));
    cx.run_until_parked();
    assert!(root.join(super::SCENE).exists());
    workspace.read_with(cx, |ws, _| assert!(ws.binder_reveal.is_some()));
    let button = cx.debug_bounds("clear-binder-filter").unwrap();
    cx.simulate_click(button.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        assert!(ws.binder_filter.read(cx).value().is_empty());
        assert_eq!(ws.binder.read(cx).selected_item().unwrap().id.as_ref(), "scene:untitled-scene");
    });
}

#[gpui::test]
fn filtering_can_open_a_match_beside_the_original_scene(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    workspace.update(cx, |ws, cx| {
        ws.project.create_scene(&ws.project.structure.sections[0].id.clone(), "Havana").unwrap();
        ws.refresh_binder(cx);
    });
    cx.simulate_keystrokes("ctrl-1 ctrl-f h a v a n a");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.open_scene_id().unwrap().as_str(), "untitled-scene"));
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| {
        assert_eq!(ws.open_scene_id().unwrap().as_str(), "havana");
        assert!(ws.is_beside(&crate::binder::BinderRef::Scene(Slug::new("untitled-scene").unwrap())));
    });
}

#[gpui::test]
fn binder_filter_narrows_the_tree(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    workspace.update(cx, |ws, cx| {
        let id = Slug::new("untitled-scene").unwrap();
        ws.project.rename_scene(&id, "Dockside").unwrap();
        ws.project.create_scene(&ws.project.structure.sections[0].id.clone(), "The Admiralty").unwrap();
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
    assert_eq!(visible(&workspace, cx), ["Project", "Chapter 1", "Dockside"]);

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
    assert_eq!(last.as_deref(), Some("group:notes"), "Notes comes last");
    assert_eq!(selected(&workspace, cx), last);
    // Typing letters in the binder doesn't leak anywhere: k moves back up.
    // It steps over the line above Notes, and so does j on the way back.
    cx.simulate_keystrokes("k");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("group:editorial"));
    cx.simulate_keystrokes("k");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("view:knowledge"));
    cx.simulate_keystrokes("j");
    cx.simulate_keystrokes("j");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx), last);
}
