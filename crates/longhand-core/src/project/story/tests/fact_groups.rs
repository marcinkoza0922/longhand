//! Tests for fact groups, fact subjects, date-anchored knowledge changes,
//! Codex Knowledge/Facts field validation, and section-level thread inheritance.

use super::{project as temp_project, slug};
use crate::entity::{FieldDef, FieldKind, StoryPoint};
use crate::story::fact_groups::{GroupKnowledgeStatus, GroupKnowledgeSummary};
use crate::story::knowledge::{Order, Step, state_at_point};
use crate::story::records::{Anchor, Change, CharacterStates, Fact, KnowledgeState, Thread};
use crate::Project;

#[test]
fn fact_groups_crud_move_rename_delete_and_subjects() {
    let (_dir, mut project) = temp_project();
    let mara = project.create_entity(&slug("character"), "Mara Voss").unwrap();
    let hale = project.create_entity(&slug("character"), "Admiral Hale").unwrap();

    let g1 = project.create_fact_group("Villain's true nature", "Hidden truths about the villain").unwrap();
    let g2 = project.create_fact_group("Family ties", "").unwrap();
    assert!(project.fact_group_path(&g1).is_file());

    let f1 = project.create_record::<Fact>("Hale is Mara's father.").unwrap();
    let mut fact = project.record::<Fact>(&f1).unwrap().clone();
    fact.group = Some(g1.clone());
    fact.subjects = vec![mara.clone(), hale.clone()];
    fact.states.push(CharacterStates {
        who: mara.to_string(),
        changes: vec![Change::new(KnowledgeState::Knows, Anchor::Date { at: "1182-03-14".into(), calendar: None })],
        extra: Default::default(),
    });
    project.save_record(fact).unwrap();

    assert_eq!(project.facts_in_group(Some(&g1)).len(), 1);
    assert_eq!(project.facts_about_entity(&mara).len(), 1);
    assert_eq!(project.facts_known_by(mara.as_str()).len(), 1);

    // Move fact between groups.
    project.move_fact_to_group(&f1, Some(g2.clone())).unwrap();
    assert_eq!(project.facts_in_group(Some(&g1)).len(), 0);
    assert_eq!(project.facts_in_group(Some(&g2)).len(), 1);

    // Renaming a group cascades to member facts.
    let g2_new = slug("bloodlines");
    assert_eq!(project.change_fact_group_id(&g2, &g2_new).unwrap(), 1);
    assert_eq!(project.record::<Fact>(&f1).unwrap().group, Some(g2_new.clone()));

    // Renaming an entity cascades to `Fact.subjects`.
    let mara_new = slug("mara-kader");
    project.change_entity_id(&mara, &mara_new).unwrap();
    assert!(project.record::<Fact>(&f1).unwrap().subjects.contains(&mara_new));

    // Deleting a group leaves facts intact as ungrouped.
    project.delete_fact_group(&g2_new).unwrap();
    assert!(project.record::<Fact>(&f1).unwrap().group.is_none());

    // Reload from disk verifies persistence.
    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert_eq!(reopened.fact_groups().len(), 1);
    assert!(reopened.record::<Fact>(&f1).unwrap().subjects.contains(&mara_new));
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
    let before = state_at_point(&project, &timeline, &reading, saved, mara.as_str(), Some(&StoryPoint::Date { at: "2024-05-01".into(), calendar: None }));
    let after = state_at_point(&project, &timeline, &reading, saved, mara.as_str(), Some(&StoryPoint::Date { at: "2024-06-10".into(), calendar: None }));
    assert_eq!(before.0, KnowledgeState::BelievesFalse);
    assert_eq!(after.0, KnowledgeState::Knows);

    let summary = GroupKnowledgeSummary::from_states([before.0, after.0]);
    assert_eq!(summary.status, GroupKnowledgeStatus::Mixed);
}

#[test]
fn knowledge_field_is_singleton_and_codex_only() {
    let (_dir, mut project) = temp_project();
    // Manuscript fields reject Facts and Knowledge.
    assert!(project.set_fields(vec![crate::fields::Field::new("scene", "k", "K", FieldKind::Knowledge)]).is_err());
    assert!(project.set_fields(vec![crate::fields::Field::new("scene", "f", "F", FieldKind::Facts)]).is_err());

    // Character already has one `knowledge` field; adding a second is refused.
    let mut ty = project.entity_type(&slug("character")).unwrap().clone();
    ty.fields.push(FieldDef::new("extra_knowledge", FieldKind::Knowledge));
    assert!(project.save_entity_type(&slug("character"), ty).is_err());

    // Subtype inheriting `knowledge` also cannot add a second one.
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
fn primary_entity_resolution_and_fact_group_subject_retarget() {
    use crate::project::{StoryReference, StoryTarget};
    use crate::story::{FactObject, FactStructure};

    let (_dir, mut project) = temp_project();
    let mike = project.create_entity(&slug("character-main"), "Mike").unwrap();
    let mary = project.create_entity(&slug("character-main"), "Mary").unwrap();

    // Structured fact picks `structure.subject` even when two entries are involved.
    let friends = project
        .create_structured_fact(
            FactStructure::new(slug("friends-with"), mike.clone(), FactObject::Entity(mary.clone())),
            None,
            None,
            true,
            None,
            &[],
        )
        .unwrap();
    assert_eq!(project.fact_primary_entity(project.record::<Fact>(&friends).unwrap()), Some(&mike));

    // Freeform fact picks the first live entry in `subjects`.
    let free = project.create_record::<Fact>("Likes Burgers").unwrap();
    let mut fact = project.record::<Fact>(&free).unwrap().clone();
    fact.subjects = vec![slug("deleted-character"), mary.clone()];
    project.save_record(fact).unwrap();
    assert_eq!(project.fact_primary_entity(project.record::<Fact>(&free).unwrap()), Some(&mary));

    // Explicit FactGroup `subject` works even when the group has no member facts.
    let explicit_group = project.create_fact_group_for("Mike's habits", "", Some(mike.clone())).unwrap();
    assert_eq!(project.fact_group_primary_entity(&explicit_group), Some(mike.clone()));

    // Unanimous member primary entity places an untagged group under that entity.
    let inferred_group = project.create_fact_group("Mary's food", "").unwrap();
    assert_eq!(project.fact_group_primary_entity(&inferred_group), None);
    project.move_fact_to_group(&free, Some(inferred_group.clone())).unwrap();
    assert_eq!(project.fact_group_primary_entity(&inferred_group), Some(mary.clone()));

    // Mixed primary entities keep an untagged group at world level.
    project.move_fact_to_group(&friends, Some(inferred_group.clone())).unwrap();
    assert_eq!(project.fact_group_primary_entity(&inferred_group), None);

    // Changing Mike's entity ID retargets `FactGroup.subject` and reports it as a reference.
    assert!(project.story_references_to(&StoryTarget::Entity(mike.clone())).contains(&StoryReference::FactGroup {
        group: explicit_group.clone(),
        field: "subject",
    }));
    let michael = slug("michael");
    project.change_entity_id(&mike, &michael).unwrap();
    assert_eq!(project.fact_group(&explicit_group).unwrap().subject, Some(michael.clone()));

    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.fact_group(&explicit_group).unwrap().subject, Some(michael));
}
