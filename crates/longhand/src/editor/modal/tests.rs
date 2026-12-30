//! Modal editing, driven by keystrokes through the real preset keymaps.

use gpui::{Entity, TestAppContext, VisualTestContext};
use gpui_base::input::CursorShape;

use super::super::{SceneEditor, ProseKind};
use super::Mode;
use crate::config::{Config, KeymapConfig, Preset};

fn editor<'a>(cx: &'a mut TestAppContext, preset: Preset, marked: &str) -> (Entity<SceneEditor>, &'a mut VisualTestContext) {
    editor_in(cx, preset, ProseKind::PlainText, marked)
}

fn editor_in<'a>(
    cx: &'a mut TestAppContext,
    preset: Preset,
    kind: ProseKind,
    marked: &str,
) -> (Entity<SceneEditor>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = Config { keymap: KeymapConfig { preset, ..Default::default() }, ..Default::default() };
        crate::app::init_with(config, None, cx);
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(String::new()));
    });
    let at = marked.find('|').expect("a | marks the cursor");
    let text = marked.replacen('|', "", 1);
    let (editor, cx) = cx.add_window_view(|window, cx| SceneEditor::new(&text, kind, window, cx));
    editor.update_in(cx, |editor, window, cx| {
        editor.focus(window, cx);
        editor.state.update(cx, |s, cx| s.set_selected_range(at..at, cx));
    });
    cx.run_until_parked();
    (editor, cx)
}

/// The text with the selection marked: `|x` for a cursor on `x` (normal
/// mode) or between characters (insert mode), `[...]` for a longer one.
fn show(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) -> String {
    editor.read_with(cx, |editor, cx| {
        let text = editor.text(cx);
        if editor.modal.mode == Mode::Insert {
            let at = editor.state.read(cx).cursor();
            return format!("{}|{}", &text[..at], &text[at..]);
        }
        let span = editor.selected_span(cx);
        let one = text[span.clone()].chars().count() <= 1;
        if one {
            format!("{}|{}", &text[..span.start], &text[span.start..])
        } else {
            format!("{}[{}]{}", &text[..span.start], &text[span.clone()], &text[span.end..])
        }
    })
}

fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn mode(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) -> Mode {
    editor.read_with(cx, |editor, _| editor.modal.mode)
}

// ---- Vim ------------------------------------------------------------------

#[gpui::test]
fn vim_starts_in_normal_mode_with_a_block_caret(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Vim, "|The ship.");
    assert_eq!(mode(&editor, cx), Mode::Normal);
    editor.read_with(cx, |e, cx| assert_eq!(e.state.read(cx).cursor_shape(), CursorShape::Block));
    // Keys don't type in normal mode.
    keys(cx, "q z");
    assert_eq!(show(&editor, cx), "|The ship.");

    keys(cx, "i");
    assert_eq!(mode(&editor, cx), Mode::Insert);
    editor.read_with(cx, |e, cx| assert_eq!(e.state.read(cx).cursor_shape(), CursorShape::Bar));
    cx.simulate_input("A ");
    assert_eq!(show(&editor, cx), "A |The ship.");
    keys(cx, "escape");
    assert_eq!(mode(&editor, cx), Mode::Normal);
    assert_eq!(show(&editor, cx), "A| The ship.", "Escape steps back onto the last character typed");
}

#[gpui::test]
fn vim_motions(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Vim, "|The ship came in. It was late.\n\nNext day.");
    keys(cx, "w");
    assert_eq!(show(&editor, cx), "The |ship came in. It was late.\n\nNext day.");
    keys(cx, "2 w");
    assert_eq!(show(&editor, cx), "The ship came |in. It was late.\n\nNext day.");
    keys(cx, "e");
    assert_eq!(show(&editor, cx), "The ship came i|n. It was late.\n\nNext day.");
    keys(cx, "b b");
    assert_eq!(show(&editor, cx), "The ship |came in. It was late.\n\nNext day.");
    keys(cx, ")");
    assert_eq!(show(&editor, cx), "The ship came in. |It was late.\n\nNext day.");
    keys(cx, "$");
    assert_eq!(show(&editor, cx), "The ship came in. It was late|.\n\nNext day.");
    keys(cx, "0");
    assert_eq!(show(&editor, cx), "|The ship came in. It was late.\n\nNext day.");
    keys(cx, "}");
    assert_eq!(show(&editor, cx), "The ship came in. It was late.\n\n|Next day.");
    keys(cx, "g g");
    assert_eq!(show(&editor, cx), "|The ship came in. It was late.\n\nNext day.");
    keys(cx, "f c");
    assert_eq!(show(&editor, cx), "The ship |came in. It was late.\n\nNext day.");
    keys(cx, "l l l");
    assert_eq!(show(&editor, cx), "The ship cam|e in. It was late.\n\nNext day.");
}

#[gpui::test]
fn vim_operators(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Vim, "|The old ship came in.");
    keys(cx, "w d w");
    assert_eq!(show(&editor, cx), "The |ship came in.");
    keys(cx, "u");
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), "The old ship came in.");

    keys(cx, "g g c w");
    assert_eq!(mode(&editor, cx), Mode::Insert);
    assert_eq!(show(&editor, cx), "| old ship came in.", "cw stops at the word's end");
    cx.simulate_input("A");
    keys(cx, "escape");
    assert_eq!(show(&editor, cx), "|A old ship came in.");

    keys(cx, "w d t i");
    assert_eq!(show(&editor, cx), "A |ip came in.", "dt stops before the character");

    keys(cx, "x");
    assert_eq!(show(&editor, cx), "A |p came in.");
    keys(cx, "p");
    assert_eq!(show(&editor, cx), "A p|i came in.", "x then p swaps characters");
}

#[gpui::test]
fn vim_text_objects(cx: &mut TestAppContext) {
    let marked = "One. He said, “Come |here,” and left. Three.\n\nNext.";
    let (editor, cx) = editor(cx, Preset::Vim, marked);
    keys(cx, "d i q");
    assert_eq!(show(&editor, cx), "One. He said, “|” and left. Three.\n\nNext.");
    keys(cx, "u d a s");
    assert_eq!(show(&editor, cx), "One. |Three.\n\nNext.");
    keys(cx, "c i p");
    assert_eq!(show(&editor, cx), "|\n\nNext.");
    assert_eq!(mode(&editor, cx), Mode::Insert);
}

#[gpui::test]
fn vim_lines_and_paste(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Vim, "|One.\nTwo.\nThree.");
    keys(cx, "d d");
    assert_eq!(show(&editor, cx), "|Two.\nThree.");
    keys(cx, "p");
    assert_eq!(show(&editor, cx), "Two.\n|One.\nThree.", "a deleted line pastes as a line");
    keys(cx, "2 d d");
    assert_eq!(show(&editor, cx), "Two|.");
    keys(cx, "o");
    assert_eq!(show(&editor, cx), "Two.\n\n|", "o opens a new paragraph");
}

#[gpui::test]
fn vim_visual_mode(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Vim, "The |ship came in.");
    keys(cx, "v e");
    assert_eq!(mode(&editor, cx), Mode::Select);
    assert_eq!(show(&editor, cx), "The [ship] came in.");
    keys(cx, "w");
    assert_eq!(show(&editor, cx), "The [ship c]ame in.");
    keys(cx, "d");
    assert_eq!(mode(&editor, cx), Mode::Normal);
    assert_eq!(show(&editor, cx), "The |ame in.");
    keys(cx, "v i w");
    assert_eq!(show(&editor, cx), "The [ame] in.");
    keys(cx, "escape");
    assert_eq!(show(&editor, cx), "The am|e in.");
}

#[gpui::test]
fn vim_status_shows_what_is_being_typed(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Vim, "|One two three.");
    keys(cx, "2 d");
    assert_eq!(editor.read_with(cx, |e, cx| e.mode_label(cx)).as_deref(), Some("NORMAL 2d"));
    keys(cx, "w");
    assert_eq!(show(&editor, cx), "|three.");
    assert_eq!(editor.read_with(cx, |e, cx| e.mode_label(cx)).as_deref(), Some("NORMAL"));
}

#[gpui::test]
fn motions_skip_hidden_markers(cx: &mut TestAppContext) {
    let (editor, cx) = editor_in(cx, Preset::Vim, ProseKind::Formatted, "|A *quiet* day.");
    keys(cx, "w");
    assert_eq!(show(&editor, cx), "A *|quiet* day.", "on the q, not on the hidden *");
    keys(cx, "w");
    assert_eq!(show(&editor, cx), "A *quiet* |day.");
    keys(cx, "b e");
    assert_eq!(show(&editor, cx), "A *quie|t* day.");
}

#[gpui::test]
fn vim_delete_keeps_hidden_styles_balanced(cx: &mut TestAppContext) {
    let (editor, cx) = editor_in(cx, Preset::Vim, ProseKind::Formatted, "|A *quiet* day.");
    keys(cx, "w d w");
    assert_eq!(show(&editor, cx), "A |day.");
    keys(cx, "u 0 d w");
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), "*quiet* day.");
}

#[gpui::test]
fn vim_change_across_the_end_of_italics(cx: &mut TestAppContext) {
    let (editor, cx) = editor_in(cx, Preset::Vim, ProseKind::Formatted, "A *quiet |day* today.");
    keys(cx, "c $");
    assert_eq!(show(&editor, cx), "A *quiet* |");
    cx.simulate_input("night.");
    assert_eq!(show(&editor, cx), "A *quiet* night.|");
}

#[gpui::test]
fn helix_delete_keeps_hidden_styles_balanced(cx: &mut TestAppContext) {
    let (editor, cx) = editor_in(cx, Preset::Helix, ProseKind::Formatted, "|A *quiet* day.");
    keys(cx, "w w d");
    assert_eq!(show(&editor, cx), "A |day.");
}

// ---- Helix ----------------------------------------------------------------

#[gpui::test]
fn formatting_keeps_the_inclusive_selection(cx: &mut TestAppContext) {
    for (preset, motion) in [
        (Preset::Vim, "w v e"), (Preset::Helix, "w e"),
        (Preset::Vim, "w e v b"), (Preset::Helix, "w e b"),
        (Preset::Vim, "w v"), (Preset::Helix, "w e ; v"),
    ] {
        let (editor, cx) = editor(cx, preset, "|The café came.");
        keys(cx, motion);
        let selected = |cx: &mut VisualTestContext| editor.read_with(cx, |e, cx| e.text(cx)[e.passage_range(cx)].to_owned());
        let word = selected(cx);
        let expected = match motion {
            "w v" => "c",
            "w e ; v" => "é",
            _ => "café",
        };
        assert_eq!(word, expected, "{preset:?} {motion}");
        for marker in ["*", "**"] {
            if marker == "*" {
                cx.dispatch_action(super::super::ToggleItalic);
            } else {
                cx.dispatch_action(super::super::ToggleBold);
            }
            cx.run_until_parked();
            let text = editor.read_with(cx, |e, cx| e.text(cx).to_string());
            assert_eq!(text, format!("The {} came.", "café".replace(&word, &format!("{marker}{word}{marker}"))));
            assert_eq!(selected(cx), word);
            if marker == "*" {
                cx.dispatch_action(super::super::ToggleItalic);
                cx.run_until_parked();
                assert_eq!(selected(cx), word);
            }
        }
        keys(cx, "escape u");
        assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), "The café came.");
    }
}

#[gpui::test]
fn passages_include_the_head_of_a_helix_motion_but_stop_at_the_end_of_an_input_selection(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Helix, "|The ship.");
    let passage = |cx: &mut VisualTestContext| editor.read_with(cx, |e, cx| e.passage_range(cx));
    assert_eq!(passage(cx), 0..0);
    keys(cx, "e");
    assert_eq!(passage(cx), 0..3);
    keys(cx, ";");
    assert!(passage(cx).is_empty());
    for range in [0..2, 4..5] {
        editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(range.clone(), cx)));
        cx.run_until_parked();
        assert_eq!(passage(cx), range);
    }
}

#[gpui::test]
fn helix_word_motions_select(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Helix, "|The ship came in.");
    keys(cx, "w");
    assert_eq!(show(&editor, cx), "[The ]ship came in.");
    keys(cx, "w");
    assert_eq!(show(&editor, cx), "The [ship ]came in.");
    keys(cx, "e");
    assert_eq!(show(&editor, cx), "The ship [came] in.", "from the space, e starts at the next word");
    keys(cx, "b");
    assert_eq!(show(&editor, cx), "The ship [came] in.");
    keys(cx, "d");
    assert_eq!(show(&editor, cx), "The ship | in.");
    keys(cx, ";");
    assert_eq!(show(&editor, cx), "The ship | in.");
}

#[gpui::test]
fn helix_selects_objects_and_lines(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Helix, "One. Tw|o here.\nLine two.\nLine three.");
    keys(cx, "m i s");
    assert_eq!(show(&editor, cx), "One. [Two here.]\nLine two.\nLine three.");
    keys(cx, "c");
    assert_eq!(mode(&editor, cx), Mode::Insert);
    cx.simulate_input("Two.");
    keys(cx, "escape");
    assert_eq!(mode(&editor, cx), Mode::Normal);

    keys(cx, "x");
    assert_eq!(show(&editor, cx), "[One. Two.\n]Line two.\nLine three.");
    keys(cx, "x");
    assert_eq!(show(&editor, cx), "[One. Two.\nLine two.\n]Line three.");
    keys(cx, "y g e g l p");
    assert_eq!(show(&editor, cx), "One. Two.\nLine two.\nLine three.[One. Two.\nLine two.\n]");
}

#[gpui::test]
fn helix_select_mode_extends(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Helix, "|The ship came in.");
    keys(cx, "v l l");
    assert_eq!(mode(&editor, cx), Mode::Select);
    assert_eq!(show(&editor, cx), "[The] ship came in.");
    keys(cx, "w");
    assert_eq!(show(&editor, cx), "[The s]hip came in.");
    keys(cx, "escape");
    assert_eq!(mode(&editor, cx), Mode::Normal);
    assert_eq!(show(&editor, cx), "[The s]hip came in.", "Helix keeps the selection");
}

#[gpui::test]
fn standard_preset_has_no_modes(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Standard, "|Ship.");
    assert_eq!(mode(&editor, cx), Mode::Insert);
    editor.read_with(cx, |e, cx| assert_eq!(e.mode_label(cx), None));
    keys(cx, "w");
    assert_eq!(show(&editor, cx), "w|Ship.");
}

// ---- Prose keys -----------------------------------------------------------
//
// Line motions go by paragraph (the logical line), not by wrapped row, and
// insert mode's Home, End, Enter and Tab behave as in the Standard keymap
// (`prose_keys`).

/// An indented paragraph that wraps onto several rows, with the cursor in
/// the middle of a later row; and where the paragraph's text ends.
fn wrapped(cx: &mut TestAppContext, preset: Preset) -> (Entity<SceneEditor>, &mut VisualTestContext, String, usize) {
    let text = format!("  {}", super::super::prose_keys::tests::long_paragraph());
    let mid = text.match_indices("nobody").nth(4).unwrap().0;
    let (editor, cx) = editor(cx, preset, &format!("{}|{}", &text[..mid], &text[mid..]));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let top = |at: usize, cx: &mut VisualTestContext| {
        editor.read_with(cx, |e, cx| e.state.read(cx).range_to_bounds(&(at..at)).unwrap().top())
    };
    let end = text.find("\n\n").unwrap();
    assert!(top(0, cx) < top(mid, cx) && top(mid, cx) < top(end, cx), "the cursor is on a middle row");
    (editor, cx, text, mid)
}

fn at(text: &str, offset: usize) -> String {
    format!("{}|{}", &text[..offset], &text[offset..])
}

fn select_at(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext, offset: usize) {
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(offset..offset, cx)));
    cx.run_until_parked();
}

#[gpui::test]
fn vim_line_motions_go_by_paragraph(cx: &mut TestAppContext) {
    let (editor, cx, text, mid) = wrapped(cx, Preset::Vim);
    let end = text.find("\n\n").unwrap();
    keys(cx, "0");
    assert_eq!(show(&editor, cx), at(&text, 0), "0");
    keys(cx, "$");
    assert_eq!(show(&editor, cx), at(&text, end - 1), "$: the paragraph's last character");
    keys(cx, "^");
    assert_eq!(show(&editor, cx), at(&text, 2), "^: past the indentation");
    select_at(&editor, cx, mid);
    keys(cx, "end");
    assert_eq!(show(&editor, cx), at(&text, end - 1), "End in normal mode");
    keys(cx, "home");
    assert_eq!(show(&editor, cx), at(&text, 0), "Home in normal mode");

    select_at(&editor, cx, mid);
    keys(cx, "A");
    assert_eq!(show(&editor, cx), at(&text, end), "A appends at the paragraph's end");
    keys(cx, "escape");
    select_at(&editor, cx, mid);
    keys(cx, "I");
    assert_eq!(show(&editor, cx), at(&text, 2), "I inserts at its first non-blank");
}

#[gpui::test]
fn vim_insert_mode_keys_are_prose_keys(cx: &mut TestAppContext) {
    let (editor, cx, text, mid) = wrapped(cx, Preset::Vim);
    let end = text.find("\n\n").unwrap();
    keys(cx, "i");
    assert_eq!(mode(&editor, cx), Mode::Insert);
    keys(cx, "home");
    assert_eq!(show(&editor, cx), at(&text, 0));
    keys(cx, "end");
    assert_eq!(show(&editor, cx), at(&text, end));
    select_at(&editor, cx, mid);
    keys(cx, "enter tab");
    assert_eq!(show(&editor, cx), format!("{}\n|{}", &text[..mid], &text[mid..]), "no indentation, Tab does nothing");
}

#[gpui::test]
fn helix_line_motions_go_by_paragraph(cx: &mut TestAppContext) {
    let (editor, cx, text, mid) = wrapped(cx, Preset::Helix);
    let end = text.find("\n\n").unwrap();
    keys(cx, "g h");
    assert_eq!(show(&editor, cx), at(&text, 0), "gh");
    keys(cx, "g l");
    assert_eq!(show(&editor, cx), at(&text, end - 1), "gl: the paragraph's last character");
    keys(cx, "g s");
    assert_eq!(show(&editor, cx), at(&text, 2), "gs: past the indentation");
    select_at(&editor, cx, mid);
    keys(cx, "home");
    assert_eq!(show(&editor, cx), at(&text, 0), "Home in normal mode");

    select_at(&editor, cx, mid);
    keys(cx, "A");
    assert_eq!(show(&editor, cx), at(&text, end), "A appends at the paragraph's end");
    keys(cx, "escape");
    select_at(&editor, cx, mid);
    keys(cx, "I");
    assert_eq!(show(&editor, cx), at(&text, 2), "I inserts at its first non-blank");
}

#[gpui::test]
fn helix_insert_mode_keys_are_prose_keys(cx: &mut TestAppContext) {
    let (editor, cx, text, mid) = wrapped(cx, Preset::Helix);
    let end = text.find("\n\n").unwrap();
    keys(cx, "i");
    assert_eq!(mode(&editor, cx), Mode::Insert);
    keys(cx, "end");
    assert_eq!(show(&editor, cx), at(&text, end));
    keys(cx, "home");
    assert_eq!(show(&editor, cx), at(&text, 0));
    select_at(&editor, cx, mid);
    keys(cx, "enter tab");
    assert_eq!(show(&editor, cx), format!("{}\n|{}", &text[..mid], &text[mid..]), "no indentation, Tab does nothing");
}
