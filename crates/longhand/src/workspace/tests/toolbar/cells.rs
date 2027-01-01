//! Exercise scene block insertion and visible paragraph geometry through the editor.
use super::*;
use longhand_core::num::LossyFrom as _;

#[gpui::test]
fn quote_indents_hard_breaks_and_wrapped_rows(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    let text = format!("Before.\n\n{}\\\nLast line.\n\nAfter.", "Letter from Mara. ".repeat(12));
    cx.simulate_input(&text);
    let at = text.find("Mara").unwrap();
    select(&ws, at..at, cx);
    cx.dispatch_action(crate::editor::ToggleQuote);
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let quoted = editor_text(&ws, cx);
    assert!(quoted.starts_with("Before.\n\n> Letter"), "{quoted}");
    ws.read_with(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap().read(cx);
        let state = editor.state().read(cx);
        let bounds = |at| state.range_to_bounds(&(at..at)).unwrap();
        let first = bounds(quoted.find("Letter").unwrap());
        let hard = bounds(quoted.find("Last line").unwrap());
        let after = bounds(quoted.find("After").unwrap());
        assert!(first.left() > after.left() + px(10.));
        assert!(hard.left() > after.left() + px(10.));
        assert!(hard.top() > first.top());
        let wrapped = quoted.match_indices("Letter").map(|(i, _)| bounds(i))
            .find(|b| b.top() > first.top()).unwrap();
        assert!(wrapped.left() > after.left() + px(10.));
    });
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(editor_text(&ws, cx), text);
}

#[gpui::test]
fn grid_cells_are_editable_and_aligned(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    cx.dispatch_action(crate::editor::InsertGrid);
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let text = editor_text(&ws, cx);
    assert_eq!(longhand_core::cells::ranges(&text).len(), 4, "{text}");
    cx.simulate_input("Mara");
    cx.simulate_keystrokes("tab");
    cx.simulate_input("Port");
    cx.run_until_parked();
    let text = editor_text(&ws, cx);
    assert!(text.contains("Mara⟫⟪Port"), "{text}");
    cx.update(|w, cx| w.draw(cx).clear(cx));
    ws.read_with(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap().read(cx);
        let state = editor.state().read(cx);
        let left = |at| state.range_to_bounds(&(at..at)).unwrap().left();
        assert!(left(text.find("Port").unwrap()) > left(text.find("Mara").unwrap()) + px(60.));
    });
    cx.simulate_keystrokes("ctrl-z ctrl-z ctrl-z");
    cx.run_until_parked();
    assert_eq!(editor_text(&ws, cx), "");
}

#[gpui::test]
fn a_wrapped_table_cell_keeps_its_neighbors_at_the_top(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    cx.dispatch_action(crate::editor::InsertTable);
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_input(&"Harbour ".repeat(12));
    cx.simulate_keystrokes("tab");
    cx.simulate_input("1905");
    cx.simulate_keystrokes("tab");
    cx.simulate_input("Station");
    cx.run_until_parked();
    let text = editor_text(&ws, cx);
    cx.update(|w, cx| w.draw(cx).clear(cx));
    ws.read_with(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap().read(cx);
        let state = editor.state().read(cx);
        let bounds = |at| state.range_to_bounds(&(at..at)).unwrap();
        let first = bounds(text.find("Harbour").unwrap());
        let last = bounds(text.rfind("Harbour").unwrap());
        let year = bounds(text.find("1905").unwrap());
        let next = bounds(text.find("Station").unwrap());
        assert!(last.top() > first.top());
        assert_eq!(year.top(), first.top());
        assert!(year.left() > first.left() + px(60.));
        assert_eq!(next.top(), last.bottom());
    });
}

// docs/spec/editor.md#edit-028. The display map and the painted rows
// must both count the tallest cell, even when several columns wrap.
#[gpui::test]
fn wrapped_cells_share_lines_after_reflow(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup_with_root(cx);
    let long = "Harbour ".repeat(12);
    let short = "Station ".repeat(7);
    let text = format!(
        "⟪table:3⟫A⟫⟪{long}⟫⟪{short}⟪/⟫\n\
         ⟪table:3⟫{long}⟫⟪{short}⟫⟪⟪/⟫\n\
         ⟪table:3⟫{short}⟫⟪B⟫⟪{long}⟪/⟫\n\n\
         ⟪grid:2⟫{long}⟫⟪{short}⟪/⟫\n\
         ⟪grid:2⟫C⟫⟪D⟪/⟫\n\nAfter."
    );
    ws.update_in(cx, |ws, window, cx| {
        let editor = ws.document_editor().unwrap().clone();
        editor.update(cx, |editor, cx| {
            editor.state().update(cx, |state, cx| state.replace_all(text.clone(), window, cx));
        });
    });
    let mut previous = None;
    for width in [1600., 1040.] {
        cx.simulate_resize(size(px(width), px(1100.)));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(editor_text(&ws, cx), text);
        let rows = ws.read_with(cx, |ws, cx| {
            let editor = ws.annotated_editor(cx).unwrap().read(cx);
            let state = editor.state().read(cx);
            let bounds = |at| state.range_to_bounds(&(at..at)).unwrap();
            let mut rows = 0;
            let mut start = 0;
            for (row, line) in text.lines().enumerate() {
                let first = bounds(start);
                let first_display = state.display_map().buffer_line_to_display_row(row);
                let mut bottom = first.bottom();
                let mut left = None;
                for cell in longhand_core::cells::ranges(line) {
                    let head = bounds(start + cell.start);
                    assert_eq!(head.top(), first.top());
                    assert!(left.is_none_or(|x| head.left() > x));
                    left = Some(head.left());
                    for at in cell {
                        let caret = bounds(start + at);
                        let display = state.display_map().offset_to_display_row(start + at, false);
                        let local = usize::lossy_from(((caret.top() - first.top()) / first.size.height).round());
                        assert_eq!(display, first_display + local);
                        bottom = bottom.max(caret.bottom());
                    }
                }
                let count = usize::lossy_from(((bottom - first.top()) / first.size.height).round());
                assert_eq!(state.display_map().visible_wrap_row_count_for_buffer_line(row), count);
                rows += count;
                start += line.len() + 1;
                if start < text.len() {
                    assert_eq!(bounds(start).top(), bottom);
                }
            }
            assert_eq!(state.display_map().wrap_row_count(), rows);
            rows
        });
        assert!(previous.is_none_or(|n| rows > n));
        previous = Some(rows);
    }

    let at = text.rfind("Harbour").unwrap();
    let (target, top) = ws.read_with(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap().read(cx);
        let state = editor.state().read(cx);
        let bounds = |at| state.range_to_bounds(&(at..at)).unwrap();
        let target = bounds(at + 1);
        let top = bounds(text.rfind("⟪table:3⟫").unwrap()).top();
        assert!(target.top() > top);
        (target, top)
    });
    cx.simulate_click(target.center(), Modifiers::none());
    cx.run_until_parked();
    let cursor = |cx: &mut VisualTestContext| ws.read_with(cx, |ws, cx| {
        ws.annotated_editor(cx).unwrap().read(cx).cursor(cx)
    });
    assert_eq!(cursor(cx), at + 1);
    cx.simulate_keystrokes("up");
    cx.run_until_parked();
    let up = cursor(cx);
    ws.read_with(cx, |ws, cx| {
        let editor = ws.annotated_editor(cx).unwrap().read(cx);
        let state = editor.state().read(cx);
        let bounds = state.range_to_bounds(&(up..up)).unwrap();
        assert_eq!(bounds.bottom(), target.top());
        assert!(bounds.top() >= top);
    });
    cx.simulate_keystrokes("down");
    cx.run_until_parked();
    assert_eq!(cursor(cx), at + 1);
    cx.simulate_input("!");
    cx.run_until_parked();
    let mut edited = text.clone();
    edited.insert(at + 1, '!');
    assert_eq!(editor_text(&ws, cx), edited);
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(editor_text(&ws, cx), text);
}
