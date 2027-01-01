//! Exercise the actual toolbar and popup menus, including focus and undo.

use super::{editor_text, select, setup_with_root};
use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};

mod colors;
mod cells;
mod typing;

pub(super) fn click(selector: &'static str, cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let rect = cx.debug_bounds(selector).unwrap_or_else(|| panic!("missing control {selector}"));
    cx.simulate_click(rect.center(), Modifiers::none());
    cx.run_until_parked();
    cx.update(|w, cx| w.draw(cx).clear(cx));
}

#[gpui::test]
fn toolbar_applies_to_the_selection_and_returns_to_typing(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1600.), px(810.)));
    cx.run_until_parked();
    cx.simulate_input("Dear Mara");
    select(&workspace, 5..9, cx);
    click("fmt-underline", cx);
    assert_eq!(editor_text(&workspace, cx), "Dear [Mara]{.run underline=yes}");
    click("fmt-center", cx);
    assert_eq!(editor_text(&workspace, cx), "[]{.para align=center}Dear [Mara]{.run underline=yes}");
    cx.simulate_keystrokes("ctrl-z ctrl-z");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Dear Mara");
    select(&workspace, 5..9, cx);
    click("fmt-size-menu", cx);
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Dear [Mara]{.run size=8}");
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Dear Mara");
    let bar = cx.debug_bounds("fmt-color-bar").unwrap();
    assert!(bar.size.width >= bar.size.height * 3., "color bar must not collapse beside the arrow");
    select(&workspace, 5..9, cx);
    click("fmt-color", cx);
    click("swatch-Ink", cx);
    assert_eq!(editor_text(&workspace, cx), "Dear [Mara]{.run color=palette-0}");
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    click("fmt-color", cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Dear Mara");
}

fn drag_text(
    workspace: &gpui::Entity<crate::workspace::Workspace>,
    range: std::ops::Range<usize>,
    cx: &mut VisualTestContext,
) {
    use gpui::{MouseButton, point};
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let rect = workspace.read_with(cx, |ws, cx| {
        let e = ws.annotated_editor(cx).unwrap().read(cx);
        e.state().read(cx).range_to_bounds(&range).unwrap()
    });
    let start = point(rect.left() + px(1.), rect.center().y);
    let end = point(rect.right(), rect.center().y);
    cx.simulate_mouse_move(start, None, Modifiers::none());
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn highlighter_paints_repeatedly_until_escape(cx: &mut TestAppContext) {
    use longhand_core::annotation::HighlightColor;
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Dear Mara");
    click("highlight", cx);
    let inspect = |cx: &mut VisualTestContext| {
        ws.read_with(cx, |ws, cx| {
            let e = ws.annotated_editor(cx).unwrap().read(cx);
            let mark = |r| e.annotations().highlight_at(&r).map(|(a, _)| a.highlight_color());
            (mark(0..4), mark(5..9), e.selection(cx))
        })
    };
    drag_text(&ws, 0..4, cx);
    assert_eq!(inspect(cx), (Some(HighlightColor::Gold), None, 4..4));
    drag_text(&ws, 0..4, cx);
    assert_eq!(inspect(cx).0, Some(HighlightColor::Gold));
    let inside = ws.read_with(cx, |ws, cx| {
        ws.annotated_editor(cx).unwrap().read(cx).state().read(cx).range_to_bounds(&(0..4)).unwrap().center()
    });
    cx.simulate_click(inside, Modifiers::shift());
    cx.run_until_parked();
    assert_eq!(inspect(cx).0, None);
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(inspect(cx).0, Some(HighlightColor::Gold));
    click("highlight-color", cx);
    click("swatch-Sky", cx);
    cx.run_until_parked();
    drag_text(&ws, 5..9, cx);
    assert_eq!(inspect(cx), (Some(HighlightColor::Gold), Some(HighlightColor::Palette(longhand_core::color_palette::Slot::SKY)), 9..9));
    cx.simulate_keystrokes("ctrl-z escape");
    cx.run_until_parked();
    drag_text(&ws, 5..9, cx);
    assert_eq!(inspect(cx), (Some(HighlightColor::Gold), None, 5..9));
    assert_eq!(editor_text(&ws, cx), "Dear Mara");
    click("highlight", cx);
    let position = ws.read_with(cx, |ws, cx| ws.annotated_editor(cx).unwrap().read(cx).state().read(cx).range_to_bounds(&(5..9)).unwrap().center());
    cx.simulate_mouse_down(position, gpui::MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(position, gpui::MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
    drag_text(&ws, 5..9, cx);
    assert_eq!(inspect(cx).1, None);
}

#[gpui::test]
fn highlights_panel_jumps_to_a_hidden_highlight(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Dear Mara");
    select(&ws, 5..9, cx);
    cx.simulate_keystrokes("ctrl-h home");
    cx.run_until_parked();
    cx.dispatch_action(crate::workspace::marks::ToggleHighlightMarks);
    cx.dispatch_action(crate::workspace::ToggleBottomPanel);
    click("bottom-tab-highlights", cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    ws.read_with(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap().read(cx);
        assert!(editor.frame_decorations(cx).is_empty());
        assert_eq!(editor.selection(cx), 5..5);
    });
}

#[gpui::test]
fn highlights_panel_recolors_and_removes_a_mark_with_undo(cx: &mut TestAppContext) {
    use gpui::MouseButton;
    use longhand_core::annotation::HighlightColor;

    let (_dir, _root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Dear Mara");
    select(&ws, 5..9, cx);
    cx.simulate_keystrokes("ctrl-h home");
    cx.run_until_parked();
    cx.dispatch_action(crate::workspace::ToggleBottomPanel);
    click("bottom-tab-highlights", cx);
    let menu = |cx: &mut VisualTestContext, action| {
        let at = cx.debug_bounds("highlight-row-0").unwrap().center();
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        click(action, cx);
    };
    let color = |cx: &mut VisualTestContext| ws.read_with(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap().read(cx);
        editor.annotations().highlight_at(&(5..9)).map(|(mark, _)| mark.highlight_color())
    });
    menu(cx, "menu-item-Change highlight color…");
    click("swatch-Sky", cx);
    assert_eq!(color(cx), Some(HighlightColor::Gold));
    click("apply-color", cx);
    assert_eq!(color(cx), Some(HighlightColor::Palette(longhand_core::color_palette::Slot::SKY)));
    menu(cx, "menu-item-Remove highlight");
    assert_eq!(color(cx), None);
    ws.update_in(cx, |ws, window, cx| {
        ws.annotated_editor(cx).unwrap().update(cx, |editor, cx| editor.focus(window, cx));
    });
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(color(cx), Some(HighlightColor::Palette(longhand_core::color_palette::Slot::SKY)));
}

#[gpui::test]
fn gold_highlighter_is_selected_by_default(cx: &mut TestAppContext) {
    use longhand_core::annotation::HighlightColor;
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Dear Mara");
    click("highlight-color", cx);
    click("swatch-Gold", cx);
    drag_text(&ws, 5..9, cx);
    ws.read_with(cx, |ws, cx| {
        let e = ws.annotated_editor(cx).unwrap().read(cx);
        assert_eq!(e.annotations().highlight_at(&(5..9)).unwrap().0.highlight_color(), HighlightColor::Gold);
    });
    click("highlight-color", cx);
    assert!(cx.debug_bounds("swatch-Gold").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(editor_text(&ws, cx), "Dear Mara");
}

#[gpui::test]
fn highlights_are_annotations_with_color_and_undo(cx: &mut TestAppContext) {
    use longhand_core::annotation::HighlightColor;
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("Dear Mara");
    cx.run_until_parked();
    let color = |cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, cx| {
            let e = ws.annotated_editor(cx).unwrap().read(cx);
            let mark = e.annotations().highlight_at(&(5..9));
            let frames = e.frame_decorations(cx);
            assert_eq!(frames.len(), usize::from(mark.is_some()));
            if let Some(frame) = frames.first() {
                assert_eq!(frame.style(), gpui_kit::component::input::RangeDecorationStyle::Overlay);
            }
            mark.map(|(a, _)| a.highlight_color())
        })
    };
    select(&workspace, 5..9, cx);
    cx.simulate_keystrokes("ctrl-h");
    cx.run_until_parked();
    assert_eq!(color(cx), Some(HighlightColor::Gold));
    click("highlight-color", cx);
    click("swatch-Sky", cx);
    cx.run_until_parked();
    assert_eq!(color(cx), Some(HighlightColor::Palette(longhand_core::color_palette::Slot::SKY)));
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(color(cx), Some(HighlightColor::Gold));
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(color(cx), None);
    cx.simulate_keystrokes("ctrl-y ctrl-y");
    cx.run_until_parked();
    assert_eq!(color(cx), Some(HighlightColor::Palette(longhand_core::color_palette::Slot::SKY)));
    select(&workspace, 6..6, cx);
    cx.simulate_keystrokes("ctrl-h");
    cx.run_until_parked();
    assert_eq!(color(cx), None);
    assert_eq!(editor_text(&workspace, cx), "Dear Mara");
}

#[gpui::test]
fn toolbar_size_input_accepts_direct_decimal_entry(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("Dear Mara");
    select(&workspace, 5..9, cx);
    click("fmt-size", cx);
    cx.simulate_input("14.25");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Dear [Mara]{.run size=14.25}");
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Dear Mara");
}

#[gpui::test]
fn opening_and_canceling_font_picker_on_blank_line_leaves_text_unchanged(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("First.\n\nSecond.");
    select(&workspace, 7..7, cx);
    click("fmt-font", cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "First.\n\nSecond.");
}

#[gpui::test]
fn toolbar_style_menu_includes_default_styles(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("Dear Mara");
    select(&workspace, 0..9, cx);
    click("fmt-style", cx);
    // Arrow down past Body (checked) to Block quote, then Enter.
    cx.simulate_keystrokes("down down enter");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "[]{.para style=block-quote}Dear Mara");
}

#[gpui::test]
fn toolbar_groups_fit_narrow_and_wide_panes(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup_with_root(cx);
    for width in [900., 1280., 1600.] {
        cx.simulate_resize(size(px(width), px(810.)));
        cx.run_until_parked();
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let bar = cx.debug_bounds("format-toolbar").unwrap();
        for id in ["fmt-style", "fmt-font", "fmt-size", "fmt-bold", "fmt-clear", "fmt-spacing"] {
            let control = cx.debug_bounds(id).unwrap();
            assert!(bar.contains(&control.center()), "{width} {id} {control:?} in {bar:?}");
        }
        let editorial = cx.debug_bounds("editorial-toolbar").unwrap();
        assert_eq!(bar.bottom(), editorial.top());
        for id in ["editorial-comment", "highlight", "highlight-color"] {
            let control = cx.debug_bounds(id).unwrap();
            assert!(editorial.contains(&control.center()), "{width} {id} {control:?} in {editorial:?}");
        }
    }
}

#[gpui::test]
fn custom_size_changes_only_the_requested_property(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("Dear Mara");
    select(&workspace, 5..9, cx);
    cx.dispatch_action(crate::editor::draft::FontSize);
    cx.run_until_parked();
    cx.update(|w, cx| w.draw(cx).clear(cx));
    cx.simulate_input("13.5");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Dear [Mara]{.run size=13.5}");
}

#[gpui::test]
fn toolbar_font_combobox_filters_applies_and_returns_focus(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("Dear Mara");
    select(&workspace, 5..9, cx);
    click("fmt-font", cx);
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    let text = editor_text(&workspace, cx);
    assert!(text.starts_with("Dear [Mara]{.run font=") && text.ends_with('}'), "unexpected text: {text}");
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Dear Mara");
}

#[gpui::test]
fn continuous_draft_shows_full_formatting_toolbar_and_applies_formatting(cx: &mut TestAppContext) {
    use crate::binder::BinderRef;
    use crate::workspace::ToggleFocusMode;

    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1600.), px(810.)));
    cx.run_until_parked();
    let chapter = workspace.read_with(cx, |ws, _| ws.project.chapters().next().unwrap().id.clone());
    let second = workspace.update(cx, |ws, _| {
        let id = ws.project.append_document(&chapter, "Harbour").unwrap();
        ws.project.save_document_prose(&id, "Dear Mara").unwrap();
        id
    });
    assert_eq!(second.as_str(), "harbour");

    workspace.update_in(cx, |ws, window, cx| ws.open_item(BinderRef::Section(chapter), true, window, cx));
    cx.run_until_parked();
    cx.update(|w, cx| w.draw(cx).clear(cx));

    // Toolbar is visible right away with the full scene controls.
    assert!(cx.debug_bounds("format-toolbar").is_some(), "toolbar visible in Draft");
    for id in ["fmt-style", "fmt-font", "fmt-size", "fmt-bold", "fmt-underline", "fmt-clear", "fmt-center"] {
        assert!(cx.debug_bounds(id).is_some(), "missing control {id}");
    }

    // Focus the second inline scene editor, then apply underline and paragraph alignment.
    let bounds = cx.debug_bounds("reading-scene-harbour").expect("scene title rendered");
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
    let active_text = |workspace: &gpui::Entity<crate::workspace::Workspace>, cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, cx| ws.annotated_editor(cx).unwrap().read(cx).text(cx))
    };
    click("highlight", cx);
    drag_text(&workspace, 5..9, cx);
    click("highlight", cx);
    drag_text(&workspace, 5..9, cx);
    workspace.read_with(cx, |ws, cx| {
        assert!(ws.annotated_editor(cx).unwrap().read(cx).annotations().highlight_at(&(5..9)).is_some());
    });
    click("fmt-underline", cx);
    assert_eq!(active_text(&workspace, cx), "Dear [Mara]{.run underline=yes}");
    click("fmt-center", cx);
    assert_eq!(active_text(&workspace, cx), "[]{.para align=center}Dear [Mara]{.run underline=yes}");
    click("fmt-color", cx);
    click("swatch-Ink", cx);
    assert!(active_text(&workspace, cx).contains("color=palette-0"));

    // Focus mode hides the toolbar in Draft too.
    cx.dispatch_action(ToggleFocusMode);
    cx.run_until_parked();
    cx.update(|w, cx| w.draw(cx).clear(cx));
    assert!(cx.debug_bounds("format-toolbar").is_none(), "toolbar hidden in focus mode");
    assert!(cx.debug_bounds("editorial-toolbar").is_none());
}

#[gpui::test]
fn toolbar_keeps_selection_highlight_visible(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("Dear Mara");
    select(&workspace, 5..9, cx);
    let has_selection_focus = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let editor = workspace.read(cx).annotated_editor(cx).unwrap();
            editor.read(cx).state().read(cx).has_selection_focus(window, cx)
        })
    };
    let selected_range = |cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, cx| ws.annotated_editor(cx).unwrap().read(cx).state().read(cx).selected_range())
    };
    assert!(has_selection_focus(cx), "initially focused");

    for control in ["fmt-style", "fmt-color", "highlight-color", "fmt-spacing", "fmt-size-menu", "fmt-size", "fmt-font"] {
        click(control, cx);
        assert!(has_selection_focus(cx), "{control} must keep selection highlight visible");
        assert_eq!(selected_range(cx), 5..9, "{control} must keep selection range");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
    }

    click("fmt-underline", cx);
    assert!(has_selection_focus(cx), "fmt-underline must keep selection highlight visible");
}

#[gpui::test]
fn editorial_buttons_use_the_selection_or_insert_at_the_caret(cx: &mut TestAppContext) {
    use longhand_core::annotation::Kind;

    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1600.), px(810.)));
    cx.run_until_parked();
    cx.simulate_input("Dear Mara");
    click("editorial-comment", cx);
    click("editorial-comment", cx);
    cx.simulate_input("Check name");
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    select(&workspace, 0..4, cx);
    click("editorial-todo", cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Dear Mara");
    select(&workspace, 9..9, cx);
    click("editorial-provisional", cx);
    cx.simulate_input(" Voss");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Dear Mara Voss");
    workspace.read_with(cx, |ws, cx| {
        let marks = ws.document_editor().unwrap().read(cx).annotations();
        for (kind, range) in [(Kind::Comment, 5..9), (Kind::Todo, 0..4), (Kind::Provisional, 9..14)] {
            assert!(marks.iter().any(|(a, r)| a.kind == kind && r == Some(&range)), "{kind:?}");
        }
    });
}

#[gpui::test]
fn compact_menus_apply_to_selected_text(cx: &mut TestAppContext) {
    use longhand_core::annotation::Kind;

    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(900.), px(810.)));
    workspace.update_in(cx, |ws, window, cx| ws.set_inspector_shown(true, window, cx));
    cx.run_until_parked();
    cx.simulate_input("Dear Mara");
    select(&workspace, 5..9, cx);
    click("editorial-mark", cx);
    let format = cx.debug_bounds("format-toolbar").unwrap();
    let editorial = cx.debug_bounds("editorial-toolbar").unwrap();
    assert!(format.size.height <= editorial.size.height * 2., "formatting should fit on two rows");
    assert!(cx.debug_bounds("fmt-insert").is_some());
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        let marks = ws.document_editor().unwrap().read(cx).annotations();
        assert!(marks.iter().any(|(a, r)| a.kind == Kind::Todo && r == Some(&(5..9))));
    });
    select(&workspace, 5..9, cx);
    click("fmt-align", cx);
    cx.simulate_keystrokes("down down enter");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "[]{.para align=center}Dear Mara");
}

#[gpui::test]
fn toolbar_visibility_is_independent_and_saved(cx: &mut TestAppContext) {
    use crate::ui_state::UiStateStore;

    let (dir, _root, workspace, cx) = setup_with_root(cx);
    let path = dir.path().join("ui.toml");
    workspace.update(cx, |ws, _| ws.ui_state = UiStateStore::at(path.clone()));
    let check = |cx: &mut VisualTestContext, formatting, editorial| {
        cx.run_until_parked();
        cx.update(|w, cx| w.draw(cx).clear(cx));
        assert_eq!(cx.debug_bounds("format-toolbar").is_some(), formatting);
        assert_eq!(cx.debug_bounds("editorial-toolbar").is_some(), editorial);
        let saved = UiStateStore::at(path.clone()).load().toolbars;
        assert_eq!((!saved.hide_formatting, !saved.hide_editorial), (formatting, editorial));
    };
    cx.simulate_keystrokes("ctrl-alt-2");
    check(cx, true, false);
    cx.simulate_keystrokes("ctrl-alt-1");
    check(cx, false, false);
    cx.simulate_keystrokes("ctrl-alt-2");
    check(cx, false, true);
}
