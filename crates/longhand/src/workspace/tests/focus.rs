//! Focus mode in the workspace: panels and status bar hidden, the window
//! fullscreen, all restored on leaving; not remembered between runs.

use gpui::{TestAppContext, VisualTestContext};
use longhand_core::Project;

use super::{open, setup};
use crate::workspace::Doc;
use crate::binder::BinderRef;
use crate::ui_state::UiStateStore;

fn panels(workspace: &gpui::Entity<super::Workspace>, cx: &mut VisualTestContext) -> (bool, bool, bool) {
    workspace.read_with(cx, |ws, _| (ws.show_binder, ws.show_inspector, ws.show_bottom_panel))
}

fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn fullscreen(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, _| window.is_fullscreen())
}

#[gpui::test]
fn focus_mode_hides_the_panels_and_leaving_restores_them(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    keys(cx, "ctrl-alt-i ctrl-alt-j");
    assert_eq!(panels(&workspace, cx), (true, true, true));
    assert!(!fullscreen(cx));

    keys(cx, "ctrl-alt-z");
    assert_eq!(panels(&workspace, cx), (false, false, false));
    workspace.read_with(cx, |ws, cx| {
        assert!(ws.in_focus_mode());
        assert!(ws.document_editor().unwrap().read(cx).focus_mode());
    });
    assert!(fullscreen(cx), "[focus] fullscreen is on by default");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("proposal-count").is_none());

    // The keyboard is still in the scene.
    cx.simulate_input("Words.");
    cx.run_until_parked();
    assert!(super::editor_text(&workspace, cx).ends_with("Words."));

    // Panel toggles still work inside it.
    keys(cx, "ctrl-alt-b");
    assert_eq!(panels(&workspace, cx), (true, false, false));

    keys(cx, "ctrl-alt-z");
    assert_eq!(panels(&workspace, cx), (true, true, true), "as before focus mode");
    workspace.read_with(cx, |ws, cx| {
        assert!(!ws.in_focus_mode());
        assert!(!ws.document_editor().unwrap().read(cx).focus_mode());
    });
    assert!(!fullscreen(cx));
}

#[gpui::test]
fn pointer_can_leave_focus_mode_at_the_top_edge(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.update(|_, cx| cx.global_mut::<crate::config::Config>().focus.word_count = false);
    let before = panels(&workspace, cx);
    keys(cx, "ctrl-alt-z");
    assert!(cx.debug_bounds("focus-word-count").is_none());
    cx.simulate_mouse_move(gpui::point(gpui::px(200.), gpui::px(2.)), None, gpui::Modifiers::none());
    cx.run_until_parked();
    let button = cx.debug_bounds("leave-focus-mode").unwrap();
    cx.simulate_click(button.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(panels(&workspace, cx), before);
    assert!(cx.debug_bounds("leave-focus-mode").is_none());
}

#[gpui::test]
fn a_window_already_fullscreen_stays_so(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup(cx);
    cx.update(|window, _| window.toggle_fullscreen());
    keys(cx, "ctrl-alt-z");
    assert!(fullscreen(cx));
    keys(cx, "ctrl-alt-z");
    assert!(fullscreen(cx), "focus mode didn't make it fullscreen");
}

#[gpui::test]
fn without_fullscreen_in_the_config_the_window_stays(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup(cx);
    cx.update(|_, cx| cx.global_mut::<crate::config::Config>().focus.fullscreen = false);
    keys(cx, "ctrl-alt-z");
    assert!(!fullscreen(cx));
}

#[gpui::test]
fn focus_mode_is_not_remembered(cx: &mut TestAppContext) {
    super::init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let state = dir.path().join("ui.toml");
    let (workspace, vcx) = open(cx, &root, UiStateStore::at(state.clone()));
    keys(vcx, "ctrl-alt-i");
    keys(vcx, "ctrl-alt-z");
    // Saved while in focus mode (a panel toggle, quitting): the panels as
    // leaving it would restore them.
    keys(vcx, "ctrl-alt-j");
    workspace.update(vcx, |ws, cx| ws.shutdown(cx));
    let saved = UiStateStore::at(state.clone()).load();
    assert!(!saved.hide_binder && !saved.hide_inspector && !saved.show_bottom_panel, "{saved:?}");

    let (workspace, vcx) = open(cx, &root, UiStateStore::at(state));
    assert_eq!(panels(&workspace, vcx), (true, true, false));
    workspace.read_with(vcx, |ws, _| assert!(!ws.in_focus_mode()));
}

#[gpui::test]
fn an_entity_sheet_shows_only_its_prose_until_the_form_is_asked_for(cx: &mut TestAppContext) {
    super::init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    std::fs::create_dir_all(root.join("codex/characters")).unwrap();
    std::fs::write(root.join("codex/characters/mara.md"), "---\nid: mara\ntype: character\nname: Mara\n---\n\nA sailor.\n")
        .unwrap();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    let mara = BinderRef::Entity(longhand_core::Slug::new("mara").unwrap());
    workspace.update_in(cx, |ws, window, cx| ws.go_to(mara, false, window, cx));
    cx.run_until_parked();
    let sheet = workspace.read_with(cx, |ws, _| match ws.pane.open.as_ref().map(|o| &o.doc) {
        Some(Doc::Entity(sheet)) => sheet.clone(),
        _ => panic!("not a sheet"),
    });
    // Whether the sheet shows its header and form.
    let form = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.debug_bounds("entity-sheet-header").is_some()
    };
    assert!(form(cx));
    keys(cx, "ctrl-alt-z");
    assert!(!form(cx), "only the prose");
    sheet.read_with(cx, |sheet, cx| assert!(sheet.body().read(cx).focus_mode()));
    keys(cx, "ctrl-alt-f");
    assert!(form(cx), "the form, asked for");
    keys(cx, "ctrl-alt-p");
    assert!(!form(cx));
    keys(cx, "ctrl-alt-z");
    assert!(form(cx));
    sheet.read_with(cx, |sheet, cx| assert!(!sheet.body().read(cx).focus_mode()));
}

#[gpui::test]
fn clean_page_is_temporary_in_focus_mode(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    let clean = |cx: &mut VisualTestContext| workspace.read_with(cx, |ws, _| ws.marks.clean_page);
    // Quiet default starts with clean page on; turn marks on to test focus mode hiding them temporarily.
    assert!(clean(cx));
    keys(cx, "ctrl-alt-h");
    assert!(!clean(cx));
    keys(cx, "ctrl-alt-z");
    assert!(clean(cx));
    workspace.read_with(cx, |ws, _| assert!(!ws.chosen_marks().clean_page));
    keys(cx, "ctrl-alt-z");
    assert!(!clean(cx));
    cx.update(|_, cx| cx.global_mut::<crate::config::Config>().focus.clean_page = false);
    keys(cx, "ctrl-alt-z");
    assert!(!clean(cx));
    keys(cx, "ctrl-alt-z ctrl-alt-h");
    assert!(clean(cx));
    keys(cx, "ctrl-alt-z ctrl-alt-z");
    assert!(clean(cx));
    keys(cx, "ctrl-alt-h");
    assert!(!clean(cx));
}

#[gpui::test]
fn escape_exits_focus_mode(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    keys(cx, "ctrl-alt-z");
    assert!(workspace.read_with(cx, |ws, _| ws.in_focus_mode()));
    keys(cx, "escape");
    assert!(!workspace.read_with(cx, |ws, _| ws.in_focus_mode()));
}
