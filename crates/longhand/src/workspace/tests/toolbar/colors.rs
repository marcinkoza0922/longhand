//! Color choices through the toolbar and formatting dialogs.
use super::*;
use crate::editor::draft::{DraftFormat, Screen, TextColor};
use crate::editor::highlight::ChooseHighlightColor;
use longhand_core::annotation::HighlightColor;
use longhand_core::color_palette::ColorPalette;

#[gpui::test]
fn closed_scene_recolor_survives_reopening_and_stays_private(cx: &mut TestAppContext) {
    use crate::bottom_panel::BottomPanelEvent;
    use longhand_core::manuscript::{Book, BookOptions};
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Dear Mara");
    select(&ws, 5..9, cx);
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let export = |project: &longhand_core::Project| {
        longhand_core::export::markdown(&Book::from_project(project, None, &BookOptions::default()).unwrap())
    };
    let before = export(&longhand_core::Project::open(&root).unwrap());
    assert!(before.contains("Dear Mara"));
    cx.simulate_keystrokes("ctrl-h ctrl-s");
    cx.run_until_parked();
    ws.update(cx, |ws, cx| {
        ws.close_open(cx);
        let scene = ws.project.structure.documents().next().unwrap().clone();
        let notes = ws.project.annotations(&scene);
        let id = notes.iter().next().unwrap().0.id.clone();
        ws.bottom_panel.update(cx, |_, cx| {
            cx.emit(BottomPanelEvent::EditHighlight(
                scene.clone(),
                id.clone(),
                Some(HighlightColor::Rgb(0x123456)),
            ));
            cx.emit(BottomPanelEvent::EditHighlight(
                scene,
                "missing".into(),
                Some(HighlightColor::Red),
            ));
        });
    });
    cx.run_until_parked();
    assert_eq!(cx.update(|_, cx| Screen::current(cx).colors), ["#123456"]);
    let project = longhand_core::Project::open(&root).unwrap();
    let scene = project.structure.documents().next().unwrap();
    let notes = project.annotations(scene);
    assert_eq!(
        notes.iter().next().unwrap().0.highlight_color(),
        HighlightColor::Rgb(0x123456)
    );
    assert_eq!(export(&project), before);
}

#[gpui::test]
fn private_color_applies_to_the_original_passage_and_preserves_prose(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Dear Mara");
    select(&ws, 5..9, cx);
    let mark = |cx: &mut VisualTestContext| {
        ws.read_with(cx, |ws, cx| {
            let editor = ws.annotated_editor(cx).unwrap().read(cx);
            editor
                .annotations()
                .highlight_at(&(5..9))
                .map(|(a, _)| a.highlight_color())
        })
    };
    cx.dispatch_action(ChooseHighlightColor);
    click("apply-color", cx);
    assert_eq!(mark(cx), Some(HighlightColor::Gold));
    select(&ws, 6..6, cx);
    cx.dispatch_action(ChooseHighlightColor);
    cx.run_until_parked();
    cx.simulate_input("#abcdef");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(mark(cx), Some(HighlightColor::Gold));
    assert_eq!(cx.update(|_, cx| Screen::current(cx).colors), Vec::<String>::new());
    cx.dispatch_action(ChooseHighlightColor);
    cx.run_until_parked();
    cx.simulate_input("#abcdef");
    click("apply-color", cx);
    assert_eq!(mark(cx), Some(HighlightColor::Rgb(0xabcdef)));
    assert_eq!(cx.update(|_, cx| Screen::current(cx).colors), ["#ABCDEF"]);
    cx.dispatch_action(ChooseHighlightColor);
    click("apply-color", cx);
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(mark(cx), Some(HighlightColor::Gold));
    assert_eq!(editor_text(&ws, cx), "Dear Mara");
}

#[gpui::test]
fn custom_pen_paints_multiple_strokes_and_merges_overlaps(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Dear Mara");
    click("highlight-color", cx);
    let first = cx.debug_bounds("swatch-Ink").unwrap();
    let last = cx.debug_bounds("swatch-Rose").unwrap();
    assert_eq!(first.top(), last.top());
    for id in ["manage-palette", "custom-color"] {
        let action = cx.debug_bounds(id).unwrap();
        assert_eq!(action.left(), first.left());
        assert_eq!(action.right(), last.right());
    }
    click("custom-color", cx);
    cx.simulate_input("#123456");
    click("apply-color", cx);
    drag_text(&ws, 0..4, cx);
    drag_text(&ws, 5..9, cx);
    drag_text(&ws, 2..7, cx);
    ws.read_with(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap().read(cx);
        let (mark, _) = editor.annotations().highlight_at(&(0..9)).unwrap();
        assert_eq!(mark.highlight_color(), HighlightColor::Rgb(0x123456));
    });
    assert_eq!(editor_text(&ws, cx), "Dear Mara");
}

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
        let mut extra = row.clone();
        extra.name = "Extra".into();
        extra.id = ColorPalette::default().new_id(&extra.name);
        extra.hex = "#ABCDEF".into();
        colors.push(extra);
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
    let first = cx.debug_bounds("swatch-Revision").unwrap();
    let last = cx.debug_bounds("swatch-project-rose").unwrap();
    let extra = cx.debug_bounds("swatch-Extra").unwrap();
    assert_eq!(first.top(), last.top());
    assert_eq!(first.left(), extra.left());
    assert!(extra.top() > first.top());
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
        "Dear [Mara]{.run color=palette-0 highlight=#FFE082}"
    );
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(editor_text(&ws, cx), "Dear Mara");
}
