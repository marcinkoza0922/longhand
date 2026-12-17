//! Writer-owned fields in saved projects, exports and changes of identity.

use super::*;
use crate::fields::{Field, FieldKind, Values};
use crate::manuscript::{Book, BookOptions};
use serde_json::json;

fn scene(key: &str, kind: FieldKind) -> Field {
    Field::new("scene", key, key, kind)
}

fn chapter(key: &str, kind: FieldKind) -> Field {
    Field::new("level:chapter", key, key, kind)
}

#[test]
fn distinct_answers_survive_and_never_enter_the_book() {
    let (_dir, mut p) = temp_project();
    let id = first_scene(&p);
    p.save_scene_prose(&id, "Arrival on the **tide**.").unwrap();
    let book = Book::from_project(&p, None, &BookOptions::default()).unwrap();
    let mut tension = scene("tension", FieldKind::Number);
    tension.min = Some(0.);
    tension.max = Some(10.);
    let mut fields = vec![tension, scene("clue", FieldKind::Bool), scene("tags", FieldKind::List),
        chapter("question", FieldKind::Longtext), chapter("opening", FieldKind::Date)];
    assert!(p.set_fields(vec![scene("wrong.key", FieldKind::Text)]).is_err());
    assert_eq!(p.manifest.format, 4);
    p.set_fields(fields.clone()).unwrap();
    assert_eq!(p.manifest.format, 8);
    let path = p.root().join(MANIFEST_FILE);
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("[[manuscript.field]]"), "{text}");
    fs::write(&path, text.replace("name = \"tension\"", "name = \"tension\" # low to high")).unwrap();
    fields[0].name = "Suspense".into();
    fields.swap(1, 2);
    p.set_fields(fields.clone()).unwrap();
    assert!(fs::read_to_string(&path).unwrap().contains("# low to high"));
    assert!(p.set_scene_field(&id, "tension", Some(json!(-1))).is_err());
    assert!(p.set_scene_field(&id, "tension", Some(json!(11))).is_err());
    assert!(p.set_scene_field(&id, "clue", Some(json!("No"))).is_err());
    assert!(p.scene(&id).unwrap().meta().custom.is_empty());
    p.set_scene_field(&id, "tension", Some(json!(0))).unwrap();
    p.set_scene_field(&id, "clue", Some(json!(false))).unwrap();
    p.set_scene_field(&id, "tags", Some(json!([]))).unwrap();
    let ch = slug("chapter-1");
    p.set_section_field(&ch, "question", Some(json!("Why?"))).unwrap();
    assert!(p.set_section_field(&ch, "opening", Some(json!({"at":"2001-02-29"}))).is_err());
    p.set_section_field(&ch, "opening", Some(json!({"at":"2000-02-29"}))).unwrap();
    let new = p.create_chapter("Late").unwrap();
    p.step_section(&new, true).unwrap();
    p.step_section(&new, false).unwrap();
    p.delete_section(&new).unwrap();
    p.save_template(crate::templates::Kind::Scene, None, None, vec![]).unwrap();
    let mut p = Project::open(p.root()).unwrap();
    assert_eq!(p.manifest.format, 8);
    assert_eq!(p.manifest.manuscript.fields, fields);
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    let custom = &p.scene(&id).unwrap().meta().custom;
    assert_eq!(custom["clue"], false);
    assert_eq!(custom["tags"], json!([]));
    assert_eq!(custom["tension"], 0);
    let details = &p.structure.section(&ch).unwrap().custom;
    assert_eq!(details["question"], "Why?");
    assert_eq!(details["opening"], json!({"at":"2000-02-29"}));
    assert_eq!(Book::from_project(&p, None, &BookOptions::default()).unwrap(), book);
    p.set_scene_field(&id, "tags", None).unwrap();
    assert!(!p.scene(&id).unwrap().meta().custom.contains_key("tags"));
}

#[test]
fn typed_references_follow_only_their_own_namespace() {
    let (_dir, mut p) = temp_project();
    let mut location = scene("location", FieldKind::Ref);
    location.to = Some(slug("location"));
    location.multiple = true;
    p.set_fields(vec![location, scene("label", FieldKind::Text), scene("in", FieldKind::Section),
        chapter("location", FieldKind::Ref), chapter("lead", FieldKind::Scene)]).unwrap();
    let original = first_scene(&p);
    let id = slug("chapter-1");
    p.change_scene_id(&original, &id).unwrap();
    p.create_entity(&slug("location"), "Chapter 1").unwrap();
    let other = p.create_entity(&slug("character"), "Other").unwrap();
    assert!(p.set_scene_field(&id, "location", Some(json!([other]))).is_err());
    p.set_scene_field(&id, "location", Some(json!([id]))).unwrap();
    p.set_scene_field(&id, "label", Some(json!(id))).unwrap();
    p.set_scene_field(&id, "in", Some(json!(id))).unwrap();
    p.set_section_field(&id, "location", Some(json!(id))).unwrap();
    p.set_section_field(&id, "lead", Some(json!(id))).unwrap();
    p.change_entity_id(&id, &slug("place")).unwrap();
    p.change_scene_id(&id, &slug("start")).unwrap();
    p.change_section_id(&id, &slug("chapter")).unwrap();
    let p = Project::open(p.root()).unwrap();
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    let custom = &p.scene(&slug("start")).unwrap().meta().custom;
    assert_eq!(custom["in"], "chapter");
    assert_eq!(custom["location"], json!(["place"]));
    assert_eq!(custom["label"], "chapter-1");
    let custom = &p.structure.section(&slug("chapter")).unwrap().custom;
    assert_eq!(custom["lead"], "start");
    assert_eq!(custom["location"], "place");
}

#[test]
fn split_and_merge_require_a_decision_for_every_conflict() {
    let (_dir, mut p) = temp_project();
    let id = first_scene(&p);
    p.save_scene_prose(&id, "A ship.\n\nAn arrival.").unwrap();
    p.set_fields(vec![scene("clue", FieldKind::Bool), scene("next", FieldKind::Scene),
        chapter("lead", FieldKind::Scene)]).unwrap();
    p.set_scene_field(&id, "clue", Some(json!(false))).unwrap();
    let new = p.split_scene(&id, 9, "Arrival").unwrap();
    assert!(p.scene(&new).unwrap().meta().custom.is_empty());
    p.set_scene_field(&new, "clue", Some(json!(true))).unwrap();
    p.set_scene_field(&new, "next", Some(json!(new))).unwrap();
    p.set_section_field(&slug("chapter-1"), "lead", Some(json!(new))).unwrap();
    assert_eq!(p.merge_field_conflicts(&id, &new).unwrap(), ["clue"]);
    assert!(p.merge_scenes(&id, &new, false).is_err());
    assert!(p.scene(&new).is_some());
    let keep = Values::from([("clue".into(), json!(true))]);
    p.merge_scenes_with_fields(&id, &new, false, &keep).unwrap();
    let p = Project::open(p.root()).unwrap();
    assert_eq!(p.scene(&id).unwrap().meta().custom["clue"], true);
    assert_eq!(p.scene(&id).unwrap().meta().custom["next"], json!(id));
    assert_eq!(p.structure.sections[0].custom["lead"], json!(id));
}

#[test]
fn removed_and_out_of_range_values_survive_unrelated_edits() {
    let (_dir, mut p) = temp_project();
    let id = first_scene(&p);
    let mut options = scene("purpose", FieldKind::Enum);
    options.options = vec!["Setup".into(), "Clue".into()];
    options.multiple = true;
    let value = options.parse(&p, "Clue, Setup").unwrap();
    p.set_fields(vec![options.clone()]).unwrap();
    p.set_scene_field(&id, "purpose", Some(value.clone())).unwrap();
    options.options.pop();
    p.set_fields(vec![options]).unwrap();
    assert!(p.problems.iter().any(Problem::is_field_warning));
    p.rename_scene(&id, "Renamed").unwrap();
    p.set_fields(Vec::new()).unwrap();
    assert!(p.problems.is_empty());
    let p = Project::open(p.root()).unwrap();
    assert_eq!(p.scene(&id).unwrap().meta().custom["purpose"], value);
}

#[test]
fn copying_compatible_answers_respects_limits_namespaces_and_existing_answers() {
    let (_dir, mut p) = temp_project();
    let from = scene("old", FieldKind::Number);
    let mut to = scene("new", FieldKind::Number);
    to.max = Some(10.);
    let a = chapter("old", FieldKind::Text);
    let b = chapter("new", FieldKind::Longtext);
    p.set_fields(vec![from.clone(), to.clone(), a.clone(), b.clone()]).unwrap();
    let first = first_scene(&p);
    let ch = slug("chapter-1");
    let over = p.create_scene(&ch, "Over").unwrap();
    let other = p.create_scene(&ch, "Other").unwrap();
    p.set_scene_field(&first, "old", Some(json!(1))).unwrap();
    p.set_scene_field(&over, "old", Some(json!(20))).unwrap();
    p.set_scene_field(&other, "old", Some(json!(4))).unwrap();
    p.set_section_field(&ch, "old", Some(json!("Resolve the argument"))).unwrap();
    let stale = p.field_copies(&from, &to).unwrap();
    assert_eq!(stale.count(), 2);
    p.set_scene_field(&other, "new", Some(json!(0))).unwrap();
    assert!(p.copy_field_answers(&stale).is_err());
    let plan = p.field_copies(&from, &to).unwrap();
    assert_eq!(plan.count(), 1);
    p.copy_field_answers(&plan).unwrap();
    assert!(p.field_copies(&from, &b).is_none());
    p.copy_field_answers(&p.field_copies(&a, &b).unwrap()).unwrap();
    p.set_fields(vec![to, b]).unwrap();
    let p = Project::open(p.root()).unwrap();
    assert_eq!(p.scene(&first).unwrap().meta().custom["old"], 1);
    assert_eq!(p.scene(&first).unwrap().meta().custom["new"], 1);
    assert_eq!(p.scene(&other).unwrap().meta().custom["new"], 0);
    assert!(!p.scene(&over).unwrap().meta().custom.contains_key("new"));
    assert_eq!(p.structure.section(&ch).unwrap().custom["new"], "Resolve the argument");
}
