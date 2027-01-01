//! The manual: F1 opens the section about the focused panel (from a
//! picker too), and the manual remembers its place.

use gpui::{Entity, TestAppContext, VisualTestContext};

use super::{setup, setup_with_root};
use crate::binder::BinderRef;
use crate::workspace::{Doc, Workspace};

/// Where the open manual is, if the manual is open.
fn manual_at(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<String> {
    workspace.read_with(cx, |ws, cx| match &ws.pane.open.as_ref()?.doc {
        Doc::Manual(view) => Some(view.read(cx).location()),
        _ => None,
    })
}

#[gpui::test]
fn f1_opens_the_section_for_the_focused_panel(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    // The scene editor has the keyboard.
    cx.simulate_keystrokes("f1");
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("writing.md"));
    workspace.read_with(cx, |ws, _| assert_eq!(ws.pane.open.as_ref().map(|o| &o.target), Some(&BinderRef::Manual)));

    // In the manual, F1 is about the manual.
    cx.simulate_keystrokes("f1");
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("getting-started.md#getting-help"));

    // The binder.
    cx.simulate_keystrokes("ctrl-1 f1");
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("structure.md#the-binder"));

    // Back returns to where the manual was before.
    cx.simulate_keystrokes("alt-left");
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("getting-started.md#getting-help"));
}

#[gpui::test]
fn the_manual_reopens_where_it_was(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_keystrokes("ctrl-1 f1");
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("structure.md#the-binder"));
    // The next chapter, then a scene, then the manual again.
    cx.simulate_keystrokes("]");
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("planning.md"));
    workspace.update_in(cx, |ws, window, cx| {
        let scene = longhand_core::Slug::new("untitled-scene").unwrap();
        ws.open_item(BinderRef::Document(scene), true, window, cx);
    });
    assert_eq!(manual_at(&workspace, cx), None);
    workspace.update_in(cx, |ws, window, cx| ws.open_manual(None, true, window, cx));
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("planning.md"));
}

#[gpui::test]
fn f1_in_a_picker_opens_its_section(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.run_until_parked();
    cx.simulate_keystrokes("f1");
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("keyboard.md#the-command-palette"));
    cx.update(|window, cx| {
        assert!(!gpui_kit::component::WindowExt::has_active_dialog(window, cx), "the palette closed")
    });

    // The manual picker finds a section by its text, and opens it there.
    cx.simulate_keystrokes("shift-f1");
    cx.run_until_parked();
    cx.simulate_input("Ctrl+Alt+V");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let at = manual_at(&workspace, cx).unwrap();
    assert!(at.contains('#'), "a section: {at}");
}

#[gpui::test]
fn the_manual_opens_again_at_startup_with_the_keyboard(cx: &mut TestAppContext) {
    super::init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = longhand_core::Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let state = dir.path().join("ui.toml");
    std::fs::write(&state, "item = \"manual:\"\n[views.manual]\nlocation = \"keyboard.md#pickers\"\n").unwrap();
    let (workspace, cx) = super::open_with_root(cx, &root, crate::ui_state::UiStateStore::at(state));
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("keyboard.md#pickers"));
    // The manual has the keyboard: F1 is about the manual.
    cx.simulate_keystrokes("f1");
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("getting-started.md#getting-help"));
}

#[gpui::test]
fn narrow_manual_keeps_chapters_search_and_navigation(cx: &mut TestAppContext) {
    use gpui::{Modifiers, px, size};

    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_resize(size(px(640.), px(400.)));
    cx.simulate_keystrokes("f1");
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("writing.md"));
    assert!(cx.debug_bounds("manual-sidebar").is_none());
    assert!(cx.debug_bounds("manual-page").unwrap().size.width >= px(300.));
    let chapters = cx.debug_bounds("manual-contents").unwrap();
    cx.simulate_click(chapters.center(), Modifiers::none());
    cx.run_until_parked();
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("getting-started.md"));
    cx.simulate_keystrokes("alt-left");
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("writing.md"));
    cx.simulate_keystrokes("ctrl-f");
    cx.simulate_input("typeface");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_resize(size(px(1400.), px(840.)));
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("appearance.md#prose-typography"));
    assert!(cx.debug_bounds("manual-sidebar").is_some());
    assert!(cx.debug_bounds("manual-contents").is_none());
}

#[gpui::test]
fn manual_header_search_finds_across_chapters_and_opens_the_result(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_keystrokes("f1");
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("writing.md"));

    // Ctrl+F focuses the single fuzzy search bar; typing searches every chapter.
    cx.simulate_keystrokes("ctrl-f");
    cx.simulate_input("typeface");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        let Some(Doc::Manual(view)) = ws.pane.open.as_ref().map(|o| &o.doc) else {
            panic!("expected manual open");
        };
        assert_eq!(view.read(cx).query(), "typeface");
        assert!(view.read(cx).hit_count() > 0, "keyword match across chapters");
    });

    // Enter opens the top result and clears the search.
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("appearance.md#prose-typography"));
    workspace.read_with(cx, |ws, cx| {
        let Some(Doc::Manual(view)) = ws.pane.open.as_ref().map(|o| &o.doc) else {
            panic!("expected manual open");
        };
        assert!(view.read(cx).query().is_empty(), "search cleared after opening result");
    });

    // Back returns to where the writer was before searching.
    cx.simulate_keystrokes("alt-left");
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("writing.md"));
}

#[gpui::test]
fn manual_back_and_forward_buttons_work_while_binder_is_focused(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_keystrokes("f1");
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("writing.md"));

    // Visit a second chapter in the manual, then move focus to the binder.
    cx.simulate_keystrokes("]");
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("structure.md"));
    cx.simulate_keystrokes("ctrl-1");
    cx.run_until_parked();

    let back = cx.debug_bounds("manual-back").expect("manual Back button rendered");
    cx.simulate_click(back.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("writing.md"));

    let forward = cx.debug_bounds("manual-forward").expect("manual Forward button rendered");
    cx.simulate_click(forward.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(manual_at(&workspace, cx).as_deref(), Some("structure.md"));
}

// docs/spec/workspace.md#ui-017. A same-layout resize must not turn a
// scroll within a section into a new jump to its heading.
#[gpui::test]
fn responsive_manual_preserves_the_page_and_section(cx: &mut TestAppContext) {
    use gpui::{px, size};
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_resize(size(px(1800.), px(700.)));
    cx.simulate_keystrokes("f1");
    cx.run_until_parked();
    let position = |cx: &mut VisualTestContext| workspace.read_with(cx, |ws, cx| {
        let Doc::Manual(view) = &ws.pane.open.as_ref().unwrap().doc else { panic!("expected manual") };
        view.read(cx).page_position()
    });
    cx.simulate_keystrokes("down down");
    cx.run_until_parked();
    let scrolled = position(cx);
    assert!(scrolled.0 < px(0.));
    assert_eq!(scrolled.1, None);
    cx.simulate_resize(size(px(1700.), px(700.)));
    cx.run_until_parked();
    assert_eq!(position(cx), scrolled);
    cx.simulate_keystrokes("ctrl-alt-b");
    cx.run_until_parked();
    assert_eq!(position(cx), scrolled);
    cx.simulate_keystrokes("pagedown pagedown");
    cx.run_until_parked();
    let section = manual_at(&workspace, cx).unwrap();
    assert!(section.contains('#'));
    let passage = position(cx);
    cx.simulate_resize(size(px(860.), px(700.)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("manual-sidebar").is_some());
    assert_eq!(manual_at(&workspace, cx).unwrap(), section);
    assert_eq!(position(cx), passage);
    for (width, wide) in [(680., false), (1600., true)] {
        cx.simulate_resize(size(px(width), px(700.)));
        cx.run_until_parked();
        assert_eq!(cx.debug_bounds("manual-sidebar").is_some(), wide);
        assert_eq!(manual_at(&workspace, cx).unwrap(), section);
        assert_eq!(position(cx).1, None);
    }
}
