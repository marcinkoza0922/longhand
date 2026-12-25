//! Exercise the actual toolbar and popup menus, including focus and undo.

use super::{editor_text, select, setup_with_root};
use gpui::{Modifiers, TestAppContext, VisualTestContext, px, size};

fn click(selector: &'static str, cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|w, cx| w.draw(cx).clear(cx));
    let rect = cx.debug_bounds(selector).expect("toolbar control");
    cx.simulate_click(rect.center(), Modifiers::none());
    cx.run_until_parked();
    cx.update(|w, cx| w.draw(cx).clear(cx));
}

#[gpui::test]
fn toolbar_applies_to_the_selection_and_returns_to_typing(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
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
    click("fmt-color", cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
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
        for id in ["fmt-style", "fmt-font", "fmt-size", "fmt-bold", "fmt-highlight", "fmt-clear", "fmt-spacing"] {
            let control = cx.debug_bounds(id).unwrap();
            assert!(bar.contains(&control.center()), "{width} {id} {control:?} in {bar:?}");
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
    use crate::workspace::focus::ToggleFocusMode;

    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    let chapter = workspace.read_with(cx, |ws, _| ws.project.chapters().next().unwrap().id.clone());
    let second = workspace.update(cx, |ws, _| {
        let id = ws.project.create_scene(&chapter, "Harbour").unwrap();
        ws.project.save_scene_prose(&id, "Dear Mara").unwrap();
        id
    });
    assert_eq!(second.as_str(), "harbour");

    workspace.update_in(cx, |ws, window, cx| ws.open_item(BinderRef::Section(chapter), true, window, cx));
    cx.run_until_parked();
    cx.update(|w, cx| w.draw(cx).clear(cx));

    // Toolbar is visible right away with the full scene controls.
    assert!(cx.debug_bounds("format-toolbar").is_some(), "toolbar visible in continuous draft");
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
    workspace.update(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap();
        editor.update(cx, |editor, cx| editor.state().update(cx, |s, cx| s.set_selected_range(5..9, cx)));
    });
    cx.run_until_parked();
    click("fmt-underline", cx);
    assert_eq!(active_text(&workspace, cx), "Dear [Mara]{.run underline=yes}");
    click("fmt-center", cx);
    assert_eq!(active_text(&workspace, cx), "[]{.para align=center}Dear [Mara]{.run underline=yes}");

    // Focus mode hides the toolbar in continuous draft too.
    cx.dispatch_action(ToggleFocusMode);
    cx.run_until_parked();
    cx.update(|w, cx| w.draw(cx).clear(cx));
    assert!(cx.debug_bounds("format-toolbar").is_none(), "toolbar hidden in focus mode");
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

    for control in ["fmt-style", "fmt-color", "fmt-highlight", "fmt-spacing", "fmt-size-menu", "fmt-size", "fmt-font"] {
        click(control, cx);
        assert!(has_selection_focus(cx), "{control} must keep selection highlight visible");
        assert_eq!(selected_range(cx), 5..9, "{control} must keep selection range");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
    }

    click("fmt-underline", cx);
    assert!(has_selection_focus(cx), "fmt-underline must keep selection highlight visible");
}
