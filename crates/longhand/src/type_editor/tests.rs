//! Tests for the entity type editor.
use std::cell::RefCell;
use std::rc::Rc;

use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use gpui_kit::component::input::InputState;
use gpui_kit::component::select::SelectEvent;
use longhand_core::Slug;
use longhand_core::entity::{EntityType, FieldKind};

// Not `use super::*`: that would import GPUI's `test` attribute through
// `gpui_kit::*`, and `#[gpui::test]` expands to a plain `#[test]`.
use super::{TypeEditor, TypeEditorEvent, TypeUsage};

const ITEM: &str = r#"
name = "Item"
plural = "items"
icon = "box"
color = "amber"

[[field]]
key = "aliases"
kind = "list"
help = "Other names."

[[field]]
key = "owner"
kind = "ref"
to = "character"
width = 3

[[field]]
key = "state"
kind = "enum"
options = ["new", "worn"]
"#;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn open(cx: &mut TestAppContext) -> (Entity<TypeEditor>, Rc<RefCell<usize>>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
        cx.set_reduce_motion(true);
    });
    let slot = Rc::new(RefCell::new(None));
    let changes = Rc::new(RefCell::new(0));
    let (_, cx) = cx.add_window_view({
        let (slot, changes) = (slot.clone(), changes.clone());
        move |window, cx| {
            let mut ty: EntityType = toml::from_str(ITEM).unwrap();
            ty.id = Some(slug("item"));
            let usage = TypeUsage { entities: 3, ..Default::default() };
            let editor = cx.new(|cx| TypeEditor::new(slug("item"), ty, usage, window, cx));
            cx.subscribe(&editor, move |_, _, _: &TypeEditorEvent, _| *changes.borrow_mut() += 1).detach();
            *slot.borrow_mut() = Some(editor.clone());
            gpui_kit::base::Root::new(editor, window, cx)
        }
    });
    cx.run_until_parked();
    let editor = slot.borrow_mut().take().unwrap();
    (editor, changes, cx)
}

fn result(editor: &Entity<TypeEditor>, cx: &mut VisualTestContext) -> Result<EntityType, String> {
    editor.read_with(cx, |e, cx| e.entity_type(cx))
}

fn keys(editor: &Entity<TypeEditor>, cx: &mut VisualTestContext) -> Vec<String> {
    result(editor, cx).unwrap().fields.into_iter().map(|f| f.key).collect()
}

fn set(input: impl Fn(&TypeEditor) -> Entity<InputState>, value: &str, editor: &Entity<TypeEditor>, cx: &mut VisualTestContext) {
    let input = editor.read_with(cx, |e, _| input(e));
    let value = value.to_owned();
    cx.update(|window, cx| input.update(cx, |i, cx| i.set_value(value, window, cx)));
}

fn uid(editor: &Entity<TypeEditor>, ix: usize, cx: &mut VisualTestContext) -> usize {
    editor.read_with(cx, |e, _| e.rows[ix].uid)
}

#[gpui::test]
fn loads_and_keeps_what_it_does_not_edit(cx: &mut TestAppContext) {
    let (editor, changes, cx) = open(cx);
    let ty = result(&editor, cx).unwrap();
    assert_eq!(ty.id, Some(slug("item")));
    assert_eq!((ty.name.as_str(), ty.plural.as_str(), ty.icon.as_deref()), ("Item", "items", Some("box")));
    assert_eq!(ty.extra.get("color").and_then(|v| v.as_str()), Some("amber"));
    assert_eq!(keys(&editor, cx), ["aliases", "owner", "state"]);
    assert_eq!(ty.fields[0].help, "Other names.");
    assert_eq!(ty.fields[1].to, Some(slug("character")));
    assert_eq!(ty.fields[1].extra.get("width").and_then(|v| v.as_integer()), Some(3));
    assert_eq!(ty.fields[2].options, ["new", "worn"]);
    assert_eq!(*changes.borrow(), 0);
}

#[gpui::test]
fn fields_can_be_added_reordered_and_removed(cx: &mut TestAppContext) {
    let (editor, changes, cx) = open(cx);
    editor.update_in(cx, |e, window, cx| e.add_field(window, cx));
    cx.run_until_parked();
    assert_eq!(result(&editor, cx).unwrap_err(), "Field 4 needs a key.");
    // The new key field has focus.
    cx.simulate_input("weight");
    cx.run_until_parked();
    assert_eq!(keys(&editor, cx), ["aliases", "owner", "state", "weight"]);
    assert!(*changes.borrow() >= 2);

    let weight = uid(&editor, 3, cx);
    editor.update(cx, |e, cx| e.move_field(weight, -1, cx));
    assert_eq!(keys(&editor, cx), ["aliases", "owner", "weight", "state"]);
    let aliases = uid(&editor, 0, cx);
    editor.update(cx, |e, cx| e.move_field(aliases, -1, cx));
    assert_eq!(keys(&editor, cx), ["aliases", "owner", "weight", "state"], "the first field can't move up");
    editor.update(cx, |e, cx| e.move_field(aliases, 1, cx));
    assert_eq!(keys(&editor, cx), ["owner", "aliases", "weight", "state"]);

    *changes.borrow_mut() = 0;
    editor.update(cx, |e, cx| e.remove_field(weight, cx));
    assert_eq!(keys(&editor, cx), ["owner", "aliases", "state"]);
    assert_eq!(*changes.borrow(), 1);
}

#[gpui::test]
fn kinds_and_reference_settings(cx: &mut TestAppContext) {
    let (editor, changes, cx) = open(cx);
    editor.update(cx, |e, cx| e.set_types(vec![(slug("character"), "Character".into()), (slug("location"), "Location".into())], cx));
    cx.run_until_parked();

    // Owner: point it at locations, and allow several.
    let owner = uid(&editor, 1, cx);
    let to = editor.read_with(cx, |e, _| e.rows[1].to.clone());
    to.update(cx, |_, cx| cx.emit(SelectEvent::Confirm(Some(Some("location".into())))));
    editor.update(cx, |e, cx| e.set_multiple(owner, true, cx));
    cx.run_until_parked();
    let field = &result(&editor, cx).unwrap().fields[1];
    assert_eq!((field.to.clone(), field.multiple), (Some(slug("location")), true));
    assert_eq!(*changes.borrow(), 2);

    // As text, the reference settings go.
    let kind = editor.read_with(cx, |e, _| e.rows[1].kind.clone());
    kind.update(cx, |_, cx| cx.emit(SelectEvent::Confirm(Some(Some("text".into())))));
    cx.run_until_parked();
    let field = &result(&editor, cx).unwrap().fields[1];
    assert_eq!((field.kind, field.to.clone(), field.multiple), (FieldKind::Text, None, false));

    // A choice needs options.
    kind.update(cx, |_, cx| cx.emit(SelectEvent::Confirm(Some(Some("enum".into())))));
    cx.run_until_parked();
    assert_eq!(result(&editor, cx).unwrap_err(), "Field “owner” is a choice and needs at least one option.");
    set(|e| e.rows[1].options.clone(), " gold, , silver ", &editor, cx);
    assert_eq!(result(&editor, cx).unwrap().fields[1].options, ["gold", "silver"]);
}

#[gpui::test]
fn invalid_definitions_explain_why(cx: &mut TestAppContext) {
    let (editor, _changes, cx) = open(cx);
    let name = |e: &TypeEditor| e.name.clone();
    let plural = |e: &TypeEditor| e.plural.clone();
    let key = |e: &TypeEditor| e.rows[2].key.clone();

    set(name, "  ", &editor, cx);
    assert_eq!(result(&editor, cx).unwrap_err(), "The type needs a name.");
    set(name, "Item", &editor, cx);

    set(plural, "", &editor, cx);
    assert!(result(&editor, cx).unwrap_err().contains("folder name"));
    set(plural, "Big Things", &editor, cx);
    assert!(result(&editor, cx).unwrap_err().contains("“Big Things” can't be a folder name"));
    set(plural, "types", &editor, cx);
    assert!(result(&editor, cx).unwrap_err().contains("“types”"));
    set(plural, "things", &editor, cx);
    assert_eq!(result(&editor, cx).unwrap().plural, slug("things"));

    set(key, "owner", &editor, cx);
    assert_eq!(result(&editor, cx).unwrap_err(), "Two fields use the key “owner”.");
    set(key, "name", &editor, cx);
    assert!(result(&editor, cx).unwrap_err().contains("“name” is used by every entry"));
    set(key, "Worn-State", &editor, cx);
    assert!(result(&editor, cx).unwrap_err().contains("lowercase letters, digits and underscores"));
    set(key, "worn_state2", &editor, cx);
    assert!(result(&editor, cx).is_ok());

    editor.update(cx, |e, cx| e.set_icon(None, cx));
    assert_eq!(result(&editor, cx).unwrap().icon, None);
}

#[gpui::test]
fn typing_emits_changed(cx: &mut TestAppContext) {
    let (editor, changes, cx) = open(cx);
    editor.update_in(cx, |e, window, cx| e.focus(window, cx));
    cx.simulate_keystrokes("end");
    cx.simulate_input("s");
    cx.run_until_parked();
    assert_eq!(result(&editor, cx).unwrap().name, "Items");
    assert!(*changes.borrow() > 0);

    // Tab moves to the plural.
    cx.simulate_keystrokes("tab");
    cx.simulate_keystrokes("ctrl-a backspace");
    cx.simulate_input("things");
    cx.run_until_parked();
    assert_eq!(result(&editor, cx).unwrap().plural, slug("things"));
}

#[gpui::test]
fn groups_can_be_added_renamed_reordered_and_removed(cx: &mut TestAppContext) {
    let (editor, changes, cx) = open(cx);
    let groups = |editor: &Entity<TypeEditor>, cx: &mut VisualTestContext| -> Vec<(String, String)> {
        result(editor, cx).unwrap().groups.iter().map(|g| (g.id.to_string(), g.name.clone())).collect()
    };
    let name = |ix: usize| move |e: &TypeEditor| e.group_rows()[ix].1.clone();
    let pair = |id: &str, name: &str| (id.to_owned(), name.to_owned());
    assert!(groups(&editor, cx).is_empty());

    editor.update_in(cx, |e, window, cx| e.add_group(window, cx));
    assert_eq!(result(&editor, cx).unwrap_err(), "Group 1 needs a name.");
    set(name(0), "Heir", &editor, cx);
    assert_eq!(groups(&editor, cx), [pair("heir", "Heir")]);
    // Its id follows the name while nothing uses it, and then stays.
    set(name(0), "Heirlooms", &editor, cx);
    assert_eq!(groups(&editor, cx), [pair("heirlooms", "Heirlooms")]);
    let usage = TypeUsage { entities: 3, groups: [("heirlooms".to_owned(), 2)].into() };
    editor.update(cx, |e, cx| e.set_usage(usage, cx));
    set(name(0), "Keepsakes", &editor, cx);
    assert_eq!(groups(&editor, cx), [pair("heirlooms", "Keepsakes")]);

    editor.update_in(cx, |e, window, cx| e.add_group(window, cx));
    set(name(1), "keepsakes", &editor, cx);
    assert!(result(&editor, cx).unwrap_err().contains("Two groups"));
    set(name(1), "Heirlooms", &editor, cx);
    assert_eq!(groups(&editor, cx)[1], pair("heirlooms-2", "Heirlooms"), "ids are unique");

    let second = editor.read_with(cx, |e, _| e.group_rows()[1].0);
    *changes.borrow_mut() = 0;
    editor.update(cx, |e, cx| e.move_group(second, -1, cx));
    assert_eq!(groups(&editor, cx)[0], pair("heirlooms-2", "Heirlooms"));
    editor.update(cx, |e, cx| e.remove_group(second, cx));
    assert_eq!(groups(&editor, cx), [pair("heirlooms", "Keepsakes")]);
    cx.run_until_parked();
    assert_eq!(*changes.borrow(), 2);
}

#[gpui::test]
fn icon_grid_keeps_unknown_names_until_a_choice(cx: &mut TestAppContext) {
    let (editor, changes, cx) = open(cx);
    editor.update_in(cx, |editor, window, cx| {
        editor.ty.icon = Some("unknown-icon".into());
        editor.choose_icon(window, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(result(&editor, cx).unwrap().icon.as_deref(), Some("unknown-icon"));
    editor.update_in(cx, |editor, window, cx| editor.choose_icon(window, cx));
    cx.run_until_parked();
    cx.simulate_input("sailboat");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(result(&editor, cx).unwrap().icon.as_deref(), Some("sailboat"));
    assert_eq!(*changes.borrow(), 1);
}
