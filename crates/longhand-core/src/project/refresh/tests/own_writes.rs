//! What `refresh` leaves alone: Longhand's own writes, an agent's writes
//! through Longhand, a reformatted TOML file, files whose stat is the same.

use super::*;

#[test]
fn own_writes_are_not_changes() {
    let (_dir, mut project) = temp_project();
    assert!(project.refresh().is_empty(), "right after opening");
    let scene = first_scene(&project);
    project.save_document_prose(&scene, PROSE).unwrap();
    comment(&mut project, &scene, 0..9, "Her full name?");
    let chapter = project.create_chapter("Chapter 2").unwrap();
    project.append_document(&chapter, "Arrival").unwrap();
    project.rename_document(&scene, "The tide").unwrap();
    let mara = project.create_entity(&slug("character"), "Mara Voss").unwrap();
    let mut meta = project.entity(&mara).unwrap().meta().clone();
    meta.aliases = vec!["Mara".into()];
    project.save_entity(meta, "Harbour pilot.").unwrap();
    let ship = project.create_entity_subtype(&slug("vehicle"), "Ship").unwrap();
    let mut ty = project.entity_type(&ship).unwrap().clone();
    ty.name = "Vessel".into();
    project.save_entity_type(&ship, ty).unwrap();
    project.add_to_dictionary("Voss").unwrap();
    project.change_entity_id(&mara, &slug("mara")).unwrap();

    assert_eq!(project.refresh(), ExternalChanges::default());
    assert!(project.refresh().is_empty());
    assert!(project.problems.is_empty(), "{:?}", project.problems);
}

#[test]
fn reformatting_a_toml_file_is_not_a_change() {
    let (_dir, mut project) = temp_project();
    project.refresh();
    let path = project.entity_type_path(&slug("character"));
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("# Characters, hand-edited.\n\n{text}\n\n")).unwrap();
    let structure = project.root().join(STRUCTURE_FILE);
    let text = fs::read_to_string(&structure).unwrap();
    fs::write(&structure, format!("{text}\n# a note\n")).unwrap();
    assert!(project.refresh().is_empty());
}

#[test]
fn files_whose_stat_is_unchanged_are_not_read_again() {
    let (_dir, mut project, scene, _) = project_with_content();
    let path = project.document_path(&scene);
    let an_hour_ago = SystemTime::now() - Duration::from_secs(3600);
    let set_time = |path: &Path| {
        fs::File::options().write(true).open(path).unwrap().set_modified(an_hour_ago).unwrap();
    };
    set_time(&path);
    assert!(project.refresh().is_empty());

    // Same length, same time, same file: not read, so not noticed.
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("Nobody", "Nobidy")).unwrap();
    set_time(&path);
    assert!(project.refresh().is_empty());
    // Any other change to the stat is.
    fs::write(&path, text.replace("Nobody", "Nobidy")).unwrap();
    assert_eq!(project.refresh().documents, [scene].into());
}

#[test]
fn agent_writes_are_own_writes_too() {
    use crate::agent::{Agent, AnnotationInput, EntityInput};
    let (_dir, mut project, scene, mara) = project_with_content();
    let agent = Agent { name: "claude".into(), task: None };
    let entity = |kind: &str, id: Option<&str>, name: &str| EntityInput {
        kind: slug(kind),
        id: id.map(slug),
        name: Some(name.into()),
        fields: Default::default(),
        changes: None,
        prose: Some("From the agent.".into()),
        sources: Vec::new(),
        note: String::new(),
    };
    // A new entity, then a change to it (still `agent`): written.
    project.agent_upsert_entity(&agent, entity("character", None, "Reyes")).unwrap();
    project.agent_upsert_entity(&agent, entity("character", Some("reyes"), "Captain Reyes")).unwrap();
    // A new subtype.
    let mut ship = project.entity_type(&slug("item")).unwrap().clone();
    ship.name = "Ship".into();
    ship.plural = slug("ships");
    ship.parent = Some(slug("vehicle"));
    ship.fields.clear();
    project.agent_upsert_entity_type(&agent, &slug("vehicle-ship"), ship, "").unwrap();
    project.agent_upsert_entity(&agent, entity("vehicle-ship", None, "The Gull")).unwrap();
    // An annotation.
    let note = AnnotationInput {
        scene: scene.clone(),
        kind: Kind::Comment,
        quote: "Nobody was waiting".into(),
        paragraph: None,
        occurrence: None,
        body: "Really?".into(),
        replacement: None,
        target: None,
        field: None,
        field_value: None,
        reply_to: None,
    };
    project.agent_add_annotation(&agent, note).unwrap();
    assert!(project.refresh().is_empty());

    // A change to the writer's entity is a proposal: only that flag.
    project.agent_upsert_entity(&agent, entity("character", Some(mara.as_str()), "Mara")).unwrap();
    assert_eq!(project.refresh(), ExternalChanges { record_suggestions: true, ..Default::default() });
    assert!(project.problems.is_empty(), "{:?}", project.problems);
}
