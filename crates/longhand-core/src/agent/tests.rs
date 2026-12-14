//! Agent writes: entity and type upserts, proposals, annotations.

use serde_json::json;

use super::*;
use crate::proposal::ProposalState;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    (dir, project)
}

fn claude() -> Agent {
    Agent { name: "claude".into(), task: Some("Bible pass".into()) }
}

fn input(kind: &str, id: Option<&str>, name: Option<&str>, fields: Value) -> EntityInput {
    let Value::Object(map) = fields else { panic!("fields must be an object") };
    EntityInput {
        kind: slug(kind),
        id: id.map(slug),
        name: name.map(str::to_owned),
        fields: map.into_iter().collect(),
        prose: None,
        sources: Vec::new(),
        note: String::new(),
    }
}

fn message(result: Result<impl std::fmt::Debug>) -> String {
    match result {
        Err(Error::Invalid(message)) => message,
        other => panic!("expected Error::Invalid, got {other:?}"),
    }
}

/// Create an entity as the writer would, with some fields.
fn human_entity(project: &mut Project, kind: &str, name: &str, fields: Value) -> Slug {
    let id = project.create_entity(&slug(kind), name).unwrap();
    let mut meta = project.entity(&id).unwrap().meta().clone();
    for (k, v) in fields.as_object().unwrap() {
        meta.set_field(k, Some(v.clone()));
    }
    project.save_entity(meta, "Written by the writer.\n").unwrap();
    id
}

fn file_text(project: &Project, id: &Slug) -> String {
    fs::read_to_string(project.entity_path(id).unwrap()).unwrap()
}

// ---- Entities -----------------------------------------------------------

#[test]
fn creates_an_entity_as_agent() {
    let (_dir, mut project) = project();
    let mut new = input("character", None, Some("  Mara Voss "), json!({ "role": "protagonist", "aliases": ["Mara"] }));
    new.prose = Some("\n\nGrey eyes.".into());
    let outcome = project.agent_upsert_entity(&claude(), new).unwrap();
    let id = slug("mara-voss");
    let path = PathBuf::from("bible/characters/mara-voss.md");
    assert_eq!(outcome, WriteOutcome::Created { id: id.clone(), path: path.clone() });
    assert_eq!(outcome.paths(), std::slice::from_ref(&path));

    let reopened = Project::open(project.root()).unwrap();
    let entity = reopened.entity(&id).unwrap();
    assert_eq!(entity.meta().name, "Mara Voss");
    assert_eq!(entity.meta().provenance, Provenance::Agent);
    assert_eq!(entity.meta().aliases, ["Mara"]);
    assert_eq!(entity.meta().field("role"), Some(json!("protagonist")));
    assert_eq!(entity.prose(), "Grey eyes.\n");
    assert!(project.root().join(path).is_file());
    assert!(project.linker().has_entity(&id), "the linker knows the new name");
}

#[test]
fn new_ids_are_unique_and_explicit_ids_are_kept() {
    let (_dir, mut project) = project();
    project.create_entity(&slug("location"), "Harbour").unwrap();
    let outcome = project.agent_upsert_entity(&claude(), input("character", None, Some("Harbour"), json!({}))).unwrap();
    assert!(matches!(outcome, WriteOutcome::Created { ref id, .. } if id.as_str() == "harbour-2"), "{outcome:?}");

    let outcome =
        project.agent_upsert_entity(&claude(), input("character", Some("the-captain"), Some("Reyes"), json!({}))).unwrap();
    assert!(matches!(outcome, WriteOutcome::Created { ref id, .. } if id.as_str() == "the-captain"), "{outcome:?}");
}

#[test]
fn refuses_a_second_entity_with_the_same_name_and_no_id() {
    let (_dir, mut project) = project();
    project.agent_upsert_entity(&claude(), input("character", None, Some("Mara Voss"), json!({}))).unwrap();
    let error = message(project.agent_upsert_entity(&claude(), input("character", None, Some("mara voss"), json!({}))));
    assert!(error.contains("already exists (mara-voss)") && error.contains("pass id"), "{error}");
}

#[test]
fn refuses_an_id_of_another_type_and_creating_without_a_name() {
    let (_dir, mut project) = project();
    project.create_entity(&slug("location"), "Harbour").unwrap();
    let error = message(project.agent_upsert_entity(&claude(), input("character", Some("harbour"), Some("H"), json!({}))));
    assert!(error.contains("harbour is a location, not a character"), "{error}");

    let error = message(project.agent_upsert_entity(&claude(), input("character", Some("nobody"), None, json!({}))));
    assert!(error.contains("there's no entity nobody") && error.contains("give its name"), "{error}");
    let error = message(project.agent_upsert_entity(&claude(), input("character", None, Some("  "), json!({}))));
    assert!(error.contains("needs a name"), "{error}");
}

#[test]
fn refuses_unknown_types_and_fields_listing_whats_allowed() {
    let (_dir, mut project) = project();
    let error = message(project.agent_upsert_entity(&claude(), input("ship", None, Some("Gull"), json!({}))));
    assert!(error.contains("no entity type ship") && error.contains("character"), "{error}");

    let error = message(project.agent_upsert_entity(
        &claude(),
        input("character", None, Some("Mara"), json!({ "eyes": "grey", "hair": "red" })),
    ));
    assert!(error.contains("no field \"eyes\"") && error.contains("no field \"hair\""), "{error}");
    assert!(error.contains("role (enum: protagonist, antagonist, supporting, minor)"), "{error}");
    assert!(error.contains("born (date)") && error.contains("aliases (list)"), "{error}");
    assert!(project.entity(&slug("mara")).is_none(), "nothing was written");

    for key in ["name", "id", "type", "provenance"] {
        let error = message(project.agent_upsert_entity(
            &claude(),
            input("character", None, Some("Mara"), json!({ key: "x" })),
        ));
        assert!(error.contains(key), "{error}");
    }
}

#[test]
fn checks_enums_and_lists() {
    let (_dir, mut project) = project();
    let mara = |fields| input("character", None, Some("Mara"), fields);
    let error = message(project.agent_upsert_entity(&claude(), mara(json!({ "role": "hero" }))));
    assert!(error.contains("role can't be \"hero\"") && error.contains("protagonist, antagonist"), "{error}");
    let error = message(project.agent_upsert_entity(&claude(), mara(json!({ "aliases": "Mara" }))));
    assert!(error.contains("aliases takes a list"), "{error}");
    let error = message(project.agent_upsert_entity(
        &claude(),
        input("character", None, Some("Mara"), json!({ "aliases": [["nested"]] })),
    ));
    assert!(error.contains("aliases takes a list of strings"), "{error}");

    project
        .agent_upsert_entity(
            &claude(),
            input("character", None, Some("Mara"), json!({ "role": "Protagonist", "summary": 42 })),
        )
        .unwrap();
    let meta = project.entity(&slug("mara")).unwrap().meta();
    assert_eq!(meta.field("role"), Some(json!("protagonist")), "matched to the option's spelling");
    assert_eq!(meta.field("summary"), Some(json!("42")));
}

#[test]
fn checks_refs() {
    let (_dir, mut project) = project();
    let mara = human_entity(&mut project, "character", "Mara", json!({}));
    let harbour = project.create_entity(&slug("location"), "Harbour").unwrap();
    let new = |fields| input("faction", None, Some("Guild"), fields);

    let error = message(project.agent_upsert_entity(&claude(), new(json!({ "members": ["tobin"] }))));
    assert!(error.contains("there's no entity tobin"), "{error}");
    let error = message(project.agent_upsert_entity(&claude(), new(json!({ "members": [harbour.as_str()] }))));
    assert!(error.contains("members takes character ids, but harbour is a location"), "{error}");
    let error = message(project.agent_upsert_entity(&claude(), new(json!({ "members": mara.as_str() }))));
    assert!(error.contains("members takes a list of entity ids"), "{error}");
    let error = message(project.agent_upsert_entity(&claude(), new(json!({ "members": ["Not An Id"] }))));
    assert!(error.contains("isn't an entity id"), "{error}");

    let error = message(project.agent_upsert_entity(
        &claude(),
        input("item", None, Some("Key"), json!({ "owner": [mara.as_str()] })),
    ));
    assert!(error.contains("owner takes one entity id"), "{error}");
    // `owner` has no `to`: any entity will do.
    project.agent_upsert_entity(&claude(), input("item", None, Some("Key"), json!({ "owner": "harbour" }))).unwrap();
    project.agent_upsert_entity(&claude(), new(json!({ "members": ["mara", "mara"] }))).unwrap();
    assert_eq!(project.entity(&slug("guild")).unwrap().meta().field("members"), Some(json!(["mara"])));
    // A location may be within itself as far as types go; refs to the new
    // entity's own id are allowed.
    let mut own = input("location", Some("quay"), Some("Quay"), json!({ "within": "quay" }));
    own.note = "self".into();
    project.agent_upsert_entity(&claude(), own).unwrap();
}

/// A type with one field of each kind, made through the agent API.
fn ship_type(project: &mut Project) -> Slug {
    let ty: EntityType = toml::from_str(
        r#"
            name = "Ship"
            plural = "ships"

            [[field]]
            key = "tons"
            kind = "number"

            [[field]]
            key = "launched"
            kind = "date"

            [[field]]
            key = "crew"
            kind = "list"

            [[field]]
            key = "captain"
            kind = "ref"
            to = "character"

            [[field]]
            key = "summary"
            kind = "text"
        "#,
    )
    .unwrap();
    let id = slug("ship");
    let outcome = project.agent_upsert_entity_type(&claude(), &id, ty, "Ships matter here.").unwrap();
    assert_eq!(outcome, WriteOutcome::Created { id: id.clone(), path: PathBuf::from("bible/types/ship.toml") });
    id
}

#[test]
fn checks_numbers_and_dates() {
    let (_dir, mut project) = project();
    ship_type(&mut project);
    let ship = |fields| input("ship", Some("gull"), Some("Gull"), fields);

    let error = message(project.agent_upsert_entity(&claude(), ship(json!({ "tons": "heavy" }))));
    assert!(error.contains("tons takes a number"), "{error}");
    let error = message(project.agent_upsert_entity(&claude(), ship(json!({ "launched": ["1158"] }))));
    assert!(error.contains("launched takes a date"), "{error}");
    let error = message(project.agent_upsert_entity(&claude(), ship(json!({ "launched": { "when": "1158" } }))));
    assert!(error.contains("\"when\""), "{error}");
    let error = message(project.agent_upsert_entity(&claude(), ship(json!({ "launched": { "calendar": "calder" } }))));
    assert!(error.contains("launched takes a date"), "{error}");

    project
        .agent_upsert_entity(
            &claude(),
            ship(json!({ "tons": "120.5", "launched": { "at": "1158-11-02", "calendar": "calder" } })),
        )
        .unwrap();
    let meta = project.entity(&slug("gull")).unwrap().meta().clone();
    assert_eq!(meta.field("tons"), Some(json!(120.5)));
    assert_eq!(meta.field("launched"), Some(json!({ "at": "1158-11-02", "calendar": "calder" })));

    // A plain string sets `at` and keeps the calendar, as the sheet does.
    project.agent_upsert_entity(&claude(), ship(json!({ "launched": "1159", "tons": 7 }))).unwrap();
    let meta = project.entity(&slug("gull")).unwrap().meta().clone();
    assert_eq!(meta.field("launched"), Some(json!({ "at": "1159", "calendar": "calder" })));
    assert_eq!(meta.field("tons"), Some(json!(7)));
    project.agent_upsert_entity(&claude(), input("ship", None, Some("Tern"), json!({ "launched": "1160" }))).unwrap();
    assert_eq!(project.entity(&slug("tern")).unwrap().meta().field("launched"), Some(json!("1160")));
}

#[test]
fn updates_agent_entities_in_place_with_merge_semantics() {
    let (_dir, mut project) = project();
    let fields = json!({ "role": "minor", "summary": "A sailor.", "aliases": ["M"] });
    let mut first = input("character", None, Some("Mara"), fields);
    first.prose = Some("Notes.".into());
    project.agent_upsert_entity(&claude(), first).unwrap();
    let id = slug("mara");

    let change = input("character", Some("mara"), None, json!({ "role": "protagonist", "aliases": null }));
    let outcome = project.agent_upsert_entity(&claude(), change).unwrap();
    assert_eq!(outcome, WriteOutcome::Updated { id: id.clone(), path: PathBuf::from("bible/characters/mara.md") });
    let entity = project.entity(&id).unwrap();
    assert_eq!(entity.meta().provenance, Provenance::Agent, "an agent's write keeps it agent");
    assert_eq!(entity.meta().field("role"), Some(json!("protagonist")));
    assert_eq!(entity.meta().field("summary"), Some(json!("A sailor.")), "fields not given stay");
    assert!(entity.meta().aliases.is_empty(), "null removes");
    assert_eq!(entity.prose(), "Notes.\n", "prose stays unless given");

    let mut renamed = input("character", Some("mara"), Some("Mara Voss"), json!({}));
    renamed.prose = Some("New notes.\n".into());
    project.agent_upsert_entity(&claude(), renamed).unwrap();
    let entity = Project::open(project.root()).unwrap().entity(&id).unwrap().clone();
    assert_eq!((entity.meta().name.as_str(), entity.prose()), ("Mara Voss", "New notes.\n"));
    assert_eq!(entity.meta().provenance, Provenance::Agent);

    // The same again changes nothing.
    let mut same = input("character", Some("mara"), Some("Mara Voss"), json!({ "role": "protagonist" }));
    same.prose = Some("New notes.".into());
    assert_eq!(project.agent_upsert_entity(&claude(), same).unwrap(), WriteOutcome::Unchanged { id });
}

#[test]
fn an_agent_entity_changed_on_disk_is_not_overwritten() {
    let (_dir, mut project) = project();
    project.agent_upsert_entity(&claude(), input("character", None, Some("Mara"), json!({}))).unwrap();
    let path = project.entity_path(&slug("mara")).unwrap();
    fs::write(&path, fs::read_to_string(&path).unwrap() + "Edited elsewhere.\n").unwrap();
    let result = project.agent_upsert_entity(&claude(), input("character", Some("mara"), None, json!({ "role": "minor" })));
    assert!(matches!(result, Err(Error::ChangedOnDisk(_))), "{result:?}");
}

#[test]
fn human_and_confirmed_entities_get_proposals() {
    let (_dir, mut project) = project();
    let id = human_entity(&mut project, "character", "Mara", json!({ "role": "minor" }));
    let before = file_text(&project, &id);

    let mut change = input("character", Some("mara"), None, json!({ "role": "protagonist" }));
    change.note = "She drives the plot from scene 3.".into();
    let outcome = project.agent_upsert_entity(&claude(), change).unwrap();
    let WriteOutcome::Proposed { id: target, proposal, path } = outcome.clone() else { panic!("{outcome:?}") };
    assert_eq!(target, id);
    assert!(proposal.starts_with("p-") && proposal.len() == 8, "{proposal}");
    assert_eq!(path, PathBuf::from(format!("proposals/{proposal}.toml")));
    assert_eq!(outcome.paths(), std::slice::from_ref(&path));
    assert_eq!(file_text(&project, &id), before, "the record itself is untouched");

    let p = project.proposal(&proposal).unwrap();
    assert_eq!(p.author, "agent:claude");
    assert_eq!(p.task.as_deref(), Some("Bible pass"));
    assert_eq!(p.note, "She drives the plot from scene 3.");
    assert_eq!(p.target, Target::Entity(id.clone()));
    assert_eq!(p.path, "bible/characters/mara.md");
    assert_eq!(p.base, before);
    assert_eq!(project.proposal_state(&p), ProposalState::Current);
    assert!(p.proposed.contains("role: protagonist") && p.proposed.contains("provenance: human"), "{}", p.proposed);
    assert!(p.proposed.contains("Written by the writer."), "the prose is kept");

    project.accept_proposal(&proposal).unwrap();
    let meta = project.entity(&id).unwrap().meta();
    assert_eq!(meta.field("role"), Some(json!("protagonist")));
    assert_eq!(meta.provenance, Provenance::Human);

    project.set_entity_provenance(&id, Provenance::Confirmed).unwrap();
    let outcome = project.agent_upsert_entity(&claude(), input("character", Some("mara"), None, json!({ "role": "minor" })));
    let WriteOutcome::Proposed { proposal, .. } = outcome.unwrap() else { panic!() };
    assert!(project.proposal(&proposal).unwrap().proposed.contains("provenance: confirmed"));
}

#[test]
fn proposals_are_checked_and_no_op_writes_propose_nothing() {
    let (_dir, mut project) = project();
    let id = human_entity(&mut project, "character", "Mara", json!({ "role": "minor" }));
    let bad = input("character", Some("mara"), None, json!({ "role": "x" }));
    let error = message(project.agent_upsert_entity(&claude(), bad));
    assert!(error.contains("options"), "{error}");
    let mut same = input("character", Some("mara"), Some("Mara"), json!({ "role": "minor" }));
    same.prose = Some("Written by the writer.".into());
    assert_eq!(project.agent_upsert_entity(&claude(), same).unwrap(), WriteOutcome::Unchanged { id });
    assert!(project.proposals().0.is_empty());
}

#[test]
fn proposing_again_replaces_and_builds_on_the_earlier_proposal() {
    let (_dir, mut project) = project();
    let id = human_entity(&mut project, "character", "Mara", json!({}));
    let change = |fields| input("character", Some("mara"), None, fields);

    let first = project.agent_upsert_entity(&claude(), change(json!({ "role": "minor" }))).unwrap();
    let WriteOutcome::Proposed { proposal: p1, .. } = first else { panic!() };
    let second = project.agent_upsert_entity(&claude(), change(json!({ "summary": "A sailor." }))).unwrap();
    let WriteOutcome::Proposed { proposal: p2, .. } = second else { panic!() };
    assert_eq!(p1, p2, "one open proposal per record per agent");
    let (all, _) = project.proposals();
    assert_eq!(all.len(), 1);
    assert!(all[0].proposed.contains("role: minor") && all[0].proposed.contains("summary: A sailor."), "{}", all[0].proposed);

    // Repeating it changes nothing.
    let again = project.agent_upsert_entity(&claude(), change(json!({ "summary": "A sailor." }))).unwrap();
    assert_eq!(again, WriteOutcome::Unchanged { id: id.clone() });

    // Another agent has its own.
    let other = Agent::from_client_name("Other Tool");
    let theirs = project.agent_upsert_entity(&other, change(json!({ "role": "antagonist" }))).unwrap();
    let WriteOutcome::Proposed { proposal: p3, .. } = theirs else { panic!() };
    assert_ne!(p3, p1);
    assert_eq!(project.proposal(&p3).unwrap().author, "agent:other-tool");
    assert!(!project.proposal(&p3).unwrap().proposed.contains("summary"), "built on the file, not on claude's proposal");

    // Once the record changes, a new proposal starts from the file again.
    let meta = project.entity(&id).unwrap().meta().clone();
    project.save_entity(meta, "Rewritten.\n").unwrap();
    project.agent_upsert_entity(&claude(), change(json!({ "role": "supporting" }))).unwrap();
    let p = project.proposal(&p1).unwrap();
    assert!(p.proposed.contains("role: supporting") && !p.proposed.contains("summary"), "{}", p.proposed);
    assert_eq!(project.proposal_state(&p), ProposalState::Current);

    // Taking every change back withdraws it.
    let back = project.agent_upsert_entity(&claude(), change(json!({ "role": null }))).unwrap();
    assert_eq!(back, WriteOutcome::Unchanged { id });
    assert!(project.proposal(&p1).is_err(), "withdrawn");
    assert_eq!(project.proposals().0.len(), 1, "the other agent's stays");
}

// ---- Entity types -------------------------------------------------------

#[test]
fn creates_types_and_proposes_changes_to_existing_ones() {
    let (_dir, mut project) = project();
    let id = ship_type(&mut project);
    assert!(project.root().join("bible/ships").is_dir());
    project.agent_upsert_entity(&claude(), input("ship", None, Some("Gull"), json!({ "tons": 3 }))).unwrap();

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
    assert_eq!(path, PathBuf::from(format!("proposals/{proposal}.toml")));
    assert_eq!(fs::read_to_string(project.entity_type_path(&id)).unwrap(), before, "the type is untouched");
    let p = project.proposal(&proposal).unwrap();
    assert_eq!(p.target, Target::EntityType(id.clone()));
    assert_eq!((p.path.as_str(), p.base.as_str()), ("bible/types/ship.toml", before.as_str()));
    assert_eq!(p.note, "Flags come up.");

    // The same proposal again is a no-op; a different one replaces it.
    assert_eq!(
        project.agent_upsert_entity_type(&claude(), &id, changed.clone(), "").unwrap(),
        WriteOutcome::Unchanged { id: id.clone() }
    );
    changed.fields.push(FieldDef::new("home_port", FieldKind::Text));
    let outcome = project.agent_upsert_entity_type(&claude(), &id, changed, "").unwrap();
    assert!(matches!(outcome, WriteOutcome::Proposed { proposal: ref again, .. } if again == &proposal));
    assert_eq!(project.proposals().0.len(), 1);

    project.accept_proposal(&proposal).unwrap();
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
    let id = slug("ship");
    let error = message(project.agent_upsert_entity_type(
        &claude(),
        &id,
        parse("name = 'Ship'\nplural = 'ships'\n[[field]]\nkey = 'rig'\nkind = 'enum'\n"),
        "",
    ));
    assert!(error.contains("needs at least one option"), "{error}");
    let error = message(project.agent_upsert_entity_type(
        &claude(),
        &id,
        parse("name = 'Ship'\nplural = 'ships'\n[[field]]\nkey = 'captain'\nkind = 'ref'\nto = 'sailor'\n"),
        "",
    ));
    assert!(error.contains("type sailor, which doesn't exist") && error.contains("character"), "{error}");
    let taken = parse("name = 'Ship'\nplural = 'characters'\n");
    let error = message(project.agent_upsert_entity_type(&claude(), &id, taken, ""));
    assert!(error.contains("already used"), "{error}");
    let error = message(project.agent_upsert_entity_type(&claude(), &id, parse("name = ' '\nplural = 'ships'\n"), ""));
    assert!(error.contains("needs a name"), "{error}");
    // A type may refer to itself.
    project
        .agent_upsert_entity_type(
            &claude(),
            &id,
            parse("name = 'Ship'\nplural = 'ships'\n[[field]]\nkey = 'escort'\nkind = 'ref'\nto = 'ship'\n"),
            "",
        )
        .unwrap();
}

// ---- Annotations --------------------------------------------------------

const PROSE: &str =
    "Mara came in on the tide. Nobody was waiting.\n\nThe sea turned with the tide. Mara watched the tide.\n\nShe left.\n";

fn scene_with_prose(project: &mut Project) -> Slug {
    let scene = project.structure.chapters[0].scenes[0].clone();
    project.save_scene_prose(&scene, PROSE).unwrap();
    scene
}

fn note(scene: &Slug, kind: Kind, quote: &str) -> AnnotationInput {
    AnnotationInput {
        scene: scene.clone(),
        kind,
        quote: quote.into(),
        paragraph: None,
        occurrence: None,
        body: "A note.".into(),
        replacement: None,
        target: None,
        reply_to: None,
    }
}

/// The quoted text of an annotation, as placed in the scene.
fn placed(project: &Project, scene: &Slug, id: &str) -> (usize, String) {
    let range = project.annotations(scene).range(id).unwrap();
    (range.start, PROSE[range].to_owned())
}

#[test]
fn adds_a_comment_by_the_agent() {
    let (_dir, mut project) = project();
    let scene = scene_with_prose(&mut project);
    let (id, path) = project.agent_add_annotation(&claude(), note(&scene, Kind::Comment, "Nobody was waiting")).unwrap();
    assert_eq!(path, PathBuf::from(format!("annotations/{scene}.jsonl")));
    assert!(project.root().join(&path).is_file());
    let reopened = Project::open(project.root()).unwrap();
    let set = reopened.annotations(&scene);
    let a = set.get(&id).unwrap();
    assert_eq!((a.kind.clone(), a.author.as_str(), a.body.as_str()), (Kind::Comment, "agent:claude", "A note."));
    assert_eq!(&PROSE[set.range(&id).unwrap()], "Nobody was waiting");
}

#[test]
fn ambiguous_quotes_are_narrowed_by_paragraph_and_occurrence() {
    let (_dir, mut project) = project();
    let scene = scene_with_prose(&mut project);
    let error = message(project.agent_add_annotation(&claude(), note(&scene, Kind::Comment, "the tide")));
    assert!(error.contains("occurs 3 times, in paragraphs 1 and 2 (twice in 2)"), "{error}");
    assert!(error.contains("pass paragraph") && error.contains("occurrence"), "{error}");

    let mut first = note(&scene, Kind::Comment, "the tide");
    first.paragraph = Some(1);
    let id = project.agent_add_annotation(&claude(), first).unwrap().0;
    assert_eq!(placed(&project, &scene, &id), (16, "the tide".into()));

    let mut second = note(&scene, Kind::Comment, "the tide");
    second.paragraph = Some(2);
    let error = message(project.agent_add_annotation(&claude(), second.clone()));
    assert!(error.contains("occurs twice in paragraph 2; pass occurrence"), "{error}");
    second.occurrence = Some(2);
    let id = project.agent_add_annotation(&claude(), second).unwrap().0;
    let last = PROSE.rfind("the tide").unwrap();
    assert_eq!(placed(&project, &scene, &id), (last, "the tide".into()));

    let mut by_occurrence = note(&scene, Kind::Comment, "Mara");
    by_occurrence.occurrence = Some(2);
    let id = project.agent_add_annotation(&claude(), by_occurrence).unwrap().0;
    assert_eq!(placed(&project, &scene, &id).0, PROSE.rfind("Mara").unwrap());

    let mut once = note(&scene, Kind::Comment, "She left");
    once.paragraph = Some(3);
    once.occurrence = Some(1);
    project.agent_add_annotation(&claude(), once).unwrap();
}

#[test]
fn missing_quotes_and_bad_places_are_explained() {
    let (_dir, mut project) = project();
    let scene = scene_with_prose(&mut project);
    let error = message(project.agent_add_annotation(&claude(), note(&scene, Kind::Comment, "nobody came")));
    assert!(error.contains("isn't in the scene's prose") && error.contains("exact text"), "{error}");
    let error = message(project.agent_add_annotation(&claude(), note(&scene, Kind::Comment, "[3] She left.")));
    assert!(error.contains("paragraph number"), "{error}");
    let error = message(project.agent_add_annotation(&claude(), note(&scene, Kind::Comment, "nobody was waiting")));
    assert!(error.contains("capitalization"), "{error}");

    let mut wrong = note(&scene, Kind::Comment, "Nobody");
    wrong.paragraph = Some(2);
    let error = message(project.agent_add_annotation(&claude(), wrong.clone()));
    assert!(error.contains("isn't in paragraph 2; it occurs in paragraph 1"), "{error}");
    wrong.paragraph = Some(9);
    let error = message(project.agent_add_annotation(&claude(), wrong.clone()));
    assert!(error.contains("no paragraph 9: the scene has 3 paragraphs"), "{error}");
    wrong.paragraph = None;
    wrong.occurrence = Some(2);
    let error = message(project.agent_add_annotation(&claude(), wrong));
    assert!(error.contains("no occurrence 2") && error.contains("occurs once"), "{error}");

    let error = message(project.agent_add_annotation(&claude(), note(&scene, Kind::Comment, "")));
    assert!(error.contains("give quote"), "{error}");
    let error = message(project.agent_add_annotation(&claude(), note(&slug("nowhere"), Kind::Comment, "x")));
    assert!(error.contains("no scene nowhere"), "{error}");
    assert!(project.annotations(&scene).is_empty(), "nothing was written");
}

#[test]
fn checks_each_kind() {
    let (_dir, mut project) = project();
    let scene = scene_with_prose(&mut project);
    let error = message(project.agent_add_annotation(&claude(), note(&scene, Kind::Revision, "She left")));
    assert!(error.contains("comment, suggestion, link and no-link"), "{error}");
    let mut empty = note(&scene, Kind::Comment, "She left");
    empty.body = "  ".into();
    assert!(message(project.agent_add_annotation(&claude(), empty)).contains("needs a body"));

    let error = message(project.agent_add_annotation(&claude(), note(&scene, Kind::Suggestion, "She left")));
    assert!(error.contains("needs a replacement"), "{error}");
    let mut same = note(&scene, Kind::Suggestion, "She left");
    same.replacement = Some("She left".into());
    assert!(message(project.agent_add_annotation(&claude(), same)).contains("change nothing"));
    let mut suggestion = note(&scene, Kind::Suggestion, "She left");
    suggestion.body = String::new();
    suggestion.replacement = Some("She went".into());
    let id = project.agent_add_annotation(&claude(), suggestion).unwrap().0;
    assert_eq!(project.annotations(&scene).get(&id).unwrap().replacement.as_deref(), Some("She went"));

    let mut misplaced = note(&scene, Kind::Comment, "She left");
    misplaced.replacement = Some("x".into());
    assert!(message(project.agent_add_annotation(&claude(), misplaced)).contains("only for suggestions"));

    let error = message(project.agent_add_annotation(&claude(), note(&scene, Kind::Link, "She left")));
    assert!(error.contains("needs a target"), "{error}");
    let mut link = note(&scene, Kind::Link, "Nobody");
    link.target = Some(slug("nobody"));
    assert!(message(project.agent_add_annotation(&claude(), link.clone())).contains("no entity nobody"));
    project.agent_upsert_entity(&claude(), input("character", None, Some("Nobody"), json!({}))).unwrap();
    let id = project.agent_add_annotation(&claude(), link).unwrap().0;
    assert_eq!(project.annotations(&scene).get(&id).unwrap().target, Some(slug("nobody")));

    let mut no_link = note(&scene, Kind::NoLink, "Mara");
    no_link.occurrence = Some(1);
    project.agent_add_annotation(&claude(), no_link).unwrap();
    assert_eq!(project.annotations(&scene).link_overrides().len(), 2);
}

#[test]
fn replies_go_to_top_level_comments() {
    let (_dir, mut project) = project();
    let scene = scene_with_prose(&mut project);
    let comment = project.agent_add_annotation(&claude(), note(&scene, Kind::Comment, "She left")).unwrap().0;
    let reply = |to: &str| AnnotationInput {
        quote: String::new(),
        reply_to: Some(to.into()),
        body: "Agreed.".into(),
        ..note(&scene, Kind::Comment, "")
    };
    let id = project.agent_add_annotation(&claude(), reply(&comment)).unwrap().0;
    let set = project.annotations(&scene);
    assert_eq!(set.get(&id).unwrap().reply_to.as_deref(), Some(comment.as_str()));
    assert!(set.get(&id).unwrap().anchor.is_none());
    assert_eq!(set.replies(&comment).count(), 1);

    assert!(message(project.agent_add_annotation(&claude(), reply(&id))).contains("itself a reply"));
    assert!(message(project.agent_add_annotation(&claude(), reply("ffffff"))).contains("no annotation ffffff"));
    let with_quote = AnnotationInput { quote: "She left".into(), ..reply(&comment) };
    assert!(message(project.agent_add_annotation(&claude(), with_quote)).contains("no quote"));
    let mut suggestion = note(&scene, Kind::Suggestion, "Mara came");
    suggestion.replacement = Some("Mara sailed".into());
    let suggestion = project.agent_add_annotation(&claude(), suggestion).unwrap().0;
    assert!(message(project.agent_add_annotation(&claude(), reply(&suggestion))).contains("only comments take replies"));
}

#[test]
fn resolves_only_the_agents_own_annotations() {
    let (_dir, mut project) = project();
    let scene = scene_with_prose(&mut project);
    let agent = claude();
    let comment = project.agent_add_annotation(&agent, note(&scene, Kind::Comment, "She left")).unwrap().0;
    let reply = AnnotationInput { quote: String::new(), reply_to: Some(comment.clone()), ..note(&scene, Kind::Comment, "") };
    let reply = project.agent_add_annotation(&agent, reply).unwrap().0;
    let mut suggestion = note(&scene, Kind::Suggestion, "Mara came");
    suggestion.replacement = Some("Mara sailed".into());
    let suggestion = project.agent_add_annotation(&agent, suggestion).unwrap().0;
    let mut link = note(&scene, Kind::NoLink, "Nobody");
    link.body = String::new();
    let link = project.agent_add_annotation(&agent, link).unwrap().0;

    // The writer's comment.
    let mut set = project.annotations(&scene);
    let prose = project.scene(&scene).unwrap().prose().to_owned();
    let mut theirs = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
    theirs.body = "Mine.".into();
    let theirs = set.add(theirs, Some(0..4), &prose);
    project.set_annotations(&scene, set).unwrap();

    let error = message(project.agent_resolve_annotation(&agent, &scene, &theirs));
    assert!(error.contains("by the writer") && error.contains("only resolve your own"), "{error}");
    let other = Agent::from_client_name("Other");
    assert!(message(project.agent_resolve_annotation(&other, &scene, &comment)).contains("by agent:claude"));
    assert!(message(project.agent_resolve_annotation(&agent, &scene, &reply)).contains("is a reply"));
    assert!(message(project.agent_resolve_annotation(&agent, &scene, &link)).contains("only comments and suggestions"));
    assert!(message(project.agent_resolve_annotation(&agent, &scene, "ffffff")).contains("no annotation"));

    let path = project.agent_resolve_annotation(&agent, &scene, &comment).unwrap();
    assert_eq!(path, PathBuf::from(format!("annotations/{scene}.jsonl")));
    project.agent_resolve_annotation(&agent, &scene, &suggestion).unwrap();
    let set = Project::open(project.root()).unwrap().annotations(&scene);
    assert_eq!(set.get(&comment).unwrap().status, Status::Resolved);
    assert_eq!(set.get(&reply).unwrap().status, Status::Resolved, "the thread is resolved");
    assert_eq!(set.get(&suggestion).unwrap().status, Status::Rejected, "a suggestion is withdrawn");
    assert_eq!(set.get(&theirs).unwrap().status, Status::Open);

    // Already closed: fine.
    project.agent_resolve_annotation(&agent, &scene, &comment).unwrap();
}

#[test]
fn quote_messages() {
    assert_eq!(where_(&[3]), "paragraph 3");
    assert_eq!(where_(&[2, 5, 5, 7]), "paragraphs 2, 5 and 7 (twice in 5)");
    assert_eq!(locate_quote("ab ab", "ab", None, Some(2)), Ok(3..5));
    assert_eq!(locate_quote("aaa", "aa", None, Some(2)), Ok(1..3), "overlapping occurrences count");
    assert_eq!(locate_quote("é é", "é", Some(1), Some(2)), Ok(3..5));
    let long = "word ".repeat(30);
    let error = locate_quote("", &long, None, None).unwrap_err();
    assert!(error.contains('…') && error.len() < long.len() + 300, "{error}");
}
