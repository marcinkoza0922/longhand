//! Entity types: creating, saving, checking, renaming and deleting them.

use super::*;
use crate::entity::{FieldDef, FieldKind};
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
fn create_entity_type() {
    let (_dir, mut project) = temp_project();
    let ship = project.create_entity_type(" Ship ").unwrap();
    let ty = project.entity_type(&ship).unwrap();
    assert_eq!((ty.name.as_str(), ty.plural.as_str()), ("Ship", "ships"));
    assert_eq!(ty.id.as_ref(), Some(&ship));
    let keys: Vec<_> = ty.fields.iter().map(|f| (f.key.as_str(), f.kind)).collect();
    assert_eq!(keys, vec![("aliases", FieldKind::List), ("summary", FieldKind::Longtext)]);
    assert!(project.root().join("codex/ships").is_dir());
    let names: Vec<_> = project.entity_type_children(None).into_iter().map(|(_, t)| t.name.as_str()).collect();
    assert_eq!(names, vec!["Character", "Concept", "Event", "Faction", "Institution", "Item", "Language", "Location", "Polity", "Ship", "Species", "Vehicle"]);

    // Duplicate sibling name at top level is refused.
    assert!(project.create_entity_type("Ship").unwrap_err().to_string().contains("already exists"));
    let city = project.create_entity_type("City").unwrap();
    assert_eq!(project.entity_type(&city).unwrap().plural.as_str(), "cities");
    let ty = project.create_entity_type("Type").unwrap();
    assert_eq!(project.entity_type(&ty).unwrap().plural.as_str(), "types-2", "codex/types is taken");
    assert!(project.create_entity_type("…").is_err());
    assert!(project.create_entity_type(" ").is_err());

    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert_eq!(reopened.entity_type(&ship).unwrap().fields.len(), 2);
    assert_eq!(project.create_entity(&ship, "The Gull").unwrap().as_str(), "the-gull");
}

#[test]
fn entity_types_round_trip_with_unknown_keys() {
    let (_dir, project) = temp_project();
    let root = project.root().to_path_buf();
    let text = r#"
name = "Ship"
plural = "ships"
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
    fs::write(root.join("codex/types/ship.toml"), text).unwrap();
    let mut project = Project::open(&root).unwrap();
    let id = slug("ship");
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

    // The default types survive a write unchanged in meaning.
    for (id, _) in entity::DEFAULT_TYPES {
        let id = slug(id);
        let mut project = Project::open(&root).unwrap();
        let before = format!("{:?}", project.entity_type(&id).unwrap());
        project.save_entity_type(&id, project.entity_type(&id).unwrap().clone()).unwrap();
        let after = format!("{:?}", Project::open(&root).unwrap().entity_type(&id).unwrap());
        assert_eq!(before, after);
    }
}

#[test]
fn save_entity_type_validates() {
    let (_dir, mut project) = temp_project();
    let id = slug("character");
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
    check(&mut project, &|t| t.fields.push(FieldDef::new("role", FieldKind::Text)), "more than once");
    check(&mut project, &|t| t.fields.push(FieldDef::new("provenance", FieldKind::Text)), "built in");
    check(&mut project, &|t| t.fields.push(FieldDef::new("Eye Colour", FieldKind::Text)), "lowercase");
    check(&mut project, &|t| t.fields.push(FieldDef::new("mood", FieldKind::Enum)), "option");
    assert_eq!(format!("{:?}", project.entity_type(&id).unwrap()), format!("{base:?}"));

    let mut ty = base.clone();
    ty.name = " People ".into();
    ty.fields.push(FieldDef::new("eye_colour_2", FieldKind::Text));
    let people_id = project.save_entity_type(&id, ty).unwrap();
    assert_eq!(people_id, slug("people"));
    assert_eq!(project.entity_type(&people_id).unwrap().name, "People");
    let names: Vec<_> = project.entity_type_children(None).into_iter().map(|(_, t)| t.name.as_str()).collect();
    assert_eq!(names, vec!["Concept", "Event", "Faction", "Institution", "Item", "Language", "Location", "People", "Polity", "Species", "Vehicle"]);
}

#[test]
fn changing_plural_moves_the_folder() {
    let (_dir, mut project) = temp_project();
    let id = slug("character");
    let mara = project.create_entity(&id, "Mara").unwrap();
    let mut ty = project.entity_type(&id).unwrap().clone();
    ty.plural = slug("people");
    project.save_entity_type(&id, ty.clone()).unwrap();
    assert!(!project.root().join("codex/characters").exists());
    assert_eq!(project.entity_path(&mara).unwrap(), project.root().join("codex/people/mara.md"));
    assert!(project.entity_path(&mara).unwrap().is_file());
    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert!(reopened.entity(&mara).is_some());

    // A non-empty folder in the way is refused; an empty one isn't.
    let crowd = project.root().join("codex/crowd");
    fs::create_dir_all(&crowd).unwrap();
    fs::write(crowd.join("x.md"), "").unwrap();
    ty.plural = slug("crowd");
    assert!(matches!(project.save_entity_type(&id, ty.clone()), Err(Error::Invalid(_))));
    assert!(project.entity_path(&mara).unwrap().is_file());
    fs::create_dir_all(project.root().join("codex/folk")).unwrap();
    ty.plural = slug("folk");
    project.save_entity_type(&id, ty).unwrap();
    assert!(project.root().join("codex/folk/mara.md").is_file());
}

#[test]
fn change_entity_type_id_updates_sheets_and_refs() {
    let (_dir, mut project) = temp_project();
    let mut fty = project.entity_type(&slug("faction")).unwrap().clone();
    let mut members = FieldDef::new("members", FieldKind::Ref);
    members.to = Some(slug("character"));
    members.multiple = true;
    fty.fields.push(members);
    project.save_entity_type(&slug("faction"), fty).unwrap();
    let old = slug("character");
    let new = slug("person");
    let mara = project.create_entity(&old, "Mara").unwrap();
    assert!(project.change_entity_type_id(&old, &slug("location")).is_err());

    project.change_entity_type_id(&old, &new).unwrap();
    assert!(project.entity_type(&old).is_none());
    assert!(!project.entity_type_path(&old).exists());
    assert_eq!(project.entity(&mara).unwrap().meta().kind, new);
    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert_eq!(reopened.entity(&mara).unwrap().meta().kind, new);
    assert_eq!(reopened.entity_type(&new).unwrap().plural.as_str(), "characters");
    let faction = reopened.entity_type(&slug("faction")).unwrap();
    let members = faction.fields.iter().find(|f| f.key == "members").unwrap();
    assert_eq!(members.to.as_ref(), Some(&new));

    // A type that refers to itself follows its own rename.
    project.change_entity_type_id(&slug("location"), &slug("place")).unwrap();
    let place = project.entity_type(&slug("place")).unwrap();
    assert_eq!(place.fields.iter().find(|f| f.key == "within").unwrap().to.as_ref(), Some(&slug("place")));
}

#[test]
fn delete_entity_type() {
    let (_dir, mut project) = temp_project();
    let ship = project.create_entity_type("Ship").unwrap();
    let gull = project.create_entity(&ship, "Gull").unwrap();
    assert!(matches!(project.delete_entity_type(&ship), Err(Error::Invalid(_))));
    project.delete_entity(&gull).unwrap();
    project.delete_entity_type(&ship).unwrap();
    assert!(project.entity_type(&ship).is_none());
    assert!(!project.entity_type_path(&ship).exists());
    assert!(!project.root().join("codex/ships").exists());
    assert!(project.delete_entity_type(&ship).is_err());

    // A folder with other files in it is kept.
    let item = slug("item");
    fs::create_dir_all(project.root().join("codex/items")).unwrap();
    fs::write(project.root().join("codex/items/README.txt"), "mine").unwrap();
    project.delete_entity_type(&item).unwrap();
    assert!(project.root().join("codex/items/README.txt").is_file());
}

#[test]
fn subtypes_folders_and_sibling_uniqueness_are_checked() {
    let (_dir, mut project) = temp_project();
    let ty = project.create_entity_type("Calendar").unwrap();
    assert_eq!(project.entity_type(&ty).unwrap().plural.as_str(), "calendars-2", "codex/calendars is taken");

    // Duplicate sibling names are refused at top level and under the same parent.
    assert!(project.create_entity_type("character").unwrap_err().to_string().contains("already exists"));
    assert!(
        project
            .create_entity_subtype(Some(&slug("character")), "Main")
            .unwrap_err()
            .to_string()
            .contains("already exists")
    );
    // The same name under a different parent is allowed and gets its own derived ID.
    let loc_main = project.create_entity_subtype(Some(&slug("location")), "Main").unwrap();
    assert_eq!(loc_main, slug("location-main"));

    let character = slug("character");
    let before = project.entity_type(&character).unwrap().clone();
    let mut refused = |change: &dyn Fn(&mut EntityType)| {
        let mut ty = before.clone();
        change(&mut ty);
        project.save_entity_type(&character, ty).unwrap_err().to_string()
    };
    assert!(refused(&|ty| ty.plural = slug("calendars")).contains("reserved"));
    assert!(refused(&|ty| ty.fields[0].key = "id".into()).contains("built in"));
    assert!(refused(&|ty| ty.parent = Some(slug("character"))).contains("own parent"));
    assert!(refused(&|ty| ty.parent = Some(slug("character-main"))).contains("own subtypes"));
}

#[test]
fn subtypes_inherit_disable_add_fields_and_derive_ids_on_rename() {
    let (_dir, mut project) = temp_project();
    let mut fty = project.entity_type(&slug("faction")).unwrap().clone();
    let mut members = FieldDef::new("members", FieldKind::Ref);
    members.to = Some(slug("character"));
    members.multiple = true;
    fty.fields.push(members);
    project.save_entity_type(&slug("faction"), fty).unwrap();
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
            "species",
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

    // Disable an inherited field and add a subtype-only field.
    let mut main_ty = project.entity_type(&main).unwrap().clone();
    main_ty.disabled_fields.push("born".into());
    main_ty.fields.push(FieldDef::new("arc", FieldKind::Longtext));
    project.save_entity_type(&main, main_ty.clone()).unwrap();
    let effective: Vec<String> = project.entity_type_effective_fields(&main).into_iter().map(|f| f.key).collect();
    assert_eq!(
        effective,
        [
            "first_name",
            "last_name",
            "aliases",
            "role",
            "species",
            "appearance",
            "summary",
            "relationships",
            "preferences",
            "places",
            "affiliations",
            "politics",
            "possessions",
            "facts",
            "knowledge",
            "arc"
        ]
    );

    // Adding an own field with the same key as an inherited field is refused.
    let mut clash = main_ty.clone();
    clash.fields.push(FieldDef::new("role", FieldKind::Text));
    assert!(project.save_entity_type(&main, clash).unwrap_err().to_string().contains("inherited"));

    // Create an entry of the subtype and rename the parent type: IDs cascade automatically.
    let mara = project.create_entity(&main, "Mara Voss").unwrap();
    let mut char_ty = project.entity_type(&slug("character")).unwrap().clone();
    char_ty.name = "Person".into();
    let new_parent = project.save_entity_type(&slug("character"), char_ty).unwrap();
    assert_eq!(new_parent, slug("person"));

    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.entity_type(&slug("character")).is_none());
    assert!(reopened.entity_type(&slug("character-main")).is_none());
    assert!(reopened.entity_type(&slug("person-main")).is_some());
    assert_eq!(reopened.entity(&mara).unwrap().meta().kind, slug("person-main"));
    let members = reopened.entity_type(&slug("faction")).unwrap().fields.iter().find(|f| f.key == "members").unwrap();
    assert_eq!(members.to, Some(slug("person")));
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
    p.change_scene_id(&first_scene(&p), &old).unwrap();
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
    assert_eq!(p.field_uses(&seen.field("codex:character")).len(), 2);
    p.change_scene_id(&old, &slug("harbour")).unwrap();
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
    let changed = fs::read_to_string(&path).unwrap().replace("Character", "Person");
    fs::write(&path, &changed).unwrap();
    ty.fields.swap(0, 1);
    assert!(matches!(project.save_entity_type(&id, ty), Err(Error::ChangedOnDisk(_))));
    assert_eq!(fs::read_to_string(path).unwrap(), changed);
}

#[test]
fn deleting_codex_types_can_reassign_move_to_notes_or_delete_all_defaults() {
    use crate::project::DeleteTypeEntries;
    use serde_json::json;

    let (_dir, mut p) = temp_project();
    let character = slug("character");
    let location = slug("location");
    let faction = slug("faction");
    let mut fty = p.entity_type(&faction).unwrap().clone();
    let mut members = FieldDef::new("members", FieldKind::Ref);
    members.to = Some(character.clone());
    members.multiple = true;
    fty.fields.push(members);
    p.save_entity_type(&faction, fty).unwrap();
    let mara = p.create_entity(&slug("character-main"), "Mara Voss").unwrap();
    let mut meta = p.entity(&mara).unwrap().meta().clone();
    meta.set_field("role", Some(json!("protagonist")));
    p.save_entity(meta, "Hero of the book.").unwrap();
    let note = p.create_note(None, "Draft bio", Some(&character)).unwrap();

    let impact = p.type_deletion_impact(&character).unwrap();
    assert_eq!(impact.entries, 1);
    assert_eq!(impact.subtypes.len(), 3);
    assert_eq!(impact.template_notes, 1);
    assert!(impact.ref_fields >= 1, "faction.members targets character");

    // Reassign Character -> Location and delete default Character type (and its subtypes).
    let outcome = p.delete_entity_type_with(&character, DeleteTypeEntries::Reassign(location.clone())).unwrap();
    assert_eq!(outcome.reassigned, std::slice::from_ref(&mara));
    assert!(p.entity_type(&character).is_none());
    assert!(p.entity_type(&slug("character-main")).is_none());
    let reopened = Project::open(p.root()).unwrap();
    let moved = reopened.entity(&mara).unwrap();
    assert_eq!(moved.meta().kind, location);
    assert_eq!(moved.meta().field("role"), Some(json!("protagonist")));
    assert_eq!(reopened.note(&note).unwrap().meta().unwrap().template, "location");
    let members = reopened.entity_type(&faction).unwrap().fields.iter().find(|f| f.key == "members").unwrap();
    assert_eq!(members.to, Some(location.clone()));

    // Move Location entries to Notes and delete Location.
    let outcome = p.delete_entity_type_with(&location, DeleteTypeEntries::MoveToNotes).unwrap();
    assert_eq!(outcome.moved_to_notes.len(), 1);
    assert!(p.entity(&mara).is_none());
    assert!(p.entity_type(&location).is_none());
    assert!(p.note(&outcome.moved_to_notes[0].1).is_some());

    // Delete remaining default types even when one has entries.
    let sword = p.create_entity(&slug("item"), "Harbour Blade").unwrap();
    let outcome = p.delete_entity_type_with(&slug("item"), DeleteTypeEntries::Delete).unwrap();
    assert_eq!(outcome.deleted, [sword]);
    p.delete_entity_type_with(&faction, DeleteTypeEntries::Forbid).unwrap();
    p.delete_entity_type_with(&slug("institution"), DeleteTypeEntries::Forbid).unwrap();
    p.delete_entity_type_with(&slug("polity"), DeleteTypeEntries::Forbid).unwrap();
    p.delete_entity_type_with(&slug("species"), DeleteTypeEntries::Forbid).unwrap();
    p.delete_entity_type_with(&slug("language"), DeleteTypeEntries::Forbid).unwrap();
    p.delete_entity_type_with(&slug("vehicle"), DeleteTypeEntries::Forbid).unwrap();
    p.delete_entity_type_with(&slug("concept"), DeleteTypeEntries::Forbid).unwrap();
    p.delete_entity_type_with(&slug("event"), DeleteTypeEntries::Forbid).unwrap();
    let reopened = Project::open(p.root()).unwrap();
    assert_eq!(reopened.entity_types().count(), 0);
}
