//! Related items from either pane, including keyboard navigation and removal.
use super::*;
use crate::workspace::notes::{Relate, RelatedItems};
use longhand_core::related::Relations;

fn frame(n: &mut Novel<'_>, ms: u64) -> gpui::Pixels {
    n.cx.executor().advance_clock(std::time::Duration::from_millis(ms));
    n.cx.update(|window, cx| window.simulate_next_frame(cx));
    n.cx.run_until_parked();
    n.cx.debug_bounds("related-reveal").map_or(px(0.), |bounds| bounds.size.height)
}

#[gpui::test]
fn related_material_reverses_and_drops_closed_rows_immediately(cx: &mut TestAppContext) {
    let mut n = setup(cx);
    n.workspace.update_in(n.cx, |ws, window, cx| {
        ws.project.create_note(None, "Map", None).unwrap();
        ws.set_inspector_shown(true, window, cx);
    });
    n.cx.run_until_parked();
    n.cx.dispatch_action(Relate);
    n.keys("enter enter");
    n.cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    assert_eq!(frame(&mut n, 0), px(0.));
    n.click("section-related-material");
    assert_eq!(frame(&mut n, 0), px(0.));
    let middle = frame(&mut n, 30);
    assert!(middle > px(0.));
    n.click("section-related-material");
    assert_eq!(frame(&mut n, 0), middle);
    assert!(frame(&mut n, 10) < middle);
    n.click("section-related-material");
    let full = frame(&mut n, 150);
    assert!(full > middle);
    let row = n.cx.debug_bounds("related-reveal").unwrap().center();
    n.click("section-related-material");
    assert_eq!(frame(&mut n, 0), full);
    n.cx.simulate_click(row, Modifiers::none());
    n.cx.run_until_parked();
    assert!(n.panes().1.is_none());
    let closing = frame(&mut n, 30);
    assert!(closing > px(0.) && closing < full);
    n.click("section-related-material");
    assert_eq!(frame(&mut n, 0), closing);
    assert!(frame(&mut n, 10) > closing);
    n.click("section-related-material");
    n.cx.update(|window, cx| {
        cx.set_reduce_motion(true);
        window.refresh();
    });
    assert_eq!(frame(&mut n, 0), px(0.));
    n.click("section-related-material");
    assert_eq!(frame(&mut n, 0), full);
}

#[gpui::test]
fn related_page_and_dirty_scene_in_both_directions(cx: &mut TestAppContext) {
    let mut n = setup(cx);
    let path = n.workspace.update(n.cx, |ws, _| {
        ws.project.create_note(None, "Map", None).unwrap()
    });
    n.type_text("Crossing");
    n.beside(BinderRef::Note(path.clone()));
    n.type_text("Ford");
    n.cx.dispatch_action(Relate);
    n.keys("enter");
    n.keys("enter");
    assert_eq!(Relations::read(&n.root).unwrap().rows().len(), 1);
    assert!(n.workspace.read_with(n.cx, |ws, _| ws.has_related()));
    n.workspace
        .update_in(n.cx, |ws, w, cx| ws.set_inspector_shown(true, w, cx));
    n.cx.run_until_parked();
    assert!(n.cx.debug_bounds("inspector-hide").is_some());
    assert!(n.cx.debug_bounds("related-heading").is_some());
    n.cx.simulate_resize(size(px(620.), px(800.)));
    n.cx.run_until_parked();
    n.cx.dispatch_action(RelatedItems);
    n.keys("enter");
    assert_eq!(
        n.panes(),
        (
            Some(scene("untitled-scene")),
            Some(BinderRef::Note(path.clone())),
            false
        )
    );
    assert_eq!(n.text_beside(), "Ford");
    n.type_text("!");
    n.cx.dispatch_action(RelatedItems);
    n.keys("enter");
    assert!(n.panes().2);
    assert_eq!(n.text_beside(), "Crossing!");
    n.cx.dispatch_action(RelatedItems);
    n.keys("down enter");
    assert!(Relations::read(&n.root).unwrap().rows().is_empty());
    assert!(!n.workspace.read_with(n.cx, |ws, _| ws.has_related()));
}

#[gpui::test]
fn related_material_follows_the_inspected_owner(cx: &mut TestAppContext) {
    let mut n = setup(cx);
    n.workspace.update_in(n.cx, |ws, w, cx| {
        ws.project.create_note(None, "Map", None).unwrap();
        ws.set_inspector_shown(true, w, cx);
    });
    n.cx.run_until_parked();
    n.cx.dispatch_action(Relate);
    n.keys("enter");
    n.keys("enter");
    assert!(n.cx.debug_bounds("section-related-material").is_some());
    assert!(n.cx.debug_bounds("related-heading").is_none());
    n.click("section-related-material");
    assert!(n.workspace.read_with(n.cx, |ws, cx| {
        ws.inspector.read(cx).collapsed_overrides().iter().any(|key| key == "+related-material")
    }));
    n.go(entity("mara"));
    assert!(n.cx.debug_bounds("section-related-material").is_none());
    n.cx.dispatch_action(Relate);
    n.keys("enter");
    n.keys("enter");
    assert!(n.cx.debug_bounds("section-related-material").is_some());
    n.click("section-related-material");
    assert!(n.workspace.read_with(n.cx, |ws, cx| {
        ws.inspector.read(cx).collapsed_overrides().iter().any(|key| key == "related-material")
    }));
    n.cx.dispatch_action(RelatedItems);
    n.keys("down enter");
    assert!(n.cx.debug_bounds("section-related-material").is_none());
}

#[gpui::test]
fn related_picker_from_entry_and_research_page(cx: &mut TestAppContext) {
    let mut n = setup(cx);
    let path = n.workspace.update(n.cx, |ws, _| {
        ws.project
            .create_research_page(None, "Chart", None)
            .unwrap()
    });
    n.go(entity("mara"));
    n.cx.dispatch_action(Relate);
    n.keys("enter");
    n.keys("escape");
    assert!(!n.root.join("related.toml").exists());
    n.cx.dispatch_action(Relate);
    n.keys("enter");
    n.keys("enter");
    n.cx.dispatch_action(RelatedItems);
    n.keys("enter");
    assert_eq!(
        n.panes(),
        (Some(entity("mara")), Some(BinderRef::Note(path)), true)
    );
    n.cx.dispatch_action(Relate);
    n.cx.run_until_parked();
    let rows = crate::picker::testing::rows(n.cx);
    assert!(rows[0].starts_with("Other pane · Mara"), "{rows:?}");
    n.type_text("Tobin");
    n.keys("enter");
    let data = Relations::read(&n.root).unwrap();
    assert_eq!(data.rows().len(), 2);
    assert_eq!(data.rows()[0].item, data.rows()[1].item);
    assert_eq!(data.rows()[1].owner, slug("tobin"));
}

#[gpui::test]
fn undo_page_deletion_reconnects_related_items(cx: &mut TestAppContext) {
    use crate::workspace::binder_undo::UndoBinder;
    let mut n = setup(cx);
    let path = n.workspace.update(n.cx, |ws, _| {
        ws.project.create_note(None, "Map", None).unwrap()
    });
    n.beside(BinderRef::Note(path.clone()));
    n.cx.dispatch_action(Relate);
    n.keys("enter");
    n.keys("enter");
    n.workspace.update(n.cx, |ws, cx| ws.delete_note(&path, cx));
    assert!(!n.root.join(path.to_project()).exists());
    n.workspace
        .update_in(n.cx, |ws, w, cx| ws.on_undo_binder(&UndoBinder, w, cx));
    n.go(BinderRef::Note(path));
    assert!(n.workspace.read_with(n.cx, |ws, _| ws.has_related()));
}

#[gpui::test]
fn other_pane_page_is_first_and_listed_once(cx: &mut TestAppContext) {
    let mut n = setup(cx);
    let path = n.workspace.update(n.cx, |ws, _| {
        ws.project.create_note(None, "Atlas", None).unwrap();
        ws.project.create_note(None, "Zebra", None).unwrap()
    });
    n.beside(BinderRef::Note(path.clone()));
    n.keys("f6");
    n.cx.dispatch_action(Relate);
    n.cx.run_until_parked();
    let rows = crate::picker::testing::rows(n.cx);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0], format!("Other pane · {}", path.to_project()));
    n.keys("escape");
    assert!(!n.root.join("related.toml").exists());
}

#[gpui::test]
fn story_and_review_disclosures_move_and_reverse(cx: &mut TestAppContext) {
    let mut n = setup(cx);
    n.cx.dispatch_action(crate::workspace::suggesting::Suggesting);
    n.type_text("A");
    n.cx.dispatch_action(crate::workspace::suggesting::Suggesting);
    n.cx.run_until_parked();
    n.workspace.update_in(n.cx, |ws, window, cx| {
        ws.set_inspector_shown(true, window, cx);
    });
    n.cx.run_until_parked();
    n.cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    for (header, body) in [
        ("section-mentions", "mentions-reveal"),
        ("review-Suggestions", "review-reveal-Suggestions"),
    ] {
        n.click(if header == "section-mentions" { "inspector-tab-story" } else { "inspector-tab-review" });
        frame(&mut n, 0);
        n.click(header);
        frame(&mut n, 30);
        let middle = n.cx.debug_bounds(body).unwrap().size.height;
        assert!(middle > px(0.));
        n.click(header);
        frame(&mut n, 0);
        assert_eq!(n.cx.debug_bounds(body).unwrap().size.height, middle);
        frame(&mut n, 150);
    }
}
