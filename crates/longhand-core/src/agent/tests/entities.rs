//! Agent writes to entities: creating, checking fields against the type,
//! updating the agent's own in place, and suggestions for the writer's.

use super::*;

#[test]
fn accepting_an_explicit_change_protects_an_unreviewed_entry() {
    let (_dir, mut p) = project();
    let id = slug("mara");
    p.agent_upsert_entity(&claude(), input("character", None, Some("Mara"), json!({}))).unwrap();
    let mut change = input("character", Some("mara"), Some("Mara Hall"), json!({}));
    change.note = "Full name".into();
    let (suggestion_id, _) = p.agent_suggest_entry_change(&claude(), change, None).unwrap();
    let update = || input("character", Some("mara"), None, json!({"role":"rival"}));
    p.agent_upsert_entity(&claude(), update()).unwrap();
    p.accept_record_suggestion(&suggestion_id).unwrap();
    let mut reopened = Project::open(p.root()).unwrap();
    let meta = reopened.entity(&id).unwrap().meta();
    assert_eq!(meta.provenance, Provenance::Human);
    assert_eq!(meta.name, "Mara Hall");
    assert_eq!(meta.field("role"), Some(json!("rival")));
    reopened.agent_upsert_entity(&claude(), input("character", Some("mara"), Some("Mary"), json!({}))).unwrap();
    assert_eq!(reopened.entity(&id).unwrap().meta().name, "Mara Hall");
    assert_eq!(reopened.open_record_suggestions().0.len(), 1);
}

#[test]
fn creates_an_entity_as_agent() {
    let (_dir, mut project) = project();
    let mut new = input("character", None, Some("  Mara Voss "), json!({ "role": "protagonist", "aliases": ["Mara"] }));
    new.prose = Some("\n\nGrey eyes.".into());
    let outcome = project.agent_upsert_entity(&claude(), new).unwrap();
    let id = slug("mara-voss");
    let path = PathBuf::from("codex/characters/mara-voss.md");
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
    assert!(error.contains("role (enum: protagonist, antagonist, ally, rival, mentor, other)"), "{error}");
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
    let mut faction_ty = project.entity_type(&slug("faction")).unwrap().clone();
    let mut members_def = FieldDef::new("members", FieldKind::Ref);
    members_def.to = Some(slug("character"));
    members_def.multiple = true;
    faction_ty.fields.push(members_def);
    project.save_entity_type(&slug("faction"), faction_ty).unwrap();
    let mut item_ty = project.entity_type(&slug("item")).unwrap().clone();
    item_ty.fields.push(FieldDef::new("owner", FieldKind::Ref));
    project.save_entity_type(&slug("item"), item_ty).unwrap();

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

#[test]
fn checks_numbers_and_dates() {
    let (_dir, mut project) = project();
    ship_type(&mut project);
    let ship = |fields| input("vehicle-ship", Some("gull"), Some("Gull"), fields);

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
    project.agent_upsert_entity(&claude(), input("vehicle-ship", None, Some("Tern"), json!({ "launched": "1160" }))).unwrap();
    assert_eq!(project.entity(&slug("tern")).unwrap().meta().field("launched"), Some(json!("1160")));
}

#[test]
fn updates_agent_entities_in_place_with_merge_semantics() {
    let (_dir, mut project) = project();
    let fields = json!({ "role": "rival", "summary": "A sailor.", "aliases": ["M"] });
    let mut first = input("character", None, Some("Mara"), fields);
    first.prose = Some("Notes.".into());
    project.agent_upsert_entity(&claude(), first).unwrap();
    let id = slug("mara");

    let change = input("character", Some("mara"), None, json!({ "role": "protagonist", "aliases": null }));
    let outcome = project.agent_upsert_entity(&claude(), change).unwrap();
    assert_eq!(outcome, WriteOutcome::Updated { id: id.clone(), path: PathBuf::from("codex/characters/mara.md") });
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
    let result = project.agent_upsert_entity(&claude(), input("character", Some("mara"), None, json!({ "role": "rival" })));
    assert!(matches!(result, Err(Error::ChangedOnDisk(_))), "{result:?}");
}

#[test]
fn human_and_confirmed_entities_get_proposals() {
    let (_dir, mut project) = project();
    let id = human_entity(&mut project, "character", "Mara", json!({ "role": "rival" }));
    let before = file_text(&project, &id);

    let mut change = input("character", Some("mara"), None, json!({ "role": "protagonist" }));
    change.note = "She drives the plot from scene 3.".into();
    let outcome = project.agent_upsert_entity(&claude(), change).unwrap();
    let WriteOutcome::Proposed { id: target, proposal, path } = outcome.clone() else { panic!("{outcome:?}") };
    assert_eq!(target, id);
    assert!(proposal.starts_with("p-") && proposal.len() == 8, "{proposal}");
    assert_eq!(path, PathBuf::from(format!("suggestions/{proposal}.toml")));
    assert_eq!(outcome.paths(), std::slice::from_ref(&path));
    assert_eq!(file_text(&project, &id), before, "the record itself is untouched");

    let p = project.open_record_suggestion(&proposal).unwrap();
    assert_eq!(p.author, "agent:claude");
    assert_eq!(p.task.as_deref(), Some("Codex pass"));
    assert_eq!(p.note, "She drives the plot from scene 3.");
    assert_eq!(p.target, Target::Entity(id.clone()));
    assert_eq!(p.path, "codex/characters/mara.md");
    assert_eq!(p.base, before);
    assert_eq!(project.record_suggestion_state(&p), RecordSuggestionState::Current);
    assert!(p.proposed.contains("role: protagonist") && p.proposed.contains("provenance: human"), "{}", p.proposed);
    assert!(p.proposed.contains("Written by the writer."), "the prose is kept");

    project.accept_record_suggestion(&proposal).unwrap();
    let meta = project.entity(&id).unwrap().meta();
    assert_eq!(meta.field("role"), Some(json!("protagonist")));
    assert_eq!(meta.provenance, Provenance::Human);

    project.set_entity_provenance(&id, Provenance::Confirmed).unwrap();
    let outcome = project.agent_upsert_entity(&claude(), input("character", Some("mara"), None, json!({ "role": "rival" })));
    let WriteOutcome::Proposed { proposal, .. } = outcome.unwrap() else { panic!() };
    assert!(project.open_record_suggestion(&proposal).unwrap().proposed.contains("provenance: confirmed"));
}

#[test]
fn proposals_are_checked_and_no_op_writes_propose_nothing() {
    let (_dir, mut project) = project();
    let id = human_entity(&mut project, "character", "Mara", json!({ "role": "rival" }));
    let bad = input("character", Some("mara"), None, json!({ "role": "x" }));
    let error = message(project.agent_upsert_entity(&claude(), bad));
    assert!(error.contains("options"), "{error}");
    let mut same = input("character", Some("mara"), Some("Mara"), json!({ "role": "rival" }));
    same.prose = Some("Written by the writer.".into());
    assert_eq!(project.agent_upsert_entity(&claude(), same).unwrap(), WriteOutcome::Unchanged { id });
    assert!(project.open_record_suggestions().0.is_empty());
}

#[test]
fn proposing_again_replaces_and_builds_on_the_earlier_proposal() {
    let (_dir, mut project) = project();
    let id = human_entity(&mut project, "character", "Mara", json!({}));
    let change = |fields| input("character", Some("mara"), None, fields);

    let first = project.agent_upsert_entity(&claude(), change(json!({ "role": "rival" }))).unwrap();
    let WriteOutcome::Proposed { proposal: p1, .. } = first else { panic!() };
    let second = project.agent_upsert_entity(&claude(), change(json!({ "summary": "A sailor." }))).unwrap();
    let WriteOutcome::Proposed { proposal: p2, .. } = second else { panic!() };
    assert_eq!(p1, p2, "one open proposal per record per agent");
    let (all, _) = project.open_record_suggestions();
    assert_eq!(all.len(), 1);
    assert!(all[0].proposed.contains("role: rival") && all[0].proposed.contains("summary: A sailor."), "{}", all[0].proposed);

    // Repeating it changes nothing.
    let again = project.agent_upsert_entity(&claude(), change(json!({ "summary": "A sailor." }))).unwrap();
    assert_eq!(again, WriteOutcome::Unchanged { id: id.clone() });

    // Another agent has its own.
    let other = Agent::from_client_name("Other Tool");
    let theirs = project.agent_upsert_entity(&other, change(json!({ "role": "antagonist" }))).unwrap();
    let WriteOutcome::Proposed { proposal: p3, .. } = theirs else { panic!() };
    assert_ne!(p3, p1);
    assert_eq!(project.open_record_suggestion(&p3).unwrap().author, "agent:other-tool");
    assert!(!project.open_record_suggestion(&p3).unwrap().proposed.contains("summary"), "built on the file, not on claude's proposal");

    // Once the record changes, a new suggestion starts from the file again.
    let meta = project.entity(&id).unwrap().meta().clone();
    project.save_entity(meta, "Rewritten.\n").unwrap();
    let stale = project.open_record_suggestion(&p1).unwrap();
    let same = project.agent_upsert_entity(&claude(), change(json!({ "role": null }))).unwrap();
    assert_eq!(same, WriteOutcome::Unchanged { id: id.clone() });
    assert_eq!(project.open_record_suggestion(&p1).unwrap(), stale, "no compatible edit to withdraw");
    project.agent_upsert_entity(&claude(), change(json!({ "role": "ally" }))).unwrap();
    let p = project.open_record_suggestion(&p1).unwrap();
    assert!(p.proposed.contains("role: ally") && !p.proposed.contains("summary"), "{}", p.proposed);
    assert_eq!(project.record_suggestion_state(&p), RecordSuggestionState::Current);

    // Taking every change back withdraws it.
    let back = project.agent_upsert_entity(&claude(), change(json!({ "role": null }))).unwrap();
    assert_eq!(back, WriteOutcome::Unchanged { id });
    assert!(project.open_record_suggestion(&p1).is_err(), "withdrawn");
    assert_eq!(project.open_record_suggestions().0.len(), 1, "the other agent's stays");
}

#[test]
fn refreshing_sources_then_reverting_an_entry_edit_keeps_explicit_review_independent() {
    let (_dir, mut project) = project();
    let id = human_entity(&mut project, "character", "Mara", json!({}));
    let section = project.structure.sections[0].id.clone();
    let source = project.append_document(&section, "Arrival").unwrap();
    let hash = project.document_hash(&source).unwrap();
    let change = |fields| input("character", Some("mara"), None, fields);
    let mut request = change(json!({ "summary": "A sailor." }));
    request.note = "Check her occupation.".into();
    let (explicit, _) = project.agent_suggest_entry_change(&claude(), request, None).unwrap();
    let original = project.open_record_suggestion(&explicit).unwrap();

    let before = file_text(&project, &id);
    let first = project.agent_upsert_entity(&claude(), change(json!({ "role": "ally" }))).unwrap();
    let WriteOutcome::Proposed { proposal, .. } = first else { panic!() };
    assert_ne!(proposal, explicit);
    let mut refresh = change(json!({}));
    refresh.sources.push(source.clone());
    let outcome = project.agent_upsert_entity(&claude(), refresh).unwrap();
    assert!(matches!(outcome, WriteOutcome::Proposed { proposal: ref next, .. } if next == &proposal));
    let pending = project.open_record_suggestion(&proposal).unwrap();
    assert!(pending.proposed.contains("role: ally") && pending.proposed.contains(&hash));
    assert!(!pending.proposed.contains("A sailor."));
    assert_eq!(file_text(&project, &id), before);

    // Reverting the role leaves just the pending hash to write (docs/spec/agents.md#agent-017).
    let back = project.agent_upsert_entity(&claude(), change(json!({ "role": null }))).unwrap();
    assert!(matches!(back, WriteOutcome::Updated { .. }));
    let meta = project.entity(&id).unwrap().meta();
    assert_eq!(meta.source_hashes[&source], hash);
    assert_eq!(meta.field("role"), None);
    assert_eq!(project.record_suggestion(&proposal).unwrap().status, Decision::Rejected);
    assert_eq!(project.open_record_suggestions().0, [original]);
}

#[test]
fn subtypes_inherit_parent_fields_for_agents() {
    let (_dir, mut project) = project();
    let mut faction_ty = project.entity_type(&slug("faction")).unwrap().clone();
    let mut members_def = FieldDef::new("members", FieldKind::Ref);
    members_def.to = Some(slug("character"));
    members_def.multiple = true;
    faction_ty.fields.push(members_def);
    project.save_entity_type(&slug("faction"), faction_ty).unwrap();
    // character-minor inherits role/born/summary/aliases from character.
    project
        .agent_upsert_entity(&claude(), input("character-minor", None, Some("Reyes"), json!({ "role": "ally" })))
        .unwrap();
    let reyes = project.entity(&slug("reyes")).unwrap();
    assert_eq!(reyes.meta().kind, slug("character-minor"));
    assert_eq!(reyes.meta().field("role"), Some(json!("ally")));
    // A ref targeting `character` accepts subtypes like `character-minor`.
    project
        .agent_upsert_entity(&claude(), input("faction", None, Some("Crew"), json!({ "members": ["reyes"] })))
        .unwrap();
    assert_eq!(project.entity(&slug("crew")).unwrap().meta().field("members"), Some(json!(["reyes"])));
}

#[test]
fn automatic_agent_ids_skip_missing_related_entries() {
    let (_dir, mut p) = project();
    let entry = p.create_entity(&slug("character"), "Mara").unwrap();
    let page = p.create_note(None, "Map", None).unwrap();
    let path = crate::items::ItemPath::from_note(&page).unwrap();
    p.relate(crate::related::Kind::Entry, entry.clone(), &path, None).unwrap();
    p.delete_entity(&entry).unwrap();
    let new = input("character", None, Some("Mara"), json!({}));
    p.agent_upsert_entity(&claude(), new).unwrap();
    assert!(p.entity(&entry).is_none());
    assert!(p.entity(&slug("mara-2")).is_some());
}
