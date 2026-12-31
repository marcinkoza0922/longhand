//! Exercise scene block insertion and visible paragraph geometry through the editor.
use super::*;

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
        assert!(next.top() > last.top());
    });
}
