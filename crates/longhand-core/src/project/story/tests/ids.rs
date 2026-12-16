//! Id changes: every reference to an event, thread, fact, scene, entity or
//! calendar follows, and nothing is written unless every file checks out.

use super::*;

#[test]
fn changing_an_event_id_updates_every_reference() {
    let (_dir, mut project) = project();
    let wedding = record::<Event>(&mut project, "The wedding", |e| e.leads_to = vec![slug("the-wedding")]);
    record::<Event>(&mut project, "Tobin leaves", |e| {
        e.leads_to = vec![slug("the-wedding")];
        e.time = Some(after_event("the-wedding"));
    });
    record::<Thread>(&mut project, "Main", |t| t.events = vec![slug("tobin-leaves"), slug("the-wedding")]);
    record::<Fact>(&mut project, "A secret.", |f| {
        let changes = vec![Change::new(KnowledgeState::Knows, Anchor::Event(slug("the-wedding")))];
        f.states.push(CharacterStates { who: "mara-voss".into(), changes, extra: toml::Table::new() });
    });
    set_scene_time(&mut project, "dockside", after_event("the-wedding"));
    let unrelated = file(&project, "manuscript/scenes/the-letter.html");

    let new = slug("the-marriage");
    let changed = project.change_record_id::<Event>(&wedding, &new).unwrap();
    assert_eq!(changed, 4, "tobin-leaves, main, a-secret, dockside");
    assert!(project.record::<Event>(&wedding).is_none());
    assert!(!project.record_path::<Event>(&wedding).exists());
    let renamed = project.record::<Event>(&new).unwrap();
    assert_eq!(renamed.leads_to, std::slice::from_ref(&new), "its reference to itself too");
    let leaves = project.record::<Event>(&slug("tobin-leaves")).unwrap();
    assert_eq!(leaves.leads_to, std::slice::from_ref(&new));
    assert_eq!(leaves.time.as_ref().unwrap().after.as_ref().unwrap().event, Some(new.clone()));
    assert_eq!(project.record::<Thread>(&slug("main")).unwrap().events, [slug("tobin-leaves"), new.clone()]);
    let fact = project.record::<Fact>(&slug("a-secret")).unwrap();
    assert_eq!(fact.states[0].changes[0].at_event, Some(new.clone()));
    let scene = project.scene(&slug("dockside")).unwrap();
    assert_eq!(scene.meta().time.as_ref().unwrap().after.as_ref().unwrap().event, Some(new.clone()));
    assert_eq!(file(&project, "manuscript/scenes/the-letter.html"), unrelated);

    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert_eq!(reopened.record::<Event>(&new), Some(renamed));
    assert!(project.story_references_to(&StoryTarget::Event(wedding)).is_empty());

    assert!(project.change_record_id::<Event>(&new, &slug("tobin-leaves")).is_err(), "taken");
    assert_eq!(project.change_record_id::<Event>(&new, &new).unwrap(), 0);
    assert!(project.change_record_id::<Event>(&slug("nobody"), &slug("x")).is_err());
}

#[test]
fn changing_a_thread_or_fact_id() {
    let (_dir, mut project) = project();
    let thread = project.create_record::<Thread>("Main").unwrap();
    record::<Event>(&mut project, "Arrival", |e| e.threads = vec![thread.clone()]);
    let mut meta = project.scene(&slug("dockside")).unwrap().meta().clone();
    meta.threads = vec![thread.clone(), slug("other")];
    project.set_scene_meta(meta).unwrap();

    let new = slug("the-inheritance");
    assert_eq!(project.change_record_id::<Thread>(&thread, &new).unwrap(), 2);
    assert_eq!(project.record::<Event>(&slug("arrival")).unwrap().threads, std::slice::from_ref(&new));
    assert_eq!(project.scene(&slug("dockside")).unwrap().meta().threads, [new.clone(), slug("other")]);
    assert!(project.record::<Thread>(&new).is_some());

    let fact = project.create_record::<Fact>("A secret.").unwrap();
    assert_eq!(project.change_record_id::<Fact>(&fact, &slug("the-secret")).unwrap(), 0);
    assert_eq!(project.record::<Fact>(&slug("the-secret")).unwrap().id, slug("the-secret"));
    assert!(file(&project, "knowledge/the-secret.toml").starts_with("id = \"the-secret\"\n"));
}

#[test]
fn changing_a_scene_id_updates_story_records() {
    let (_dir, mut project) = project();
    let dockside = slug("dockside");
    let hash = project.scene_hash(&dockside).unwrap();
    record::<Event>(&mut project, "Arrival", |e| {
        e.depicted_in = vec![dockside.clone()];
        e.time = Some(after_scene("dockside"));
        e.source_hashes.insert(dockside.clone(), hash.clone());
    });
    record::<Fact>(&mut project, "A secret.", |f| {
        let changes = vec![Change::new(KnowledgeState::Suspects, Anchor::Scene(dockside.clone()))];
        f.states.push(CharacterStates { who: "@reader".into(), changes, extra: toml::Table::new() });
        f.source_hashes.insert(dockside.clone(), hash.clone());
    });
    record::<Thread>(&mut project, "Main", |t| {
        t.source_hashes.insert(dockside.clone(), hash.clone());
    });
    set_scene_time(&mut project, "the-letter", after_scene("dockside"));
    set_scene_time(&mut project, "dockside", after_scene("dockside"));
    let mara = slug("mara-voss");
    let mut meta = project.entity(&mara).unwrap().meta().clone();
    meta.source_hashes.insert(dockside.clone(), hash.clone());
    project.overwrite_entity(meta, "").unwrap();

    let new = slug("the-docks");
    project.change_scene_id(&dockside, &new).unwrap();
    let arrival = project.record::<Event>(&slug("arrival")).unwrap();
    assert_eq!(arrival.depicted_in, std::slice::from_ref(&new));
    assert_eq!(arrival.time.as_ref().unwrap().before.as_ref().unwrap().scene, Some(new.clone()));
    assert_eq!(arrival.source_hashes.get(&new), Some(&hash));
    assert!(!arrival.source_hashes.contains_key(&dockside));
    let fact = project.record::<Fact>(&slug("a-secret")).unwrap();
    assert_eq!(fact.states[0].changes[0].at_scene, Some(new.clone()));
    assert!(fact.source_hashes.contains_key(&new));
    assert!(project.record::<Thread>(&slug("main")).unwrap().source_hashes.contains_key(&new));
    let scene_ref = |p: &Project, s: &Slug| p.scene(s).unwrap().meta().time.as_ref().unwrap().before.as_ref().unwrap().scene.clone();
    assert_eq!(scene_ref(&project, &slug("the-letter")), Some(new.clone()));
    assert_eq!(scene_ref(&project, &new), Some(new.clone()), "its own time, relative to itself");
    assert!(project.entity(&mara).unwrap().meta().source_hashes.contains_key(&new));
    assert!(project.stale_records().is_empty(), "the hashes moved with the scene");

    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert_eq!(reopened.record::<Event>(&slug("arrival")), Some(arrival));
    assert_eq!(scene_ref(&reopened, &new), Some(new.clone()));
}

#[test]
fn changing_an_entity_id_updates_story_records() {
    let (_dir, mut project) = project();
    let (mara, harbour) = (slug("mara-voss"), slug("harbour"));
    record::<Event>(&mut project, "Arrival", |e| {
        e.participants = vec![mara.clone(), slug("tobin")];
        e.location = Some(harbour.clone());
    });
    record::<Fact>(&mut project, "A secret.", |f| {
        let mut change = Change::new(KnowledgeState::Knows, Anchor::Start);
        change.source = Some("mara-voss".into());
        let mut gossip = Change::new(KnowledgeState::Suspects, Anchor::Start);
        gossip.source = Some("mara-voss's letter".into());
        f.states.push(CharacterStates { who: "mara-voss".into(), changes: vec![gossip], extra: toml::Table::new() });
        f.states.push(CharacterStates { who: "tobin".into(), changes: vec![change], extra: toml::Table::new() });
    });
    let refs = project.story_references_to(&StoryTarget::Entity(mara.clone()));
    assert_eq!(
        refs,
        [
            StoryReference::Event { event: slug("arrival"), field: "participants" },
            StoryReference::Fact { fact: slug("a-secret"), field: "source" },
            StoryReference::Fact { fact: slug("a-secret"), field: "who" },
        ]
    );

    let new = slug("mara");
    assert_eq!(project.change_entity_id(&mara, &new).unwrap(), 3);
    let arrival = project.record::<Event>(&slug("arrival")).unwrap();
    assert_eq!(arrival.participants, [new.clone(), slug("tobin")]);
    let fact = project.record::<Fact>(&slug("a-secret")).unwrap();
    assert_eq!(fact.states[0].who, "mara");
    assert_eq!(fact.states[1].changes[0].source.as_deref(), Some("mara"));
    assert_eq!(fact.states[0].changes[0].source.as_deref(), Some("mara-voss's letter"), "free text stays");

    project.change_entity_id(&harbour, &slug("the-harbour")).unwrap();
    assert_eq!(project.record::<Event>(&slug("arrival")).unwrap().location, Some(slug("the-harbour")));
}

#[test]
fn changing_a_calendar_id_updates_every_calendar_key() {
    let (_dir, mut project) = project();
    let calder = slug("calder");
    project.save_calendar_text(&calder, CALDER).unwrap();
    let epoch = "name = \"Old Reckoning\"\nepoch = { at = \"1-01-21\", calendar = \"calder\" }   # where it starts\n\n[[month]]\nname = \"One\"\ndays = 10\n";
    project.save_calendar_text(&slug("old"), epoch).unwrap();
    project.set_default_calendar(Some(&calder)).unwrap();
    let path = project.root().join(MANIFEST_FILE);
    let manifest = fs::read_to_string(&path).unwrap().replace("\"calder\"", "\"calder\"  # custom year");
    fs::write(&path, &manifest).unwrap();
    let time = TimeSpec { calendar: Some(calder.clone()), ..TimeSpec::at("1182") };
    record::<Event>(&mut project, "Arrival", |e| e.time = Some(time.clone()));
    set_scene_time(&mut project, "dockside", time.clone());
    let mara = slug("mara-voss");
    let mut meta = project.entity(&mara).unwrap().meta().clone();
    meta.set_field("born", Some(json!({ "at": "1158-11-02", "calendar": "calder" })));
    meta.set_field("role", Some(json!("protagonist")));
    project.overwrite_entity(meta, "").unwrap();

    let refs = project.story_references_to(&StoryTarget::Calendar(calder.clone()));
    assert_eq!(
        refs,
        [
            StoryReference::Event { event: slug("arrival"), field: "time" },
            StoryReference::Scene { scene: slug("dockside"), field: "time" },
            StoryReference::Entity { entity: mara.clone(), field: "born".into() },
            StoryReference::Calendar { calendar: slug("old"), field: "epoch" },
            StoryReference::Manifest,
        ]
    );

    let new = slug("port-calder");
    assert_eq!(project.change_calendar_id(&calder, &new).unwrap(), 5);
    assert_eq!(fs::read_to_string(&path).unwrap(), manifest.replace("\"calder\"", "\"port-calder\""));
    assert!(project.calendars().get(&calder).is_none());
    assert_eq!(project.calendar_text(&new), Some(CALDER));
    assert!(!project.calendar_path(&calder).exists());
    assert_eq!(project.calendars().default_id(), &new);
    assert_eq!(project.manifest.timeline.calendar, Some(new.clone()));
    let calendar_of = |t: &Option<TimeSpec>| t.as_ref().unwrap().calendar.clone();
    assert_eq!(calendar_of(&project.record::<Event>(&slug("arrival")).unwrap().time), Some(new.clone()));
    assert_eq!(calendar_of(&project.scene(&slug("dockside")).unwrap().meta().time), Some(new.clone()));
    assert_eq!(project.entity(&mara).unwrap().meta().field("born"), Some(json!({ "at": "1158-11-02", "calendar": "port-calder" })));
    assert_eq!(
        project.calendar_text(&slug("old")).unwrap(),
        epoch.replace("calendar = \"calder\"", "calendar = \"port-calder\""),
        "the rest of the text as typed"
    );

    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert_eq!(reopened.calendars().default_id(), &new);
    assert!(project.change_calendar_id(&new, &slug("gregorian")).is_err(), "the built-in's id is taken");
    assert!(project.change_calendar_id(&slug("gregorian"), &slug("mine")).is_err(), "the built-in has no file");
}

#[test]
fn an_id_change_checks_every_file_first() {
    let (_dir, mut project) = project();
    let thread = project.create_record::<Thread>("Main").unwrap();
    record::<Event>(&mut project, "Arrival", |e| e.threads = vec![thread.clone()]);
    record::<Event>(&mut project, "Departure", |e| e.threads = vec![thread.clone()]);
    let path = project.record_path::<Event>(&slug("departure"));
    fs::write(&path, "id = \"departure\"\ntitle = \"Changed outside\"\nthreads = [\"main\"]\n").unwrap();

    let error = project.change_record_id::<Thread>(&thread, &slug("the-main")).unwrap_err();
    assert!(matches!(error, Error::ChangedOnDisk(ref p) if p == &path), "{error}");
    assert!(project.record::<Thread>(&thread).is_some(), "nothing changed");
    assert!(project.record_path::<Thread>(&thread).exists());
    assert!(file(&project, "timeline/events/arrival.toml").contains("threads = [\"main\"]"));

    // Scenes and sheets too.
    let dockside = slug("dockside");
    record::<Fact>(&mut project, "A secret.", |f| {
        f.source_hashes.insert(dockside.clone(), "b3:0000000000000000".into());
    });
    let mut meta = project.entity(&slug("tobin")).unwrap().meta().clone();
    meta.source_hashes.insert(dockside.clone(), "b3:0000000000000000".into());
    project.overwrite_entity(meta, "").unwrap();
    let sheet = project.entity_path(&slug("tobin")).unwrap();
    fs::write(&sheet, fs::read_to_string(&sheet).unwrap() + "Edited outside.\n").unwrap();
    assert!(matches!(project.change_scene_id(&dockside, &slug("docks")), Err(Error::ChangedOnDisk(_))));
    assert!(project.scene(&dockside).is_some());
    assert!(project.record::<Fact>(&slug("a-secret")).unwrap().source_hashes.contains_key(&dockside));
}
