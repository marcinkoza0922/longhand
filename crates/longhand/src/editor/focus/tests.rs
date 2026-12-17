//! Focus mode in the editor: dimming around the cursor's paragraph or
//! sentence, in formatted and plain text, and the toolbar hidden.

use gpui::{Entity, TestAppContext, VisualTestContext};

use super::super::{SceneEditor, ProseKind};
use crate::config::{Config, FocusConfig, FocusDim, KeymapConfig, Preset};

const TEXT: &str = "First paragraph. It has *two* sentences.\n\nSecond one. Also two.\n\nThird.";

fn editor(
    cx: &mut TestAppContext,
    dim: FocusDim,
    kind: ProseKind,
    at: usize,
) -> (Entity<SceneEditor>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = Config {
            keymap: KeymapConfig { preset: Preset::Standard, ..Default::default() },
            focus: FocusConfig { dim, ..Default::default() },
            ..Default::default()
        };
        crate::app::init_with(config, None, cx);
    });
    let (editor, cx) = cx.add_window_view(|window, cx| SceneEditor::new(TEXT, kind, window, cx));
    editor.update_in(cx, |editor, window, cx| {
        editor.focus(window, cx);
        editor.state.update(cx, |s, cx| s.set_selected_range(at..at, cx));
    });
    cx.run_until_parked();
    (editor, cx)
}

/// The dimmed ranges, as text.
fn dimmed(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) -> Vec<String> {
    editor.read_with(cx, |e, cx| e.dim.get_ranges(cx).into_iter().map(|r| e.text[r].to_owned()).collect())
}

fn set_focus_mode(editor: &Entity<SceneEditor>, on: bool, cx: &mut VisualTestContext) {
    editor.update(cx, |e, cx| e.set_focus_mode(on, cx));
    cx.run_until_parked();
}

fn second() -> usize {
    TEXT.find("Also").unwrap()
}

#[gpui::test]
fn dims_outside_the_paragraph_only_in_focus_mode(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, FocusDim::Paragraph, ProseKind::PlainText, second());
    assert!(dimmed(&editor, cx).is_empty());
    set_focus_mode(&editor, true, cx);
    assert_eq!(dimmed(&editor, cx), ["First paragraph. It has *two* sentences.\n\n", "\n\nThird."]);

    // It follows the cursor, and typing at a paragraph's end.
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(TEXT.len()..TEXT.len(), cx)));
    cx.run_until_parked();
    assert_eq!(dimmed(&editor, cx), [&TEXT[..TEXT.len() - "Third.".len()]]);
    cx.simulate_input(" More");
    cx.run_until_parked();
    assert_eq!(dimmed(&editor, cx), [&TEXT[..TEXT.len() - "Third.".len()]]);

    // On a blank line, everything but it is dim.
    let blank = TEXT.find("\n\n").unwrap() + 1;
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(blank..blank, cx)));
    cx.run_until_parked();
    assert_eq!(dimmed(&editor, cx).len(), 2);

    set_focus_mode(&editor, false, cx);
    assert!(dimmed(&editor, cx).is_empty());
}

#[gpui::test]
fn dims_outside_the_sentence(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, FocusDim::Sentence, ProseKind::PlainText, second());
    set_focus_mode(&editor, true, cx);
    let dim = dimmed(&editor, cx);
    assert_eq!(dim.len(), 2);
    assert!(dim[0].ends_with("Second one. "), "{dim:?}");
    assert!(dim[1].starts_with("\n\nThird"), "{dim:?}");
    // A selection across sentences lights them all.
    let start = TEXT.find("It has").unwrap();
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(start..second() + 2, cx)));
    cx.run_until_parked();
    assert_eq!(dimmed(&editor, cx), ["First paragraph. ", "\n\nThird."]);
}

#[gpui::test]
fn dim_none_dims_nothing(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, FocusDim::None, ProseKind::PlainText, second());
    set_focus_mode(&editor, true, cx);
    assert!(dimmed(&editor, cx).is_empty());
}

#[gpui::test]
fn dims_in_formatted_and_plain_text_beside_the_styling(cx: &mut TestAppContext) {
    for kind in [ProseKind::PlainText, ProseKind::Formatted] {
        let (editor, vcx) = editor(cx, FocusDim::Paragraph, kind, second());
        set_focus_mode(&editor, true, vcx);
        assert_eq!(dimmed(&editor, vcx).len(), 2, "{kind:?}");
        // The Markdown styling is untouched: emphasis is still italic.
        let italic = editor.read_with(vcx, |e, cx| {
            e.decorations(cx).iter().any(|d| d.style.font_style == Some(gpui::FontStyle::Italic))
        });
        assert!(italic, "{kind:?}");
    }
}

#[gpui::test]
fn the_toolbar_hides_in_focus_mode(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, FocusDim::Paragraph, ProseKind::Formatted, 0);
    let toolbar = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.debug_bounds("format-toolbar").is_some()
    };
    assert!(toolbar(cx));
    set_focus_mode(&editor, true, cx);
    assert!(!toolbar(cx));
    set_focus_mode(&editor, false, cx);
    assert!(toolbar(cx));
}
