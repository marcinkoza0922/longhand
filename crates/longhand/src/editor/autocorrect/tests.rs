//! Autocorrect while typing: through keys, IME commits and modal insert
//! mode; undone by Undo or Backspace; never on pastes, in normal mode or
//! when turned off.

use gpui::{Entity, EntityInputHandler as _, TestAppContext, VisualTestContext};

use super::super::{SceneEditor, ProseKind};
use crate::config::{Config, EditorConfig, KeymapConfig, Preset};

fn editor_with<'a>(
    cx: &'a mut TestAppContext,
    config: Config,
    kind: ProseKind,
    text: &str,
) -> (Entity<SceneEditor>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(config, None, cx);
    });
    let (editor, cx) = cx.add_window_view(|window, cx| SceneEditor::new(text, kind, window, cx));
    let end = text.len();
    editor.update_in(cx, |editor, window, cx| {
        editor.focus(window, cx);
        editor.state.update(cx, |s, cx| s.set_selected_range(end..end, cx));
    });
    cx.run_until_parked();
    (editor, cx)
}

fn standard() -> Config {
    Config { keymap: KeymapConfig { preset: Preset::Standard, ..Default::default() }, ..Default::default() }
}

/// An editor in the Standard keymap with the cursor at the end of `text`.
fn editor<'a>(cx: &'a mut TestAppContext, text: &str) -> (Entity<SceneEditor>, &'a mut VisualTestContext) {
    editor_with(cx, standard(), ProseKind::PlainText, text)
}

fn text(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) -> String {
    editor.read_with(cx, |e, cx| e.text(cx))
}

fn cursor(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) -> usize {
    editor.read_with(cx, |e, cx| e.cursor(cx))
}

fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn typing(cx: &mut VisualTestContext, text: &str) {
    cx.simulate_input(text);
    cx.run_until_parked();
}

#[gpui::test]
fn typing_curls_quotes_and_makes_dashes_and_ellipses(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "");
    typing(cx, "\"Wait--don't go...\" she said. 'Tis late.");
    assert_eq!(text(&editor, cx), "“Wait—don’t go…” she said. ’Tis late.");
    assert_eq!(cursor(&editor, cx), text(&editor, cx).len());
}

#[gpui::test]
fn in_formatted_and_plain_text(cx: &mut TestAppContext) {
    for kind in [ProseKind::PlainText, ProseKind::Formatted] {
        let (editor, vcx) = editor_with(cx, standard(), kind, "Some *emphasis* here. ");
        typing(vcx, "\"Yes--*no*...\"");
        assert_eq!(text(&editor, vcx), "Some *emphasis* here. “Yes—*no*…”", "{kind:?}");
    }
}

#[gpui::test]
fn not_in_inline_code(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "Type ");
    typing(cx, "`say \"hi\" -- ...` then \"go\"");
    assert_eq!(text(&editor, cx), "Type `say \"hi\" -- ...` then “go”");
}

#[gpui::test]
fn undo_puts_back_what_was_typed(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "He said ");
    typing(cx, "\"");
    assert_eq!(text(&editor, cx), "He said “");
    keys(cx, "ctrl-z");
    assert_eq!(text(&editor, cx), "He said \"");
    assert_eq!(cursor(&editor, cx), "He said \"".len());
    // Typing on keeps the straight quote; only what is typed next is corrected.
    typing(cx, "x--");
    assert_eq!(text(&editor, cx), "He said \"x—");
    keys(cx, "ctrl-z");
    assert_eq!(text(&editor, cx), "He said \"x--");
}

#[gpui::test]
fn backspace_right_after_puts_back_what_was_typed(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "Wait");
    typing(cx, "--");
    assert_eq!(text(&editor, cx), "Wait—");
    keys(cx, "backspace");
    assert_eq!(text(&editor, cx), "Wait--");
    assert_eq!(cursor(&editor, cx), "Wait--".len());
    // Then Backspace deletes as usual.
    keys(cx, "backspace");
    assert_eq!(text(&editor, cx), "Wait-");

    // Not once the moment has passed: after typing on, or moving away.
    typing(cx, "-x");
    assert_eq!(text(&editor, cx), "Wait—x");
    keys(cx, "backspace backspace");
    assert_eq!(text(&editor, cx), "Wait");
    typing(cx, "...");
    keys(cx, "left right backspace");
    assert_eq!(text(&editor, cx), "Wait");
}

#[gpui::test]
fn backspace_after_an_elision_puts_back_the_quote(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "");
    typing(cx, "'90 ");
    assert_eq!(text(&editor, cx), "’90 ");
    keys(cx, "backspace");
    assert_eq!(text(&editor, cx), "‘90 ", "a quotation after all: ‘90 days’");
    assert_eq!(cursor(&editor, cx), "‘90 ".len());
}

#[gpui::test]
fn an_ime_commit_is_corrected(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "He said ");
    // A dead key: the quote is composed (marked), then committed.
    editor.update_in(cx, |e, window, cx| {
        e.state.update(cx, |s, cx| s.replace_and_mark_text_in_range(None, "\"", None, window, cx));
    });
    cx.run_until_parked();
    assert_eq!(text(&editor, cx), "He said \"", "not while composing");
    editor.update_in(cx, |e, window, cx| e.state.update(cx, |s, cx| s.replace_text_in_range(None, "\"", window, cx)));
    cx.run_until_parked();
    assert_eq!(text(&editor, cx), "He said “");
}

#[gpui::test]
fn pastes_are_left_as_they_are(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, "x ");
    cx.update(|_, cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string("\"".into())));
    keys(cx, "ctrl-v");
    assert_eq!(text(&editor, cx), "x \"");
}

#[gpui::test]
fn turned_off_it_changes_nothing(cx: &mut TestAppContext) {
    let config = Config { editor: EditorConfig { autocorrect: false, ..Default::default() }, ..standard() };
    let (editor, cx) = editor_with(cx, config, ProseKind::PlainText, "");
    typing(cx, "\"a--b...\"");
    assert_eq!(text(&editor, cx), "\"a--b...\"");
}

#[gpui::test]
fn in_modal_insert_mode_only(cx: &mut TestAppContext) {
    for preset in [Preset::Vim, Preset::Helix] {
        let config = Config { keymap: KeymapConfig { preset, ..Default::default() }, ..Default::default() };
        let (editor, vcx) = editor_with(cx, config, ProseKind::PlainText, "Go");
        editor.update(vcx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(0..0, cx)));
        vcx.run_until_parked();
        // `r"` in normal mode replaces a character: a command, not typing.
        keys(vcx, "r \"");
        assert_eq!(text(&editor, vcx), "\"o", "{preset:?}");
        keys(vcx, "A");
        typing(vcx, " 'now--'");
        assert_eq!(text(&editor, vcx), "\"o ‘now—’", "{preset:?}");
        keys(vcx, "backspace");
        assert_eq!(text(&editor, vcx), "\"o ‘now—'", "{preset:?}");
    }
}
