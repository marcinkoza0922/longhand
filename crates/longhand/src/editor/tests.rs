//! The editor on GPUI Kit's code-editor mode: tokens, marks and spacing.

mod timings;
mod undo_sequences;
mod review;

use gpui::{Bounds, Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px};

use super::marks::{Mark, MarkKind, MarkLayer};
use super::{SceneEditor, ProseKind};
use crate::config::{Config, KeymapConfig, Preset};

fn editor<'a>(cx: &'a mut TestAppContext, kind: ProseKind, text: &str) -> (Entity<SceneEditor>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = Config { keymap: KeymapConfig { preset: Preset::Standard, ..Default::default() }, ..Default::default() };
        crate::app::init_with(config, None, cx);
    });
    let (editor, cx) = cx.add_window_view(|window, cx| SceneEditor::new(text, kind, window, cx));
    editor.update_in(cx, |editor, window, cx| editor.focus(window, cx));
    cx.run_until_parked();
    (editor, cx)
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn cursor(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) -> usize {
    editor.read_with(cx, |e, cx| e.cursor(cx))
}

fn mark(range: std::ops::Range<usize>, kind: MarkKind) -> Mark {
    Mark { range, kind }
}

const TEXT: &str = "The ship came in on the evening tide, and nobody was waiting.\n\nShe did not ask which Hale he meant.\n";

#[gpui::test]
fn marks_get_a_gutter_icon_per_row(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, ProseKind::PlainText, TEXT);
    let second = TEXT.find("She").unwrap();
    editor.update(cx, |e, cx| {
        e.set_marks(MarkLayer::Annotations, vec![mark(4..8, MarkKind::Comment), mark(second..second + 3, MarkKind::Closed)], cx);
        e.set_marks(MarkLayer::Diagnostics, vec![mark(24..31, MarkKind::Spelling)], cx);
    });
    draw(cx);
    let painted = editor.read_with(cx, |e, _| e.painted_marks());
    assert_eq!(painted.iter().map(|(_, at)| *at).collect::<Vec<_>>(), vec![4, second], "{painted:?}");
}

#[gpui::test]
fn marks_show_beside_hidden_markers(cx: &mut TestAppContext) {
    let text = "Intro line.\n\nThe ship came in on the evening tide, and *nobody* was waiting. Mara stood on the quay.\n\nShe did not ask which Hale he meant.\n";
    let (editor, cx) = editor(cx, ProseKind::Formatted, text);
    let on = text.find("on the").unwrap();
    let she = text.find("Hale").unwrap();
    editor.update(cx, |e, cx| e.set_marks(MarkLayer::Annotations, vec![mark(on..on + 2, MarkKind::Comment), mark(she..she + 4, MarkKind::Suggestion)], cx));
    draw(cx);
    let tokens = editor.read_with(cx, |e, cx| e.state.read(cx).tokens().len());
    assert!(tokens > 0, "markers are hidden");
    let painted = editor.read_with(cx, |e, _| e.painted_marks());
    assert_eq!(painted.iter().map(|(_, at)| *at).collect::<Vec<_>>(), vec![on, she], "{painted:?}");
}

#[gpui::test]
fn clicking_a_gutter_icon_moves_the_cursor_to_the_mark(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, ProseKind::Formatted, TEXT);
    let second = TEXT.find("Hale").unwrap();
    editor.update(cx, |e, cx| e.set_marks(MarkLayer::Diagnostics, vec![mark(second..second + 4, MarkKind::Grammar)], cx));
    draw(cx);
    let (bounds, at) = editor.read_with(cx, |e, _| e.painted_marks())[0];
    assert_eq!(at, second);
    // The gutter sits left of the text, outside it.
    let text = editor.read_with(cx, |e, cx| e.state.read(cx).range_to_bounds(&(second..second + 1))).unwrap();
    assert!(bounds.right() <= editor.read_with(cx, |e, cx| e.state.read(cx).range_to_bounds(&(0..0))).unwrap().left());
    assert!(bounds.top() < text.bottom() && text.top() < bounds.bottom(), "beside the mark's row");
    assert_eq!(cursor(&editor, cx), 0);
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(cursor(&editor, cx), second);
}

#[gpui::test]
fn marks_on_one_row_collapse_into_one_icon(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, ProseKind::PlainText, TEXT);
    editor.update(cx, |e, cx| {
        e.set_marks(MarkLayer::Diagnostics, vec![mark(9..13, MarkKind::Spelling), mark(14..16, MarkKind::Grammar)], cx);
        e.set_marks(MarkLayer::Annotations, vec![mark(20..24, MarkKind::Closed)], cx);
    });
    draw(cx);
    let painted = editor.read_with(cx, |e, _| e.painted_marks());
    assert_eq!(painted.len(), 1, "{painted:?}");
    assert_eq!(painted[0].1, 14, "a click goes to the highlighted grammar issue");
    assert_eq!(editor.read_with(cx, |e, _| e.marks().len()), 3);
    // Setting a layer again replaces it.
    editor.update(cx, |e, cx| e.set_marks(MarkLayer::Diagnostics, Vec::new(), cx));
    assert_eq!(editor.read_with(cx, |e, _| e.marks()), vec![mark(20..24, MarkKind::Closed)]);
}

#[gpui::test]
fn clicking_a_ruler_tick_moves_the_cursor_to_the_mark(cx: &mut TestAppContext) {
    let long: String = (0..80).map(|i| format!("Paragraph {i} of the scene, long enough to read.\n\n")).collect();
    let (editor, cx) = editor(cx, ProseKind::Formatted, &long);
    let target = long.find("Paragraph 60").unwrap();
    editor.update(cx, |e, cx| e.set_marks(MarkLayer::Annotations, vec![mark(target..target + 9, MarkKind::Comment)], cx));
    draw(cx);
    let tick = cx.debug_bounds("ruler-tick-0").unwrap();
    assert!(cx.debug_bounds("ruler-tick-1").is_none());
    cx.simulate_click(tick.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(cursor(&editor, cx), target);
}

fn line_of(text: &str, offset: usize) -> usize {
    text[..offset].matches('\n').count()
}

#[gpui::test]
fn tokens_hide_markers_in_editor_mode(cx: &mut TestAppContext) {
    let text = "A *bold* move.\n\n***\n\n> Quoted.[^1]\n\n[^1]: A note.\n";
    let (editor, cx) = editor(cx, ProseKind::Formatted, text);
    draw(cx);
    let tokens: Vec<String> =
        editor.read_with(cx, |e, cx| e.state.read(cx).tokens().iter().map(|t| text[t.range()].to_string()).collect());
    assert_eq!(tokens, ["*", "*", "***", "> ", "[^1]"]);
    // The cursor steps over a hidden marker in one keypress.
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(2..2, cx)));
    cx.simulate_keystrokes("right");
    cx.run_until_parked();
    assert_eq!(cursor(&editor, cx), 3, "past the hidden `*`");
}

#[gpui::test]
fn formatting_is_one_undo_step_in_editor_mode(cx: &mut TestAppContext) {
    let text = "A bold move.\n";
    let (editor, cx) = editor(cx, ProseKind::Formatted, text);
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(2..6, cx)));
    cx.dispatch_action(super::ToggleBold);
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), "A **bold** move.\n");
    assert_eq!(editor.read_with(cx, |e, cx| e.state.read(cx).tokens().len()), 2, "the new markers are hidden");
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), text);
}

#[gpui::test]
fn the_cursor_moves_through_spaced_lines(cx: &mut TestAppContext) {
    let text = "One line.\n***\nTwo lines.\n\nThree.\n";
    let (editor, cx) = editor(cx, ProseKind::Formatted, text);
    draw(cx);
    let spacers = editor.read_with(cx, |e, _| e.spacing.get().len());
    assert_eq!(spacers, 2, "space above and below the scene break");
    let mut lines = vec![line_of(text, cursor(&editor, cx))];
    for _ in 0..4 {
        cx.simulate_keystrokes("down");
        cx.run_until_parked();
        lines.push(line_of(text, cursor(&editor, cx)));
    }
    assert_eq!(lines, [0, 1, 2, 3, 4], "down stops on the scene break and the blank line");
    for _ in 0..4 {
        cx.simulate_keystrokes("up");
        cx.run_until_parked();
    }
    assert_eq!(line_of(text, cursor(&editor, cx)), 0);
    // Typing on the blank line works.
    let blank = text.find("\n\n").unwrap() + 1;
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(blank..blank, cx)));
    cx.simulate_input("New.");
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), "One line.\n***\nTwo lines.\nNew.\nThree.\n");
}

// ---- Paragraph spacing: rows of different heights ----------------------

const SPACED: &str = "One line of the scene.\n\nTwo.\n\nThree, the last.\n";

fn line_height(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) -> f32 {
    editor.read_with(cx, |e, cx| f32::from(e.state.read(cx).line_height().unwrap()))
}

/// The bounds of a buffer line's rows, as last painted.
fn line_bounds(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext, line: usize) -> Bounds<Pixels> {
    editor.read_with(cx, |e, cx| e.state.read(cx).row_bounds(line)).unwrap_or_else(|| panic!("line {line} is laid out"))
}

/// The active caret, in window coordinates.
fn caret(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    editor.read_with(cx, |e, cx| e.state.read(cx).prepaint_caret_geometry().unwrap().cursor_bounds())
}

/// Where the text of a line starts, a little inside it, in window coordinates.
fn text_left(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) -> Pixels {
    editor.read_with(cx, |e, cx| e.state.read(cx).range_to_bounds(&(0..0))).unwrap().left()
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

#[gpui::test]
fn blank_lines_between_paragraphs_are_short_rows(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, ProseKind::Formatted, SPACED);
    draw(cx);
    let lh = line_height(&editor, cx);
    let heights = editor.read_with(cx, |e, _| e.spacing.heights());
    assert_eq!(heights.iter().map(|h| (h.line(), h.height())).collect::<Vec<_>>(), [(1, 0.5), (3, 0.5)]);
    let rows: Vec<_> = (0..5).map(|line| line_bounds(&editor, cx, line)).collect();
    let tall: Vec<f32> = rows.iter().map(|b| f32::from(b.size.height) / lh).collect();
    assert_eq!(tall, [1., 0.5, 1., 0.5, 1.], "{rows:?}");
    for pair in rows.windows(2) {
        assert!(close(f32::from(pair[0].bottom()), f32::from(pair[1].top())), "rows follow each other: {pair:?}");
    }
    // The display map's row <-> y, in line heights.
    editor.read_with(cx, |e, cx| {
        let map = e.state.read(cx).display_map();
        assert_eq!((0..6).map(|row| map.display_row_top(row)).collect::<Vec<_>>(), [0., 1., 1.5, 2.5, 3., 4.]);
        assert_eq!(map.display_row_height(1), 0.5);
        let at = |y: f64| map.display_row_at_y(y);
        assert_eq!([at(0.9), at(1.0), at(1.4), at(1.5), at(2.6), at(3.2), at(99.)], [0, 1, 1, 2, 3, 4, 5]);
    });
}

#[gpui::test]
fn typing_on_a_short_row_makes_it_a_paragraph(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, ProseKind::Formatted, SPACED);
    let blank = SPACED.find("\n\n").unwrap() + 1;
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(blank..blank, cx)));
    draw(cx);
    let lh = line_height(&editor, cx);
    assert!(close(f32::from(line_bounds(&editor, cx, 1).size.height), lh / 2.));
    // The caret fits the short row.
    let (row, at) = (line_bounds(&editor, cx, 1), caret(&editor, cx));
    assert!(at.top() >= row.top() && at.bottom() <= row.bottom(), "{at:?} in {row:?}");
    cx.simulate_input("Between.");
    draw(cx);
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), "One line of the scene.\nBetween.\nTwo.\n\nThree, the last.\n");
    assert!(close(f32::from(line_bounds(&editor, cx, 1).size.height), lh));
    assert!(close(f32::from(caret(&editor, cx).size.height), 0.85 * lh));
    // Deleting it again makes it a blank line between paragraphs, short again.
    for _ in 0.."Between.".len() {
        cx.simulate_keystrokes("backspace");
    }
    draw(cx);
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), SPACED);
    assert!(close(f32::from(line_bounds(&editor, cx, 1).size.height), lh / 2.));
}

#[gpui::test]
fn the_cursor_moves_through_short_rows(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, ProseKind::Formatted, SPACED);
    draw(cx);
    let mut lines = vec![line_of(SPACED, cursor(&editor, cx))];
    for _ in 0..4 {
        cx.simulate_keystrokes("down");
        draw(cx);
        let line = line_of(SPACED, cursor(&editor, cx));
        let (row, at) = (line_bounds(&editor, cx, line), caret(&editor, cx));
        assert!(at.top() >= row.top() && at.bottom() <= row.bottom(), "line {line}: caret {at:?} in {row:?}");
        lines.push(line);
    }
    assert_eq!(lines, [0, 1, 2, 3, 4], "down stops on every blank line");
    for _ in 0..4 {
        cx.simulate_keystrokes("up");
    }
    assert_eq!(line_of(SPACED, cursor(&editor, cx)), 0);
}

#[gpui::test]
fn clicks_land_on_and_beside_a_short_row(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, ProseKind::Formatted, SPACED);
    draw(cx);
    let blank = SPACED.find("\n\n").unwrap() + 1;
    let two = SPACED.find("Two").unwrap();
    let row = line_bounds(&editor, cx, 1);
    let x = text_left(&editor, cx) + px(30.);
    let click = |cx: &mut VisualTestContext, at: Point<Pixels>| {
        cx.simulate_click(at, Modifiers::none());
        cx.run_until_parked();
        draw(cx);
        cursor(&editor, cx)
    };
    assert_eq!(click(cx, point(x, row.center().y)), blank, "on the short row");
    assert_eq!(click(cx, point(x + px(300.), row.top() + px(1.))), blank, "past its end");
    assert_eq!(line_of(SPACED, click(cx, point(x, row.top() - px(2.)))), 0, "just above it");
    assert_eq!(line_of(SPACED, click(cx, point(x, row.bottom() + px(2.)))), 2, "just below it");
    let left = text_left(&editor, cx);
    assert_eq!(click(cx, point(left, row.bottom() + px(2.))), two);
}

#[gpui::test]
fn dragging_selects_onto_and_across_short_rows(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, ProseKind::Formatted, SPACED);
    draw(cx);
    let left = text_left(&editor, cx);
    let start = point(left + px(1.), line_bounds(&editor, cx, 0).center().y);
    let drag = |cx: &mut VisualTestContext, to: Point<Pixels>| {
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        draw(cx);
        editor.read_with(cx, |e, cx| e.state.read(cx).selected_range())
    };
    let blank = SPACED.rfind("\n\n").unwrap() + 1;
    let to = point(left + px(200.), line_bounds(&editor, cx, 3).center().y);
    let onto = drag(cx, to);
    assert_eq!(onto, 0..blank, "onto the second short row");
    let three = SPACED.find("Three").unwrap();
    let to = point(left, line_bounds(&editor, cx, 4).center().y);
    let across = drag(cx, to);
    assert_eq!(across, 0..three, "across both, to the start of the last line");
}

/// `n` paragraphs, each followed by a blank line.
fn paragraphs(n: usize) -> String {
    (0..n).map(|i| format!("Paragraph {i} of the scene, long enough to read.\n\n")).collect()
}

#[gpui::test]
fn short_rows_shorten_the_scroll_height(cx: &mut TestAppContext) {
    let long = paragraphs(80);
    let (editor, cx) = editor(cx, ProseKind::Formatted, &long);
    draw(cx);
    let lh = f64::from(line_height(&editor, cx));
    let height = |cx: &mut VisualTestContext| editor.read_with(cx, |e, cx| e.state.read(cx).content_height_f64());
    let short = height(cx);
    cx.update(|_, cx| cx.global_mut::<Config>().prose.paragraph_spacing = 1.);
    draw(cx);
    let full = height(cx);
    // The blank line after each paragraph but the last is half a row.
    assert!((full - short - 79. * 0.5 * lh).abs() < 0.5, "{full} - {short}, line height {lh}");
}

#[gpui::test]
fn revealing_the_cursor_counts_short_rows(cx: &mut TestAppContext) {
    let long = paragraphs(80);
    let (editor, cx) = editor(cx, ProseKind::Formatted, &long);
    draw(cx);
    let visible = |editor: &Entity<SceneEditor>, cx: &mut VisualTestContext| {
        let viewport = editor.read_with(cx, |e, cx| e.state.read(cx).prepaint_caret_geometry().unwrap().input_bounds());
        let at = caret(editor, cx);
        at.top() >= viewport.top() && at.bottom() <= viewport.bottom()
    };
    for target in ["Paragraph 79", "Paragraph 40", "Paragraph 3"] {
        let offset = long.find(target).unwrap();
        editor.update_in(cx, |e, window, cx| e.set_cursor(offset, window, cx));
        draw(cx);
        draw(cx);
        assert_eq!(cursor(&editor, cx), offset);
        assert!(visible(&editor, cx), "{target}: caret {:?}", caret(&editor, cx));
    }
    // The blank line after the last paragraph but one, a short row, near the end.
    let blank = long.find("Paragraph 79").unwrap() - 1;
    editor.update_in(cx, |e, window, cx| e.set_cursor(blank, window, cx));
    draw(cx);
    draw(cx);
    assert!(visible(&editor, cx), "the short row: caret {:?}", caret(&editor, cx));
    // Paging down and up keeps the caret on screen.
    editor.update_in(cx, |e, window, cx| e.set_cursor(0, window, cx));
    draw(cx);
    for keys in ["pagedown", "pagedown", "pageup"] {
        cx.simulate_keystrokes(keys);
        draw(cx);
        draw(cx);
        assert!(visible(&editor, cx), "after {keys}: caret {:?}", caret(&editor, cx));
    }
    assert!(cursor(&editor, cx) > 0);
}

#[gpui::test]
fn gutter_icons_line_up_below_short_rows(cx: &mut TestAppContext) {
    let text = paragraphs(6);
    let (editor, cx) = editor(cx, ProseKind::Formatted, &text);
    let targets: Vec<usize> = ["Paragraph 1", "Paragraph 5"].iter().map(|t| text.find(t).unwrap()).collect();
    editor.update(cx, |e, cx| {
        e.set_marks(MarkLayer::Annotations, targets.iter().map(|&t| mark(t..t + 9, MarkKind::Comment)).collect(), cx)
    });
    draw(cx);
    let painted = editor.read_with(cx, |e, _| e.painted_marks());
    assert_eq!(painted.iter().map(|(_, at)| *at).collect::<Vec<_>>(), targets);
    for ((icon, at), line) in painted.iter().zip([2, 10]) {
        assert_eq!(line_of(&text, *at), line);
        let row = line_bounds(&editor, cx, line);
        assert!(close(f32::from(icon.center().y), f32::from(row.center().y)), "{icon:?} beside {row:?}");
    }
}

#[gpui::test]
fn ruler_ticks_stand_where_their_rows_are(cx: &mut TestAppContext) {
    // Lines without blank lines between them, then paragraphs with them, so
    // short rows change where the ticks go.
    let lines: String = (0..40).map(|i| format!("Line {i} of a letter.\n")).collect();
    let text = format!("{lines}\n{}", paragraphs(60));
    let (editor, cx) = editor(cx, ProseKind::Formatted, &text);
    let targets: Vec<usize> =
        ["Line 5 ", "Line 39", "Paragraph 59"].iter().map(|t| text.find(t).unwrap()).collect();
    editor.update(cx, |e, cx| {
        e.set_marks(MarkLayer::Annotations, targets.iter().map(|&t| mark(t..t + 4, MarkKind::Comment)).collect(), cx)
    });
    draw(cx);
    let ticks = ["ruler-tick-0", "ruler-tick-1", "ruler-tick-2"].map(|name| cx.debug_bounds(name).unwrap());
    assert!(cx.debug_bounds("ruler-tick-3").is_none());
    let ys = ticks.map(|b| f64::from(f32::from(b.center().y)));
    let tops: Vec<f64> = editor.read_with(cx, |e, cx| {
        let map = e.state.read(cx).display_map();
        targets.iter().map(|&t| map.display_row_top(map.offset_to_display_row(t, false))).collect()
    });
    let rows: Vec<f64> = targets.iter().map(|&t| line_of(&text, t) as f64).collect();
    let ratio = |v: &[f64]| (v[1] - v[0]) / (v[2] - v[0]);
    assert!((ratio(&tops) - ratio(&rows)).abs() > 0.05, "short rows move the ticks: {tops:?} {rows:?}");
    assert!((ratio(&ys) - ratio(&tops)).abs() < 0.01, "ticks {ys:?}, row tops {tops:?}");
}

#[gpui::test]
fn draft_mixed_rows_wrap_hit_test_and_scroll(cx: &mut TestAppContext) {
    let t = format!(
        "A [tall word]{{.run size=38 font=Missing+Face}} then more.\n\n{}\n\nThe end.",
        "[Wide letters and words]{.run size=26} ".repeat(45)
    );
    let (editor, cx) = editor(cx, ProseKind::Formatted, &t);
    draw(cx);
    let row = line_bounds(&editor, cx, 0);
    assert!(f32::from(row.size.height) > line_height(&editor, cx) * 1.8);
    let bounds = |cx: &mut VisualTestContext, at| {
        editor.read_with(cx, |e, cx| e.state.read(cx).range_to_bounds(&(at..at))).unwrap()
    };
    let a = bounds(cx, 3).center();
    let b = bounds(cx, 7).center();
    cx.simulate_mouse_down(a, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(b, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(b, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(editor.read_with(cx, |e, cx| e.state.read(cx).selected_range()), 3..7);
    cx.simulate_keystrokes("right down");
    draw(cx);
    assert!(caret(&editor, cx).top() >= row.bottom() - px(1.));
    assert!(editor.read_with(cx, |e, cx| e.state.read(cx).display_map().wrap_row_count()) > 10);
    editor.update_in(cx, |e, w, cx| e.set_cursor(t.len(), w, cx));
    draw(cx);
    assert!(caret(&editor, cx).top() >= px(0.));
    assert_eq!(cursor(&editor, cx), t.len());
}

#[gpui::test]
fn shifted_draft_runs_wrap_like_a_fresh_layout(cx: &mut TestAppContext) {
    let text = format!(
        "Lead.\n\n{}\n\nMiddle.\n\n[{}]{{.run size=31}}\n\nEnd.",
        "[Wide letters and words]{.run size=26} ".repeat(20),
        "è".repeat(300)
    );
    let (editor, cx) = editor(cx, ProseKind::Formatted, &text);
    let rows = |cx: &mut VisualTestContext| {
        draw(cx);
        editor.read_with(cx, |e, cx| {
            let map = e.state.read(cx).display_map();
            e.text.char_indices().map(|(i, _)| map.offset_to_display_row(i, false)).collect::<Vec<_>>()
        })
    };
    let check = |cx: &mut VisualTestContext| {
        let incremental = rows(cx);
        editor.update(cx, |e, cx| {
            e.state.update(cx, |state, cx| state.set_rich_runs(Vec::new(), cx));
            e.sync_spacing(cx);
        });
        assert_eq!(rows(cx), incremental);
    };
    let initial = rows(cx);
    editor.update_in(cx, |e, w, cx| e.set_cursor(1, w, cx));
    cx.simulate_input("é");
    check(cx);
    let current = editor.read_with(cx, |e, cx| e.text(cx));
    let first = current.find("Wide").unwrap();
    let middle = current.find("Middle").unwrap();
    editor.update_in(cx, |e, w, cx| {
        e.state.update(cx, |state, cx| {
            state.replace_ranges(&[(first..first + 4, "Narrower".into()), (middle..middle + 6, "One\n\nTwo".into())], w, cx);
        });
    });
    cx.run_until_parked();
    assert!(editor.read_with(cx, |e, cx| e.text(cx)).contains("One\n\nTwo"));
    check(cx);
    cx.simulate_keystrokes("ctrl-z ctrl-z");
    assert_eq!(rows(cx), initial);
}
