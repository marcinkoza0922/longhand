//! Story records and calendars changed outside, and Longhand's own story
//! writes, which are not changes.

use super::*;

#[test]
fn story_records_follow_external_changes() {
    use crate::story::{Event, Fact, Thread};
    let (_dir, mut project, _scene, _mara) = project_with_content();
    let arrival = project.create_record::<Event>("Arrival").unwrap();
    assert!(project.refresh().is_empty());
    let path = project.record_path::<Event>(&arrival);

    // Reformatted: not a change.
    fs::write(&path, "---\nname: Arrival\nid: arrival\ntype: event\nprovenance: human\n---\n").unwrap();
    let _ = project.refresh();

    fs::write(&path, "---\nid: arrival\ntype: event\nname: Arrival at dusk\n---\n").unwrap();
    let fact = project.root().join("codex/facts/a-secret.toml");
    fs::write(&fact, "id = \"a-secret\"\nstatement = \"A secret.\"\n").unwrap();
    let changes = project.refresh();
    assert_eq!(
        changes,
        ExternalChanges {
            entities: [arrival.clone()].into(),
            events: [arrival.clone()].into(),
            facts: [slug("a-secret")].into(),
            ..Default::default()
        }
    );
    assert_eq!(project.record::<Event>(&arrival).unwrap().title, "Arrival at dusk");
    assert!(project.record::<Fact>(&slug("a-secret")).is_some());

    // Broken: reported, and the last good version stays.
    fs::write(&path, "---\nid: arrival\ntype: event\nname: [\n---\n").unwrap();
    assert!(project.refresh().is_empty());
    assert_eq!(problems_for(&project, &path).len(), 1);
    assert_eq!(project.record::<Event>(&arrival).unwrap().title, "Arrival at dusk");
    fs::write(&path, "---\nid: other\ntype: event\nname: Other\n---\n").unwrap();
    project.refresh();
    assert!(problems_for(&project, &path)[0].contains("doesn't match the file name"));
    fs::write(&path, "---\nid: arrival\ntype: event\nname: Arrival\n---\n").unwrap();
    assert_eq!(project.refresh().events, [arrival.clone()].into());
    assert!(problems_for(&project, &path).is_empty());

    // A broken file that goes away takes its problem with it.
    let broken = project.root().join("threads/broken.toml");
    fs::write(&broken, "nope").unwrap();
    project.refresh();
    assert_eq!(problems_for(&project, &broken).len(), 1);
    fs::remove_file(&broken).unwrap();
    project.refresh();
    assert!(problems_for(&project, &broken).is_empty());

    // Removed.
    fs::remove_file(&fact).unwrap();
    let thread = project.root().join("threads/main.toml");
    fs::write(&thread, "id = \"main\"\ntitle = \"Main\"\n").unwrap();
    let changes = project.refresh();
    assert_eq!(
        changes,
        ExternalChanges { facts: [slug("a-secret")].into(), threads: [slug("main")].into(), ..Default::default() }
    );
    assert!(project.record::<Fact>(&slug("a-secret")).is_none());
    assert!(project.record::<Thread>(&slug("main")).is_some());
    assert!(project.problems.is_empty(), "{:?}", project.problems);
}

#[test]
fn calendars_follow_external_changes() {
    let (_dir, mut project, _scene, _mara) = project_with_content();
    let calder = slug("calder");
    let path = project.calendar_path(&calder);
    let text = "name = \"Calder\"\n\n[[month]]\nname = \"Thaw\"\ndays = 30\n";
    fs::write(&path, text).unwrap();
    assert_eq!(project.refresh(), ExternalChanges { calendars: [calder.clone()].into(), ..Default::default() });
    assert_eq!(project.calendar_text(&calder), Some(text));
    assert!(project.calendars().get(&calder).is_some());

    // The default, set in the manifest from outside.
    let manifest = project.root().join("longhand.toml");
    let with_default = fs::read_to_string(&manifest).unwrap() + "\n[timeline]\ncalendar = \"calder\"\n";
    fs::write(&manifest, with_default).unwrap();
    assert_eq!(project.refresh(), ExternalChanges { manifest: true, ..Default::default() });
    assert_eq!(project.calendars().default_id(), &calder);

    // Calendars compare as text: a comment is a change (it's the writer's text).
    let commented = format!("# Port Calder.\n{text}");
    fs::write(&path, &commented).unwrap();
    assert_eq!(project.refresh().calendars, [calder.clone()].into());
    assert_eq!(project.calendar_text(&calder), Some(commented.as_str()));

    fs::write(&path, "name = \"No months\"\n").unwrap();
    assert!(project.refresh().is_empty());
    assert_eq!(problems_for(&project, &path).len(), 1);
    assert_eq!(project.calendar_text(&calder), Some(commented.as_str()), "the last good text stays");

    fs::remove_file(&path).unwrap();
    assert_eq!(project.refresh().calendars, [calder.clone()].into());
    assert!(project.calendars().get(&calder).is_none());
    assert!(problems_for(&project, &path).is_empty());
}

#[test]
fn own_story_writes_are_not_changes() {
    use crate::agent::{Agent, RecordInput};
    use crate::entity::Provenance;
    use crate::story::{Event, Fact, RecordKind, RecordRef, Thread};
    let (_dir, mut project, scene, mara) = project_with_content();
    let calder = project.create_calendar("Calder").unwrap();
    let text = project.calendar_text(&calder).unwrap().replace("Month 1", "Thaw");
    project.save_calendar_text(&calder, &text).unwrap();
    project.set_default_calendar(Some(&calder)).unwrap();
    let wedding = project.create_record::<Event>("The wedding").unwrap();
    let mut event = project.record::<Event>(&wedding).unwrap().clone();
    event.participants = vec![mara.clone()];
    event.summary = "Rain.\nMore rain.".into();
    project.save_record(event).unwrap();
    project.set_record_provenance::<Event>(&wedding, Provenance::Confirmed).unwrap();
    let thread = project.create_record::<Thread>("Main").unwrap();
    project.change_record_id::<Thread>(&thread, &slug("the-main")).unwrap();
    project.create_record::<Fact>("A secret.").unwrap();
    project.change_calendar_id(&calder, &slug("port-calder")).unwrap();
    assert!(project.refresh().is_empty());

    let agent = Agent { name: "claude".into(), task: None };
    let input = |kind, id: Option<&str>, fields: serde_json::Value| RecordInput {
        kind,
        id: id.map(slug),
        fields: fields.as_object().unwrap().clone(),
        sources: vec![scene.clone()],
        note: String::new(),
    };
    let new = input(RecordKind::Event, None, serde_json::json!({ "title": "Arrival", "participants": ["mara-voss"] }));
    project.agent_upsert_record(&agent, new).unwrap();
    let new = input(RecordKind::Thread, None, serde_json::json!({ "title": "Smuggling", "events": ["arrival"] }));
    project.agent_upsert_record(&agent, new).unwrap();
    // Sources alone on the writer's record: written in place.
    project.agent_upsert_record(&agent, input(RecordKind::Event, Some("the-wedding"), serde_json::json!({}))).unwrap();
    assert!(project.refresh().is_empty());
    project.save_document_prose(&scene, "Different now.").unwrap();
    project.mark_up_to_date(&RecordRef::Event(wedding.clone())).unwrap();
    assert!(project.refresh().is_empty());

    // A change to the writer's record is a proposal: only that flag.
    let change = input(RecordKind::Event, Some("the-wedding"), serde_json::json!({ "title": "The marriage" }));
    project.agent_upsert_record(&agent, change).unwrap();
    assert_eq!(project.refresh(), ExternalChanges { record_suggestions: true, ..Default::default() });
    assert!(project.problems.is_empty(), "{:?}", project.problems);
}
