//! Extended Codex field controls, including generic list fields beyond aliases.

use gpui::TestAppContext;
use serde_json::json;

use super::super::{Control, FocusFields, FocusProse};
use super::{ALIASES, character, field_error, focused_field, mara, meta, open, retype};

#[gpui::test]
fn extended_codex_fields_use_typed_controls(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let project = longhand_core::Project::create(dir.path().join("novel"), "Novel").unwrap();
    let ty = toml::from_str(
        r#"
name = "Character"
plural = "characters"
field = [
 {key = "age", kind = "number", min = 1, max = 100},
 {key = "alive", kind = "bool"},
 {key = "roles", kind = "enum", options = ["Leader", "Ally"], multiple = true},
 {key = "intro", kind = "section", to = "chapter"},
 {key = "seen", kind = "scene", multiple = true},
 {key = "factions", kind = "list"}
]
"#,
    )
    .unwrap();
    let (sheet, log, cx) = open(cx, mara(), Some(ty));
    sheet.update(cx, |s, cx| s.update_targets(&project, cx));
    retype(&sheet, 0, "999", cx);
    assert!(field_error(&sheet, 0, cx).is_some());
    retype(&sheet, 0, "34", cx);
    assert_eq!(meta(&sheet, cx).extra["age"], 34);
    sheet.read_with(cx, |s, _| assert!(matches!(s.fields[1].control, Control::Bool)));
    sheet.update(cx, |s, cx| s.set_bool(1, true, cx));
    assert_eq!(meta(&sheet, cx).extra["alive"], true);
    sheet.update(cx, |s, cx| s.set_bool(1, false, cx));
    for (ix, keys) in [(2, "enter"), (2, "enter"), (3, "down enter"), (4, "enter")] {
        sheet.update_in(cx, |s, w, cx| s.pick_ref(ix, w, cx));
        cx.run_until_parked();
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
    }
    // Generic list field: add two text boxes (second via Enter) and verify commas stay intact.
    sheet.update_in(cx, |s, w, cx| s.add_list_item(5, w, cx));
    cx.run_until_parked();
    cx.simulate_input("Tide Guild");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_input("Dockers, North");
    cx.run_until_parked();
    let values = meta(&sheet, cx).extra;
    assert_eq!(values["alive"], false);
    assert_eq!(values["roles"], json!(["Leader", "Ally"]));
    assert_eq!(values["intro"], "chapter-1");
    assert_eq!(values["seen"], json!(["untitled-scene"]));
    assert_eq!(values["factions"], json!(["Tide Guild", "Dockers, North"]));
    sheet.update(cx, |s, cx| s.open_ref(3, "chapter-1", cx));
    assert!(log.borrow().contains(&"open section:chapter-1".to_owned()));
}

#[gpui::test]
fn sheet_scrolls_fields_and_prose_as_one_document(cx: &mut TestAppContext) {
    // Give the sheet many fields so they exceed half the viewport height.
    let mut spec = String::from("name = \"Character\"\nplural = \"characters\"\n");
    for i in 0..14 {
        spec.push_str(&format!("[[field]]\nkey = \"f{i}\"\nkind = \"text\"\n"));
    }
    let ty: longhand_core::entity::EntityType = toml::from_str(&spec).unwrap();
    let (sheet, _log, cx) = open(cx, mara(), Some(ty));
    sheet.update(cx, |s, cx| {
        s.show_empty_fields = true;
        cx.notify();
    });
    cx.simulate_resize(gpui::size(gpui::px(900.), gpui::px(500.)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();

    let scroll = cx.debug_bounds("entity-sheet-scroll").expect("single document scroll container");
    let fields = cx.debug_bounds("entity-sheet-fields").expect("fields block");
    let prose = cx.debug_bounds("sheet").expect("prose block");
    assert!(
        fields.size.height > scroll.size.height * 0.5,
        "fields are not capped at 45% of the sheet: fields={fields:?}, scroll={scroll:?}"
    );
    assert!(prose.top() >= fields.bottom(), "prose sits directly below the full fields block");

    // Scrolling the single container moves both the header and prose together.
    let header_before = cx.debug_bounds("entity-sheet-header").unwrap().top();
    let prose_before = prose.top();
    sheet.update(cx, |s, cx| {
        s.scroll.set_offset(gpui::point(gpui::px(0.), gpui::px(-200.)));
        cx.notify();
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    let header_after = cx.debug_bounds("entity-sheet-header").unwrap().top();
    let prose_after = cx.debug_bounds("sheet").unwrap().top();
    assert!(header_after < header_before - gpui::px(50.), "header scrolled up");
    assert!(prose_after < prose_before - gpui::px(50.), "prose scrolled up with header");

    // FocusFields scrolls back to the top.
    sheet.update_in(cx, |s, w, cx| s.on_focus_fields(&FocusFields, w, cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    assert_eq!(sheet.read_with(cx, |s, _| s.scroll.offset().y), gpui::px(0.));
}

#[gpui::test]
fn sheet_notes_show_no_scrollbar_until_overflowing_and_shrink_when_cleared(cx: &mut TestAppContext) {
    let ty: longhand_core::entity::EntityType = toml::from_str(
        r#"
name = "Creature"
plural = "creatures"
[[field]]
key = "habitat"
kind = "text"
[[field]]
key = "traits"
kind = "text"
"#,
    )
    .unwrap();
    let meta = longhand_core::entity::EntityMeta::new(super::slug("l"), super::slug("creature"), "l");
    let (sheet, _log, cx) = open(cx, meta, Some(ty));
    cx.simulate_resize(gpui::size(gpui::px(1000.), gpui::px(700.)));

    let settle = |cx: &mut gpui::VisualTestContext| {
        for _ in 0..3 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.run_until_parked();
        }
    };
    let set_notes = |text: &str, cx: &mut gpui::VisualTestContext| {
        let body = sheet.read_with(cx, |s, _| s.body().clone());
        let state = body.read_with(cx, |b, _| b.state().clone());
        state.update_in(cx, |state, window, cx| state.set_value(text, window, cx));
        settle(cx);
    };
    let inner_overflows = |cx: &mut gpui::VisualTestContext| {
        let body = sheet.read_with(cx, |s, _| s.body().clone());
        body.read_with(cx, |b, cx| {
            let state = b.state().read(cx);
            let viewport = f64::from(f32::from(state.input_bounds().size.height));
            (state.content_height_f64(), viewport)
        })
    };

    // Empty notes: neither the inner editor nor the outer sheet container overflows.
    set_notes("", cx);
    let (inner_content, inner_viewport) = inner_overflows(cx);
    let outer_max = sheet.read_with(cx, |s, _| s.scroll.max_offset().y);
    assert!(
        inner_content <= inner_viewport + 0.5,
        "empty notes must not overflow internally: content={inner_content}, viewport={inner_viewport}"
    );
    assert!(outer_max <= gpui::px(0.5), "short sheet must not overflow outer scroll: max_y={outer_max:?}");
    let empty_height = cx.debug_bounds("sheet").unwrap().size.height;

    // A single long paragraph that soft-wraps across many lines grows the inline editor
    // without triggering an inner scrollbar, and activates the outer sheet scrollbar.
    let overflowing = "A creature of the northern marshes that hunts only by starlight. ".repeat(60);
    set_notes(&overflowing, cx);
    let (inner_content, inner_viewport) = inner_overflows(cx);
    let outer_max = sheet.read_with(cx, |s, _| s.scroll.max_offset().y);
    let tall_height = cx.debug_bounds("sheet").unwrap().size.height;
    assert!(tall_height > empty_height + gpui::px(200.), "inline notes grew: {empty_height:?} -> {tall_height:?}");
    assert!(
        inner_content <= inner_viewport + 0.5,
        "overflowing notes still fit inside inline editor: content={inner_content}, viewport={inner_viewport}"
    );
    assert!(outer_max > gpui::px(100.), "overflowing notes activate outer sheet scrollbar: max_y={outer_max:?}");

    // Clearing the notes shrinks the inline editor back down and hides the outer scrollbar again.
    set_notes("", cx);
    let (inner_content, inner_viewport) = inner_overflows(cx);
    let outer_max = sheet.read_with(cx, |s, _| s.scroll.max_offset().y);
    let shrunk_height = cx.debug_bounds("sheet").unwrap().size.height;
    assert!(
        (shrunk_height - empty_height).abs() <= gpui::px(2.),
        "clearing notes shrinks editor back: empty={empty_height:?}, shrunk={shrunk_height:?}"
    );
    assert!(
        inner_content <= inner_viewport + 0.5,
        "cleared notes must not overflow internally: content={inner_content}, viewport={inner_viewport}"
    );
    assert!(outer_max <= gpui::px(0.5), "cleared sheet must not overflow outer scroll: max_y={outer_max:?}");
}

#[gpui::test]
fn empty_fields_and_redundant_name_parts_hide_until_expanded(cx: &mut TestAppContext) {
    let ty: longhand_core::entity::EntityType = toml::from_str(
        r#"
name = "Character"
plural = "characters"
[[field]]
key = "first_name"
name = "First name"
kind = "text"
[[field]]
key = "last_name"
name = "Last name"
kind = "text"
[[field]]
key = "role"
kind = "text"
[[field]]
key = "summary"
kind = "longtext"
[[field]]
key = "relationships"
name = "Relationships"
kind = "facts"
category = "relationships"
"#,
    )
    .unwrap();
    let mut m = longhand_core::entity::EntityMeta::new(super::slug("mara-voss"), super::slug("character"), "Mara Voss");
    m.set_field(longhand_core::entity::FIRST_NAME_KEY, Some(json!("Mara")));
    m.set_field(longhand_core::entity::LAST_NAME_KEY, Some(json!("Voss")));
    let (sheet, _log, cx) = open(cx, m, Some(ty));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();

    // Summary is promoted to the header; redundant name parts, empty role, and empty facts stay hidden.
    assert!(cx.debug_bounds("sheet-more-fields").is_some(), "Show empty fields toggle is drawn");
    assert!(cx.debug_bounds("sheet-quick-add-fact").is_some(), "quick Add fact action is drawn");
    assert!(cx.debug_bounds("sf-add-relationships").is_none(), "empty fact category stays hidden at rest");

    // Expanding shows empty fields and hides the quick Add fact button (each category has its own Add).
    sheet.update(cx, |s, cx| {
        s.show_empty_fields = true;
        cx.notify();
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("sf-add-relationships").is_some(), "empty fact category shown when expanded");
    assert!(cx.debug_bounds("sheet-quick-add-fact").is_none(), "quick Add fact hidden when categories are shown");

    // Filling role and then collapsing keeps role visible at rest while hiding empty categories again.
    retype(&sheet, 2, "protagonist", cx);
    sheet.update(cx, |s, cx| {
        s.show_empty_fields = false;
        cx.notify();
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("sf-add-relationships").is_none());
    assert!(sheet.update_in(cx, |s, w, cx| s.is_field_visible(2, w, cx)), "filled role stays visible");
    assert!(!sheet.update_in(cx, |s, w, cx| s.is_field_visible(0, w, cx)), "redundant first_name stays hidden");
}

#[gpui::test]
fn actions_move_between_form_and_prose(cx: &mut TestAppContext) {
    let (sheet, _log, cx) = open(cx, mara(), character());
    sheet.update_in(cx, |s, window, cx| {
        s.fields_collapsed = true;
        s.focus(window, cx);
    });
    cx.dispatch_action(FocusFields);
    cx.run_until_parked();
    sheet.read_with(cx, |s, _| assert!(!s.fields_collapsed));
    assert_eq!(focused_field(&sheet, cx), Some(ALIASES));

    cx.dispatch_action(FocusProse);
    cx.run_until_parked();
    assert_eq!(focused_field(&sheet, cx), None);
    cx.simulate_input("X");
    assert!(sheet.read_with(cx, |s, cx| s.prose(cx)).contains('X'));
}

#[gpui::test]
fn a_standalone_type_shows_no_family_switcher(cx: &mut TestAppContext) {
    let (sheet, _, _cx) = open(cx, mara(), character());
    sheet.read_with(_cx, |s, _| assert!(s.type_picker.is_none()));
}
