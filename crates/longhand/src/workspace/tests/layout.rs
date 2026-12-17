//! Switching Writing and Reviewing in a real workspace, including reflow.

use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};
use gpui_kit::component::WindowExt as _;
use longhand_core::Project;

use super::{editor_text, init, open, open_with_root, select, setup, setup_with_root};
use crate::bottom_panel::Tab;
use crate::config::{Config, KeymapConfig, Preset};
use crate::editor::{paragraph_spacing, prose_column_width, prose_size};
use crate::ui_state::{Layout, Spacing, UiStateStore};
use crate::workspace::layout::{LayoutSpacing, ReviewingLayout, WritingLayout};
use crate::workspace::marks::ToggleLinkMarks;

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    draw(cx);
}

fn switch_in_modal_editor(preset: Preset, cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = Config { keymap: KeymapConfig { preset, ..Default::default() }, ..Default::default() };
        crate::app::init_with(config, None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    Project::create(&root, "Novel").unwrap();
    let (ws, cx) = open(cx, &root, UiStateStore::none());
    keys(cx, "escape ctrl-k l");
    assert_eq!(ws.read_with(cx, |ws, _| ws.layout), Layout::Writing);
    keys(cx, "i ctrl-k l");
    assert_eq!(ws.read_with(cx, |ws, _| ws.layout), Layout::Reviewing);
    cx.simulate_input("Here.");
    assert_eq!(editor_text(&ws, cx), "Here.");
}

#[gpui::test]
fn switch_in_helix(cx: &mut TestAppContext) {
    switch_in_modal_editor(Preset::Helix, cx);
}

#[gpui::test]
fn switch_in_vim(cx: &mut TestAppContext) {
    switch_in_modal_editor(Preset::Vim, cx);
}

#[gpui::test]
fn older_choices_and_both_layouts_survive_reopening(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    Project::create(&root, "Novel").unwrap();
    let path = dir.path().join("ui.toml");
    std::fs::write(
        &path,
        "hide_binder = true\nhide_suggestions = true\nshow_bottom_panel = true\nbottom_tab = 'history'\nbinder_width = 340.0\n",
    ).unwrap();
    let store = UiStateStore::at(path);
    let (ws, vcx) = open(cx, &root, store.clone());
    let old = ws.read_with(vcx, |ws, cx| ws.current_layout(cx));
    assert!(old.hide_binder && old.show_bottom_panel && old.marks.hide_suggestions);
    assert_eq!(old.tab(), Tab::History);
    assert_eq!(old.binder_width, Some(340.));
    vcx.dispatch_action(WritingLayout);
    draw(vcx);
    assert_eq!(store.load().layout, Layout::Writing);
    assert!(vcx.debug_bounds("marks-hidden").is_some());
    keys(vcx, "ctrl-alt-h ctrl-shift-d");
    vcx.dispatch_action(ToggleLinkMarks);
    draw(vcx);
    let draft = store.load().current;
    assert!(draft.hide_inspector && !draft.hide_binder && draft.show_bottom_panel);
    assert_eq!(draft.tab(), Tab::Diagnostics);
    assert!(draft.marks.hide_links && !draft.marks.hide_suggestions && !draft.marks.clean_page);
    let (ws, vcx) = open(cx, &root, store.clone());
    ws.read_with(vcx, |ws, cx| {
        assert_eq!(ws.layout, Layout::Writing);
        assert_eq!(ws.current_layout(cx), draft);
    });
    vcx.dispatch_action(ReviewingLayout);
    draw(vcx);
    assert_eq!(store.load().current, old);
    vcx.dispatch_action(ReviewingLayout);
    draw(vcx);
    assert_eq!(store.load().current, old, "selecting the active layout is harmless");
    let at = vcx.debug_bounds("layout").unwrap().center();
    vcx.simulate_click(at, Modifiers::none());
    draw(vcx);
    assert_eq!(store.load().current, draft);
}

#[gpui::test]
fn focus_mode_covers_the_chosen_layout_and_the_keyboard_leaves_hidden_panels(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup(cx);
    keys(cx, "ctrl-shift-d");
    keys(cx, "ctrl-k l");
    assert!(cx.update(|w, cx| ws.read(cx).scene_editor().unwrap().read(cx).is_focused(w, cx)));
    keys(cx, "ctrl-alt-z");
    keys(cx, "ctrl-k l");
    ws.read_with(cx, |ws, cx| {
        assert!(ws.in_focus_mode() && ws.marks.clean_page);
        assert!(!ws.show_binder && !ws.show_inspector && !ws.show_bottom_panel);
        let reviewing = ws.current_layout(cx);
        assert!(!reviewing.marks.clean_page && !reviewing.hide_inspector && reviewing.show_bottom_panel);
        assert_eq!(reviewing.tab(), Tab::Diagnostics);
        assert!(ws.other_layout.hide_inspector && ws.other_layout.marks.clean_page);
    });
    keys(cx, "ctrl-alt-z");
    ws.read_with(cx, |ws, _| {
        assert!(!ws.marks.clean_page && ws.show_binder && ws.show_inspector && ws.show_bottom_panel);
    });
}

#[gpui::test]
fn a_hidden_comment_tracks_drafting_and_undo(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Wait here.");
    select(&ws, 5..9, cx);
    keys(cx, "ctrl-alt-m");
    cx.simulate_input("Where?");
    keys(cx, "ctrl-enter");
    let editor = ws.read_with(cx, |ws, _| ws.scene_editor().unwrap().clone());
    assert_eq!(editor.read_with(cx, |e, _| e.marks().len()), 1);
    keys(cx, "ctrl-k l");
    assert!(editor.read_with(cx, |e, _| e.marks().is_empty()));
    select(&ws, 0..0, cx);
    cx.simulate_input("Please ");
    keys(cx, "ctrl-k l");
    assert_eq!(editor.read_with(cx, |e, _| e.marks()[0].range.clone()), 12..16);
    keys(cx, "ctrl-z");
    assert_eq!(editor_text(&ws, cx), "Wait here.");
    assert_eq!(editor.read_with(cx, |e, _| e.marks()[0].range.clone()), 5..9);
}

#[gpui::test]
fn layout_spacing_is_optional_checked_and_local(cx: &mut TestAppContext) {
    let (_dir, _root, _ws, cx) = setup_with_root(cx);
    let before = cx.update(|_, cx| cx.global::<Config>().clone());
    let drawn = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| (prose_column_width(false, window, cx), prose_size(cx).1, paragraph_spacing(cx)))
    };
    let normal = drawn(cx);
    cx.dispatch_action(LayoutSpacing);
    draw(cx);
    cx.simulate_input("201");
    keys(cx, "enter");
    assert!(cx.update(|w, cx| w.has_active_dialog(cx)));
    assert_eq!(drawn(cx), normal);
    keys(cx, "ctrl-a");
    cx.simulate_input("40");
    keys(cx, "tab");
    cx.simulate_input("2");
    keys(cx, "tab");
    cx.simulate_input("1.25");
    keys(cx, "enter");
    assert!(!cx.update(|w, cx| w.has_active_dialog(cx)));
    let customized = drawn(cx);
    assert!(customized.0 < normal.0);
    assert_eq!((customized.1, customized.2), (2., 1.25));
    keys(cx, "ctrl-k l");
    assert_eq!(drawn(cx), normal);
    keys(cx, "ctrl-k l");
    assert_eq!(drawn(cx), customized);
    cx.dispatch_action(LayoutSpacing);
    draw(cx);
    keys(cx, "ctrl-a backspace enter");
    assert_eq!(drawn(cx), (normal.0, 2., 1.25));
    cx.dispatch_action(LayoutSpacing);
    draw(cx);
    let reset = cx.debug_bounds("layout-defaults").unwrap().center();
    cx.simulate_click(reset, Modifiers::none());
    draw(cx);
    keys(cx, "enter");
    assert_eq!(drawn(cx), normal);
    cx.update(|_, cx| assert_eq!(*cx.global::<Config>(), before));
}

#[gpui::test]
fn each_layout_reopens_with_its_own_overrides_and_follows_unset_values(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    Project::create(&root, "Novel").unwrap();
    let store = UiStateStore::at(dir.path().join("ui.toml"));
    let (_ws, vcx) = open_with_root(cx, &root, store.clone());
    for width in ["90", "60"] {
        vcx.dispatch_action(LayoutSpacing);
        draw(vcx);
        vcx.simulate_input(width);
        keys(vcx, "enter");
        keys(vcx, "ctrl-k l");
    }
    let (_ws, vcx) = open_with_root(cx, &root, store.clone());
    vcx.update(|_, cx| {
        assert_eq!(Spacing::get(cx).measure, Some(90.));
        cx.global_mut::<Config>().prose.line_height = 2.25;
        assert_eq!(prose_size(cx).1, 2.25);
    });
    keys(vcx, "ctrl-k l");
    vcx.update(|_, cx| {
        assert_eq!(Spacing::get(cx).measure, Some(60.));
        assert_eq!(prose_size(cx).1, 2.25);
    });
    vcx.dispatch_action(LayoutSpacing);
    draw(vcx);
    vcx.simulate_input("100");
    keys(vcx, "escape");
    assert_eq!(store.load().current.spacing.measure, Some(60.));
    let (_ws, vcx) = open(cx, &root, UiStateStore::none());
    vcx.update(|_, cx| assert_eq!(Spacing::get(cx), Spacing::default()));
}

#[gpui::test]
fn rewrapping_keeps_the_selection_at_the_same_height(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup(cx);
    cx.simulate_resize(size(px(1250.), px(800.)));
    let paragraph = "A light appeared in the distance. The fog above the harbour shifted and the world came back.\n\n";
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(paragraph.repeat(60)));
    keys(cx, "ctrl-v");
    let at = paragraph.len() * 25 + 41;
    select(&ws, at..at + 8, cx);
    draw(cx);
    let state = ws.read_with(cx, |ws, cx| ws.scene_editor().unwrap().read(cx).state().clone());
    state.update(cx, |s, cx| {
        let map = s.display_map();
        let row = map.offset_to_display_row(s.cursor(), false);
        let y = map.display_row_top(row) * f64::from(s.line_height().unwrap());
        s.set_scroll_y_f64(260. - y, cx);
    });
    draw(cx);
    let top = |cx: &mut VisualTestContext| {
        state.read_with(cx, |s, _| {
            assert_eq!(s.selected_range(), at..at + 8);
            s.prepaint_caret_geometry().unwrap().cursor_bounds().top()
        })
    };
    let before = top(cx);
    let scroll = state.read_with(cx, |s, _| s.scroll_y_f64());
    ws.update(cx, |ws, _| {
        ws.other_layout.spacing = Spacing { measure: Some(36.), line_height: Some(2.), paragraph_spacing: Some(1.) };
    });
    keys(cx, "ctrl-k l");
    assert!((top(cx) - before).abs() <= px(1.), "{before:?} to {:?}", top(cx));
    assert!(state.read_with(cx, |s, _| (s.scroll_y_f64() - scroll).abs() > 500.));
    keys(cx, "ctrl-k l");
    assert!((top(cx) - before).abs() <= px(1.));

    // The selection stays at the same window position as the toolbar disappears.
    keys(cx, "ctrl-alt-z");
    assert!((top(cx) - before).abs() <= px(1.), "{before:?} to {:?}", top(cx));
    keys(cx, "ctrl-alt-z");
    assert!((top(cx) - before).abs() <= px(1.));

    // The writer has scrolled away from the selection to read ahead.
    state.update(cx, |s, cx| s.set_scroll_y_f64(scroll - 1000., cx));
    draw(cx);
    let (offset, y) = state.read_with(cx, |s, _| {
        let bounds = s.text_bounds().unwrap();
        let (offset, _) = s.index_for_mouse_position(bounds.center());
        (offset, s.range_to_bounds(&(offset..offset)).unwrap().top())
    });
    keys(cx, "ctrl-k l");
    state.read_with(cx, |s, _| {
        let next = s.range_to_bounds(&(offset..offset)).unwrap().top();
        assert!((next - y).abs() <= s.line_height().unwrap(), "{y:?} to {next:?}");
        assert_eq!(s.selected_range(), at..at + 8);
    });
}
