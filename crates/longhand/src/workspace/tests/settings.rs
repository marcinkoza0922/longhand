//! Settings in the workspace: Ctrl+, opens them in the editor area,
//! Escape goes back, they reopen at their page, and `[startup] open`.

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::Project;
use longhand_core::manifest::StartupOpen;

use super::{open_with_root, setup_with_root};
use crate::binder::{BinderRef, StoryView};
use crate::ui_state::UiStateStore;
use crate::workspace::{Doc, Workspace};

fn open_target(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<BinderRef> {
    workspace.read_with(cx, |ws, _| ws.pane.open.as_ref().map(|o| o.target.clone()))
}

/// The open Settings' page, if Settings are open.
fn settings_page(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<&'static str> {
    workspace.read_with(cx, |ws, cx| match &ws.pane.open.as_ref()?.doc {
        Doc::Settings(view) => Some(view.read(cx).page()),
        _ => None,
    })
}

#[gpui::test]
fn ctrl_comma_opens_settings_and_escape_goes_back(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    let scene = open_target(&workspace, cx);
    assert!(matches!(scene, Some(BinderRef::Scene(_))));
    cx.simulate_keystrokes("ctrl-,");
    cx.run_until_parked();
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Settings));
    assert_eq!(settings_page(&workspace, cx), Some("Appearance"));

    // The search field has the keyboard.
    cx.simulate_input("autoc");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        let Some(Doc::Settings(view)) = ws.pane.open.as_ref().map(|o| &o.doc) else { panic!("settings") };
        assert_eq!(view.read(cx).visible().first().map(|s| s.key), Some("editor.autocorrect"));
    });
    cx.simulate_keystrokes("escape escape");
    cx.run_until_parked();
    assert_eq!(open_target(&workspace, cx), scene, "back to the scene");
}

#[gpui::test]
fn settings_reopen_at_their_page_and_at_startup(cx: &mut TestAppContext) {
    super::init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let state = dir.path().join("ui.toml");
    {
        let (workspace, cx) = open_with_root(cx, &root, UiStateStore::at(state.clone()));
        workspace.update_in(cx, |ws, window, cx| ws.open_settings(None, true, window, cx));
        workspace.update_in(cx, |ws, window, cx| {
            let Some(Doc::Settings(view)) = ws.pane.open.as_ref().map(|o| &o.doc) else { panic!("settings") };
            view.update(cx, |view, cx| view.show_page("Keyboard", window, cx));
        });
        workspace.update(cx, |ws, cx| ws.shutdown(cx));
    }
    let saved = UiStateStore::at(state.clone()).load();
    assert_eq!(saved.item.as_deref(), Some("settings:"));
    assert_eq!(saved.views.get("settings").and_then(|v| v.get("page")?.as_str()), Some("Keyboard"));
    let (workspace, cx) = open_with_root(cx, &root, UiStateStore::at(state));
    assert_eq!(settings_page(&workspace, cx), Some("Keyboard"));
}

#[gpui::test]
fn no_match_hands_the_search_to_the_manual(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_keystrokes("ctrl-,");
    cx.run_until_parked();
    // No setting is about the binder; the manual is.
    cx.simulate_input("the binder");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Manual));
}

fn open_with_startup(cx: &mut TestAppContext, mine: StartupOpen, novel: Option<StartupOpen>) -> Option<BinderRef> {
    super::init(cx);
    cx.update(|cx| cx.global_mut::<crate::config::Config>().startup.open = mine);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    if let Some(open) = novel {
        let manifest = root.join("longhand.toml");
        let text = std::fs::read_to_string(&manifest).unwrap();
        let open = toml::Value::try_from(open).unwrap();
        std::fs::write(&manifest, format!("{text}\n[startup]\nopen = {open}\n")).unwrap();
    }
    let (workspace, cx) = open_with_root(cx, &root, UiStateStore::none());
    open_target(&workspace, cx)
}

#[gpui::test]
fn startup_opens_what_the_writer_chose(cx: &mut TestAppContext) {
    super::init(cx);
    cx.update(|cx| cx.global_mut::<crate::config::Config>().startup.open = StartupOpen::Progress);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let (workspace, cx) = open_with_root(cx, &root, UiStateStore::none());
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, _| ws.progress_view().is_some()));
}

#[gpui::test]
fn startup_can_open_nothing(cx: &mut TestAppContext) {
    assert_eq!(open_with_startup(cx, StartupOpen::None, None), None);
}

#[gpui::test]
fn the_novel_overrides_the_startup_setting(cx: &mut TestAppContext) {
    let opened = open_with_startup(cx, StartupOpen::None, Some(StartupOpen::Timeline));
    assert_eq!(opened, Some(BinderRef::View(StoryView::Timeline)));
}
