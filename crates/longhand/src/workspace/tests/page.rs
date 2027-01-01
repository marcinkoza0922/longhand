//! The heading shares scene metadata with the inspector and scrolls with the prose.

use gpui::{Modifiers, TestAppContext, VisualTestContext, px};

use super::{AUTOSAVE_DELAY, editor_text, setup};

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn the_title_edits_metadata_and_enter_goes_to_the_prose(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    cx.simulate_keystrokes("ctrl-alt-i");
    draw(cx);
    let title = cx.debug_bounds("scene-title").expect("a title on an empty scene");
    let first =
        ws.read_with(cx, |ws, cx| ws.document_editor().unwrap().read(cx).state().read(cx).range_to_bounds(&(0..0)).unwrap());
    assert!(title.bottom() < first.top() && title.size.width > px(100.), "{title:?} {first:?}");
    cx.simulate_click(title.center(), Modifiers::none());
    cx.simulate_input("The harbour");
    draw(cx);
    assert_eq!(editor_text(&ws, cx), "");
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.inspector.read(cx).document_meta().unwrap().title, "The harbour");
    });
    cx.simulate_keystrokes("enter");
    cx.simulate_input("A gull called.");
    draw(cx);
    assert_eq!(editor_text(&ws, cx), "A gull called.");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    draw(cx);
    let saved = longhand_core::Project::open(root).unwrap();
    let scene = saved.document(&longhand_core::Slug::new("untitled-scene").unwrap()).unwrap();
    assert_eq!(scene.meta().title, "The harbour");
    assert_eq!(scene.prose(), "A gull called.");
}

#[gpui::test]
fn the_heading_moves_with_the_first_line_and_focus_mode_takes_it_away(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup(cx);
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("A paragraph.\n\n".repeat(80)));
    cx.simulate_keystrokes("ctrl-v");
    assert_eq!(editor_text(&ws, cx), "A paragraph.\n\n".repeat(80));
    ws.update_in(cx, |ws, window, cx| {
        ws.document_editor().unwrap().update(cx, |editor, cx| editor.set_cursor(0, window, cx));
    });
    draw(cx);
    let state = ws.read_with(cx, |ws, cx| ws.document_editor().unwrap().read(cx).state().clone());
    state.update(cx, |state, cx| state.set_scroll_y_f64(0., cx));
    draw(cx);
    let top = cx.debug_bounds("scene-title").unwrap().top();
    state.update(cx, |state, cx| state.set_scroll_y_f64(-20., cx));
    draw(cx);
    assert_eq!(cx.debug_bounds("scene-title").unwrap().top(), top - px(20.));
    cx.simulate_keystrokes("ctrl-alt-z");
    draw(cx);
    assert!(cx.debug_bounds("scene-title").is_none());
}

#[gpui::test]
fn unnamed_scenes_follow_their_openings_without_renaming_files(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = super::setup_with_root(cx);
    let labels = |cx: &mut VisualTestContext| {
        ws.read_with(cx, |ws, cx| {
            let tree = ws.binder.read(cx);
            (0..)
                .map_while(|i| tree.entry(i))
                .map(|entry| entry.item())
                .filter(|item| item.id.starts_with("scene:"))
                .map(|item| item.label.to_string())
                .collect::<Vec<_>>()
        })
    };
    cx.simulate_input("Mara waited.");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    draw(cx);
    assert_eq!(labels(cx), ["Mara waited."]);
    for text in ["The ship left.", "Wind rose."] {
        cx.simulate_keystrokes("ctrl-n");
        draw(cx);
        cx.simulate_keystrokes("enter");
        draw(cx);
        cx.simulate_input(text);
        cx.simulate_keystrokes("ctrl-s");
        draw(cx);
    }
    assert_eq!(labels(cx), ["Mara waited.", "The ship left.", "Wind rose."]);
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("Rain fell.");
    cx.simulate_keystrokes("ctrl-s");
    draw(cx);
    assert_eq!(labels(cx)[2], "Rain fell.");

    // A title wins until cleared. Opening words are never put in the field.
    let title = cx.debug_bounds("scene-title").unwrap();
    cx.simulate_click(title.center(), Modifiers::none());
    cx.simulate_input("Departure");
    cx.simulate_keystrokes("enter ctrl-s");
    draw(cx);
    assert_eq!(labels(cx)[2], "Departure");
    cx.simulate_click(title.center(), Modifiers::none());
    cx.simulate_keystrokes("ctrl-a backspace enter ctrl-s");
    draw(cx);
    assert_eq!(labels(cx)[2], "Rain fell.");

    let saved = longhand_core::Project::open(root).unwrap();
    assert_eq!(saved.manuscript_word_count(), 7);
    let last = saved.structure.documents().last().unwrap();
    assert_eq!(last.as_str(), "untitled-scene-3");
    assert_eq!(saved.document(last).unwrap().meta().title, "Untitled scene");
    assert_eq!(saved.document(last).unwrap().prose(), "Rain fell.");
    let hits = crate::binder::items(&saved, "rain", &Default::default(), false);
    assert_eq!(hits[0].children[0].children[0].label.as_ref(), "Rain fell.");
    cx.simulate_keystrokes("ctrl-p");
    draw(cx);
    cx.simulate_input("waited");
    cx.simulate_keystrokes("enter");
    draw(cx);
    assert_eq!(editor_text(&ws, cx), "Mara waited.");
}
