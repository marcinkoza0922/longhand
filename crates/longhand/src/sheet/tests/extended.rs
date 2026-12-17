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
