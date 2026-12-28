//! Tests for the entity sheet.
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};
use gpui_kit::component::select::SelectEvent;
use longhand_core::Slug;
use longhand_core::entity::{EntityMeta, EntityType};
use serde_json::json;

// Not `use super::*`: that would import GPUI's `test` attribute through
// `gpui_kit::*`, and `#[gpui::test]` expands to a plain `#[test]`.
use super::{Control, EntitySheet, EntitySheetEvent};
use crate::codex::{Cards, EntityCard};

mod changes;
mod dates;
mod extended;
mod view_mode;

const CHARACTER: &str = r#"
name = "Character"
plural = "characters"

[[field]]
key = "aliases"
kind = "list"
help = "Other names."

[[field]]
key = "role"
kind = "enum"
options = ["protagonist", "minor"]

[[field]]
key = "born"
kind = "date"

[[field]]
key = "age"
kind = "number"

[[field]]
key = "nickname"
kind = "text"

[[field]]
key = "summary"
kind = "longtext"

[[field]]
key = "mentor"
kind = "ref"
to = "character"

[[field]]
key = "allies"
kind = "ref"
multiple = true
"#;

// Field indexes in CHARACTER.
const ALIASES: usize = 0;
const ROLE: usize = 1;
const BORN: usize = 2;
const AGE: usize = 3;
const NICKNAME: usize = 4;
const SUMMARY: usize = 5;
const MENTOR: usize = 6;
const ALLIES: usize = 7;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn card(id: &str, name: &str, ty: &str) -> (Slug, EntityCard) {
    let card = EntityCard {
        id: slug(id),
        name: name.into(),
        type_id: slug(ty),
        ancestor_types: Vec::new(),
        type_name: if ty == "character" { "Character".into() } else { "Location".into() },
        aliases: Vec::new(),
        summary: String::new(),
        time_note: None,
        fields: Vec::new(),
    };
    (slug(id), card)
}

fn cards() -> Cards {
    let cards = BTreeMap::from([
        card("mara-voss", "Mara Voss", "character"),
        card("tomas", "Tomas Brandt", "character"),
        card("ilse", "Ilse Brandt", "character"),
        card("harbor", "The Harbor", "location"),
    ]);
    Cards::new(cards, [(slug("character"), "Character".into()), (slug("location"), "Location".into())].into_iter().collect())
}

fn mara() -> EntityMeta {
    let mut meta = EntityMeta::new(slug("mara-voss"), slug("character"), "Mara Voss");
    meta.aliases = vec!["Mara".into()];
    meta.extra.insert("born".into(), json!({ "at": "1158-11-02", "calendar": "calder" }));
    meta.extra.insert("height".into(), json!(170));
    meta.extra.insert("tags".into(), json!(["a", "b"]));
    meta
}

type Log = Rc<RefCell<Vec<String>>>;

/// A sheet in a window with GPUI Kit's `Root` (dialogs need it), and a log
/// of the events it emits.
fn open(
    cx: &mut TestAppContext,
    meta: EntityMeta,
    ty: Option<EntityType>,
) -> (Entity<EntitySheet>, Log, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
        cx.set_reduce_motion(true);
    });
    let slot = Rc::new(RefCell::new(None));
    let log: Log = Rc::default();
    let (_, cx) = cx.add_window_view({
        let (slot, log) = (slot.clone(), log.clone());
        move |window, cx| {
            let sheet = cx.new(|cx| EntitySheet::new(meta, "Prose.", ty, cards(), |_, _| {}, window, cx));
            cx.subscribe(&sheet, move |_, _, event: &EntitySheetEvent, _| {
                log.borrow_mut().push(match event {
                    EntitySheetEvent::ReviewMark(_) | EntitySheetEvent::Review(_) | EntitySheetEvent::Feedback(..) | EntitySheetEvent::FeedbackChanged | EntitySheetEvent::Finding(_) => "feedback".into(),
                    EntitySheetEvent::Changed => "changed".into(),
                    EntitySheetEvent::EditStarted => "edit started".into(),
                    EntitySheetEvent::SaveRequested => "save requested".into(),
                    EntitySheetEvent::EditFinished => "edit finished".into(),
                    EntitySheetEvent::DiagnosticsChanged => return,
                    EntitySheetEvent::SelectionChanged => "selection".into(),
                    EntitySheetEvent::OpenEntity { id, .. } => format!("open {id}"),
                    EntitySheetEvent::OpenManuscript(item) => format!("open {}", item.id()),
                    EntitySheetEvent::AddToDictionary(word) => format!("learn {word}"),
                    EntitySheetEvent::AddToLanguageLexicon(word) => format!("lexicon {word}"),
                    EntitySheetEvent::IgnoreHere { .. }  => "ignore here".into(),
                    EntitySheetEvent::IgnoreDiagnostic { rule, text } => format!("ignore {rule}:{text}"),
                    EntitySheetEvent::MarkUpToDate(id) => format!("up to date {id}"),
                    EntitySheetEvent::Create(create) => format!("create {create:?}"),
                    EntitySheetEvent::ChooseDate(ix) => format!("choose {ix}"),
                    EntitySheetEvent::AddAlias(id, name) => format!("alias of {id} {name}"),
                    EntitySheetEvent::ChangeType(kind) => format!("type {kind}"),
                    EntitySheetEvent::PreviewAt(pt) => format!("preview {pt:?}"),
                    EntitySheetEvent::OpenFact(id) => format!("open fact {id}"),
                    EntitySheetEvent::EditFact(id) => format!("edit fact {id}"),
                    EntitySheetEvent::RemoveSubjectFact { entity, fact } => format!("remove subject {entity} {fact}"),
                    EntitySheetEvent::SetKnowledge { entity, fact } => format!("set knowledge {entity} {fact:?}"),
                    EntitySheetEvent::TrackFieldFact { entity, key, .. } => {
                        format!("track field fact {entity} {key}")
                    }
                    EntitySheetEvent::OpenFactBuilder { entity, category, as_knowledge } => {
                        format!("fact builder {entity:?} {category:?} {as_knowledge}")
                    }
                    EntitySheetEvent::EndOrChangeFact { entity, fact } => format!("end fact {entity} {fact}"),
                    EntitySheetEvent::DeleteFact(id) => format!("delete fact {id}"),
                    EntitySheetEvent::QuickAddRoute { from, to, .. } => format!("add route {from} {to}"),
                    EntitySheetEvent::DeleteRoute(id) => format!("delete route {id}"),
                    EntitySheetEvent::OpenWorldSettings => "open world settings".into(),
                    EntitySheetEvent::EditAppearance { field_index } => format!("edit appearance {field_index}"),
                    EntitySheetEvent::EditAppearanceTable { field_index } => {
                        format!("edit appearance table {field_index}")
                    }
                    EntitySheetEvent::EditLexicon { field_index } => format!("edit lexicon {field_index}"),
                });
            })
            .detach();
            *slot.borrow_mut() = Some(sheet.clone());
            gpui_kit::base::Root::new(sheet, window, cx)
        }
    });
    cx.run_until_parked();
    let sheet = slot.borrow_mut().take().unwrap();
    log.borrow_mut().clear();
    (sheet, log, cx)
}

fn character() -> Option<EntityType> {
    Some(toml::from_str(CHARACTER).unwrap())
}

fn meta(sheet: &Entity<EntitySheet>, cx: &mut VisualTestContext) -> EntityMeta {
    sheet.read_with(cx, |s, cx| s.meta(cx))
}

fn changes(log: &Log) -> usize {
    let n = log.borrow().iter().filter(|e| *e == "changed").count();
    log.borrow_mut().clear();
    n
}

/// Focus a field's text control and replace its text by typing.
fn retype(sheet: &Entity<EntitySheet>, ix: usize, text: &str, cx: &mut VisualTestContext) {
    sheet.update_in(cx, |s, window, cx| match &s.fields[ix].control {
        Control::Line(input) => input.update(cx, |i, cx| i.focus(window, cx)),
        Control::Long(input) => input.update(cx, |i, cx| i.focus(window, cx)),
        _ => panic!("field {ix} has no text"),
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-a backspace");
    if !text.is_empty() {
        cx.simulate_input(text);
    }
    cx.run_until_parked();
}

fn field_error(sheet: &Entity<EntitySheet>, ix: usize, cx: &mut VisualTestContext) -> Option<String> {
    sheet.read_with(cx, |s, _| s.fields[ix].error.as_ref().map(|e| e.to_string()))
}

#[gpui::test]
fn text_fields_update_the_metadata(cx: &mut TestAppContext) {
    let (sheet, log, cx) = open(cx, mara(), character());
    retype(&sheet, NICKNAME, "Ned ", cx);
    assert_eq!(meta(&sheet, cx).extra.get("nickname"), Some(&json!("Ned")));
    assert!(changes(&log) > 0);

    retype(&sheet, SUMMARY, "Quiet. Watchful.", cx);
    assert_eq!(meta(&sheet, cx).extra.get("summary"), Some(&json!("Quiet. Watchful.")));
    assert!(changes(&log) > 0);

    // Clearing a field removes it.
    retype(&sheet, NICKNAME, "", cx);
    assert!(!meta(&sheet, cx).extra.contains_key("nickname"));
    assert!(changes(&log) > 0);
}

#[gpui::test]
fn lists_add_edit_and_remove_items(cx: &mut TestAppContext) {
    let (sheet, log, cx) = open(cx, mara(), character());
    let uid = sheet.read_with(cx, |s, cx| match &s.fields[ALIASES].control {
        Control::List(items) => {
            assert_eq!(items.len(), 1);
            assert_eq!(items[0].input.read(cx).value(), "Mara");
            items[0].uid
        }
        _ => panic!(),
    });
    sheet.update_in(cx, |s, window, cx| s.add_list_item(ALIASES, window, cx));
    cx.run_until_parked();
    cx.simulate_input("Miss Voss");
    cx.run_until_parked();
    let m = meta(&sheet, cx);
    assert_eq!(m.aliases, ["Mara", "Miss Voss"]);
    assert!(!m.extra.contains_key("aliases"), "aliases are not an extra field");
    assert!(changes(&log) > 0);
    sheet.update(cx, |s, cx| s.remove_list_item(ALIASES, uid, cx));
    assert_eq!(meta(&sheet, cx).aliases, ["Miss Voss"]);
}

#[gpui::test]
fn numbers_must_parse(cx: &mut TestAppContext) {
    let (sheet, log, cx) = open(cx, mara(), character());
    retype(&sheet, AGE, "4x", cx);
    assert!(field_error(&sheet, AGE, cx).is_some());
    // "4" was applied before the "x"; the invalid text isn't.
    assert_eq!(meta(&sheet, cx).extra.get("age"), Some(&json!(4)));
    changes(&log);

    cx.simulate_keystrokes("backspace");
    cx.simulate_input("2.5");
    cx.run_until_parked();
    assert_eq!(field_error(&sheet, AGE, cx), None);
    assert_eq!(meta(&sheet, cx).extra.get("age"), Some(&json!(42.5)));
    assert!(changes(&log) > 0);

    retype(&sheet, AGE, "old", cx);
    assert!(field_error(&sheet, AGE, cx).is_some());
    assert_eq!(meta(&sheet, cx).extra.get("age"), None, "cleared by ctrl-a backspace, then not applied");
}

#[gpui::test]
fn a_stored_non_number_is_flagged_but_kept(cx: &mut TestAppContext) {
    let mut m = mara();
    m.extra.insert("age".into(), json!("about 30"));
    let (sheet, _log, cx) = open(cx, m, character());
    assert!(field_error(&sheet, AGE, cx).is_some());
    assert_eq!(meta(&sheet, cx).extra.get("age"), Some(&json!("about 30")));
}

#[gpui::test]
fn choices_set_and_clear_enum_fields(cx: &mut TestAppContext) {
    let (sheet, log, cx) = open(cx, mara(), character());
    let select = sheet.read_with(cx, |s, _| match &s.fields[ROLE].control {
        Control::Choice(select) => select.clone(),
        _ => panic!(),
    });
    select.update(cx, |_, cx| cx.emit(SelectEvent::Confirm(Some(Some("minor".into())))));
    cx.run_until_parked();
    assert_eq!(meta(&sheet, cx).extra.get("role"), Some(&json!("minor")));
    assert_eq!(changes(&log), 1);

    // The empty choice removes the field.
    select.update(cx, |_, cx| cx.emit(SelectEvent::Confirm(Some(None))));
    cx.run_until_parked();
    assert!(!meta(&sheet, cx).extra.contains_key("role"));
    assert_eq!(changes(&log), 1);
}

#[gpui::test]
fn references_are_picked_by_name(cx: &mut TestAppContext) {
    let (sheet, log, cx) = open(cx, mara(), character());
    sheet.update_in(cx, |s, window, cx| s.pick_ref(MENTOR, window, cx));
    cx.run_until_parked();
    cx.simulate_input("tomas");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(meta(&sheet, cx).extra.get("mentor"), Some(&json!("tomas")));
    assert_eq!(changes(&log), 1);
    assert_eq!(sheet.read_with(cx, |s, _| s.ref_label("tomas")), ("Tomas Brandt".into(), true));
    assert_eq!(sheet.read_with(cx, |s, _| s.ref_label("gone")), ("gone (missing)".into(), false));

    // "None" clears it.
    sheet.update_in(cx, |s, window, cx| s.pick_ref(MENTOR, window, cx));
    cx.run_until_parked();
    cx.simulate_input("none");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!meta(&sheet, cx).extra.contains_key("mentor"));

    // Only characters are offered: a location doesn't match.
    sheet.update_in(cx, |s, window, cx| s.pick_ref(MENTOR, window, cx));
    cx.run_until_parked();
    cx.simulate_input("harbor");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!meta(&sheet, cx).extra.contains_key("mentor"));
}

#[gpui::test]
fn multiple_references_add_remove_and_open(cx: &mut TestAppContext) {
    let (sheet, log, cx) = open(cx, mara(), character());
    for name in ["ilse", "harbor"] {
        sheet.update_in(cx, |s, window, cx| s.pick_ref(ALLIES, window, cx));
        cx.run_until_parked();
        cx.simulate_input(name);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
    }
    assert_eq!(meta(&sheet, cx).extra.get("allies"), Some(&json!(["ilse", "harbor"])));
    assert_eq!(changes(&log), 2);

    sheet.update(cx, |s, cx| s.remove_ref(ALLIES, "ilse", cx));
    assert_eq!(meta(&sheet, cx).extra.get("allies"), Some(&json!(["harbor"])));
    sheet.update(cx, |s, cx| s.remove_ref(ALLIES, "harbor", cx));
    assert!(!meta(&sheet, cx).extra.contains_key("allies"));
    assert_eq!(changes(&log), 2);

    sheet.update(cx, |s, cx| s.open_entity("tomas", cx));
    assert_eq!(*log.borrow(), ["open tomas"]);
}

#[gpui::test]
fn cards_refresh_reference_labels(cx: &mut TestAppContext) {
    let mut m = mara();
    m.extra.insert("mentor".into(), json!("newcomer"));
    let (sheet, _log, cx) = open(cx, m, character());
    assert!(!sheet.read_with(cx, |s, _| s.ref_label("newcomer")).1);
    let mut more = (*cards()).clone();
    more.extend([card("newcomer", "The Newcomer", "character")]);
    sheet.update(cx, |s, cx| s.set_cards(Cards::new(more, Default::default()), cx));
    assert_eq!(sheet.read_with(cx, |s, _| s.ref_label("newcomer")), ("The Newcomer".into(), true));
}

#[gpui::test]
fn unknown_fields_are_shown_and_kept(cx: &mut TestAppContext) {
    let (sheet, _log, cx) = open(cx, mara(), character());
    let others = sheet.read_with(cx, |s, _| s.others.clone());
    assert_eq!(others, [("Height".to_string(), "170".to_string()), ("Tags".into(), "a, b".into())]);
    retype(&sheet, NICKNAME, "Ned", cx);
    let m = meta(&sheet, cx);
    assert_eq!(m.extra.get("height"), Some(&json!(170)));
    assert_eq!(m.extra.get("tags"), Some(&json!(["a", "b"])));
}

#[gpui::test]
fn without_a_type_every_field_is_read_only(cx: &mut TestAppContext) {
    let original = mara();
    let (sheet, _log, cx) = open(cx, original.clone(), None);
    sheet.read_with(cx, |s, _| {
        assert!(s.fields.is_empty());
        let labels: Vec<_> = s.others.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(labels, ["Aliases", "Born", "Height", "Tags"]);
    });
    assert_eq!(meta(&sheet, cx), original);
}

#[gpui::test]
fn an_empty_name_keeps_the_last_one(cx: &mut TestAppContext) {
    let (sheet, log, cx) = open(cx, mara(), character());
    sheet.update_in(cx, |s, window, cx| s.focus_name(window, cx));
    cx.simulate_keystrokes("ctrl-a backspace");
    cx.run_until_parked();
    assert_eq!(meta(&sheet, cx).name, "Mara Voss");
    assert_eq!(changes(&log), 0);
    cx.simulate_input("Mara");
    cx.run_until_parked();
    assert_eq!(meta(&sheet, cx).name, "Mara");
    assert!(changes(&log) > 0);
}

#[gpui::test]
fn prose_changes_are_forwarded(cx: &mut TestAppContext) {
    let (sheet, log, cx) = open(cx, mara(), character());
    sheet.update_in(cx, |s, window, cx| s.focus(window, cx));
    cx.simulate_input(" More.");
    cx.run_until_parked();
    assert!(sheet.read_with(cx, |s, cx| s.prose(cx)).contains("More."));
    assert!(changes(&log) > 0);
}

fn focused_field(sheet: &Entity<EntitySheet>, cx: &mut VisualTestContext) -> Option<usize> {
    sheet.update_in(cx, |s, window, cx| {
        s.fields.iter().position(|f| {
            let handle = match &f.control {
                Control::Line(i) => i.read(cx).focus_handle(cx),
                Control::Long(i) => i.read(cx).focus_handle(cx),
                Control::Choice(c) => c.read(cx).focus_handle(cx),
                Control::RefSelect(c) => c.read(cx).focus_handle(cx),
                Control::List(items) => {
                    return items.iter().any(|item| item.input.read(cx).focus_handle(cx).is_focused(window));
                }
                Control::Bool | Control::Ref => return false,
            };
            handle.is_focused(window)
        })
    })
}

#[gpui::test]
fn tab_moves_through_the_form(cx: &mut TestAppContext) {
    let (sheet, _log, cx) = open(cx, mara(), character());
    // All attribute fields stay visible in schema order: Tab moves ALIASES (+ Add) -> ROLE -> BORN.
    sheet.update_in(cx, |s, window, cx| s.focus_fields(window, cx));
    cx.run_until_parked();
    assert_eq!(focused_field(&sheet, cx), Some(ALIASES));
    cx.simulate_keystrokes("tab");
    cx.simulate_keystrokes("tab");
    assert_eq!(focused_field(&sheet, cx), Some(ROLE));
    cx.simulate_keystrokes("tab");
    assert_eq!(focused_field(&sheet, cx), Some(BORN));
    cx.simulate_keystrokes("shift-tab");
    assert_eq!(focused_field(&sheet, cx), Some(ROLE));

    // Tab leaves the promoted summary field rather than indenting it.
    retype(&sheet, SUMMARY, "Quiet.", cx);
    cx.simulate_keystrokes("tab");
    assert_ne!(focused_field(&sheet, cx), Some(SUMMARY));
    assert_eq!(meta(&sheet, cx).extra.get("summary"), Some(&json!("Quiet.")));

    // Shift-Tab from prose returns to the form fields above it.
    sheet.update_in(cx, |s, window, cx| s.focus(window, cx));
    cx.run_until_parked();
    assert!(sheet.update_in(cx, |s, window, cx| s.body.read(cx).text_focused(window, cx)));
    cx.simulate_keystrokes("shift-tab");
    cx.run_until_parked();
    assert!(!sheet.update_in(cx, |s, window, cx| s.body.read(cx).text_focused(window, cx)), "shift-tab leaves notes back to fields");
}

#[gpui::test]
fn tab_reaches_empty_list_add_button(cx: &mut TestAppContext) {
    let mut empty = mara();
    empty.aliases.clear();
    let (sheet, _log, cx) = open(cx, empty, character());
    sheet.update_in(cx, |s, window, cx| s.focus_name(window, cx));
    cx.run_until_parked();
    // Tab from Name lands on the promoted Summary, then the empty aliases Add button, then ROLE.
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    assert_eq!(focused_field(&sheet, cx), Some(SUMMARY));
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    assert_eq!(focused_field(&sheet, cx), None, "focused on empty list Add button, not skipped to ROLE");
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    assert_eq!(focused_field(&sheet, cx), Some(ROLE));
}
