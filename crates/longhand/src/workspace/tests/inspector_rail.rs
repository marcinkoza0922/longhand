//! The inspector becomes its rail where there is nothing to inspect, and
//! comes back with the next document; the writer's own choice is kept apart.

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::{Project, Slug};

use super::{init, open_with_root as open, setup};
use crate::binder::{BinderRef, StoryView};
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

fn go(workspace: &Entity<Workspace>, item: BinderRef, cx: &mut VisualTestContext) {
    workspace.update_in(cx, |ws, window, cx| ws.go_to(item, false, window, cx));
    draw(cx);
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    draw(cx);
}

/// Whether the inspector is shown, as drawn: the panel or its rail.
fn shown(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> bool {
    draw(cx);
    let shown = workspace.read_with(cx, |ws, cx| ws.inspector_shown(cx));
    assert_eq!(cx.debug_bounds("inspector-hide").is_some(), shown);
    shown
}

fn scene() -> BinderRef {
    BinderRef::Scene(Slug::new("untitled-scene").unwrap())
}

#[gpui::test]
fn it_hides_where_there_is_nothing_to_inspect(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = super::setup_with_root(cx);
    keys(cx, "ctrl-alt-i");
    assert!(shown(&workspace, cx));
    go(&workspace, BinderRef::Settings, cx);
    assert!(shown(&workspace, cx));
    keys(cx, "escape");
    {
        let page = BinderRef::Manual;
        go(&workspace, page.clone(), cx);
        assert!(!shown(&workspace, cx), "{page:?}");
        assert!(cx.debug_bounds("inspector-rail").is_some(), "{page:?}");
        go(&workspace, scene(), cx);
        assert!(shown(&workspace, cx), "back with the scene");
    }
    // The story views keep it: their selection comes and goes.
    go(&workspace, BinderRef::View(StoryView::Timeline), cx);
    assert!(shown(&workspace, cx));
    // Progress opens as a modal over the current view, leaving the inspector as it was.
    go(&workspace, BinderRef::View(StoryView::Progress), cx);
    assert!(workspace.read_with(cx, |ws, _| ws.progress_view().is_some()));
    assert!(shown(&workspace, cx));
}

#[gpui::test]
fn opened_anyway_it_stays_until_the_page_is_left(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    keys(cx, "ctrl-alt-i");
    go(&workspace, BinderRef::Manual, cx);
    keys(cx, "ctrl-alt-i");
    assert!(shown(&workspace, cx));
    keys(cx, "ctrl-alt-i");
    assert!(!shown(&workspace, cx));
    // Focusing it opens it too.
    keys(cx, "ctrl-3");
    assert!(shown(&workspace, cx));

    go(&workspace, scene(), cx);
    assert!(shown(&workspace, cx));
    go(&workspace, BinderRef::Manual, cx);
    assert!(!shown(&workspace, cx), "the page was left");
}

#[gpui::test]
fn the_writers_choice_is_not_touched(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let state = dir.path().join("ui.toml");
    let (workspace, vcx) = open(cx, &root, UiStateStore::at(state.clone()));
    go(&workspace, scene(), vcx);
    keys(vcx, "ctrl-alt-i");
    go(&workspace, BinderRef::Manual, vcx);
    keys(vcx, "ctrl-alt-i ctrl-alt-i");
    assert!(!shown(&workspace, vcx));
    workspace.update(vcx, |ws, cx| ws.shutdown(cx));
    assert!(!UiStateStore::at(state.clone()).load().hide_inspector);

    // Hidden by the writer, it stays hidden where there is something to
    // inspect, and opening it on a page without is for that page.
    go(&workspace, scene(), vcx);
    keys(vcx, "ctrl-alt-i");
    go(&workspace, BinderRef::Manual, vcx);
    keys(vcx, "ctrl-alt-i");
    assert!(shown(&workspace, vcx));
    go(&workspace, scene(), vcx);
    assert!(!shown(&workspace, vcx));
    workspace.update(vcx, |ws, cx| ws.shutdown(cx));
    assert!(UiStateStore::at(state).load().hide_inspector);
}

#[gpui::test]
fn focus_mode_hides_it_and_brings_it_back(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    go(&workspace, BinderRef::Manual, cx);
    keys(cx, "ctrl-alt-i");
    keys(cx, "ctrl-alt-z");
    assert!(!shown(&workspace, cx));
    keys(cx, "ctrl-alt-z");
    assert!(shown(&workspace, cx), "as before focus mode");

    // Another document while in focus mode: the page was left.
    keys(cx, "ctrl-alt-z");
    go(&workspace, scene(), cx);
    go(&workspace, BinderRef::Manual, cx);
    keys(cx, "ctrl-alt-z");
    assert!(!shown(&workspace, cx));
}

#[gpui::test]
fn the_keyboard_doesnt_stay_in_it(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    keys(cx, "ctrl-3");
    let inspector = workspace.read_with(cx, |ws, _| ws.inspector.clone());
    let focused = |cx: &mut VisualTestContext| cx.update(|window, cx| inspector.read(cx).contains_focus(window, cx));
    assert!(focused(cx));
    workspace.update_in(cx, |ws, window, cx| ws.open_item(BinderRef::Manual, false, window, cx));
    draw(cx);
    assert!(!shown(&workspace, cx));
    assert!(!focused(cx));
    // The keys still work.
    keys(cx, "ctrl-alt-i");
    assert!(shown(&workspace, cx));
}
