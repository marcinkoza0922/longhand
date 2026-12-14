//! Events, facts and threads: loading them with the project, creating,
//! saving, provenance and deleting.

use super::*;

#[test]
fn records_load_with_the_project() {
    let (_dir, project) = project();
    write(&project, "timeline/events/the-wedding.toml", "id = \"the-wedding\"\ntitle = \"The wedding\"\nparticipants = [\"tobin\"]\n");
    write(&project, "knowledge/a-secret.toml", "id = \"a-secret\"\nstatement = \"A secret.\"\n\n[[state]]\nwho = \"mara-voss\"\nchanges = [ { state = \"knows\", from = \"start\" } ]\n");
    write(&project, "threads/the-inheritance.toml", "id = \"the-inheritance\"\ntitle = \"The Inheritance\"\nkind = \"main\"\n");
    write(&project, "timeline/calendars/calder.toml", CALDER);

    let project = Project::open(project.root()).unwrap();
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    let wedding = project.record::<Event>(&slug("the-wedding")).unwrap();
    assert_eq!((wedding.title.as_str(), wedding.participants.as_slice()), ("The wedding", &[slug("tobin")][..]));
    let fact = project.record::<Fact>(&slug("a-secret")).unwrap();
    assert_eq!(fact.states[0].changes, [Change::new(KnowledgeState::Knows, Anchor::Start)]);
    assert_eq!(project.record::<Thread>(&slug("the-inheritance")).unwrap().kind, ThreadKind::Main);
    assert_eq!(project.records::<Event>().len(), 1);
    assert_eq!(project.calendar_text(&slug("calder")), Some(CALDER), "the text as typed, comment and all");
    assert!(project.calendars().get(&slug("calder")).is_some());
    assert!(project.calendars().get(&slug("gregorian")).is_some(), "the built-in is there too");
    assert_eq!(project.calendar_text(&slug("gregorian")), None);
}

#[test]
fn broken_record_files_are_problems_and_left_alone() {
    let (_dir, project) = project();
    let broken = "id = \"broken\"\ntitle = [unclosed\n";
    write(&project, "timeline/events/broken.toml", broken);
    write(&project, "timeline/events/renamed.toml", "id = \"other\"\ntitle = \"Other\"\n");
    write(&project, "threads/epic.toml", "id = \"epic\"\ntitle = \"Epic\"\nkind = \"epic\"\n");
    write(&project, "knowledge/no-statement.toml", "id = \"no-statement\"\n");
    write(&project, "timeline/calendars/bad.toml", "name = \"No months\"\n");
    write(&project, "timeline/events/Not An Id.toml", "id = \"x\"\ntitle = \"X\"\n");

    let project = Project::open(project.root()).unwrap();
    assert!(project.records::<Event>().is_empty());
    assert!(project.records::<Thread>().is_empty());
    assert!(project.records::<Fact>().is_empty());
    assert!(project.calendars().get(&slug("bad")).is_none());
    assert_eq!(problems_for(&project, "timeline/events/broken.toml").len(), 1);
    let renamed = problems_for(&project, "timeline/events/renamed.toml");
    assert!(renamed[0].contains("doesn't match the file name"), "{renamed:?}");
    assert!(problems_for(&project, "threads/epic.toml")[0].contains("epic"));
    assert_eq!(problems_for(&project, "knowledge/no-statement.toml").len(), 1);
    assert!(problems_for(&project, "timeline/calendars/bad.toml")[0].contains("month"));
    assert_eq!(problems_for(&project, "timeline/events/Not An Id.toml").len(), 1);
    assert_eq!(file(&project, "timeline/events/broken.toml"), broken, "never rewritten");
}

#[test]
fn creating_records() {
    let (_dir, mut project) = project();
    let id = project.create_record::<Event>("  The Wedding ").unwrap();
    assert_eq!(id, slug("the-wedding"));
    let event = project.record::<Event>(&id).unwrap();
    assert_eq!((event.title.as_str(), event.provenance), ("The Wedding", Provenance::Human));
    assert_eq!(file(&project, "timeline/events/the-wedding.toml"), "id = \"the-wedding\"\ntitle = \"The Wedding\"\nprovenance = \"human\"\n");
    assert_eq!(project.create_record::<Event>("The wedding").unwrap(), slug("the-wedding-2"));
    assert_eq!(project.create_record::<Thread>("The wedding").unwrap(), slug("the-wedding"), "kinds have their own ids");
    assert_eq!(project.create_record::<Fact>("Mara's father is Hale.").unwrap(), slug("maras-father-is-hale"));
    assert_eq!(project.create_record::<Event>("!!!").unwrap(), slug("event"));
    let error = project.create_record::<Fact>(" ").unwrap_err();
    assert!(error.to_string().contains("a fact needs statement"), "{error}");
    // A file that didn't load still holds its id.
    write(&project, "timeline/events/the-run.toml", "broken = [");
    assert_eq!(project.create_record::<Event>("The run").unwrap(), slug("the-run-2"));
}

#[test]
fn new_threads_get_the_next_unused_color() {
    let (_dir, mut project) = project();
    let first = project.create_record::<Thread>("One").unwrap();
    let second = project.create_record::<Thread>("Two").unwrap();
    let color = |p: &Project, id: &Slug| p.record::<Thread>(id).unwrap().color.clone().unwrap();
    assert_eq!(color(&project, &first), "thread-1");
    assert_eq!(color(&project, &second), "thread-2");
    let mut thread = project.record::<Thread>(&first).unwrap().clone();
    thread.color = Some("thread-3".into());
    project.save_record(thread).unwrap();
    let third = project.create_record::<Thread>("Three").unwrap();
    assert_eq!(color(&project, &third), "thread-1", "the first one no thread has");
    for n in 4..=9 {
        project.create_record::<Thread>(&format!("Thread {n}")).unwrap();
    }
    let ninth = project.create_record::<Thread>("Ninth").unwrap();
    assert!(THREAD_COLORS.contains(&color(&project, &ninth).as_str()), "all taken: they go round");
}

#[test]
fn the_writers_save_makes_agent_records_human_and_keeps_hashes() {
    let (_dir, mut project) = project();
    let id = record::<Event>(&mut project, "Arrival", |e| {
        e.provenance = Provenance::Agent;
        e.source_hashes.insert(slug("dockside"), "b3:0000000000000000".into());
    });
    let mut event = project.record::<Event>(&id).unwrap().clone();
    event.summary = "She comes in on the tide.".into();
    event.source_hashes.clear();
    event.source_hashes.insert(slug("the-letter"), "b3:1111111111111111".into());
    project.save_record(event).unwrap();
    let saved = project.record::<Event>(&id).unwrap();
    assert_eq!(saved.provenance, Provenance::Human);
    assert_eq!(saved.summary, "She comes in on the tide.");
    assert_eq!(saved.source_hashes.keys().collect::<Vec<_>>(), [&slug("dockside")], "the writer's edits don't touch them");
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.record::<Event>(&id), Some(saved));

    // Unchanged: nothing written, provenance as it was.
    let id = record::<Thread>(&mut project, "Quiet", |t| t.provenance = Provenance::Agent);
    let thread = project.record::<Thread>(&id).unwrap().clone();
    fs::remove_file(project.record_path::<Thread>(&id)).unwrap();
    project.save_record(thread).unwrap();
    assert!(!project.record_path::<Thread>(&id).exists());
    assert_eq!(project.record::<Thread>(&id).unwrap().provenance, Provenance::Agent);

    // A blank title, an unknown id.
    let mut event = project.record::<Event>(&slug("arrival")).unwrap().clone();
    event.title = " ".into();
    assert!(project.save_record(event).is_err());
    assert!(project.save_record(Event::new(slug("nobody"), "Nobody")).is_err());
}

#[test]
fn unknown_keys_survive_a_save() {
    let (_dir, project) = project();
    write(&project, "timeline/events/storm.toml", "id = \"storm\"\ntitle = \"Storm\"\nweather = \"grim\"\ntime = { at = \"1182\", certainty = \"low\" }\n");
    let mut project = Project::open(project.root()).unwrap();
    let mut event = project.record::<Event>(&slug("storm")).unwrap().clone();
    event.title = "The storm".into();
    project.save_record(event).unwrap();
    let text = file(&project, "timeline/events/storm.toml");
    assert_eq!(
        text,
        "id = \"storm\"\ntitle = \"The storm\"\ntime = { at = \"1182\", certainty = \"low\" }\nprovenance = \"human\"\nweather = \"grim\"\n"
    );
}

#[test]
fn saving_over_a_change_on_disk_fails() {
    let (_dir, mut project) = project();
    let id = record::<Fact>(&mut project, "A secret.", |_| {});
    let path = project.record_path::<Fact>(&id);
    // Reformatted on disk but the same: not a conflict.
    fs::write(&path, "statement = 'A secret.'\nid = 'a-secret'\nprovenance = 'human'\ntruth = true\n").unwrap();
    let mut fact = project.record::<Fact>(&id).unwrap().clone();
    fact.truth = false;
    project.save_record(fact.clone()).unwrap();

    fs::write(&path, "id = \"a-secret\"\nstatement = \"Changed by someone else.\"\n").unwrap();
    fact.statement = "Mine.".into();
    let error = project.save_record(fact.clone()).unwrap_err();
    assert!(matches!(error, Error::ChangedOnDisk(_)), "{error}");
    assert!(file(&project, "knowledge/a-secret.toml").contains("someone else"), "nothing written");
    assert!(matches!(project.set_record_provenance::<Fact>(&id, Provenance::Confirmed), Err(Error::ChangedOnDisk(_))));

    // "Keep mine" writes anyway, provenance as given.
    fact.provenance = Provenance::Confirmed;
    project.overwrite_record(fact).unwrap();
    let kept = project.record::<Fact>(&id).unwrap();
    assert_eq!((kept.statement.as_str(), kept.provenance), ("Mine.", Provenance::Confirmed));
    assert!(file(&project, "knowledge/a-secret.toml").contains("Mine."));

    // "Reload" takes the disk version.
    fs::write(&path, "id = \"a-secret\"\nstatement = \"Theirs.\"\n").unwrap();
    project.reload_record::<Fact>(&id).unwrap();
    assert_eq!(project.record::<Fact>(&id).unwrap().statement, "Theirs.");
    fs::write(&path, "id = \"someone-else\"\nstatement = \"Theirs.\"\n").unwrap();
    assert!(project.reload_record::<Fact>(&id).is_err(), "the id must still match");
    assert_eq!(project.record::<Fact>(&id).unwrap().statement, "Theirs.");
}

#[test]
fn provenance_alone() {
    let (_dir, mut project) = project();
    let id = record::<Event>(&mut project, "Arrival", |e| e.provenance = Provenance::Agent);
    project.set_record_provenance::<Event>(&id, Provenance::Confirmed).unwrap();
    assert_eq!(project.record::<Event>(&id).unwrap().provenance, Provenance::Confirmed);
    assert!(file(&project, "timeline/events/arrival.toml").contains("provenance = \"confirmed\""));
    assert!(project.set_record_provenance::<Event>(&slug("nobody"), Provenance::Human).is_err());
}

#[test]
fn deleting_leaves_references_and_counts_them() {
    let (_dir, mut project) = project();
    let wedding = project.create_record::<Event>("The wedding").unwrap();
    record::<Event>(&mut project, "Tobin leaves", |e| {
        e.leads_to = vec![wedding.clone()];
        e.time = Some(after_event("the-wedding"));
    });
    record::<Thread>(&mut project, "Main", |t| t.events = vec![wedding.clone()]);
    record::<Fact>(&mut project, "A secret.", |f| {
        let changes = vec![Change::new(KnowledgeState::Knows, Anchor::Event(wedding.clone()))];
        f.states.push(CharacterStates { who: "mara-voss".into(), changes, extra: toml::Table::new() });
    });
    let refs = project.story_references_to(&StoryTarget::Event(wedding.clone()));
    assert_eq!(
        refs,
        [
            StoryReference::Event { event: slug("tobin-leaves"), field: "leads_to" },
            StoryReference::Event { event: slug("tobin-leaves"), field: "time" },
            StoryReference::Fact { fact: slug("a-secret"), field: "at_event" },
            StoryReference::Thread { thread: slug("main"), field: "events" },
        ]
    );
    project.delete_record::<Event>(&wedding).unwrap();
    assert!(project.record::<Event>(&wedding).is_none());
    assert!(!project.record_path::<Event>(&wedding).exists());
    assert_eq!(project.story_references_to(&StoryTarget::Event(wedding.clone())).len(), 4, "left in place");
    assert!(project.delete_record::<Event>(&wedding).is_err());
}
