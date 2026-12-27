//! Color choices through the toolbar and formatting dialogs.
use super::*;
use crate::editor::draft::{DraftFormat, Screen, TextColor};
use longhand_core::color_palette::ColorPalette;

#[gpui::test]
fn project_palette_and_recent_colors_follow_successful_choices(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Dear Mara");
    select(&ws, 5..9, cx);
    ws.update(cx, |ws, cx| {
        let mut colors = ColorPalette::defaults();
        let row = colors.first_mut().unwrap();
        row.name = "Revision".into();
        row.hex = "#123456".into();
        ws.project
            .set_color_palette(
                &ColorPalette::default(),
                ColorPalette {
                    use_project: true,
                    colors,
                    ..Default::default()
                },
            )
            .unwrap();
        ws.refresh_palette(cx);
    });
    click("fmt-color", cx);
    click("swatch-Revision", cx);
    assert_eq!(editor_text(&ws, cx), "Dear [Mara]{.run color=#123456}");
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    select(&ws, 5..9, cx);
    cx.dispatch_action(TextColor);
    cx.run_until_parked();
    cx.simulate_input("#2449");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(editor_text(&ws, cx), "Dear Mara");
    cx.simulate_input("#244989");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(editor_text(&ws, cx), "Dear [Mara]{.run color=#244989}");
    assert_eq!(cx.update(|_, cx| Screen::current(cx).colors), ["#244989", "#123456"]);
}

#[gpui::test]
fn toolbar_custom_color_applies_to_the_next_words(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Dear ");
    click("fmt-color", cx);
    click("custom-color", cx);
    cx.simulate_input("abcdef");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_input("Mara");
    cx.run_until_parked();
    assert_eq!(editor_text(&ws, cx), "Dear [Mara]{.run color=#ABCDEF}");
}

#[gpui::test]
fn form_colors_are_pending_until_apply(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Dear Mara");
    select(&ws, 5..9, cx);
    cx.dispatch_action(DraftFormat);
    click("Colors", cx);
    click("field-color", cx);
    click("swatch-Ink", cx);
    click("field-highlight", cx);
    click("custom-color", cx);
    cx.simulate_input("#abcdef");
    cx.simulate_keystrokes("escape");
    click("field-highlight", cx);
    click("custom-color", cx);
    cx.simulate_input("#ffe082");
    click("apply-color", cx);
    assert_eq!(editor_text(&ws, cx), "Dear Mara");
    assert!(cx.update(|_, cx| Screen::current(cx).colors.is_empty()));
    click("apply-format", cx);
    assert_eq!(
        editor_text(&ws, cx),
        "Dear [Mara]{.run color=#244989 highlight=#FFE082}"
    );
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(editor_text(&ws, cx), "Dear Mara");
}
