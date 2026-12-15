//! Entities: loading, creating and saving sheets, id changes, deletion and
//! mentions.

use super::*;
use crate::entity::{Provenance, Reference};

/// Create an entity and give it aliases.
fn entity_with_aliases(project: &mut Project, kind: &str, name: &str, aliases: &[&str]) -> Slug {
    let id = project.create_entity(&slug(kind), name).unwrap();
    let mut meta = project.entity(&id).unwrap().meta().clone();
    meta.aliases = aliases.iter().map(|a| a.to_string()).collect();
    project.save_entity(meta, "").unwrap();
    id
}

fn set_field(project: &mut Project, id: &Slug, key: &str, value: serde_json::Value) {
    let entity = project.entity(id).unwrap();
    let (mut meta, prose) = (entity.meta().clone(), entity.prose().to_owned());
    meta.set_field(key, Some(value));
    project.save_entity(meta, &prose).unwrap();
}

#[test]
fn loads_entities() {
    let (_dir, project) = temp_project();
    let root = project.root().to_path_buf();
    let chars = root.join("codex/characters");
    fs::create_dir_all(&chars).unwrap();
    fs::write(
        chars.join("mara-voss.md"),
        "---\nid: mara-voss\ntype: character\nname: Mara Voss\naliases: [Mara]\nrole: protagonist\n---\n\nNotes.\n",
    )
    .unwrap();
    let reopened = Project::open(&root).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    let kind = Slug::new("character").unwrap();
    let chars = reopened.entities_of(&kind);
    assert_eq!(chars.len(), 1);
    assert_eq!(chars[0].meta().aliases, vec!["Mara".to_string()]);
    assert_eq!(chars[0].meta().extra["role"], serde_json::json!("protagonist"));
}

#[test]
fn create_entity_writes_a_sheet() {
    let (_dir, mut project) = temp_project();
    let id = project.create_entity(&slug("character"), "  Mara Voss ").unwrap();
    assert_eq!(id.as_str(), "mara-voss");
    let path = project.entity_path(&id).unwrap();
    assert_eq!(path, project.root().join("codex/characters/mara-voss.md"));
    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    let meta = reopened.entity(&id).unwrap().meta();
    assert_eq!((meta.name.as_str(), meta.kind.as_str()), ("Mara Voss", "character"));
    assert_eq!(meta.provenance, Provenance::Human);

    // Ids are unique across types, and across files Longhand didn't load.
    let place = project.create_entity(&slug("location"), "Mara Voss").unwrap();
    assert_eq!(place.as_str(), "mara-voss-2");
    fs::create_dir_all(project.root().join("codex/items")).unwrap();
    fs::write(project.root().join("codex/items/gull.md"), "not loaded yet").unwrap();
    assert_eq!(project.create_entity(&slug("character"), "Gull").unwrap().as_str(), "gull-2");
    assert_eq!(project.create_entity(&slug("concept"), "?!").unwrap().as_str(), "entity");

    assert!(project.create_entity(&slug("starship"), "Gull").is_err());
    assert!(project.create_entity(&slug("character"), "  ").is_err());
    assert_eq!(project.entity_path(&slug("nobody")), None);
}

#[test]
fn save_entity_round_trips_and_flips_agent_to_human() {
    let (_dir, mut project) = temp_project();
    let id = project.create_entity(&slug("character"), "Mara").unwrap();
    let mut meta = project.entity(&id).unwrap().meta().clone();
    meta.provenance = Provenance::Agent;
    meta.set_field("role", Some(serde_json::json!("protagonist")));
    project.overwrite_entity(meta.clone(), "Notes.\n").unwrap();
    assert_eq!(project.entity(&id).unwrap().meta().provenance, Provenance::Agent, "no previous agent edit");

    // Saving without changes doesn't count as an edit.
    project.save_entity(meta.clone(), "Notes.\n").unwrap();
    assert_eq!(project.entity(&id).unwrap().meta().provenance, Provenance::Agent);

    project.save_entity(meta.clone(), "More notes.\n").unwrap();
    assert_eq!(project.entity(&id).unwrap().meta().provenance, Provenance::Human);

    let reopened = Project::open(project.root()).unwrap();
    let entity = reopened.entity(&id).unwrap();
    assert_eq!(entity.meta().provenance, Provenance::Human);
    assert_eq!(entity.meta().field("role"), Some(serde_json::json!("protagonist")));
    assert_eq!(entity.prose(), "More notes.\n");

    let mut other_kind = entity.meta().clone();
    other_kind.kind = slug("location");
    assert!(project.save_entity(other_kind, "").is_err());
}

#[test]
fn entity_changes_on_disk_are_not_overwritten() {
    let (_dir, mut project) = temp_project();
    let id = project.create_entity(&slug("character"), "Mara").unwrap();
    let path = project.entity_path(&id).unwrap();
    let theirs = "---\nid: mara\ntype: character\nname: Mara\naliases: [Miss Voss]\n---\n\nWritten elsewhere.\n";
    fs::write(&path, theirs).unwrap();

    let meta = project.entity(&id).unwrap().meta().clone();
    // Unchanged in memory: nothing to save, so no conflict either.
    project.save_entity(meta.clone(), "").unwrap();
    let err = project.save_entity(meta.clone(), "Mine.").unwrap_err();
    assert!(matches!(err, Error::ChangedOnDisk(_)), "{err}");
    assert!(project.set_entity_provenance(&id, Provenance::Confirmed).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), theirs);

    project.reload_entity(&id).unwrap();
    assert_eq!(project.entity(&id).unwrap().prose(), "Written elsewhere.\n");
    assert_eq!(project.linker().find("Miss Voss").len(), 1, "reload rebuilds the linker");

    fs::write(&path, theirs.replace("elsewhere", "again")).unwrap();
    project.overwrite_entity(meta, "Mine.").unwrap();
    assert!(fs::read_to_string(&path).unwrap().ends_with("\nMine."));
    assert!(project.linker().find("Miss Voss").is_empty());
}

#[test]
fn set_entity_provenance_is_not_an_edit() {
    let (_dir, mut project) = temp_project();
    let id = project.create_entity(&slug("concept"), "The Tide").unwrap();
    let mut meta = project.entity(&id).unwrap().meta().clone();
    meta.provenance = Provenance::Agent;
    project.overwrite_entity(meta, "").unwrap();
    project.set_entity_provenance(&id, Provenance::Confirmed).unwrap();
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.entity(&id).unwrap().meta().provenance, Provenance::Confirmed);
    project.set_entity_provenance(&id, Provenance::Agent).unwrap();
    assert_eq!(project.entity(&id).unwrap().meta().provenance, Provenance::Agent);
}

#[test]
fn change_entity_id_updates_references() {
    let (_dir, mut project) = temp_project();
    let scene = first_scene(&project);
    let mara = project.create_entity(&slug("character"), "Mara").unwrap();
    let tobin = project.create_entity(&slug("character"), "Tobin").unwrap();
    let guild = project.create_entity(&slug("faction"), "Guild").unwrap();
    let coat = project.create_entity(&slug("item"), "Coat").unwrap();
    let port = project.create_entity(&slug("location"), "Port").unwrap();
    set_field(&mut project, &guild, "members", serde_json::json!(["tobin", "mara"]));
    set_field(&mut project, &coat, "owner", serde_json::json!("mara"));
    set_field(&mut project, &port, "within", serde_json::json!("port"));
    let mut meta = project.scene(&scene).unwrap().meta().clone();
    meta.pov = Some(mara.clone());
    project.set_scene_meta(meta).unwrap();

    assert_eq!(
        project.references_to(&mara),
        vec![
            Reference::ScenePov(scene.clone()),
            Reference::EntityField { entity: coat.clone(), field: "owner".into() },
            Reference::EntityField { entity: guild.clone(), field: "members".into() },
        ]
    );
    assert!(project.change_entity_id(&mara, &tobin).is_err(), "taken");

    let voss = slug("mara-voss");
    assert_eq!(project.change_entity_id(&mara, &voss).unwrap(), 3);
    assert!(project.entity(&mara).is_none());
    assert!(!project.root().join("codex/characters/mara.md").exists());
    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert_eq!(reopened.entity(&voss).unwrap().meta().id, voss);
    assert_eq!(reopened.scene(&scene).unwrap().meta().pov, Some(voss.clone()));
    let members = reopened.entity(&guild).unwrap().meta().field("members");
    assert_eq!(members, Some(serde_json::json!(["tobin", "mara-voss"])));
    assert_eq!(reopened.entity(&coat).unwrap().meta().field("owner"), Some(serde_json::json!("mara-voss")));
    assert!(reopened.references_to(&mara).is_empty());
    assert_eq!(reopened.references_to(&voss).len(), 3);

    // An entity that refers to itself.
    let harbour = slug("harbour");
    assert_eq!(project.change_entity_id(&port, &harbour).unwrap(), 1);
    assert_eq!(project.entity(&harbour).unwrap().meta().field("within"), Some(serde_json::json!("harbour")));
    assert_eq!(project.change_entity_id(&harbour, &harbour).unwrap(), 0);
}

#[test]
fn change_entity_id_checks_every_file_first() {
    let (_dir, mut project) = temp_project();
    let scene = first_scene(&project);
    let mara = project.create_entity(&slug("character"), "Mara").unwrap();
    let mut meta = project.scene(&scene).unwrap().meta().clone();
    meta.pov = Some(mara.clone());
    project.set_scene_meta(meta).unwrap();
    let scene_path = project.scene_path(&scene);
    let edited = fs::read_to_string(&scene_path).unwrap() + "Edited elsewhere.\n";
    fs::write(&scene_path, &edited).unwrap();

    let err = project.change_entity_id(&mara, &slug("mara-voss")).unwrap_err();
    assert!(matches!(err, Error::ChangedOnDisk(_)), "{err}");
    assert!(project.entity(&mara).is_some());
    assert!(project.entity_path(&mara).unwrap().is_file());
    assert_eq!(fs::read_to_string(&scene_path).unwrap(), edited);
}

#[test]
fn delete_entity_removes_file_and_links() {
    let (_dir, mut project) = temp_project();
    let scene = first_scene(&project);
    let mara = entity_with_aliases(&mut project, "character", "Mara Voss", &["Mara"]);
    project.save_scene_prose(&scene, "Mara waited.").unwrap();
    assert_eq!(project.mentions().entities_in(&scene), vec![(mara.clone(), 1)]);
    let path = project.entity_path(&mara).unwrap();
    project.delete_entity(&mara).unwrap();
    assert!(!path.exists());
    assert!(project.entity(&mara).is_none());
    assert!(project.linker().is_empty());
    assert!(project.mentions().entities_in(&scene).is_empty());
    assert!(project.delete_entity(&mara).is_err());
}

#[test]
fn mention_index_follows_scenes_and_codex() {
    let (_dir, mut project) = temp_project();
    let chapter = project.structure.sections[0].id.clone();
    let scene = first_scene(&project);
    let mara = entity_with_aliases(&mut project, "character", "Mara Voss", &["Mara"]);
    project.save_scene_prose(&scene, "Mara Voss came in. Mara sat. Tobin didn't.").unwrap();
    assert_eq!(project.mentions().scenes_mentioning(&mara), vec![(scene.clone(), 2)]);

    // A new entity is linked in existing prose at once.
    let tobin = project.create_entity(&slug("character"), "Tobin").unwrap();
    assert_eq!(project.mentions().entities_in(&scene), vec![(mara.clone(), 2), (tobin.clone(), 1)]);

    // Changing aliases rebuilds the linker.
    let mut meta = project.entity(&mara).unwrap().meta().clone();
    meta.aliases.clear();
    project.save_entity(meta, "").unwrap();
    assert_eq!(project.mentions().scenes_mentioning(&mara), vec![(scene.clone(), 1)]);

    // Opening builds the index from the files.
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.mentions().entities_in(&scene), vec![(mara.clone(), 1), (tobin.clone(), 1)]);

    // Renaming a scene's id moves its counts.
    let dock = slug("dockside");
    project.change_scene_id(&scene, &dock).unwrap();
    assert!(project.mentions().entities_in(&scene).is_empty());
    assert_eq!(project.mentions().scenes_mentioning(&tobin), vec![(dock.clone(), 1)]);

    // Reloading counts the prose on disk.
    let path = project.scene_path(&dock);
    let text = fs::read_to_string(&path).unwrap().replace("Tobin", "Nobody");
    fs::write(&path, text).unwrap();
    project.reload_scene(&dock).unwrap();
    assert!(project.mentions().scenes_mentioning(&tobin).is_empty());

    let other = project.create_scene(&chapter, "Other").unwrap();
    project.overwrite_scene_prose(&other, "Tobin.").unwrap();
    assert_eq!(project.mentions().scenes_mentioning(&tobin), vec![(other.clone(), 1)]);
    project.delete_scene(&other).unwrap();
    assert!(project.mentions().scenes_mentioning(&tobin).is_empty());

    // Renaming an entity's id relinks under the new id.
    let voss = slug("voss");
    project.change_entity_id(&mara, &voss).unwrap();
    assert_eq!(project.mentions().scenes_mentioning(&voss), vec![(dock.clone(), 1)]);
}

#[test]
fn mismatched_sheets_are_skipped() {
    let (_dir, project) = temp_project();
    let root = project.root().to_path_buf();
    let chars = root.join("codex/characters");
    fs::create_dir_all(&chars).unwrap();
    fs::write(chars.join("a.md"), "---\nid: b\ntype: character\nname: B\n---\n").unwrap();
    fs::write(chars.join("c.md"), "---\nid: c\ntype: location\nname: C\n---\n").unwrap();
    fs::write(chars.join("d.md"), "Just notes.").unwrap();
    let reopened = Project::open(&root).unwrap();
    assert_eq!(reopened.problems.len(), 2, "{:?}", reopened.problems);
    let ids: Vec<_> = reopened.entities().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, vec!["d"]);
}

#[test]
fn entities_are_in_groups_of_their_type() {
    let (_dir, mut project) = temp_project();
    let character = slug("character");
    let mara = project.create_entity_in(&character, Some(&slug("main")), "Mara").unwrap();
    let tobin = project.create_entity(&character, "Tobin").unwrap();
    let text = fs::read_to_string(project.entity_path(&mara).unwrap()).unwrap();
    assert!(text.contains("\ngroup: main\n"), "{text}");
    assert!(!fs::read_to_string(project.entity_path(&tobin).unwrap()).unwrap().contains("group"));

    let group = |project: &Project, id: &Slug| {
        let meta = project.entity(id).unwrap().meta();
        project.entity_type(&meta.kind).unwrap().group_of(meta).map(|g| g.name.clone())
    };
    assert_eq!(group(&project, &mara).as_deref(), Some("Main"));
    assert_eq!(group(&project, &tobin), None);

    // Removing the group leaves the sheet alone; putting it back, the
    // entity is in it again. Renaming it doesn't touch sheets either.
    let whole = project.entity_type(&character).unwrap().clone();
    let mut without = whole.clone();
    without.groups.retain(|g| g.id != slug("main"));
    project.save_entity_type(&character, without).unwrap();
    assert_eq!(group(&project, &mara), None);
    let mut renamed = whole;
    renamed.groups[0].name = "Leads".into();
    project.save_entity_type(&character, renamed).unwrap();
    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert_eq!(group(&reopened, &mara).as_deref(), Some("Leads"));
}

#[test]
fn a_mistyped_group_is_kept() {
    let (_dir, mut project) = temp_project();
    let mara = project.create_entity(&slug("character"), "Mara").unwrap();
    let path = project.entity_path(&mara).unwrap();
    fs::write(&path, "---\nid: mara\ntype: character\nname: Mara\ngroup: Main Cast!\n---\n").unwrap();
    let mut reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    let mut meta = reopened.entity(&mara).unwrap().meta().clone();
    assert!(reopened.entity_type(&slug("character")).unwrap().group_of(&meta).is_none());
    meta.name = "Mara Voss".into();
    reopened.save_entity(meta, "").unwrap();
    assert!(fs::read_to_string(&path).unwrap().contains("group: Main Cast!"));
}
