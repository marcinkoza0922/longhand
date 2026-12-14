//! What the records add up to: resolved times, the timeline, knowledge.

use super::*;

#[test]
fn resolving_a_time_names_what_is_missing() {
    let (_dir, mut project) = project();
    let error = project.resolve_time(&after_event("nobody")).unwrap_err();
    assert!(error.contains("event nobody, which doesn't exist"), "{error}");
    let error = project.resolve_time(&after_scene("nowhere")).unwrap_err();
    assert!(error.contains("scene nowhere, which doesn't exist"), "{error}");
    let time = TimeSpec { calendar: Some(slug("calder")), ..TimeSpec::at("1182") };
    let error = project.resolve_time(&time).unwrap_err();
    assert!(error.contains("no calendar calder") && error.contains("gregorian"), "{error}");
    project.create_record::<Event>("Undated").unwrap();
    let error = project.resolve_time(&after_event("undated")).unwrap_err();
    assert!(error.contains("which has no time"), "{error}");
}

#[test]
fn resolving_a_relative_time_goes_through_the_timeline() {
    let (_dir, mut project) = project();
    record::<Event>(&mut project, "The wedding", |e| e.time = Some(TimeSpec::at("1181-09-01")));
    let wedding = project.resolve_time(&TimeSpec::at("1181-09-01")).unwrap();
    let after = project.resolve_time(&after_event("the-wedding")).unwrap();
    assert_eq!(after, wedding.shifted(86_400));
    set_scene_time(&mut project, "dockside", TimeSpec::at("1181-09-03"));
    let scene = project.resolve_time(&TimeSpec::at("1181-09-03")).unwrap();
    let before = project.resolve_time(&after_scene("dockside")).unwrap();
    assert_eq!(before, scene, "no offset");
    assert!(project.resolve_time(&TimeSpec::at("1181-13")).is_err(), "no month 13");
}

#[test]
fn the_timeline_and_knowledge_come_from_the_project() {
    let (_dir, mut project) = project();
    let wedding = record::<Event>(&mut project, "The wedding", |e| {
        e.time = Some(TimeSpec::at("1181-09-01"));
        e.depicted_in = vec![slug("the-letter")];
    });
    record::<Event>(&mut project, "Undated", |_| {});
    set_scene_time(&mut project, "dockside", TimeSpec::at("1181-08"));
    let timeline = project.timeline();
    let dated: Vec<TimeRef> = timeline.story.iter().filter(|i| i.span.is_some()).map(|i| i.item.clone()).collect();
    assert_eq!(
        dated,
        [TimeRef::Scene(slug("dockside")), TimeRef::Scene(slug("the-letter")), TimeRef::Event(wedding.clone())],
        "the letter takes the wedding's time; a tie puts the scene first"
    );
    record::<Fact>(&mut project, "A secret.", |f| {
        let changes = vec![Change::new(KnowledgeState::Knows, Anchor::Event(wedding.clone()))];
        f.states.push(CharacterStates { who: "mara-voss".into(), changes, extra: toml::Table::new() });
    });
    let knowledge = project.knowledge(Order::Reading, &timeline);
    let step = knowledge.step_of(&crate::story::knowledge::Step::Scene(slug("the-letter"))).unwrap();
    let fact = project.record::<Fact>(&slug("a-secret")).unwrap();
    assert_eq!(knowledge.cell(fact, "mara-voss", step).state, KnowledgeState::Knows);
}
