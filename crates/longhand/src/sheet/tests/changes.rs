//! Tests for structured character name syncing and time-spanned field
//! changes on Codex sheets and typed notes.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::entity::{ChangeAnchor, EntityMeta, EntityType, FIRST_NAME_KEY, FieldChange, LAST_NAME_KEY};
use serde_json::json;

use super::{EntitySheet, meta, open, retype, slug};

const CHARACTER_WITH_NAMES: &str = r#"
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
kind = "enum"
options = ["ally", "rival"]
"#;

fn mara_structured() -> EntityMeta {
    let mut m = EntityMeta::new(slug("mara-voss"), slug("character"), "Mara Voss");
    m.set_field(FIRST_NAME_KEY, Some(json!("Mara")));
    m.set_field(LAST_NAME_KEY, Some(json!("Voss")));
    m.set_field("role", Some(json!("ally")));
    m
}

fn open_structured(cx: &mut TestAppContext) -> (Entity<EntitySheet>, Rc<RefCell<Vec<String>>>, &mut VisualTestContext) {
    let ty: EntityType = toml::from_str(CHARACTER_WITH_NAMES).unwrap();
    open(cx, mara_structured(), Some(ty))
}

#[gpui::test]
fn first_and_last_name_sync_with_display_name(cx: &mut TestAppContext) {
    let (sheet, _log, cx) = open_structured(cx);

    // Edit last_name (index 1): `name` auto-updates from "Mara Voss" -> "Mara Kader".
    retype(&sheet, 1, "Kader", cx);
    assert_eq!(meta(&sheet, cx).name, "Mara Kader");

    // Once the writer manually overrides `name` to something custom, editing
    // `first_name` (index 0) leaves the custom `name` alone.
    sheet.update_in(cx, |s, window, cx| s.focus_name(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-a backspace");
    cx.simulate_input("Captain Mara");
    cx.run_until_parked();
    assert_eq!(meta(&sheet, cx).name, "Captain Mara");

    retype(&sheet, 0, "M.", cx);
    assert_eq!(meta(&sheet, cx).name, "Captain Mara");
}

#[gpui::test]
fn timed_change_editor_validates_saves_edits_and_removes(cx: &mut TestAppContext) {
    let (sheet, log, cx) = open_structured(cx);

    // Open the inline timed-change editor on `last_name` (defaults to Date since no events).
    sheet.update_in(cx, |s, window, cx| s.open_change_editor(LAST_NAME_KEY.into(), None, window, cx));
    cx.run_until_parked();

    // Saving with blank required `from` date shows an error and adds nothing.
    sheet.update_in(cx, |s, _, cx| s.save_change_editor(cx));
    cx.run_until_parked();
    assert!(sheet.read_with(cx, |s, _| s.editing_change.as_ref().unwrap().error.is_some()));
    assert!(meta(&sheet, cx).changes.is_empty());

    // Fill date, new value "Kader", and note, then save.
    let (from_date, value_input, note_input) = sheet.read_with(cx, |s, _| {
        let d = s.editing_change.as_ref().unwrap();
        (d.from_date.clone(), d.value_input.clone().unwrap(), d.note.clone())
    });
    from_date.update_in(cx, |i, window, cx| i.set_value("1182-06-15", window, cx));
    value_input.update_in(cx, |i, window, cx| i.set_value("Kader", window, cx));
    note_input.update_in(cx, |i, window, cx| i.set_value("Married Tobin", window, cx));
    sheet.update_in(cx, |s, _, cx| s.save_change_editor(cx));
    cx.run_until_parked();

    let saved = meta(&sheet, cx);
    assert_eq!(
        saved.changes,
        vec![FieldChange {
            field: LAST_NAME_KEY.into(),
            from: ChangeAnchor::date("1182-06-15", None),
            until: None,
            value: json!("Kader"),
            note: "Married Tobin".into(),
        }]
    );
    assert!(log.borrow().iter().any(|e| e == "changed"));
    assert!(log.borrow().iter().any(|e| e == "names finished"));

    // Remove the timed change.
    sheet.update_in(cx, |s, _, cx| s.remove_change(0, cx));
    cx.run_until_parked();
    assert!(meta(&sheet, cx).changes.is_empty());
}
