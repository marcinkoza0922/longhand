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
    assert!(cx.debug_bounds("palette-edit-ink").is_none());
    click("add-color", cx);
    cx.simulate_input("Night");
    click("color-hex", cx);
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("#102030");
    click("apply-color", cx);
    click("palette-edit-night", cx);
    cx.simulate_input("Midnight");
    click("apply-color", cx);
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
    assert_eq!(saved.colors[0].name, "Midnight");
    assert_eq!(saved.colors[0].hex, "#102030");
    assert_eq!(saved.colors.last().unwrap().hex, "#123456");
    assert_eq!(saved.colors.len(), 2);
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
    click("palette-remove-night", cx);
    click("cancel-palette", cx);
    assert_eq!(palette(), saved);
    click("highlight-color", cx);
    click("manage-palette", cx);
    click("palette-down-night", cx);
    click("save-palette", cx);
    assert_eq!(palette().colors[0].name, "Revision");
    assert_eq!(editor_text(&ws, cx), text);
    assert_eq!(cx.update(|_, cx| crate::editor::highlight::pen(cx)), pen);
    assert_eq!(cx.update(|_, cx| Screen::current(cx).colors), ["#123456"]);
    let project = Project::open(&root).unwrap();
    let scene = project.structure.documents().next().unwrap();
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
    click("palette-up-night", cx);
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
    click("add-color", cx);
    cx.simulate_input("Local");
    click("apply-color", cx);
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
    cx.run_until_parked();
    // A theme change with the picker open must leave partial input and focus alone.
    cx.update(|_, cx| {
        let dark = crate::theme::find("Longhand Dark").unwrap();
        crate::theme::apply(&dark, cx);
    });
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
            .document_editor()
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
    assert_eq!(editor_text(&ws, cx), "Dear [Mara]{.run color=palette-1}");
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
    click("add-color", cx);
    cx.simulate_input("Extra");
    click("apply-color", cx);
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
    assert!(saved.use_project);
    assert!(saved.colors.starts_with(&palette.colors));
    assert_eq!(saved.colors.last().unwrap().name, "Extra");
    cx.simulate_keystrokes("escape");
}

#[gpui::test]
fn page_commands_keep_the_selection_and_switch_only_adaptive_ink(cx: &mut TestAppContext) {
    use crate::theme::{self, document};
    use crate::workspace::focus::{PageDark, PageFollowTheme, PageSepia, PageWhite};
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Dear Mara");
    select(&ws, 5..9, cx);
    click("fmt-color", cx);
    click("swatch-Ink", cx);
    select(&ws, 6..10, cx);
    let snapshot = |cx: &mut gpui::VisualTestContext| {
        ws.read_with(cx, |ws, cx| {
            let editor = ws.document_editor().unwrap().read(cx);
            assert_eq!(editor.selection(cx), 6..10);
            assert_eq!(
                document::resolve("#244989", false, cx).unwrap().to_hex(),
                "#244989"
            );
            (
                document::current(cx).page.to_hex(),
                editor.first_colors(cx).0.unwrap().to_hex(),
            )
        })
    };
    cx.dispatch_action(PageWhite);
    cx.run_until_parked();
    let white = snapshot(cx);
    assert_eq!(white, ("#ffffff".into(), "#244989".into()));
    cx.update(|_, cx| {
        let mut dark = theme::find("Longhand Dark").unwrap();
        let mut palette = longhand_theme::DocumentPalette {
            text: [longhand_theme::Color::WHITE; 8],
            background: [longhand_theme::Color::BLACK; 8],
        };
        palette.text[0] = longhand_theme::Color::parse("#ff7733").unwrap();
        dark.document = Some(palette);
        theme::apply(&longhand_theme::Theme::parse(&dark.to_toml()).unwrap(), cx);
    });
    assert_eq!(snapshot(cx), white);
    cx.dispatch_action(PageSepia);
    cx.run_until_parked();
    let sepia = snapshot(cx);
    assert_ne!(sepia.1, white.1);
    cx.dispatch_action(PageDark);
    cx.run_until_parked();
    let dark = snapshot(cx);
    assert_ne!(dark.1, sepia.1);
    cx.dispatch_action(PageFollowTheme);
    cx.run_until_parked();
    assert_eq!(snapshot(cx), (dark.0, "#ff7733".into()));
    assert_eq!(editor_text(&ws, cx), "Dear [Mara]{.run color=palette-0}");
}

#[gpui::test]
fn a_saved_highlight_and_the_pen_follow_the_writing_page(cx: &mut TestAppContext) {
    use crate::workspace::focus::{PageDark, PageWhite};
    use longhand_core::color_palette::Slot;
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Dear Mara");
    select(&ws, 5..9, cx);
    click("highlight-color", cx);
    click("swatch-Sky", cx);
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let project = Project::open(&root).unwrap();
    let scene = project.structure.documents().next().unwrap();
    let mark = project
        .annotations(scene)
        .iter()
        .next()
        .unwrap()
        .0
        .highlight_color();
    assert_eq!(
        mark,
        HighlightColor::Palette(Slot::parse("palette-6").unwrap())
    );
    let colors = |cx: &mut gpui::VisualTestContext| {
        ws.read_with(cx, |ws, cx| {
            use crate::editor::highlight::{ink, pen};
            let editor = ws.annotated_editor(cx).unwrap().read(cx);
            let overlay = editor.frame_decorations(cx)[0].color().unwrap();
            assert_eq!(
                overlay,
                ink(mark, cx).opacity(crate::editor::highlight::OPACITY)
            );
            (
                overlay,
                ink(pen(cx), cx),
                ink(HighlightColor::Rgb(0x93ceff), cx),
            )
        })
    };
    cx.dispatch_action(PageWhite);
    cx.run_until_parked();
    let white = colors(cx);
    cx.dispatch_action(PageDark);
    cx.run_until_parked();
    let dark = colors(cx);
    assert_ne!(white.0, dark.0);
    assert_ne!(white.1, dark.1);
    assert_eq!(white.2, dark.2);
    assert_eq!(editor_text(&ws, cx), "Dear Mara");
}
