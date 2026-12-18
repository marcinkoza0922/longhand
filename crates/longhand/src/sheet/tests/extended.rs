//! Extended Codex field controls, including generic list fields beyond aliases.

use gpui::TestAppContext;
use serde_json::json;

use super::super::Control;
use super::{field_error, mara, meta, open, retype};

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
    sheet.update_in(cx, |s, w, cx| s.on_focus_fields(&super::FocusFields, w, cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    assert_eq!(sheet.read_with(cx, |s, _| s.scroll.offset().y), gpui::px(0.));
}
