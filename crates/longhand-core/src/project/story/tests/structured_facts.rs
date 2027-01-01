//! Tests for structured facts: viewpoint projection, symmetric/directional
//! predicates, qualifiers, live statement refresh on rename, ID retargeting,
//! self-awareness filtering, validity spans, custom predicates, Institution
//! default type, and agent `upsert_fact` support.

use super::*;
use crate::agent::{Agent, RecordInput, WriteOutcome};
use crate::entity::StoryPoint;
use crate::story::{
    FactObject, FactSpan, FactStructure, PredicateDef, SelfAwareness, SpanAnchor, TargetMode, ValidityStatus,
    is_self_known_for, view_for_entity,
};

#[test]
fn structured_facts_project_by_viewpoint_and_filter_self_knowledge() {
    let (_dir, mut project) = project();
    let mara = slug("mara-voss");
    let tobin = slug("tobin");
    let lira = project.create_entity(&slug("character"), "Lira").unwrap();
    let academy = project.create_entity(&slug("institution"), "Storm Academy").unwrap();
    let harbour = slug("harbour");

    // 1. Mutual relationship: Mara & Tobin are friends (childhood).
    let friends_id = project
        .create_structured_fact(
            FactStructure {
                predicate: slug("friends-with"),
                subject: mara.clone(),
                object: FactObject::Entity(tobin.clone()),
                qualifier: Some("childhood".into()),
                quantity: None,
                custom_statement: false,
            },
            None,
            None,
            true,
            &[],
        )
        .unwrap();
    let friends = project.record::<Fact>(&friends_id).unwrap();
    assert_eq!(friends.statement, "Mara Voss and Tobin are friends (childhood).");
    assert!(friends.subjects.contains(&mara) && friends.subjects.contains(&tobin));

    // Viewpoint on Mara vs Tobin vs third-party Lira.
    let tl = project.timeline();
    let ro = project.reading_order();
    let on_mara = view_for_entity(&project, &tl, &ro, friends, &mara, None).unwrap();
    assert_eq!((on_mara.relation_label.as_str(), on_mara.target_display.as_str()), ("Friends with", "Tobin"));
    assert_eq!(on_mara.qualifier.as_deref(), Some("childhood"));

    let on_tobin = view_for_entity(&project, &tl, &ro, friends, &tobin, None).unwrap();
    assert_eq!((on_tobin.relation_label.as_str(), on_tobin.target_display.as_str()), ("Friends with", "Mara Voss"));

    // Filtered out of both Mara's and Tobin's Knowledge by default, visible to Lira!
    assert!(is_self_known_for(friends, &mara, project.predicates()));
    assert!(is_self_known_for(friends, &tobin, project.predicates()));
    assert!(!is_self_known_for(friends, &lira, project.predicates()));

    // 2. Preference with text target: Mara likes Burgers.
    let likes_id = project
        .create_structured_fact(
            FactStructure::new(slug("likes"), mara.clone(), FactObject::Text("Burgers".into())),
            None,
            None,
            true,
            &[],
        )
        .unwrap();
    let likes = project.record::<Fact>(&likes_id).unwrap();
    assert_eq!(likes.statement, "Mara Voss likes Burgers.");
    assert!(is_self_known_for(likes, &mara, project.predicates()));
    assert!(!is_self_known_for(likes, &lira, project.predicates()));

    // 3. Directional affiliation: Mara attends Storm Academy & lives in Harbour.
    let attends_id = project
        .create_structured_fact(
            FactStructure::new(slug("attends"), mara.clone(), FactObject::Entity(academy.clone())),
            None,
            None,
            true,
            &[],
        )
        .unwrap();
    let lives_id = project
        .create_structured_fact(
            FactStructure::new(slug("lives-in"), mara.clone(), FactObject::Entity(harbour.clone())),
            None,
            None,
            true,
            &[],
        )
        .unwrap();
    let attends = project.record::<Fact>(&attends_id).unwrap();
    let on_academy = view_for_entity(&project, &tl, &ro, attends, &academy, None).unwrap();
    assert_eq!((on_academy.relation_label.as_str(), on_academy.target_display.as_str()), ("Attends", "Mara Voss"));
    let lives = project.record::<Fact>(&lives_id).unwrap();
    let on_harbour = view_for_entity(&project, &tl, &ro, lives, &harbour, None).unwrap();
    assert_eq!((on_harbour.relation_label.as_str(), on_harbour.target_display.as_str()), ("Resident", "Mara Voss"));

    // 4. Secret relationship: Admiral Hale is Mara's father (Mara starts Unaware!).
    let hale = project.create_entity(&slug("character"), "Admiral Hale").unwrap();
    let secret_id = project
        .create_structured_fact(
            FactStructure {
                predicate: slug("parent-of"),
                subject: hale.clone(),
                object: FactObject::Entity(mara.clone()),
                qualifier: Some("father".into()),
                quantity: None,
                custom_statement: false,
            },
            Some("Admiral Hale is Mara's father.".into()),
            None,
            true,
            std::slice::from_ref(&mara),
        )
        .unwrap();
    let secret = project.record::<Fact>(&secret_id).unwrap();
    assert_eq!(secret.statement, "Admiral Hale is Mara's father.");
    // Explicit [[state]] on Mara overrides self-awareness so it surfaces in Mara's Knowledge.
    assert!(!is_self_known_for(secret, &mara, project.predicates()));
    let on_mara_parent = view_for_entity(&project, &tl, &ro, secret, &mara, None).unwrap();
    assert_eq!(on_mara_parent.relation_label, "Child of");
    assert!(on_mara_parent.tracked_for_entity);

    // 5. Renaming Mara updates non-custom structured facts automatically, leaving custom phrasing intact.
    let mut mara_meta = project.entity(&mara).unwrap().meta().clone();
    mara_meta.name = "Maren Voss".into();
    project.save_entity(mara_meta, "").unwrap();
    assert_eq!(project.record::<Fact>(&friends_id).unwrap().statement, "Maren Voss and Tobin are friends (childhood).");
    assert_eq!(project.record::<Fact>(&likes_id).unwrap().statement, "Maren Voss likes Burgers.");
    assert_eq!(project.record::<Fact>(&secret_id).unwrap().statement, "Admiral Hale is Mara's father.");
}

#[test]
fn temporal_fact_spans_and_retargeting_work_across_story_points() {
    let (_dir, mut project) = project();
    let mara = slug("mara-voss");
    let harbour = slug("harbour");
    let north = project.create_entity(&slug("location"), "North Quarter").unwrap();
    let dockside = slug("dockside");
    let letter = slug("the-letter");

    // Fact 1: Lives in Harbour until `the-letter`.
    let f1 = project
        .create_structured_fact(
            FactStructure::new(slug("lives-in"), mara.clone(), FactObject::Entity(harbour.clone())),
            None,
            None,
            true,
            &[],
        )
        .unwrap();
    project.end_fact_at(&f1, SpanAnchor::Scene(letter.clone())).unwrap();

    // Fact 2: Lives in North Quarter from `the-letter` onward.
    let f2 = project
        .create_structured_fact(
            FactStructure::new(slug("lives-in"), mara.clone(), FactObject::Entity(north.clone())),
            None,
            Some(FactSpan { from: Some(SpanAnchor::Scene(letter.clone())), until: None }),
            true,
            &[],
        )
        .unwrap();

    let tl = project.timeline();
    let ro = project.reading_order();
    let v1_at_dock = view_for_entity(&project, &tl, &ro, project.record::<Fact>(&f1).unwrap(), &mara, Some(&StoryPoint::Scene(dockside.clone()))).unwrap();
    let v2_at_dock = view_for_entity(&project, &tl, &ro, project.record::<Fact>(&f2).unwrap(), &mara, Some(&StoryPoint::Scene(dockside))).unwrap();
    assert_eq!((v1_at_dock.validity, v2_at_dock.validity), (ValidityStatus::Active, ValidityStatus::Future));

    let v1_at_letter = view_for_entity(&project, &tl, &ro, project.record::<Fact>(&f1).unwrap(), &mara, Some(&StoryPoint::Scene(letter.clone()))).unwrap();
    let v2_at_letter = view_for_entity(&project, &tl, &ro, project.record::<Fact>(&f2).unwrap(), &mara, Some(&StoryPoint::Scene(letter.clone()))).unwrap();
    assert_eq!((v1_at_letter.validity, v2_at_letter.validity), (ValidityStatus::Past, ValidityStatus::Active));

    // Retargeting entity and scene IDs updates `structure` and `valid` cleanly.
    project.change_entity_id(&north, &slug("old-quarter")).unwrap();
    project.change_document_id(&letter, &slug("the-dispatch")).unwrap();
    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    let f2_re = reopened.record::<Fact>(&f2).unwrap();
    assert_eq!(f2_re.structure.as_ref().unwrap().object, FactObject::Entity(slug("old-quarter")));
    assert_eq!(f2_re.valid.as_ref().unwrap().from, Some(SpanAnchor::Scene(slug("the-dispatch"))));
}

#[test]
fn custom_predicates_and_agent_upsert_structured_facts() {
    let (_dir, mut project) = project();
    let mara = slug("mara-voss");
    let tobin = slug("tobin");

    // Save a custom project predicate and verify reload persistence.
    project
        .save_custom_predicate(PredicateDef {
            id: slug("sworn-to"),
            category: "relationships".into(),
            label: "Sworn to".into(),
            inverse_label: Some("Sworn by".into()),
            symmetric: false,
            self_awareness: SelfAwareness::Both,
            target_mode: TargetMode::EntityOnly,
            target_types: vec![slug("character")],
            third_person: "{subject} is sworn to {object}".into(),
        })
        .unwrap();
    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert_eq!(reopened.predicates().get(&slug("sworn-to")).unwrap().object_label(), "Sworn by");

    // Agent upserts a structured fact without providing `statement` — auto-generated!
    let agent = Agent { name: "claude".into(), task: None };
    let mut fields = serde_json::Map::new();
    fields.insert(
        "structure".into(),
        json!({
            "predicate": "sworn-to",
            "subject": "mara-voss",
            "object_entity": "tobin",
            "qualifier": "blood oath"
        }),
    );
    fields.insert("valid".into(), json!({ "from": { "scene": "dockside" } }));
    let outcome = project
        .agent_upsert_record(&agent, RecordInput { kind: RecordKind::Fact, id: None, fields, sources: Vec::new(), note: String::new() })
        .unwrap();
    let WriteOutcome::Created { id, .. } = outcome else { panic!("expected Created, got {outcome:?}") };
    let fact = project.record::<Fact>(&id).unwrap();
    assert_eq!(fact.statement, "Mara Voss is sworn to Tobin (blood oath).");
    assert_eq!(fact.subjects, vec![mara, tobin]);
    assert_eq!(fact.valid.as_ref().unwrap().from, Some(SpanAnchor::Scene(slug("dockside"))));
}

#[test]
fn places_and_affiliations_are_separate_with_travel_and_visit_predicates() {
    let (_dir, project) = project();
    let catalog = project.predicates();
    let places: Vec<&str> = catalog.in_category("places").into_iter().map(|p| p.id.as_str()).collect();
    let affiliations: Vec<&str> = catalog.in_category("affiliations").into_iter().map(|p| p.id.as_str()).collect();
    for id in ["lives-in", "lives-with", "visiting", "imprisoned-in", "travelling-through", "travelling-to"] {
        assert!(places.contains(&id), "missing {id} in places: {places:?}");
        assert!(!affiliations.contains(&id), "{id} should not be in affiliations");
    }
    for id in ["works-at", "attends", "member-of", "leads", "owns"] {
        assert!(affiliations.contains(&id), "missing {id} in affiliations: {affiliations:?}");
        assert!(!places.contains(&id), "{id} should not be in places");
    }
    assert_eq!(crate::story::category_label("places"), "Places");
    assert_eq!(crate::story::category_label("affiliations"), "Affiliations");
}
