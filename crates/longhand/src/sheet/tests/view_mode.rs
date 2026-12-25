//! Tests for Codex View mode vs. Edit mode and full-dossier zoom scaling.

use gpui::{Modifiers, TestAppContext, px, size};
use longhand_core::entity::{EntityMeta, ResolvedEntity, ResolvedFieldValue, StoryPoint};
use serde_json::json;

use super::super::{FocusFields, SheetMode, ToggleEditMode};
use super::{character, mara, open, slug};
use crate::zoom::Zoom;

#[gpui::test]
fn view_mode_hides_empty_fields_navigates_refs_and_toggles_to_edit(cx: &mut TestAppContext) {
    let mut meta = mara();
    meta.extra.insert("mentor".into(), json!("tomas"));
    let (sheet, log, cx) = open(cx, meta, character());
    sheet.update_in(cx, |s, window, cx| {
        s.set_view_mode(cx);
        s.focus(window, cx);
    });
    cx.simulate_resize(size(px(1000.), px(700.)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();

    assert_eq!(sheet.read_with(cx, |s, _| s.mode()), SheetMode::View);
    assert!(cx.debug_bounds("sheet-view-title").is_some(), "View mode shows display title");
    assert!(cx.debug_bounds("entity-sheet-fields").is_none(), "View mode hides Edit form");
    assert!(cx.debug_bounds("sheet-view-field-aliases").is_some(), "populated aliases shown");
    assert!(cx.debug_bounds("sheet-view-field-born").is_some(), "populated born shown");
    assert!(cx.debug_bounds("sheet-view-field-mentor").is_some(), "populated mentor shown");
    assert!(cx.debug_bounds("sheet-view-field-role").is_none(), "empty role hidden in View mode");
    assert!(cx.debug_bounds("sheet-view-field-nickname").is_none(), "empty nickname hidden in View mode");

    // Clicking a reference in View mode opens that entity directly.
    let ref_btn = cx.debug_bounds("sheet-view-ref-mentor-0").expect("clickable mentor ref");
    cx.simulate_click(ref_btn.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(log.borrow().contains(&"open tomas".to_owned()), "log={:?}", log.borrow());

    // Prose is read-only in View mode: focusing prose and typing does not modify it.
    let before_prose = sheet.read_with(cx, |s, cx| s.prose(cx));
    sheet.update_in(cx, |s, window, cx| {
        s.body().update(cx, |b, cx| b.focus(window, cx));
    });
    cx.simulate_input("xyz");
    cx.run_until_parked();
    assert_eq!(sheet.read_with(cx, |s, cx| s.prose(cx)), before_prose);

    // Clicking Edit switches to Edit mode and shows the full form.
    let toggle = cx.debug_bounds("sheet-toggle-mode").expect("Edit button");
    cx.simulate_click(toggle.center(), Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    assert_eq!(sheet.read_with(cx, |s, _| s.mode()), SheetMode::Edit);
    assert!(cx.debug_bounds("entity-sheet-fields").is_some(), "Edit mode shows full form");

    // ToggleEditMode requests save in Edit mode (handled by workspace); set_mode(View) switches back.
    cx.dispatch_action(ToggleEditMode);
    cx.run_until_parked();
    assert_eq!(sheet.read_with(cx, |s, _| s.mode()), SheetMode::Edit, "ToggleEditMode does not bypass SaveRequested");
    sheet.update_in(cx, |s, window, cx| s.set_mode(SheetMode::View, window, cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    assert_eq!(sheet.read_with(cx, |s, _| s.mode()), SheetMode::View);

    cx.simulate_keystrokes("e");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    assert_eq!(sheet.read_with(cx, |s, _| s.mode()), SheetMode::Edit);

    // FocusFields also enters Edit mode from View mode.
    sheet.update_in(cx, |s, window, cx| s.set_mode(SheetMode::View, window, cx));
    cx.run_until_parked();
    cx.dispatch_action(FocusFields);
    cx.run_until_parked();
    assert_eq!(sheet.read_with(cx, |s, _| s.mode()), SheetMode::Edit);
}

#[gpui::test]
fn empty_entry_starts_in_view_mode_and_typed_notes_stay_in_edit_mode(cx: &mut TestAppContext) {
    let ty: longhand_core::entity::EntityType = toml::from_str(
        r#"
name = "Character"
plural = "characters"
[[field]]
key = "first_name"
kind = "text"
[[field]]
key = "last_name"
kind = "text"
[[field]]
key = "role"
kind = "text"
"#,
    )
    .unwrap();
    let mut blank = EntityMeta::new(slug("lira"), slug("character"), "Lira Hale");
    blank.extra.insert("first_name".into(), json!("Lira"));
    blank.extra.insert("last_name".into(), json!("Hale"));
    let (sheet, _, cx) = open(cx, blank, Some(ty));
    // Clear the default "Prose." from the test helper, then pick initial mode.
    sheet.update_in(cx, |s, window, cx| {
        let state = s.body().read(cx).state().clone();
        state.update(cx, |st, cx| st.set_value("", window, cx));
    });
    cx.run_until_parked();
    sheet.update(cx, |s, cx| s.set_view_mode(cx));
    cx.run_until_parked();
    assert_eq!(sheet.read_with(cx, |s, _| s.mode()), SheetMode::View, "a saved name alone opens in View mode");

    // Switching a completely empty entry (no fields, no prose) to View shows the empty fallback.
    let empty_meta = EntityMeta::new(slug("harbor"), slug("character"), "Harbor");
    let (empty_sheet, _, cx) = open(cx, empty_meta, character());
    empty_sheet.update_in(cx, |s, window, cx| {
        let state = s.body().read(cx).state().clone();
        state.update(cx, |st, cx| st.set_value("", window, cx));
    });
    cx.run_until_parked();
    empty_sheet.update_in(cx, |s, window, cx| s.set_mode(SheetMode::View, window, cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("sheet-view-empty-edit").is_some(), "empty View mode offers Edit button");
    assert!(cx.debug_bounds("sheet").is_none(), "empty prose card is hidden in View mode");

    // Typed notes never enter View mode.
    let (note, _, cx) = open(cx, mara(), character());
    note.update_in(cx, |s, window, cx| {
        s.show_as_note("character".into());
        s.set_view_mode(cx);
        s.set_mode(SheetMode::View, window, cx);
    });
    cx.run_until_parked();
    assert_eq!(note.read_with(cx, |s, _| s.mode()), SheetMode::Edit);
    assert!(!note.read_with(cx, |s, _| s.is_view_mode()));
}

#[gpui::test]
fn view_mode_resolves_preview_and_scales_entire_dossier_with_zoom(cx: &mut TestAppContext) {
    let (sheet, _, cx) = open(cx, mara(), character());
    sheet.update_in(cx, |s, _, cx| {
        s.set_view_mode(cx);
        let mut resolved = ResolvedEntity {
            display_name: "Mara Kader".into(),
            name_changed: true,
            name_change_index: None,
            fields: Default::default(),
            unplaced_changes: Vec::new(),
        };
        resolved.fields.insert(
            "role".into(),
            ResolvedFieldValue {
                value: Some(json!("protagonist")),
                base: None,
                change_index: None,
                changed: true,
            },
        );
        s.set_preview(Some(("The wedding".into(), StoryPoint::Event(slug("the-wedding")), resolved)), cx);
    });
    cx.simulate_resize(size(px(1000.), px(700.)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();

    // Even though `role` is unset on base meta, View as of… populates it in View mode.
    assert!(cx.debug_bounds("sheet-view-field-role").is_some(), "preview-changed field shown in View mode");

    let title_100 = cx.debug_bounds("sheet-view-title").expect("title at 100%").size.height;
    let row_100 = cx.debug_bounds("sheet-view-field-born").expect("row at 100%").size.height;

    cx.update(|window, cx| {
        cx.set_global(Zoom::from_percent(200));
        window.refresh();
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();

    let title_200 = cx.debug_bounds("sheet-view-title").expect("title at 200%").size.height;
    let row_200 = cx.debug_bounds("sheet-view-field-born").expect("row at 200%").size.height;
    assert!(title_200 > title_100 * 1.5, "title scales with zoom: 100%={title_100:?}, 200%={title_200:?}");
    assert!(row_200 > row_100 * 1.2, "details row scales with zoom: 100%={row_100:?}, 200%={row_200:?}");
}
