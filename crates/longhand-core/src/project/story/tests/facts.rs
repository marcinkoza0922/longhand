//! Tests for fact subjects, date-anchored knowledge changes, Codex
//! Knowledge/Facts field validation, canonical vs. metadata fields, lazy
//! field-backed fact promotion/sync, and section-level thread inheritance.

use serde_json::json;

use super::{project as temp_project, slug};
use crate::Project;
use crate::entity::{ChangeAnchor, FieldChange, FieldDef, FieldKind, StoryPoint};
use crate::story::knowledge::{Order, Step, state_at_point};
use crate::story::records::{Anchor, Change, CharacterStates, Fact, KnowledgeState, Thread};
use crate::story::{FactObject, FactStructure, SpanAnchor};

#[test]
fn canonical_codex_fields_promote_lazily_and_sync_on_edit() {
    let (_dir, mut project) = temp_project();
    let mara = project.create_entity(&slug("character"), "Mara Voss").unwrap();
    let mut meta = project.entity(&mara).unwrap().meta().clone();
    meta.aliases = vec!["Miss Voss".into()];
    meta.extra.insert("born".into(), json!({ "at": "1158-11-02" }));
    meta.extra.insert("role".into(), json!("protagonist"));
    meta.extra.insert("summary".into(), json!("A harbour clerk."));
    meta.changes.push(FieldChange {
        field: "last_name".into(),
        from: ChangeAnchor::Date { at: "1182-05-01".into(), calendar: None },
        until: None,
        value: json!("Kader"),
        note: "Married Tobin".into(),
    });
    project.save_entity(meta, "").unwrap();

    // Authorial metadata fields (`role`, `summary`) are excluded from canonical candidates.
    let candidates = project.canonical_field_facts(&mara);
    assert!(candidates.iter().any(|c| c.key == "name"));
    assert!(candidates.iter().any(|c| c.key == "aliases"));
    assert!(candidates.iter().any(|c| c.key == "born"));
    assert!(candidates.iter().any(|c| c.key == "last_name" && c.change_from.is_some()));
    assert!(!candidates.iter().any(|c| c.key == "role"));
    assert!(!candidates.iter().any(|c| c.key == "summary"));

    // Promoting an author metadata field is refused.
    assert!(project.find_or_create_field_fact(&mara, "role", None).is_err());

    // Lazily promote `born` twice -> idempotent, returns same fact ID.
    let born_fact_id = project.find_or_create_field_fact(&mara, "born", None).unwrap();
    let again = project.find_or_create_field_fact(&mara, "born", None).unwrap();
    assert_eq!(born_fact_id, again);
    let born_fact = project.record::<Fact>(&born_fact_id).unwrap();
    assert!(born_fact.statement.contains("Mara Voss was born"));
    assert_eq!(born_fact.subjects, vec![mara.clone()]);
    assert!(born_fact.field.is_some());

    // Editing Mara's birth date updates the linked fact statement automatically.
    let mut meta = project.entity(&mara).unwrap().meta().clone();
    meta.extra.insert("born".into(), json!({ "at": "1160" }));
    project.save_entity(meta, "").unwrap();
    assert_eq!(project.record::<Fact>(&born_fact_id).unwrap().statement, "Mara Voss was born in 1160.");

    // Promoting a timed field change sets `valid.from` on the fact.
    let change_from = SpanAnchor::Date { at: "1182-05-01".into(), calendar: None };
    let married_id = project.find_or_create_field_fact(&mara, "last_name", Some(change_from.clone())).unwrap();
    let married = project.record::<Fact>(&married_id).unwrap();
    assert_eq!(married.statement, "Mara Voss's last name is Kader.");
    assert_eq!(married.valid.as_ref().and_then(|v| v.from.as_ref()), Some(&change_from));

    // Sole-subject query finds both field-backed facts; renaming Mara cascades `field.entity`.
    assert_eq!(project.facts_solely_about_entity(&mara).len(), 2);
    let mara_new = slug("mara-kader");
    project.change_entity_id(&mara, &mara_new).unwrap();
    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    let reloaded = reopened.record::<Fact>(&born_fact_id).unwrap();
    assert_eq!(reloaded.field.as_ref().map(|f| &f.entity), Some(&mara_new));
    assert!(reloaded.subjects.contains(&mara_new));
}

#[test]
fn date_anchored_knowledge_resolves_in_story_order_and_at_point() {
    let (_dir, mut project) = temp_project();
    let mara = project.create_entity(&slug("character"), "Mara").unwrap();
    let f1 = project.create_record::<Fact>("The key is under the pier.").unwrap();
    let mut fact = project.record::<Fact>(&f1).unwrap().clone();
    fact.states.push(CharacterStates {
        who: mara.to_string(),
        changes: vec![
            Change::new(KnowledgeState::BelievesFalse, Anchor::Start),
            Change::new(KnowledgeState::Knows, Anchor::Date { at: "2024-06-01".into(), calendar: None }),
        ],
        extra: Default::default(),
    });
    project.save_record(fact).unwrap();

    let timeline = project.timeline();
    let knowledge = project.knowledge(Order::Story, &timeline);
    let step = knowledge.step_of(&Step::Date { at: "2024-06-01".into(), calendar: None }).unwrap();
    let saved = project.record::<Fact>(&f1).unwrap();
    assert_eq!(knowledge.cell(saved, mara.as_str(), 0).state, KnowledgeState::BelievesFalse);
    assert_eq!(knowledge.cell(saved, mara.as_str(), step).state, KnowledgeState::Knows);

    let reading = project.reading_order();
    let before = state_at_point(
        &project,
        &timeline,
        &reading,
        saved,
        mara.as_str(),
        Some(&StoryPoint::Date { at: "2024-05-01".into(), calendar: None }),
    );
    let after = state_at_point(
        &project,
        &timeline,
        &reading,
        saved,
        mara.as_str(),
        Some(&StoryPoint::Date { at: "2024-06-10".into(), calendar: None }),
    );
    assert_eq!(before.0, KnowledgeState::BelievesFalse);
    assert_eq!(after.0, KnowledgeState::Knows);
}

#[test]
fn knowledge_field_is_singleton_and_codex_only() {
    let (_dir, mut project) = temp_project();
    assert!(project.set_fields(vec![crate::fields::Field::new("scene", "k", "K", FieldKind::Knowledge)]).is_err());
    assert!(project.set_fields(vec![crate::fields::Field::new("scene", "f", "F", FieldKind::Facts)]).is_err());

    let mut ty = project.entity_type(&slug("character")).unwrap().clone();
    ty.fields.push(FieldDef::new("extra_knowledge", FieldKind::Knowledge));
    assert!(project.save_entity_type(&slug("character"), ty).is_err());

    let mut sub = project.entity_type(&slug("character-main")).unwrap().clone();
    sub.fields.push(FieldDef::new("extra_knowledge", FieldKind::Knowledge));
    assert!(project.save_entity_type(&slug("character-main"), sub).is_err());
}

#[test]
fn section_threads_inherit_and_retarget() {
    let (_dir, mut project) = temp_project();
    let thread = project.create_record::<Thread>("The Inheritance").unwrap();
    let chapter_id = project.structure.sections.first().unwrap().id.clone();
    let scene_id = project.reading_order().first().unwrap().clone();

    project.set_section_threads(&chapter_id, vec![thread.clone()]).unwrap();
    let (direct, inherited, from_events) = project.scene_effective_threads(&scene_id);
    assert!(direct.is_empty());
    assert_eq!(inherited, vec![thread.clone()]);
    assert!(from_events.is_empty());

    let renamed = slug("inheritance-arc");
    project.change_record_id::<Thread>(&thread, &renamed).unwrap();
    assert_eq!(project.structure.section(&chapter_id).unwrap().threads, vec![renamed]);
}

#[test]
fn primary_entity_and_unlinked_facts() {
    let (_dir, mut project) = temp_project();
    let mike = project.create_entity(&slug("character-main"), "Mike").unwrap();
    let mary = project.create_entity(&slug("character-main"), "Mary").unwrap();

    let friends = project
        .create_structured_fact(
            FactStructure::new(slug("friends-with"), mike.clone(), FactObject::Entity(mary.clone())),
            None,
            None,
            true,
            &[],
        )
        .unwrap();
    assert_eq!(project.fact_primary_entity(project.record::<Fact>(&friends).unwrap()), Some(&mike));
    // Two live subjects -> not solely about Mike.
    assert!(project.facts_solely_about_entity(&mike).is_empty());

    let orphan = project.create_record::<Fact>("An unattached rumour.").unwrap();
    assert_eq!(project.unlinked_facts().len(), 1);
    assert_eq!(project.unlinked_facts()[0].id, orphan);
}
