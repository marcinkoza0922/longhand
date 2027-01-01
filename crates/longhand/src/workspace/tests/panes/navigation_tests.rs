//! Document navigation in split panes and with a pending save.

use super::{entity, scene, select, setup};
use gpui::TestAppContext;
#[gpui::test]
fn draft_keeps_the_current_document(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.click("pane-view-reading");
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), None, false));
}


#[gpui::test]
fn leaving_focus_with_the_pointer_restores_both_panes_and_the_caret(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.beside(scene("harbour"));
    novel.type_text("The tide");
    novel.keys("left left");
    let before = novel.panes();
    novel.keys("ctrl-alt-z");
    novel.cx.simulate_mouse_move(gpui::point(gpui::px(200.), gpui::px(2.)), None, gpui::Modifiers::none());
    novel.cx.run_until_parked();
    novel.click("leave-focus-mode");
    assert_eq!(novel.panes(), before);
    novel.workspace.read_with(novel.cx, |ws, cx| assert_eq!(ws.document_editor().unwrap().read(cx).cursor(cx), 6));
}

#[gpui::test]
fn remapped_picker_hint_tracks_the_query_and_the_working_key(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.cx.update(|_, cx| {
        cx.bind_keys([gpui::KeyBinding::new("alt-enter", crate::picker::PickToSide, Some("Picker > Input"))]);
        crate::keys::clear_cache(cx);
    });
    novel.keys("ctrl-shift-e");
    novel.type_text("tobin");
    assert!(novel.cx.debug_bounds("picker-hint-Alt+Enter opens to the side   ·   Esc clears search").is_some());
    novel.keys("escape");
    assert!(novel.cx.debug_bounds("picker-hint-Alt+Enter opens to the side   ·   Esc closes").is_some());
    novel.type_text("tobin");
    novel.keys("alt-enter");
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(entity("tobin")), true));
}

#[gpui::test]
fn continuous_draft_pages_through_unmounted_paragraphs_and_reaches_the_last_scene(cx: &mut TestAppContext) {
    use crate::manuscript::ManuscriptDoc;
    let mut novel = setup(cx);
    let last = novel.workspace.update(novel.cx, |ws, _| {
        let chapter = ws.project.structure.sections[0].id.clone();
        let mut last = None;
        for n in 1..=20 {
            let id = ws.project.append_document(&chapter, &format!("Scene {n}")).unwrap();
            ws.project.save_document_prose(&id, &"A paragraph.\n\n".repeat(40)).unwrap();
            last = Some(id);
        }
        last.unwrap()
    });
    novel.cx.dispatch_action(crate::workspace::OpenReading);
    let click = super::super::toolbar::click;
    click("nav-next", novel.cx);
    let screen = |novel: &mut super::Novel<'_>| novel.workspace.read_with(novel.cx, |ws, cx| {
        let Some(ManuscriptDoc::Reading(view)) = ws.manuscript() else { panic!("expected Draft") };
        let view = view.read(cx);
        (view.screen(cx), view.top_document().cloned())
    });
    let (before, _) = screen(&mut novel);
    click("nav-down", novel.cx);
    let (after, _) = screen(&mut novel);
    assert!(after.top > before.top && after.top < before.top + before.height);
    click("nav-bottom", novel.cx);
    let (bottom, scene) = screen(&mut novel);
    assert_eq!(scene, Some(last));
    assert!((bottom.top - bottom.end).abs() < 1.);
    click("nav-top", novel.cx);
    assert_eq!(screen(&mut novel).0.top, 0.);
}

#[gpui::test]
fn resizing_remeasures_the_page_and_keeps_the_editing_position(cx: &mut TestAppContext) {
    use gpui::{px, size};
    let mut novel = setup(cx);
    novel.cx.write_to_clipboard(gpui::ClipboardItem::new_string("A line.\n\n".repeat(100)));
    novel.keys("ctrl-v");
    select(&novel.workspace, 2..5, novel.cx);
    let screen = |novel: &mut super::Novel<'_>| novel.workspace.read_with(novel.cx, |ws, cx| {
        let editor = ws.document_editor().unwrap().read(cx);
        assert_eq!(editor.selection(cx), 2..5);
        editor.screen(cx)
    });
    let click = super::super::toolbar::click;
    click("nav-top", novel.cx);
    click("nav-down", novel.cx);
    let first = screen(&mut novel);
    assert!(first.top > 0.);
    novel.cx.simulate_resize(size(px(1600.), px(560.)));
    click("nav-top", novel.cx);
    click("nav-down", novel.cx);
    let shorter = screen(&mut novel);
    assert!(shorter.height < first.height && shorter.top < first.top);
    click("nav-bottom", novel.cx);
    let bottom = screen(&mut novel);
    assert!((bottom.top - bottom.end).abs() < 1.);
    novel.type_text("X");
    assert!(novel.workspace.read_with(novel.cx, |ws, cx| {
        let editor = ws.document_editor().unwrap().read(cx);
        editor.text(cx).starts_with("A Xe.") && editor.screen(cx).top < bottom.top
    }));
}

#[gpui::test]
fn document_buttons_reset_scroll_but_an_ordinary_open_resumes_it(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    let first = scene("untitled-scene");
    let second = scene("harbour");
    novel.go(second.clone());
    novel.cx.write_to_clipboard(gpui::ClipboardItem::new_string("A line.\n\n".repeat(100)));
    novel.keys("ctrl-v");
    let click = super::super::toolbar::click;
    let position = |novel: &mut super::Novel<'_>| novel.workspace.read_with(novel.cx, |ws, cx| {
        let editor = ws.document_editor().unwrap().read(cx);
        (editor.scroll_y(cx), editor.selection(cx))
    });
    click("nav-bottom", novel.cx);
    novel.go(first.clone());
    click("nav-next", novel.cx);
    assert_eq!(position(&mut novel), (0., 0..0));
    click("nav-down", novel.cx);
    let saved = position(&mut novel);
    assert!(saved.0 < 0.);
    novel.go(first);
    novel.go(second);
    novel.cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(position(&mut novel), saved);
    click("nav-previous", novel.cx);
    click("nav-next", novel.cx);
    assert_eq!(position(&mut novel), (0., 0..0));
}

#[gpui::test]
fn document_navigation_to_the_other_pane_preserves_the_source(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.type_text("First.");
    select(&novel.workspace, 1..4, novel.cx);
    novel.beside(scene("harbour"));
    novel.type_text("Second.");
    select(&novel.workspace, 2..5, novel.cx);
    novel.workspace.update_in(novel.cx, |ws, window, cx| {
        ws.open_beginning(scene("untitled-scene"), window, cx);
    });
    novel.cx.run_until_parked();
    assert_eq!(novel.panes(), (Some(scene("untitled-scene")), Some(scene("harbour")), false));
    novel.workspace.read_with(novel.cx, |ws, cx| {
        assert_eq!(ws.document_editor().unwrap().read(cx).selection(cx), 0..0);
        let source = ws.beside.as_ref().unwrap().open.as_ref().unwrap().prose(cx).unwrap();
        assert_eq!(source.read(cx).selection(cx), 2..5);
    });
}

#[gpui::test]
fn cancelling_a_sheet_switch_keeps_the_edited_entry(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.go(entity("mara"));
    novel.keys("ctrl-alt-p");
    novel.type_text("A new detail.");
    novel.workspace.update_in(novel.cx, |ws, window, cx| ws.open_beginning(entity("tobin"), window, cx));
    novel.cx.run_until_parked();
    novel.keys("escape");
    assert_eq!(novel.panes().0, Some(entity("mara")));
    novel.workspace.read_with(novel.cx, |ws, cx| {
        assert_eq!(ws.prose_editor(cx).unwrap().read(cx).text(cx), "A new detail.");
    });
}

#[gpui::test]
fn tab_and_enter_activate_the_next_document_button(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    let third = novel.workspace.update(novel.cx, |ws, _| {
        let chapter = ws.project.structure.sections[0].id.clone();
        ws.project.append_document(&chapter, "Third").unwrap()
    });
    novel.go(scene("harbour"));
    novel.workspace.update_in(novel.cx, |ws, window, cx| {
        ws.pane.navigation.previous().focus(window, cx);
    });
    novel.cx.update(|window, cx| window.draw(cx).clear(cx));
    novel.keys("tab");
    novel.cx.update(|window, cx| window.draw(cx).clear(cx));
    novel.keys("enter");
    novel.cx.simulate_event(gpui::KeyUpEvent { keystroke: gpui::Keystroke::parse("enter").unwrap() });
    novel.cx.run_until_parked();
    assert_eq!(novel.panes().0, Some(crate::binder::BinderRef::Document(third)));
}

#[gpui::test]
fn codex_navigation_scrolls_the_entry_then_opens_the_next_at_the_top(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.go(entity("tobin"));
    novel.keys("ctrl-alt-p");
    novel.cx.write_to_clipboard(gpui::ClipboardItem::new_string("A detail.\n\n".repeat(100)));
    novel.keys("ctrl-v");
    novel.save();
    novel.go(entity("mara"));
    novel.click("nav-next");
    novel.cx.update(|window, cx| window.draw(cx).clear(cx));
    let screen = |novel: &mut super::Novel<'_>| novel.workspace.read_with(novel.cx, |ws, cx| {
        ws.pane.open.as_ref().unwrap().sheet().unwrap().read(cx).screen(cx)
    });
    assert_eq!(screen(&mut novel).top, 0.);
    novel.click("nav-bottom");
    let bottom = screen(&mut novel);
    assert!(bottom.top > 0. && (bottom.top - bottom.end).abs() < 1.);
    novel.click("nav-previous");
    assert_eq!(novel.panes().0, Some(entity("mara")));
}
