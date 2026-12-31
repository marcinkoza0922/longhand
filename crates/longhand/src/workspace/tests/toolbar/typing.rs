//! Formatting choices made before the first keystroke.

use super::*;

#[gpui::test]
fn character_buttons_wait_for_typing_across_alignment_changes(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1600.), px(810.)));
    let buttons = ["bold", "italic", "underline", "strike", "caps"];
    for id in ["fmt-bold", "fmt-italic", "fmt-underline", "fmt-strike", "fmt-caps"] {
        click(id, cx);
        assert_eq!(editor_text(&ws, cx), "", "{id}");
    }
    click("fmt-center", cx);
    cx.simulate_keystrokes("M a r a");
    cx.run_until_parked();
    ws.read_with(cx, |ws, cx| {
        let e = ws.annotated_editor(cx).unwrap().read(cx);
        let text = e.text(cx);
        assert!(text.contains("Mara"), "{text}");
        assert_eq!(e.state().read(cx).tokens().len(), 3, "{text}");
        let current = e.current_format(cx);
        for key in buttons {
            assert_eq!(current.value(key), "yes", "{key} in {text}");
        }
        assert_eq!(current.value("align"), "center");
    });
}

#[gpui::test]
fn emphasis_can_be_removed_from_a_typed_run(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    click("fmt-bold", cx);
    click("fmt-italic", cx);
    cx.simulate_input("Mara");
    cx.run_until_parked();
    let text = editor_text(&ws, cx);
    let start = text.find("Mara").unwrap();
    select(&ws, start..start + 4, cx);
    click("fmt-bold", cx);
    ws.read_with(cx, |ws, cx| {
        let e = ws.annotated_editor(cx).unwrap().read(cx);
        let current = e.current_format(cx);
        assert_ne!(current.value("bold"), "yes");
        assert_eq!(current.value("italic"), "yes");
        assert_eq!(e.state().read(cx).tokens().len(), 2);
    });
}

#[gpui::test]
fn clear_cancels_pending_choices_before_typing(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    click("fmt-bold", cx);
    click("fmt-color", cx);
    click("swatch-Ink", cx);
    click("fmt-clear", cx);
    cx.simulate_input("Mara");
    cx.run_until_parked();
    assert_eq!(editor_text(&ws, cx), "Mara");
}

#[gpui::test]
fn emphasis_across_paragraphs_has_no_visible_delimiters(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    let text = "Mara\n\nEve";
    cx.simulate_input(text);
    cx.run_until_parked();
    select(&ws, 0..text.len(), cx);
    click("fmt-italic", cx);
    assert_eq!(editor_text(&ws, cx), "[Mara]{.run italic=yes}\n\n[Eve]{.run italic=yes}");
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(editor_text(&ws, cx), text);
}
