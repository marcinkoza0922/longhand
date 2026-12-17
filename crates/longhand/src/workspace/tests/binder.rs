//! The binder: filtering it and moving through it with Vim keys.

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::{Project, Slug};

use super::super::Workspace;
use super::{editor_text, open, setup};
use crate::ui_state::UiStateStore;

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
    assert_eq!(selected(&workspace, cx).as_deref(), Some("story:"));
    cx.simulate_keystrokes("j");
    cx.simulate_keystrokes("j");
    cx.run_until_parked();
    assert_eq!(selected(&workspace, cx), last);
}
