//! Back and Forward: the places the writer was in, as document and cursor.

use std::path::PathBuf;

use gpui::{Entity, Modifiers, MouseButton, NavigationDirection, TestAppContext, VisualTestContext, point, px};
use gpui_kit::test::TestWindowExt as _;
use longhand_core::{Project, Slug};

use super::{init, open_with_root as open, select};
use crate::binder::BinderRef;
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn scene(id: &str) -> BinderRef {
    BinderRef::Document(slug(id))
}

fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    project.append_document(&chapter, "Harbour").unwrap();
    project.append_document(&chapter, "Storm").unwrap();
    project.create_entity(&slug("character"), "Mara").unwrap();
    let root = project.root().to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    (dir, root, workspace, cx)
}

fn go(workspace: &Entity<Workspace>, item: BinderRef, cx: &mut VisualTestContext) {
    workspace.update_in(cx, |ws, window, cx| ws.open_item(item, true, window, cx));
    cx.run_until_parked();
}

fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn here(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<BinderRef> {
    workspace.read_with(cx, |ws, _| ws.pane.target().cloned())
}

fn cursor(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> usize {
    workspace.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap().read(cx).cursor(cx))
}

#[gpui::test]
fn travel_arrows_show_shortcuts_in_tooltips(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    go(&workspace, scene("harbour"), cx);
    cx.update(|window, cx| {
        window.render_frame(cx);
        let back = window.find("pane-back");
        let forward = window.find("pane-forward");
        assert_eq!(back.label(), Some("Back"));
        assert_eq!(forward.label(), Some("Forward"));
        assert_eq!(back.description(), Some("Back (Alt+Left)"));
        assert_eq!(forward.description(), Some("Forward (Alt+Right)"));
        assert_eq!(back.bounds().size, forward.bounds().size);
    });
}

#[gpui::test]
fn back_and_forward_return_to_document_and_cursor(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_input("The ship came in.");
    cx.run_until_parked();
    select(&workspace, 4..4, cx);
    go(&workspace, scene("harbour"), cx);
    go(&workspace, BinderRef::Entity(slug("mara")), cx);

    keys(cx, "alt-left");
    assert_eq!(here(&workspace, cx), Some(scene("harbour")));
    keys(cx, "alt-left");
    assert_eq!((here(&workspace, cx), cursor(&workspace, cx)), (Some(scene("untitled-scene")), 4));
    keys(cx, "alt-left");
    assert_eq!(here(&workspace, cx), Some(scene("untitled-scene")), "nowhere further");

    keys(cx, "alt-right alt-right");
    assert_eq!(here(&workspace, cx), Some(BinderRef::Entity(slug("mara"))));

    // Going somewhere new forgets what was forward.
    keys(cx, "alt-left");
    go(&workspace, scene("storm"), cx);
    keys(cx, "alt-right");
    assert_eq!(here(&workspace, cx), Some(scene("storm")));
    keys(cx, "alt-left");
    assert_eq!(here(&workspace, cx), Some(scene("harbour")));
}

#[gpui::test]
fn looking_through_the_binder_is_not_going_there(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    keys(cx, "ctrl-1 down down");
    assert_eq!(here(&workspace, cx), Some(scene("storm")), "the binder's selection opens");
    keys(cx, "alt-left");
    assert_eq!(here(&workspace, cx), Some(scene("untitled-scene")), "past the scene looked at");

    // Entering one makes it a place.
    keys(cx, "ctrl-1 down enter");
    assert_eq!(here(&workspace, cx), Some(scene("harbour")));
    keys(cx, "ctrl-1 down enter alt-left");
    assert_eq!(here(&workspace, cx), Some(scene("harbour")));
}

#[gpui::test]
fn what_is_gone_is_skipped_and_what_moved_followed(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    go(&workspace, scene("harbour"), cx);
    go(&workspace, scene("storm"), cx);
    workspace.update(cx, |ws, cx| {
        ws.change_document_id(&slug("untitled-scene"), &slug("arrival"), cx).unwrap();
        ws.project.delete_document(&slug("harbour")).unwrap();
    });
    cx.run_until_parked();
    keys(cx, "alt-left");
    assert_eq!(here(&workspace, cx), Some(scene("arrival")));
}

#[gpui::test]
fn each_pane_has_its_own(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    go(&workspace, scene("harbour"), cx);
    workspace.update_in(cx, |ws, window, cx| ws.open_to_side(scene("storm"), window, cx));
    cx.run_until_parked();
    keys(cx, "alt-left");
    assert_eq!(here(&workspace, cx), Some(scene("storm")), "this pane was nowhere else");
    keys(cx, "f6 alt-left");
    assert_eq!(here(&workspace, cx), Some(scene("untitled-scene")));
}

#[gpui::test]
fn the_mouse_goes_back_too(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    go(&workspace, scene("harbour"), cx);
    let at = point(px(500.), px(300.));
    for (direction, there) in [(NavigationDirection::Back, "untitled-scene"), (NavigationDirection::Forward, "harbour")]
    {
        cx.simulate_mouse_down(at, MouseButton::Navigate(direction), Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Navigate(direction), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(here(&workspace, cx), Some(scene(there)));
    }
}

#[gpui::test]
fn the_manual_goes_through_its_own_pages_first(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    workspace.update_in(cx, |ws, window, cx| ws.open_manual(Some("writing.md"), true, window, cx));
    workspace.update_in(cx, |ws, window, cx| ws.open_manual(Some("keyboard.md"), true, window, cx));
    cx.run_until_parked();
    keys(cx, "alt-left");
    assert_eq!(here(&workspace, cx), Some(BinderRef::Manual), "the page before");
    keys(cx, "alt-left");
    assert_eq!(here(&workspace, cx), Some(scene("untitled-scene")), "then what was open before the manual");
}

fn in_modal_keymap(preset: crate::config::Preset, cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = crate::config::Config {
            keymap: crate::config::KeymapConfig { preset, ..Default::default() },
            ..Default::default()
        };
        crate::app::init_with(config, None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    project.append_document(&chapter, "Harbour").unwrap();
    let root = project.root().to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    go(&workspace, scene("harbour"), cx);
    keys(cx, "ctrl-o");
    assert_eq!(here(&workspace, cx), Some(scene("untitled-scene")));
    keys(cx, "ctrl-i");
    assert_eq!(here(&workspace, cx), Some(scene("harbour")));

    // Ctrl+W v on the current document lets the writer choose a companion
    // without moving the page that already has the keyboard.
    keys(cx, "ctrl-w v");
    cx.simulate_input("Untitled scene");
    cx.run_until_parked();
    keys(cx, "enter");
    let beside = |cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, _| ws.beside.as_ref().and_then(|pane| pane.target().cloned()))
    };
    assert_eq!((here(&workspace, cx), beside(cx)), (Some(scene("untitled-scene")), Some(scene("harbour"))));
    keys(cx, "ctrl-w w");
    assert_eq!((here(&workspace, cx), beside(cx)), (Some(scene("harbour")), Some(scene("untitled-scene"))));
    keys(cx, "ctrl-w q");
    assert_eq!((here(&workspace, cx), beside(cx)), (Some(scene("untitled-scene")), None));
}

#[gpui::test]
fn helix_has_its_own_keys(cx: &mut TestAppContext) {
    in_modal_keymap(crate::config::Preset::Helix, cx);
}

#[gpui::test]
fn vim_has_its_own_keys(cx: &mut TestAppContext) {
    in_modal_keymap(crate::config::Preset::Vim, cx);
}
