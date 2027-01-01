//! Agent writes to entity types: creating them, proposing changes to
//! existing ones, and checking their fields.

use super::*;

#[test]
fn creates_types_and_proposes_changes_to_existing_ones() {
    let (_dir, mut project) = project();
    let id = ship_type(&mut project);
    assert!(project.root().join("codex/ships").is_dir());
    project.agent_upsert_entity(&claude(), input("vehicle-ship", None, Some("Gull"), json!({ "tons": 3 }))).unwrap();

    let unchanged = project.entity_type(&id).unwrap().clone();
    assert_eq!(
        project.agent_upsert_entity_type(&claude(), &id, unchanged.clone(), "").unwrap(),
        WriteOutcome::Unchanged { id: id.clone() }
    );

    let mut changed = unchanged.clone();
    changed.fields.push(FieldDef::new("flag", FieldKind::Text));
    let before = fs::read_to_string(project.entity_type_path(&id)).unwrap();
    let outcome = project.agent_upsert_entity_type(&claude(), &id, changed.clone(), "Flags come up.").unwrap();
    let WriteOutcome::Proposed { proposal, path, .. } = outcome else { panic!("{outcome:?}") };
    assert_eq!(path, PathBuf::from(format!("suggestions/{proposal}.toml")));
    assert_eq!(fs::read_to_string(project.entity_type_path(&id)).unwrap(), before, "the type is untouched");
    let p = project.open_record_suggestion(&proposal).unwrap();
    assert_eq!(p.target, Target::EntityType(id.clone()));
    assert_eq!((p.path.as_str(), p.base.as_str()), ("codex/types/vehicle-ship.toml", before.as_str()));
    assert_eq!(p.note, "Flags come up.");

    // The same suggestion again is a no-op; a different one replaces it.
    assert_eq!(
        project.agent_upsert_entity_type(&claude(), &id, changed.clone(), "").unwrap(),
        WriteOutcome::Unchanged { id: id.clone() }
    );
    changed.fields.push(FieldDef::new("home_port", FieldKind::Text));
    let outcome = project.agent_upsert_entity_type(&claude(), &id, changed, "").unwrap();
    assert!(matches!(outcome, WriteOutcome::Proposed { proposal: ref again, .. } if again == &proposal));
    assert_eq!(project.open_record_suggestions().0.len(), 1);

    project.accept_record_suggestion(&proposal).unwrap();
    let keys: Vec<_> = project.entity_type(&id).unwrap().fields.iter().map(|f| f.key.clone()).collect();
    assert!(keys.ends_with(&["flag".to_owned(), "home_port".to_owned()]), "{keys:?}");

    // Default types are the writer's too.
    let mut character = project.entity_type(&slug("character")).unwrap().clone();
    character.icon = Some("person".into());
    let outcome = project.agent_upsert_entity_type(&claude(), &slug("character"), character, "").unwrap();
    assert!(matches!(outcome, WriteOutcome::Proposed { .. }), "{outcome:?}");
}

#[test]
fn checks_types() {
    let (_dir, mut project) = project();
    let parse = |text: &str| toml::from_str::<EntityType>(text).unwrap();
    let id = slug("vehicle-ship");
    let error = message(project.agent_upsert_entity_type(
        &claude(),
        &id,
        parse("name = 'Ship'\nplural = 'ships'\nparent = 'vehicle'\n[[field]]\nkey = 'rig'\nkind = 'enum'\n"),
        "",
    ));
    assert!(error.contains("needs at least one option"), "{error}");
    let error = message(project.agent_upsert_entity_type(
        &claude(),
        &id,
        parse("name = 'Ship'\nplural = 'ships'\nparent = 'vehicle'\n[[field]]\nkey = 'captain'\nkind = 'ref'\nto = 'sailor'\n"),
        "",
    ));
    assert!(error.contains("type sailor, which doesn't exist") && error.contains("character"), "{error}");
    let taken = parse("name = 'Ship'\nplural = 'characters'\nparent = 'vehicle'\n");
    let error = message(project.agent_upsert_entity_type(&claude(), &id, taken, ""));
    assert!(error.contains("already used"), "{error}");
    let error = message(project.agent_upsert_entity_type(&claude(), &id, parse("name = ' '\nplural = 'ships'\nparent = 'vehicle'\n"), ""));
    assert!(error.contains("needs a name"), "{error}");
    // A subtype may refer to itself.
    project
        .agent_upsert_entity_type(
            &claude(),
            &id,
            parse("name = 'Ship'\nplural = 'ships'\nparent = 'vehicle'\n[[field]]\nkey = 'escort'\nkind = 'ref'\nto = 'vehicle-ship'\n"),
            "",
        )
        .unwrap();
}

#[test]
fn extended_field_kinds_check_agent_writes() {
    let (_dir, mut p) = project();
    let kind = slug("vehicle-ship");
    let ty: EntityType = toml::from_str(
        r#"
name = "Ship"
plural = "ships"
parent = "vehicle"
[[field]]
key = "rank"
kind = "number"
min = 1
max = 3
[[field]]
key = "sunk"
kind = "bool"
[[field]]
key = "sails"
kind = "enum"
options = ["red", "blue"]
multiple = true
[[field]]
key = "intro"
kind = "section"
to = "chapter"
"#,
    )
    .unwrap();
    p.agent_upsert_entity_type(&claude(), &kind, ty, "").unwrap();
    for invalid in [json!({"rank": 4}), json!({"sunk": "no"}), json!({"sails": ["green"]}), json!({"intro": "absent"})]
    {
        assert!(p.agent_upsert_entity(&claude(), input("vehicle-ship", None, Some("Gull"), invalid)).is_err());
    }
    let values = json!({"rank": 1, "sunk": false, "sails": ["red", "blue"], "intro": "chapter-1"});
    p.agent_upsert_entity(&claude(), input("vehicle-ship", None, Some("Gull"), values)).unwrap();
    assert_eq!(p.entity(&slug("gull")).unwrap().meta().extra["sunk"], false);
}
