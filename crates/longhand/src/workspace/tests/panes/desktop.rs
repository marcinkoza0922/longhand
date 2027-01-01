//! Keyboard routing and accessibility through GPUI's test platform.

use gpui::{Focusable as _, TestAppContext};
use serde_json::Value;

use super::{Novel, setup};
mod session;

fn draw(novel: &mut Novel<'_>) {
    novel.cx.run_until_parked();
    novel.cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn tree(novel: &mut Novel<'_>) -> Value {
    draw(novel);
    let json = novel.cx.update(|window, _| window.debug_a11y_tree_json()).expect("activated AccessKit tree");
    serde_json::from_str(&json).unwrap()
}

#[gpui::test]
fn hiding_the_focused_binder_returns_input_to_the_scene(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.cx.simulate_accessibility_activation();
    novel.keys("ctrl-1");
    let active = tree(&mut novel);
    let selection = novel.workspace.read_with(novel.cx, |ws, cx| ws.binder.read(cx).selected_item().unwrap().id.clone());
    novel.workspace.update_in(novel.cx, |ws, window, cx| {
        assert!(ws.binder.read(cx).focus_handle(cx).is_focused(window));
    });
    let focus = active["gpui_focus"].as_str().unwrap();
    assert_eq!(active["nodes"][focus]["aria"]["role"], "Tree");
    let nodes = active["nodes"].as_object().unwrap();
    let row = |label: &str| {
        nodes.values().map(|node| &node["aria"])
            .find(|aria| aria["role"] == "TreeItem" && aria["label"] == label)
            .unwrap_or_else(|| panic!("missing tree item {label}"))
    };
    assert_eq!(row("Chapter 1")["expanded"], true);
    assert_eq!(row("Untitled scene")["selected"], true);
    assert_eq!(row("Harbour")["selected"], false);
    assert!(nodes.values().any(|node| node["aria"]["label"] == "Hide binder (Ctrl+Alt+B)"
        && node["aria"]["role"] == "Button" && node["aria"]["on_action"].is_array()));
    novel.keys("ctrl-alt-b");
    let hidden = tree(&mut novel);
    let focus = hidden["gpui_focus"].as_str().unwrap();
    assert_eq!(hidden["nodes"][focus]["aria"]["role"], "MultilineTextInput");
    assert_eq!(hidden["nodes"][focus]["aria"]["label"], "Start writing…");
    assert!(!hidden["nodes"].as_object().unwrap().values().any(|node| node["aria"]["role"] == "Tree"));
    novel.workspace.update_in(novel.cx, |ws, window, cx| {
        assert!(!ws.show_binder);
        assert!(ws.document_editor().unwrap().read(cx).text_focused(window, cx));
    });
    novel.keys("down");
    novel.type_text("Lantern");
    draw(&mut novel);
    novel.workspace.read_with(novel.cx, |ws, cx| {
        assert_eq!(ws.binder.read(cx).selected_item().unwrap().id, selection);
    });
    assert_eq!(super::super::editor_text(&novel.workspace, novel.cx), "Lantern");
}

#[gpui::test]
fn switching_panes_moves_the_annotation_source(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.type_text("First scene");
    novel.keys("ctrl-a");
    novel.beside(super::scene("harbour"));
    novel.type_text("Second scene");
    novel.keys("ctrl-a");
    novel.keys("f6");
    draw(&mut novel);
    assert!(!novel.panes().2);
    novel.keys("ctrl-alt-m");
    draw(&mut novel);
    assert!(novel.cx.debug_bounds("prompt-hint").is_some());
    novel.type_text("Check the first scene.");
    novel.keys("ctrl-enter");
    draw(&mut novel);
    novel.save();
    let project = longhand_core::Project::open(&novel.root).unwrap();
    let first = project.saved_annotations(&super::slug("untitled-scene"));
    let (annotation, range) = first.iter().next().expect("comment on first scene");
    assert_eq!(annotation.body, "Check the first scene.");
    assert_eq!(range, Some(&(0..11)));
    assert!(project.saved_annotations(&super::slug("harbour")).iter().next().is_none());
    assert_eq!(novel.text_beside(), "Second scene");
}

fn modal_route(cx: &mut TestAppContext, preset: crate::config::Preset) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = crate::config::Config {
            keymap: crate::config::KeymapConfig { preset, ..Default::default() },
            ..Default::default()
        };
        crate::app::init_with(config, None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let root = super::project(&dir);
    let (workspace, cx) = super::open(cx, &root, crate::ui_state::UiStateStore::none());
    let mut novel = Novel { dir, root, workspace, cx };
    novel.cx.simulate_resize(gpui::size(gpui::px(1600.), gpui::px(900.)));
    novel.beside(super::scene("harbour"));
    novel.keys("ctrl-w w");
    draw(&mut novel);
    assert!(!novel.panes().2);
    novel.keys("i");
    novel.type_text("Lantern");
    draw(&mut novel);
    assert_eq!(super::super::editor_text(&novel.workspace, novel.cx), "Lantern");
    assert_eq!(novel.text_beside(), "");
}

#[gpui::test]
fn helix_writes_in_the_newly_focused_pane(cx: &mut TestAppContext) {
    modal_route(cx, crate::config::Preset::Helix);
}

#[gpui::test]
fn vim_writes_in_the_newly_focused_pane(cx: &mut TestAppContext) {
    modal_route(cx, crate::config::Preset::Vim);
}
