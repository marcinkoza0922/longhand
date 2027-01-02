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
    for keys in ["ctrl-1 home delete", "ctrl-f z z z z z z z z enter delete"] {
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
        workspace.update_in(cx, |ws, window, cx| {
            assert!(ws.target(cx).is_none(), "{keys}");
            ws.on_delete(&DeleteItem, window, cx);
            ws.on_rename(&RenameItem, window, cx);
            ws.on_change_id(&ChangeItemId, window, cx);
            assert!(ws.binder_undo.is_empty());
            assert_eq!(ws.open_document_id().unwrap().as_str(), "untitled-scene");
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
    workspace.read_with(cx, |ws, _| assert!(ws.binder_reveal.hidden.is_some()));
    assert!(cx.debug_bounds("arrival-highlight").is_none());
    let button = cx.debug_bounds("clear-binder-filter").unwrap();
    cx.simulate_click(button.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        assert!(ws.binder_filter.read(cx).value().is_empty());
        assert_eq!(ws.binder.read(cx).selected_item().unwrap().id.as_ref(), "scene:untitled-scene");
    });
    let cue = cx.debug_bounds("arrival-highlight").unwrap();
    assert_eq!(cx.debug_bounds("binder-row-scene:untitled-scene"), Some(cue));
}

#[gpui::test]
fn filtering_can_open_a_match_beside_the_original_scene(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    workspace.update(cx, |ws, cx| {
        ws.project.append_document(&ws.project.structure.sections[0].id.clone(), "Havana").unwrap();
        ws.refresh_binder(cx);
    });
    cx.simulate_keystrokes("ctrl-1 ctrl-f h a v a n a");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.open_document_id().unwrap().as_str(), "untitled-scene"));
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| {
        assert_eq!(ws.open_document_id().unwrap().as_str(), "havana");
        assert!(ws.is_beside(&crate::binder::BinderRef::Document(Slug::new("untitled-scene").unwrap())));
    });
}

#[gpui::test]
fn binder_filter_narrows_the_tree(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    workspace.update(cx, |ws, cx| {
        let id = Slug::new("untitled-scene").unwrap();
        ws.project.rename_document(&id, "Dockside").unwrap();
        ws.project.append_document(&ws.project.structure.sections[0].id.clone(), "The Admiralty").unwrap();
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
    workspace.read_with(cx, |ws, _| assert_eq!(ws.open_document_id().unwrap().as_str(), "untitled-scene"));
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
    assert_eq!(last.as_deref(), Some("scene:untitled-scene"), "the last scene in the Manuscript tab");
    assert_eq!(selected(&workspace, cx), last);
    // Typing letters in the binder doesn't leak anywhere: k moves back up, j back down.
    cx.simulate_keystrokes("k");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("section:chapter-1"));
    cx.simulate_keystrokes("k");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("group:manuscript"));
    cx.simulate_keystrokes("j j");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx), last);
    // h moves to parent, collapses on the next h; l expands, then moves to first child.
    cx.simulate_keystrokes("h");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("section:chapter-1"));
    cx.simulate_keystrokes("h");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("section:chapter-1"));
    assert_eq!(workspace.read_with(cx, |ws, cx| ws.binder.read(cx).index_of(&"scene:untitled-scene".into())), None);
    cx.simulate_keystrokes("l");
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, cx| ws.binder.read(cx).index_of(&"scene:untitled-scene".into()).is_some()));
    cx.simulate_keystrokes("l");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("scene:untitled-scene"));
}

#[gpui::test]
fn arrow_keys_navigate_in_the_binder(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    let selected = |workspace: &Entity<Workspace>, cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, cx| ws.binder.read(cx).selected_item().map(|i| i.id.to_string()))
    };
    cx.simulate_keystrokes("ctrl-1 home");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("group:manuscript"));
    // Right enters the expanded group; Down moves to its scene; Left returns to the parent, then collapses.
    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("section:chapter-1"));
    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("scene:untitled-scene"));
    cx.simulate_keystrokes("left");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("section:chapter-1"));
    cx.simulate_keystrokes("left");
    cx.run_until_parked();
    assert_eq!(workspace.read_with(cx, |ws, cx| ws.binder.read(cx).index_of(&"scene:untitled-scene".into())), None);
    cx.simulate_keystrokes("right down");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("scene:untitled-scene"));
    cx.simulate_keystrokes("up");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("section:chapter-1"));

    // Clicking a binder tab focuses the binder tree so arrow keys work immediately.
    let codex_tab = cx.debug_bounds("binder-tab-codex").unwrap().center();
    cx.simulate_click(codex_tab, gpui::Modifiers::none());
    cx.run_until_parked();
    cx.simulate_keystrokes("home down");
    cx.run_until_parked();
    assert_ne!(selected(&workspace, cx).as_deref(), Some("group:codex"));
    assert!(selected(&workspace, cx).is_some());
}

#[gpui::test]
fn helix_keys_move_in_the_binder(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = crate::config::Config {
            keymap: crate::config::KeymapConfig { preset: crate::config::Preset::Helix, ..Default::default() },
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
    cx.simulate_keystrokes("l");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("section:chapter-1"));
    cx.simulate_keystrokes("j");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("scene:untitled-scene"));
    cx.simulate_keystrokes("h");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("section:chapter-1"));
    cx.simulate_keystrokes("k");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("group:manuscript"));
    cx.simulate_keystrokes("g e");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx).as_deref(), Some("scene:untitled-scene"));
}

#[gpui::test]
fn clicking_a_file_in_the_binder_keeps_focus_for_arrow_navigation(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    workspace.update(cx, |ws, cx| {
        let ch = ws.project.structure.sections[0].id.clone();
        ws.project.append_document(&ch, "Second").unwrap();
        ws.refresh_binder(cx);
    });
    cx.run_until_parked();

    let second = cx.debug_bounds("binder-row-scene:second").unwrap().center();
    cx.simulate_click(second, gpui::Modifiers::none());
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        assert_eq!(ws.open_document_id().unwrap().as_str(), "second");
        assert_eq!(ws.binder.read(cx).selected_item().unwrap().id.as_ref(), "scene:second");
    });

    cx.simulate_keystrokes("up");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        assert_eq!(ws.binder.read(cx).selected_item().unwrap().id.as_ref(), "scene:untitled-scene");
        assert_eq!(ws.open_document_id().unwrap().as_str(), "untitled-scene");
    });

    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        assert_eq!(ws.binder.read(cx).selected_item().unwrap().id.as_ref(), "scene:second");
        assert_eq!(ws.open_document_id().unwrap().as_str(), "second");
    });
}
