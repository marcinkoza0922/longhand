//! Palette edits through the same controls used for draft and private colors.

use super::{Project, TestAppContext, editor_text, select, setup_with_root, toolbar::click};
use crate::editor::draft::{Screen, TextColor};
use crate::editor::highlight::ChooseHighlightColor;
use gpui::{px, size};
use longhand_core::annotation::HighlightColor;
use longhand_core::color_palette::ColorPalette;

#[gpui::test]
fn palette_save_is_independent_of_the_pending_passage(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Dear Mara");
    select(&ws, 5..9, cx);
    click("fmt-color", cx);
    click("manage-palette", cx);
    click("palette-edit-ink", cx);
    cx.simulate_input("Night");
    click("color-hex", cx);
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("#102030");
    click("apply-color", cx);
    click("palette-remove-gold", cx);
    click("palette-down-ink", cx);
    click("save-palette", cx);
    assert_eq!(editor_text(&ws, cx), "Dear Mara");
    cx.dispatch_action(TextColor);
    cx.run_until_parked();
    cx.simulate_input("#123456");
    click("add-to-palette", cx);
    cx.simulate_input("Revision");
    click("apply-color", cx);
    click("save-palette", cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(editor_text(&ws, cx), "Dear Mara");
    assert!(cx.update(|_, cx| Screen::current(cx).colors.is_empty()));
    let palette = || Project::open(&root).unwrap().manifest.color_palette;
    let saved = palette();
    assert_eq!(saved.colors[1].name, "Night");
    assert_eq!(saved.colors[1].hex, "#102030");
    assert_eq!(saved.colors.last().unwrap().hex, "#123456");
    assert_eq!(saved.colors.len(), 8);
    click("fmt-color", cx);
    click("swatch-Revision", cx);
    assert_eq!(editor_text(&ws, cx), "Dear [Mara]{.run color=#123456}");
    select(&ws, 6..10, cx);
    cx.dispatch_action(ChooseHighlightColor);
    click("swatch-Revision", cx);
    click("apply-color", cx);
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let text = editor_text(&ws, cx);
    let pen = cx.update(|_, cx| crate::editor::highlight::pen(cx));
    click("highlight-color", cx);
    click("manage-palette", cx);
    click("restore-palette", cx);
    click("cancel-palette", cx);
    assert_eq!(palette(), saved);
    click("highlight-color", cx);
    click("manage-palette", cx);
    click("restore-palette", cx);
    click("save-palette", cx);
    assert_eq!(palette().active(), ColorPalette::defaults());
    assert_eq!(editor_text(&ws, cx), text);
    assert_eq!(cx.update(|_, cx| crate::editor::highlight::pen(cx)), pen);
    assert_eq!(cx.update(|_, cx| Screen::current(cx).colors), ["#123456"]);
    let project = Project::open(&root).unwrap();
    let scene = project.structure.scenes().next().unwrap();
    assert_eq!(
        project
            .annotations(scene)
            .iter()
            .next()
            .unwrap()
            .0
            .highlight_color(),
        HighlightColor::Rgb(0x123456)
    );
    click("fmt-color", cx);
    click("manage-palette", cx);
    click("use-project", cx);
    click("save-palette", cx);
    assert_eq!(palette(), saved);
    let other = Project::create(root.with_file_name("other"), "Other").unwrap();
    assert_eq!(other.manifest.color_palette, ColorPalette::default());
}

#[gpui::test]
fn conflicting_save_keeps_the_manager_open_until_reload(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.dispatch_action(TextColor);
    click("manage-palette", cx);
    click("palette-remove-gold", cx);
    let mut external = Project::open(&root).unwrap();
    let mut colors = ColorPalette::defaults();
    colors.reverse();
    let palette = ColorPalette {
        use_project: true,
        colors,
        ..Default::default()
    };
    external
        .set_color_palette(&ColorPalette::default(), palette.clone())
        .unwrap();
    click("save-palette", cx);
    assert_eq!(
        Project::open(&root).unwrap().manifest.color_palette,
        palette
    );
    click("reload-palette", cx);
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.palette.read(cx).colors.clone()),
        palette
    );
    cx.simulate_keystrokes("escape escape");
    cx.run_until_parked();
    assert_eq!(editor_text(&ws, cx), "");
}
#[gpui::test]
fn custom_color_rejects_partial_input_and_applies_to_the_original_selection(
    cx: &mut TestAppContext,
) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(900.), px(640.)));
    cx.simulate_input("Dear Mara");
    select(&workspace, 5..9, cx);
    cx.dispatch_action(TextColor);
    cx.run_until_parked();
    cx.simulate_input("#2449");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(editor_text(&workspace, cx), "Dear Mara");
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("#244989");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        editor_text(&workspace, cx),
        "Dear [Mara]{.run color=#244989}"
    );
}

fn keyboard(preset: crate::config::Preset, cx: &mut TestAppContext) {
    use crate::config::{Config, KeymapConfig, Preset};
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = Config {
            keymap: KeymapConfig {
                preset,
                ..Default::default()
            },
            ..Default::default()
        };
        crate::app::init_with(config, None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Novel");
    Project::create(&root, "Novel").unwrap();
    let (ws, cx) = super::open_with_root(cx, &root, crate::ui_state::UiStateStore::none());
    if preset != Preset::Standard {
        cx.simulate_keystrokes("i");
    }
    cx.simulate_input("Dear Mara");
    select(&ws, 5..9, cx);
    cx.dispatch_action(TextColor);
    cx.run_until_parked();
    cx.simulate_keystrokes("tab right escape");
    cx.run_until_parked();
    assert_eq!(editor_text(&ws, cx), "Dear Mara");
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws
            .scene_editor()
            .unwrap()
            .read(cx)
            .selection(cx)),
        5..9
    );
    click("fmt-color", cx);
    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(editor_text(&ws, cx), "Dear [Mara]{.run color=#933354}");
}

#[gpui::test]
fn standard_keyboard(cx: &mut TestAppContext) {
    keyboard(crate::config::Preset::Standard, cx);
}

#[gpui::test]
fn helix_keyboard(cx: &mut TestAppContext) {
    keyboard(crate::config::Preset::Helix, cx);
}

#[gpui::test]
fn vim_keyboard(cx: &mut TestAppContext) {
    keyboard(crate::config::Preset::Vim, cx);
}

#[gpui::test]
fn long_palette_and_failed_write_keep_the_working_copy(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    let mut palette = ColorPalette {
        use_project: true,
        ..Default::default()
    };
    for i in 0..40 {
        let name = format!("Revision {i} {}", "with a long name ".repeat(8).trim());
        palette
            .colors
            .push(longhand_core::color_palette::PaletteColor {
                id: palette.new_id(&name),
                name,
                hex: format!("#{i:06X}"),
                extra: Default::default(),
            });
    }
    ws.update(cx, |ws, cx| {
        ws.project
            .set_color_palette(&ColorPalette::default(), palette.clone())
            .unwrap();
        ws.refresh_palette(cx);
    });
    cx.simulate_resize(size(px(900.), px(640.)));
    cx.dispatch_action(TextColor);
    click("manage-palette", cx);
    click("add-color", cx);
    cx.simulate_keystrokes("escape");
    click("restore-palette", cx);
    let path = root.join("longhand.toml");
    let original = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, "broken = [").unwrap();
    click("save-palette", cx);
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.palette.read(cx).colors.clone()),
        palette
    );
    std::fs::write(&path, original).unwrap();
    click("save-palette", cx);
    let saved = Project::open(&root).unwrap().manifest.color_palette;
    assert!(!saved.use_project);
    assert_eq!(saved.colors, palette.colors);
    cx.simulate_keystrokes("escape");
}
