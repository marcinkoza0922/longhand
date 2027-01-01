//! Entity types: built-in top-level invariants, subtypes, visibility overrides,
//! saving, checking, renaming and deleting them.

use super::*;
use crate::entity::{FieldDef, FieldKind, FieldOrigin};
use crate::project::entity_types::english_plural;

#[test]
fn english_plurals() {
    for (word, plural) in [
        ("city", "cities"),
        ("day", "days"),
        ("class", "classes"),
        ("box", "boxes"),
        ("church", "churches"),
        ("ship", "ships"),
        ("secret-society", "secret-societies"),
        ("y", "ys"),
    ] {
        assert_eq!(english_plural(word), plural);
    }
}

#[test]
fn create_entity_subtype() {
    let (_dir, mut project) = temp_project();
    let ship = project.create_entity_subtype(&slug("vehicle"), " Ship ").unwrap();
    assert_eq!(ship, slug("vehicle-ship"));
    let ty = project.entity_type(&ship).unwrap();
    assert_eq!((ty.name.as_str(), ty.plural.as_str()), ("Ship", "vehicle-ships"));
    assert_eq!(ty.id.as_ref(), Some(&ship));
    assert_eq!(ty.parent.as_ref(), Some(&slug("vehicle")));
    assert!(ty.fields.is_empty());
    assert!(project.root().join("codex/vehicle-ships").is_dir());

    let names: Vec<_> = project.entity_type_children(None).into_iter().map(|(_, t)| t.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "Character", "Concept", "Creature", "Culture", "Event", "Faction",
            "Institution", "Item", "Language", "Location", "Magic", "Plant",
            "Polity", "Race", "Technology", "Vehicle",
        ]
    );

    // Duplicate sibling name under the same parent is refused.
    assert!(project.create_entity_subtype(&slug("vehicle"), "Ship").unwrap_err().to_string().contains("already exists"));
    assert!(project.create_entity_subtype(&slug("vehicle"), "…").is_err());
    assert!(project.create_entity_subtype(&slug("vehicle"), " ").is_err());

    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert_eq!(reopened.entity_type(&ship).unwrap().parent.as_ref(), Some(&slug("vehicle")));
    assert_eq!(project.create_entity(&ship, "The Gull").unwrap().as_str(), "the-gull");
}

#[test]
fn entity_types_round_trip_with_unknown_keys() {
    let (_dir, project) = temp_project();
    let root = project.root().to_path_buf();
    let text = r#"
name = "Ship"
plural = "ships"
parent = "vehicle"
color = "blue"

[[field]]
key = "class"
kind = "enum"
options = ["sloop", "brig"]
widget = "radio"

[[field]]
key = "captain"
kind = "ref"
to = "character"

[display]
compact = true
"#;
    fs::write(root.join("codex/types/vehicle-ship.toml"), text).unwrap();
    let mut project = Project::open(&root).unwrap();
    let id = slug("vehicle-ship");
    let mut ty = project.entity_type(&id).unwrap().clone();
    ty.icon = Some("anchor".into());
    project.save_entity_type(&id, ty).unwrap();

    let written = fs::read_to_string(project.entity_type_path(&id)).unwrap();
    assert!(!written.contains("help"), "{written}");
    assert!(!written.contains("multiple"), "{written}");
    let reopened = Project::open(&root).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    let ty = reopened.entity_type(&id).unwrap();
    assert_eq!(ty.icon.as_deref(), Some("anchor"));
    assert_eq!(ty.extra["color"].as_str(), Some("blue"));
    assert_eq!(ty.extra["display"]["compact"].as_bool(), Some(true));
    assert_eq!(ty.fields[0].options, vec!["sloop", "brig"]);
    assert_eq!(ty.fields[0].extra["widget"].as_str(), Some("radio"));
    assert_eq!(ty.fields[1].to.as_ref(), Some(&slug("character")));
    assert!(ty.fields[0].to.is_none() && !ty.fields[0].multiple);

    // Every default type survives a write unchanged in meaning.
    for (id, _) in entity::DEFAULT_TYPES {
        let id = slug(id);
        let mut project = Project::open(&root).unwrap();
        let before = format!("{:?}", project.entity_type(&id).unwrap());
        project.save_entity_type(&id, project.entity_type(&id).unwrap().clone()).unwrap();
        let after = format!("{:?}", Project::open(&root).unwrap().entity_type(&id).unwrap());
        assert_eq!(before, after, "round-trip mismatch for {id}");
    }
}

#[test]
fn builtin_top_level_types_cannot_be_renamed_reparented_or_deleted() {
    let (_dir, mut project) = temp_project();
    let character = slug("character");
    let base = project.entity_type(&character).unwrap().clone();

    let mut renamed = base.clone();
    renamed.name = "People".into();
    assert!(project.save_entity_type(&character, renamed).unwrap_err().to_string().contains("cannot be renamed"));

    let mut moved_plural = base.clone();
    moved_plural.plural = slug("people");
    assert!(project.save_entity_type(&character, moved_plural).unwrap_err().to_string().contains("folder name"));

    let mut reparented = base.clone();
    reparented.parent = Some(slug("location"));
    assert!(project.save_entity_type(&character, reparented).unwrap_err().to_string().contains("cannot have a parent"));

    assert!(project.delete_entity_type(&character).unwrap_err().to_string().contains("cannot be deleted"));
    assert!(project.delete_entity_type(&slug("location")).unwrap_err().to_string().contains("cannot be deleted"));

    // Custom fields and icon can be saved on a built-in type, and only custom
    // fields are persisted in its overlay file on disk.
    let mut custom = base;
    custom.icon = Some("smile".into());
    custom.fields.push(FieldDef::new("temperament", FieldKind::Text));
    project.save_entity_type(&character, custom).unwrap();
    let disk_text = fs::read_to_string(project.entity_type_path(&character)).unwrap();
    assert!(disk_text.contains("temperament"), "{disk_text}");
    assert!(!disk_text.contains("first_name"), "built-in field must not be persisted: {disk_text}");

    let reopened = Project::open(project.root()).unwrap();
    let char_ty = reopened.entity_type(&character).unwrap();
    assert_eq!(char_ty.icon.as_deref(), Some("smile"));
    assert!(char_ty.fields.iter().any(|f| f.key == "first_name"));
    assert!(char_ty.fields.iter().any(|f| f.key == "temperament"));
}

#[test]
fn save_entity_type_validates() {
    let (_dir, mut project) = temp_project();
    let id = slug("character-main");
    let base = project.entity_type(&id).unwrap().clone();
    let check = |project: &mut Project, change: &dyn Fn(&mut EntityType), needle: &str| {
        let mut ty = base.clone();
        change(&mut ty);
        match project.save_entity_type(&id, ty) {
            Err(Error::Invalid(message)) => assert!(message.contains(needle), "{message}"),
            other => panic!("expected Invalid containing {needle:?}, got {other:?}"),
        }
    };
    check(&mut project, &|t| t.name = "  ".into(), "name");
    check(&mut project, &|t| t.plural = slug("types"), "reserved");
    check(&mut project, &|t| t.plural = slug("locations"), "Location");
    check(&mut project, &|t| t.fields.push(FieldDef::new("", FieldKind::Text)), "no key");
    check(&mut project, &|t| t.fields.push(FieldDef::new("role", FieldKind::Text)), "inherited");
    check(&mut project, &|t| t.fields.push(FieldDef::new("provenance", FieldKind::Text)), "built in");
    check(&mut project, &|t| t.fields.push(FieldDef::new("Eye Colour", FieldKind::Text)), "lowercase");
    check(&mut project, &|t| t.fields.push(FieldDef::new("mood", FieldKind::Enum)), "option");
    check(&mut project, &|t| t.parent = Some(slug("location")), "cannot be moved");
    assert_eq!(format!("{:?}", project.entity_type(&id).unwrap()), format!("{base:?}"));
}

#[test]
fn deleting_missing_builtin_toml_restores_defaults_on_refresh() {
    let (_dir, mut project) = temp_project();
    let character = slug("character");
    let mut ty = project.entity_type(&character).unwrap().clone();
    ty.hidden_fields.push("born".into());
    project.save_entity_type(&character, ty).unwrap();
    assert!(project.entity_type(&character).unwrap().hidden_fields.contains(&"born".to_owned()));

    fs::remove_file(project.entity_type_path(&character)).unwrap();
    let changes = project.refresh();
    assert!(changes.entity_types.contains(&character));
    let restored = project.entity_type(&character).expect("built-in must never be evicted");
    assert!(restored.hidden_fields.is_empty());
    assert!(restored.fields.iter().any(|f| f.key == "first_name"));
}

#[test]
fn bidirectional_hidden_and_shown_field_inheritance() {
    let (_dir, mut project) = temp_project();
    let character = slug("character");
    let main = slug("character-main");
    let lead = project.create_entity_subtype(&main, "Lead").unwrap();

    // Hide `born` on Character: inherited as hidden on Main and Lead.
    project.set_entity_field_visible(&character, "born", false).unwrap();
    let main_born = project.entity_type_resolved_fields(&main).into_iter().find(|f| f.def.key == "born").unwrap();
    assert!(main_born.hidden);
    assert!(main_born.inherited_hidden);
    assert!(matches!(main_born.origin, FieldOrigin::BuiltIn { .. }));
    assert!(!project.entity_type_effective_fields(&main).iter().any(|f| f.key == "born"));

    // Re-show `born` on Main: visible on Main and Lead, still hidden on Character.
    project.set_entity_field_visible(&main, "born", true).unwrap();
    assert!(project.entity_type_effective_fields(&main).iter().any(|f| f.key == "born"));
    assert!(project.entity_type_effective_fields(&lead).iter().any(|f| f.key == "born"));
    assert!(!project.entity_type_effective_fields(&character).iter().any(|f| f.key == "born"));
    assert_eq!(project.entity_type(&main).unwrap().shown_fields, vec!["born"]);

    // Hide `born` again on Lead: overrides Main's re-show.
    project.set_entity_field_visible(&lead, "born", false).unwrap();
    assert!(!project.entity_type_effective_fields(&lead).iter().any(|f| f.key == "born"));

    // Re-show `born` on Character: Main now inherits visible, so restoring
    // visibility on Main clears its `shown_fields` entry.
    project.set_entity_field_visible(&character, "born", true).unwrap();
    project.set_entity_field_visible(&main, "born", true).unwrap();
    assert!(project.entity_type(&main).unwrap().shown_fields.is_empty());
    assert!(project.entity_type(&main).unwrap().hidden_fields.is_empty());
}

#[test]
fn changing_subtype_plural_moves_the_folder() {
    let (_dir, mut project) = temp_project();
    let id = project.create_entity_subtype(&slug("vehicle"), "Ship").unwrap();
    let gull = project.create_entity(&id, "Gull").unwrap();
    let mut ty = project.entity_type(&id).unwrap().clone();
    ty.plural = slug("vessels");
    project.save_entity_type(&id, ty.clone()).unwrap();
    assert!(!project.root().join("codex/vehicle-ships").exists());
    assert_eq!(project.entity_path(&gull).unwrap(), project.root().join("codex/vessels/gull.md"));
    assert!(project.entity_path(&gull).unwrap().is_file());
    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert!(reopened.entity(&gull).is_some());

    // A non-empty folder in the way is refused; an empty one isn't.
    let crowd = project.root().join("codex/fleet");
    fs::create_dir_all(&crowd).unwrap();
    fs::write(crowd.join("x.md"), "").unwrap();
    ty.plural = slug("fleet");
    assert!(matches!(project.save_entity_type(&id, ty.clone()), Err(Error::Invalid(_))));
    assert!(project.entity_path(&gull).unwrap().is_file());
    fs::create_dir_all(project.root().join("codex/boats")).unwrap();
    ty.plural = slug("boats");
    project.save_entity_type(&id, ty).unwrap();
    assert!(project.root().join("codex/boats/gull.md").is_file());
}

#[test]
fn delete_entity_subtype() {
    let (_dir, mut project) = temp_project();
    let ship = project.create_entity_subtype(&slug("vehicle"), "Ship").unwrap();
    let gull = project.create_entity(&ship, "Gull").unwrap();
    assert!(matches!(project.delete_entity_type(&ship), Err(Error::Invalid(_))));
    project.delete_entity(&gull).unwrap();
    project.delete_entity_type(&ship).unwrap();
    assert!(project.entity_type(&ship).is_none());
    assert!(!project.entity_type_path(&ship).exists());
    assert!(!project.root().join("codex/vehicle-ships").exists());
    assert!(project.delete_entity_type(&ship).is_err());

    // Deleting a subtype with a folder containing other files keeps the folder.
    let sub = project.create_entity_subtype(&slug("item"), "Relic").unwrap();
    fs::create_dir_all(project.root().join("codex/item-relics")).unwrap();
    fs::write(project.root().join("codex/item-relics/README.txt"), "mine").unwrap();
    project.delete_entity_type(&sub).unwrap();
    assert!(project.root().join("codex/item-relics/README.txt").is_file());
}

#[test]
fn subtypes_inherit_hide_add_fields_and_derive_ids_on_rename() {
    let (_dir, mut project) = temp_project();
    let main = slug("character-main");
    let inherited: Vec<String> = project.entity_type_effective_fields(&main).into_iter().map(|f| f.key).collect();
    assert_eq!(
        inherited,
        [
            "first_name",
            "last_name",
            "aliases",
            "role",
            "born",
            "race",
            "appearance",
            "summary",
            "relationships",
            "preferences",
            "places",
            "affiliations",
            "politics",
            "possessions",
            "facts",
            "knowledge"
        ]
    );

    // Hide an inherited field and add a subtype-only field.
    let mut main_ty = project.entity_type(&main).unwrap().clone();
    main_ty.hidden_fields.push("born".into());
    main_ty.fields.push(FieldDef::new("arc", FieldKind::Longtext));
    project.save_entity_type(&main, main_ty.clone()).unwrap();
    let effective: Vec<String> = project.entity_type_effective_fields(&main).into_iter().map(|f| f.key).collect();
    assert!(effective.contains(&"arc".to_owned()));
    assert!(!effective.contains(&"born".to_owned()));

    // Renaming a subtype updates its derived ID and its entities.
    let mara = project.create_entity(&main, "Mara Voss").unwrap();
    let mut renamed = project.entity_type(&main).unwrap().clone();
    renamed.name = "Hero".into();
    let new_id = project.save_entity_type(&main, renamed).unwrap();
    assert_eq!(new_id, slug("character-hero"));

    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.entity_type(&main).is_none());
    assert!(reopened.entity_type(&new_id).is_some());
    assert_eq!(reopened.entity(&mara).unwrap().meta().kind, new_id);
}

#[test]
fn codex_fields_and_notes_keep_typed_manuscript_links_across_id_changes() {
    use serde_json::json;
    let (_dir, mut p) = temp_project();
    let kind = slug("character");
    let mut ty = p.entity_type(&kind).unwrap().clone();
    let mut seen = FieldDef::new("seen", FieldKind::Scene);
    seen.name = "Appears in".into();
    seen.multiple = true;
    let mut introduction = FieldDef::new("intro", FieldKind::Section);
    introduction.to = Some(slug("chapter"));
    let mut rank = FieldDef::new("rank", FieldKind::Number);
    rank.min = Some(0.);
    rank.max = Some(5.);
    let old = slug("chapter-1");
    p.change_document_id(&first_scene(&p), &old).unwrap();
    assert!(seen.field("").validate(&p, &json!([old])).is_ok());
    assert!(introduction.field("").validate(&p, &json!(old)).is_ok());
    assert!(rank.field("").validate(&p, &json!(6)).is_err());
    ty.fields.extend([seen.clone(), introduction, rank, FieldDef::new("missing", FieldKind::Bool)]);
    p.save_entity_type(&kind, ty.clone()).unwrap();

    let id = p.create_entity(&kind, "Mara").unwrap();
    let mut meta = p.entity(&id).unwrap().meta().clone();
    meta.set_field("seen", Some(json!([old, "missing"])));
    meta.set_field("intro", Some(json!(old)));
    meta.set_field("missing", Some(json!(false)));
    meta.set_field("summary", Some(json!(old)));
    p.save_entity(meta.clone(), "Details").unwrap();
    let note = p.create_note(None, "Draft", Some(&kind)).unwrap();
    let mut draft = p.note(&note).unwrap().meta().unwrap().clone();
    draft.extra = meta.extra;
    p.save_note(&note, Some(&draft), "Text").unwrap();
    p.change_document_id(&old, &slug("harbour")).unwrap();
    p.change_section_id(&old, &slug("opening")).unwrap();
    let p = Project::open(p.root()).unwrap();
    assert_eq!(p.entity_type(&kind), Some(&ty));
    for values in [&p.entity(&id).unwrap().meta().extra, &p.note(&note).unwrap().meta().unwrap().extra] {
        assert_eq!(values["seen"], json!(["harbour", "missing"]));
        assert_eq!(values["intro"], "opening");
        assert_eq!(values["summary"], "chapter-1");
        assert_eq!(values["missing"], false);
    }
}

#[test]
fn saving_a_schema_does_not_overwrite_an_external_edit() {
    let (_dir, mut project) = temp_project();
    let id = slug("character");
    let mut ty = project.entity_type(&id).unwrap().clone();
    let path = project.entity_type_path(&id);
    let changed = fs::read_to_string(&path).unwrap().replace("icon = \"user\"", "icon = \"smile\"");
    fs::write(&path, &changed).unwrap();
    ty.hidden_fields.push("born".into());
    assert!(matches!(project.save_entity_type(&id, ty), Err(Error::ChangedOnDisk(_))));
    assert_eq!(fs::read_to_string(path).unwrap(), changed);
}

#[test]
fn deleting_subtypes_can_reassign_move_to_notes_or_delete_entries() {
    use crate::project::DeleteTypeEntries;
    use serde_json::json;

    let (_dir, mut p) = temp_project();
    let character = slug("character");
    let main = slug("character-main");
    let lead = p.create_entity_subtype(&main, "Lead").unwrap();
    let mara = p.create_entity(&lead, "Mara Voss").unwrap();
    let mut meta = p.entity(&mara).unwrap().meta().clone();
    meta.set_field("role", Some(json!("protagonist")));
    p.save_entity(meta, "Hero of the book.").unwrap();
    let note = p.create_note(None, "Draft bio", Some(&main)).unwrap();

    let impact = p.type_deletion_impact(&main).unwrap();
    assert_eq!(impact.entries, 1);
    assert_eq!(impact.subtypes.len(), 1);
    assert_eq!(impact.template_notes, 1);

    // Reassign Main (and Lead) -> Character.
    let outcome = p.delete_entity_type_with(&main, DeleteTypeEntries::Reassign(character.clone())).unwrap();
    assert_eq!(outcome.reassigned, std::slice::from_ref(&mara));
    assert!(p.entity_type(&main).is_none());
    assert!(p.entity_type(&lead).is_none());
    let reopened = Project::open(p.root()).unwrap();
    let moved = reopened.entity(&mara).unwrap();
    assert_eq!(moved.meta().kind, character);
    assert_eq!(moved.meta().field("role"), Some(json!("protagonist")));
    assert_eq!(reopened.note(&note).unwrap().meta().unwrap().template, "character");

    // Move subtype entries to Notes and delete subtype.
    let supporting = slug("character-supporting");
    let jess = p.create_entity(&supporting, "Jess").unwrap();
    let outcome = p.delete_entity_type_with(&supporting, DeleteTypeEntries::MoveToNotes).unwrap();
    assert_eq!(outcome.moved_to_notes.len(), 1);
    assert!(p.entity(&jess).is_none());
    assert!(p.entity_type(&supporting).is_none());
    assert!(p.note(&outcome.moved_to_notes[0].1).is_some());

    // Delete subtype along with its entries.
    let minor = slug("character-minor");
    let guard = p.create_entity(&minor, "Dock Guard").unwrap();
    let outcome = p.delete_entity_type_with(&minor, DeleteTypeEntries::Delete).unwrap();
    assert_eq!(outcome.deleted, [guard]);
    assert!(p.entity_type(&minor).is_none());
}
