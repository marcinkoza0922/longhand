//! Composing automatic story suggestions across calls to the agent API.

use super::*;
use crate::record_suggestion::Decision;

fn thread(fields: Value) -> RecordInput {
    input(RecordKind::Thread, Some("main"), fields)
}

fn propose(project: &mut Project, agent: &Agent, input: RecordInput) -> String {
    let outcome = project.agent_upsert_record(agent, input).unwrap();
    let WriteOutcome::Proposed { proposal, .. } = outcome else { panic!("{outcome:?}") };
    proposal
}

#[test]
fn refreshing_sources_keeps_the_thread_edit_pending_until_acceptance() {
    let (_dir, mut project) = project();
    let id = project.create_record::<Thread>("Main").unwrap();
    let before = file(&project, "threads/main.toml");
    let first = propose(&mut project, &claude(), thread(json!({ "summary": "A mystery." })));
    let dockside = slug("dockside");
    let mut refresh = thread(json!({}));
    refresh.sources.push(dockside.clone());
    assert_eq!(propose(&mut project, &claude(), refresh.clone()), first);
    let same = project.agent_upsert_record(&claude(), refresh).unwrap();
    assert_eq!(same, WriteOutcome::Unchanged { id: id.clone() });
    assert_eq!(file(&project, "threads/main.toml"), before);

    project.accept_record_suggestion(&first).unwrap();
    let saved = project.record::<Thread>(&id).unwrap();
    assert_eq!(saved.summary, "A mystery.");
    assert_eq!(saved.source_hashes[&dockside], project.document_hash(&dockside).unwrap());
}

#[test]
fn a_changed_base_prevents_composing_or_withdrawing_an_event_edit() {
    let (_dir, mut project) = project();
    let id = project.create_record::<Event>("Arrival").unwrap();
    let edit = |fields| event(Some("arrival"), fields);
    let first = propose(&mut project, &claude(), edit(json!({ "summary": "Dusk." })));
    let other = Agent::from_client_name("Other Tool");
    let theirs = propose(&mut project, &other, edit(json!({ "location": "harbour" })));
    let independent = project.open_record_suggestion(&theirs).unwrap();
    assert_ne!(first, theirs);
    assert!(!independent.proposed.contains("Dusk."));

    let mut saved = project.record::<Event>(&id).unwrap().clone();
    saved.title = "Landing".into();
    project.save_record(saved).unwrap();
    let stale = project.open_record_suggestion(&first).unwrap();
    let same = project.agent_upsert_record(&claude(), edit(json!({ "summary": null }))).unwrap();
    assert_eq!(same, WriteOutcome::Unchanged { id });
    assert_eq!(project.open_record_suggestion(&first).unwrap(), stale);

    assert_eq!(propose(&mut project, &claude(), edit(json!({ "participants": ["tobin"] }))), first);
    let next = project.open_record_suggestion(&first).unwrap();
    assert_eq!(next.base, file(&project, "codex/events/arrival.md"));
    assert!(next.proposed.contains("Landing") && !next.proposed.contains("Dusk."));
    assert_eq!(project.open_record_suggestion(&theirs).unwrap(), independent);
}

#[test]
fn the_first_compatible_edit_supplies_the_content_but_the_oldest_id_is_reused() {
    let (_dir, mut project) = project();
    project.create_record::<Thread>("Main").unwrap();
    let first = propose(&mut project, &claude(), thread(json!({ "summary": "A mystery." })));
    let mut candidate = project.open_record_suggestion(&first).unwrap();
    let mut content = records::from_toml::<Thread>(&candidate.proposed).unwrap();
    // Simulate multiple files from independent copies of the project. The oldest
    // suggestion has a matching base but its proposed record has the wrong ID.
    let mut save = |id: &str, date: &str, content: &Thread| {
        candidate.id = id.into();
        candidate.created = format!("{date}T00:00:00Z");
        candidate.proposed = records::to_toml(content).unwrap();
        fs::write(project.root().join(RecordSuggestion::file_path(id)), candidate.to_toml().unwrap()).unwrap();
    };
    content.id = slug("other");
    save(&first, "2026-01-01", &content);
    content.id = slug("main");
    save("p-second", "2026-01-02", &content);
    content.summary = "A journey.".into();
    save("p-third", "2026-01-03", &content);

    assert_eq!(propose(&mut project, &claude(), thread(json!({ "title": "Revised" }))), first);
    let updated = project.open_record_suggestion(&first).unwrap();
    let proposed = records::from_toml::<Thread>(&updated.proposed).unwrap();
    assert_eq!(proposed.id, slug("main"));
    assert_eq!(proposed.summary, "A mystery.");
    assert_eq!(proposed.title, "Revised");
    for id in ["p-second", "p-third"] {
        assert_eq!(project.record_suggestion(id).unwrap().status, Decision::Rejected);
    }
}
