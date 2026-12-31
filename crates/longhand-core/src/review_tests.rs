//! Saved review operations across independent project handles.

use super::*;
use crate::issue::{IssueKind, IssueStatus};
use crate::record_suggestion::Decision;
use crate::{Project, Slug};

fn fixture() -> (tempfile::TempDir, Project, Slug) {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path(), "Harbour").unwrap();
    let id = project.create_entity(&Slug::new("character").unwrap(), "Mara").unwrap();
    let mut meta = project.entity(&id).unwrap().meta().clone();
    meta.set_field("summary", Some("Blue eyes".into()));
    project.save_entity(meta, "Green eyes").unwrap();
    (dir, project, id)
}

#[test]
fn a_pending_thread_follows_its_id_and_checks_references_again() {
    use crate::agent::{Agent, RecordInput, WriteOutcome};
    use crate::story::{Event, RecordKind, Thread};
    let (dir, mut project, _) = fixture();
    let thread = project.create_record::<Thread>("Clue").unwrap();
    let event = project.create_record::<Event>("Discovery").unwrap();
    let change = RecordInput {
        kind: RecordKind::Thread,
        id: Some(thread.clone()),
        fields: serde_json::Map::from_iter([("events".into(), serde_json::json!([event]))]),
        sources: Vec::new(),
        note: String::new(),
    };
    let result = project.agent_upsert_record(&Agent::from_client_name("Jo"), change).unwrap();
    let WriteOutcome::Proposed { proposal, .. } = result else { panic!("expected proposal") };
    let renamed = Slug::new("missing-clue").unwrap();
    project.change_record_id::<Thread>(&thread, &renamed).unwrap();
    let mut project = Project::open(dir.path()).unwrap();
    assert_eq!(project.proposal(&proposal).unwrap().target, record_suggestion::Target::Thread(renamed.clone()));
    project.delete_record::<Event>(&event).unwrap();
    assert!(project.accept_proposal(&proposal).is_err());
    assert!(project.record::<Thread>(&renamed).unwrap().events.is_empty());
    assert!(project.proposal(&proposal).is_ok());
}

#[test]
fn threads_and_locations_survive_reload_and_follow_ids() {
    let (dir, mut project, id) = fixture();
    let field = Target::Field(id.clone(), "summary".into());
    let issue = project.report_issue(IssueKind::Contradiction, "Eye color", "human", &field).unwrap();
    let comment = project.comment(&field, "human", " Check this ").unwrap();
    let mut other = Project::open(dir.path()).unwrap();
    let key = ReviewKey::Issue(issue.clone());
    project.reply(&key, "human", "Check chapter two").unwrap();
    other.reply(&key, "agent:jo", "See chapter eight").unwrap();
    project.reply(&comment, "human", "Thanks").unwrap();
    other.reply(&comment, "agent:jo", "Follow up").unwrap();
    project.refresh();
    project.resolve_thread(&comment, true).unwrap();
    assert!(project.reply(&comment, "human", "Late").is_err());
    project.set_finding_status(&issue, IssueStatus::Resolved, None).unwrap();
    let mut project = Project::open(dir.path()).unwrap();
    assert_eq!(project.finding(&issue).unwrap().finding().replies.len(), 2);
    let renamed = Slug::new("mara-voss").unwrap();
    project.change_entity_id(&id, &renamed).unwrap();
    let project = Project::open(dir.path()).unwrap();
    let rows = project.review(Some(&Document::Entry(renamed))).0;
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.outcome == Outcome::Resolved));
    assert!(rows.iter().all(|row| row.replies == 2));
}

#[test]
fn review_rechecks_changed_suggestions_and_preserves_yaml() {
    let (dir, mut project, id) = fixture();
    let path = project.entity_path(&id).unwrap();
    let original = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, original.replace("\nname: Mara", "\nname: Mara # keep this\ncustom: unknown")).unwrap();
    project.refresh();
    let mut draft = project.entity(&id).unwrap().clone();
    let mut meta = draft.meta().clone();
    meta.set_field("role", Some("rival".into()));
    draft.set_meta(meta).unwrap();
    let proposal = project.suggest_entry(&draft, "human", "", None).unwrap();
    let earlier = project.proposal(&proposal).unwrap();
    let mut other = Project::open(dir.path()).unwrap();
    let issue = other.report_issue(IssueKind::Other, "Check", "human", &Target::Entry(id.clone())).unwrap();
    other.link_suggestion(&ReviewKey::Record(proposal.clone()), Some(issue.clone())).unwrap();
    assert!(project.accept_reviewed(&earlier).is_err());
    project.refresh();
    project.accept_proposal(&proposal).unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains("name: Mara # keep this") && text.contains("custom: unknown"));
    let reopened = Project::open(dir.path()).unwrap();
    assert_eq!(reopened.record_suggestion(&proposal).unwrap().issue, Some(issue.clone()));
    assert!(reopened.finding(&issue).unwrap().finding().status.is_open());
}

#[test]
fn missing_and_unreadable_targets_keep_feedback() {
    let (dir, mut project, id) = fixture();
    let key = project.comment(&Target::Entry(id.clone()), "human", "Check").unwrap();
    let path = project.entry_feedback_path(&id);
    let good = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, format!("{good}bad\n")).unwrap();
    project.refresh();
    let (rows, problems) = project.review(None);
    assert_eq!(rows.first().unwrap().availability, Availability::Unreadable);
    assert!(!problems.is_empty());
    assert!(project.resolve_thread(&key, true).is_err());
    std::fs::write(&path, good).unwrap();
    project.refresh();
    project.resolve_thread(&key, true).unwrap();
    let scene = project.structure.scenes().next().unwrap().clone();
    project.save_scene_prose(&scene, "Tide").unwrap();
    let edit = project.suggest_text(&Target::Scene(scene.clone(), 0..4), "human", "Sea", "", None).unwrap();
    std::fs::remove_file(project.scene_path(&scene)).unwrap();
    let mut reopened = Project::open(dir.path()).unwrap();
    assert!(reopened.decide_suggestion(&edit, true).is_err());
    reopened.decide_suggestion(&edit, false).unwrap();
    assert_eq!(
        Project::open(dir.path()).unwrap().review(Some(&Document::Scene(scene))).0.first().unwrap().outcome,
        Outcome::Rejected
    );
}

#[test]
fn insertion_recovery_never_inserts_twice() {
    let (dir, mut project, _) = fixture();
    let scene = project.structure.scenes().next().unwrap().clone();
    project.save_scene_prose(&scene, "Tide").unwrap();
    let key = project.suggest_text(&Target::Scene(scene.clone(), 0..0), "human", "High ", "", None).unwrap();
    project.save_scene_prose(&scene, "High Tide").unwrap();
    let mut reopened = Project::open(dir.path()).unwrap();
    assert!(reopened.decide_suggestion(&key, true).is_err());
    reopened.mark_text_accepted(&key).unwrap();
    let reopened = Project::open(dir.path()).unwrap();
    assert_eq!(reopened.scene(&scene).unwrap().prose(), "High Tide");
    assert_eq!(reopened.review(Some(&Document::Scene(scene))).0.first().unwrap().outcome, Outcome::Accepted);
}

#[path = "review_tests/properties.rs"]
mod properties;

fn field_proposals(summary: &str, role: &str) -> (tempfile::TempDir, Slug, [String; 3]) {
    let (dir, mut project, id) = fixture();
    let propose = |project: &mut Project, key: &str, value: &str| {
        let mut draft = project.entity(&id).unwrap().clone();
        let mut meta = draft.meta().clone();
        meta.set_field(key, Some(value.into()));
        draft.set_meta(meta).unwrap();
        project.suggest_entry(&draft, "human", "", None).unwrap()
    };
    let first = propose(&mut project, "summary", summary);
    let second = propose(&mut project, "role", role);
    let third = propose(&mut project, "summary", "Brown eyes");
    (dir, id, [first, second, third])
}

#[test]
fn independent_fields_merge_and_overlapping_changes_stay_pending() {
    let (dir, id, [first, second, third]) = field_proposals("Green eyes", "rival");
    for pending in [&second, &first] {
        let mut reopened = Project::open(dir.path()).unwrap();
        reopened.accept_proposal(pending).unwrap();
        assert!(reopened.accept_proposal(pending).is_err());
    }
    let mut project = Project::open(dir.path()).unwrap();
    assert!(project.accept_proposal(&third).is_err());
    let meta = project.entity(&id).unwrap().meta();
    assert_eq!(meta.field("summary"), Some("Green eyes".into()));
    assert_eq!(meta.field("role"), Some("rival".into()));
    assert_eq!(project.proposals().0.len(), 1);
    project.reject_proposal(&third).unwrap();
    let project = Project::open(dir.path()).unwrap();
    assert_eq!(project.record_suggestion(&third).unwrap().status, Decision::Rejected);
    assert_eq!(project.record_suggestion(&first).unwrap().status, Decision::Accepted);
}

#[test]
fn text_slots_are_independent_and_missing_entries_keep_feedback() {
    let (dir, mut project, id) = fixture();
    let target = Target::EntryText(id.clone(), TextSlot::Notes, 0..5);
    let key = project.suggest_text(&target, "human", "Blue", "", None).unwrap();
    let field = Target::EntryText(id.clone(), TextSlot::Field("summary".into()), 0..4);
    let other = project.suggest_text(&field, "human", "Red", "", None).unwrap();
    let mut project = Project::open(dir.path()).unwrap();
    project.decide_suggestion(&key, true).unwrap();
    let mut project = Project::open(dir.path()).unwrap();
    assert_eq!(project.entity(&id).unwrap().prose(), "Blue eyes");
    project.delete_entity(&id).unwrap();
    let mut project = Project::open(dir.path()).unwrap();
    assert!(project.decide_suggestion(&other, true).is_err());
    project.decide_suggestion(&other, false).unwrap();
    assert_ne!(project.create_entity(&Slug::new("character").unwrap(), "Mara").unwrap(), id);
    assert_eq!(Project::open(dir.path()).unwrap().review(Some(&Document::Entry(id))).0.len(), 2);
}

#[test]
fn conflicting_field_blocks_entire_proposal() {
    let (dir, mut project, id) = fixture();
    let mut draft = project.entity(&id).unwrap().clone();
    let mut meta = draft.meta().clone();
    meta.set_field("role", Some("rival".into()));
    meta.set_field("summary", Some("Green eyes".into()));
    draft.set_meta(meta).unwrap();
    let key = project.suggest_entry(&draft, "human", "", None).unwrap();

    // The changed summary blocks even the independent role (docs/spec/review.md#review-020).
    let mut meta = project.entity(&id).unwrap().meta().clone();
    meta.set_field("summary", Some("Brown eyes".into()));
    project.save_entity(meta, "Writer's new notes").unwrap();
    assert!(project.accept_proposal(&key).is_err());
    let reopened = Project::open(dir.path()).unwrap();
    let entry = reopened.entity(&id).unwrap();
    assert_eq!(entry.meta().field("summary"), Some("Brown eyes".into()));
    assert_eq!(entry.meta().field("role"), None);
    assert_eq!(entry.prose().trim(), "Writer's new notes");
    assert!(reopened.proposal(&key).is_ok());
}
