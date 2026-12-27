//! Document navigation in split panes and with a pending save.

use super::{entity, scene, select, setup};
use gpui::TestAppContext;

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
        assert_eq!(ws.scene_editor().unwrap().read(cx).selection(cx), 0..0);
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
        ws.project.create_scene(&chapter, "Third").unwrap()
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
    assert_eq!(novel.panes().0, Some(crate::binder::BinderRef::Scene(third)));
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
