//! Connected scenes and their dependents, checked against the original case.

use super::*;
use crate::annotation::{Annotation, Kind};
use crate::issue::IssueKind;
use crate::items::ItemPath;
use crate::related::{self, Relations};
use crate::story::Event;
use crate::story::knowledge::{Order, Step};
use crate::story::records::{Anchor, Change, CharacterStates, KnowledgeState};
use crate::story::{Fact, TimeSpec};
use proptest::prelude::*;
use std::ops::Range;

struct Links {
    comment: String,
    issue: Slug,
    event: Slug,
    passage: Range<usize>,
}

impl Links {
    fn check(&self, project: &Project, scene: &Slug, prose: &str) {
        assert!(project.problems.is_empty(), "{:?}", project.problems);
        assert_eq!(project.document(scene).unwrap().prose(), prose);
        assert_eq!(project.document(scene).unwrap().meta().id, *scene);
        assert_eq!(
            project.annotations(scene).range(&self.comment),
            Some(self.passage.clone())
        );
        let issue = project.issue(&self.issue).unwrap();
        let passages: Vec<_> = issue
            .passages()
            .map(|(passage, range)| (&passage.scene, range))
            .collect();
        assert_eq!(passages, vec![(scene, Some(&self.passage))]);
        assert_eq!(
            project.record::<Event>(&self.event).unwrap().depicted_in,
            std::slice::from_ref(scene)
        );
        let relations = Relations::read(project.root()).unwrap();
        assert_eq!(relations.rows().first().unwrap().owner, *scene);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]

    // docs/spec/story.md#story-009
    #[test]
    fn flashback_moves_the_reader_but_not_dated_knowledge(year in 1..=9000) {
        let (_dir, mut p) = temp_project();
        let reveal = first_scene(&p);
        let chapter = p.document_parent(&reveal).unwrap().id.clone();
        let flashback = p.append_document(&chapter, "Flashback").unwrap();
        for (scene, date) in [(&reveal, year + 1), (&flashback, year)] {
            let mut meta = p.document(scene).unwrap().meta().clone();
            meta.time = Some(TimeSpec::at(format!("{date}-01-01")));
            p.set_document_meta(meta).unwrap();
        }
        let mara = p.create_entity(&slug("character"), "Mara").unwrap();
        let id = p.create_record::<Fact>("The secret").unwrap();
        let mut fact = p.record::<Fact>(&id).unwrap().clone();
        for who in ["@reader", mara.as_str()] {
            fact.states.push(CharacterStates {
                who: who.into(),
                changes: vec![Change::new(KnowledgeState::Knows, Anchor::Scene(reveal.clone()))],
                extra: Default::default(),
            });
        }
        p.save_record(fact).unwrap();
        for moved in [false, true] {
            if moved {
                assert!(p.step_document(&flashback, true).unwrap());
            }
            let saved = Project::open(p.root()).unwrap();
            let timeline = saved.timeline();
            let fact = saved.record::<Fact>(&id).unwrap();
            let reading = saved.knowledge(Order::Reading, &timeline);
            let story = saved.knowledge(Order::Story, &timeline);
            let flash = Step::Scene(flashback.clone());
            let reader = reading.cell(fact, "@reader", reading.step_of(&flash).unwrap());
            let expected = if moved { KnowledgeState::Unaware } else { KnowledgeState::Knows };
            prop_assert_eq!(reader.state, expected);
            let before = story.cell(fact, mara.as_str(), story.step_of(&flash).unwrap());
            let after = story.cell(fact, mara.as_str(), story.step_of(&Step::Scene(reveal.clone())).unwrap());
            prop_assert_eq!(before.state, KnowledgeState::Unaware);
            prop_assert_eq!(after.state, KnowledgeState::Knows);
        }
    }

    #[test]
    fn linked_mentions_match_live_and_saved_counts(count in 1usize..=8, revised in 1usize..=8) {
        let (_dir, mut p) = temp_project();
        let scene = first_scene(&p);
        let mara = p.create_entity(&slug("character"), "Mara").unwrap();
        let port = p.create_entity(&slug("location"), "Harbour").unwrap();
        let mut meta = p.document(&scene).unwrap().meta().clone();
        meta.pov = Some(mara.clone());
        p.set_document_meta(meta).unwrap();
        for n in [count, revised] {
            let prose = vec!["Mara sails"; n].join(" ");
            p.save_document_prose(&scene, &prose).unwrap();
            let mut notes = p.annotations(&scene);
            let mut link = Annotation::new(Kind::Link, "human");
            link.target = Some(port.clone());
            let start = prose.find("sails").unwrap();
            let id = notes.add(link, Some(start..start + "sails".len()), &prose);
            p.set_annotations(&scene, notes).unwrap();
            let saved = Project::open(p.root()).unwrap();
            for project in [&p, &saved] {
                assert_eq!(project.document_word_count(&scene), n * 2);
                assert_eq!(project.mentions().documents_mentioning(&mara), [(scene.clone(), n)]);
                assert_eq!(project.mentions().documents_mentioning(&port), [(scene.clone(), 1)]);
            }
            let mut notes = p.annotations(&scene);
            notes.remove(&id);
            p.set_annotations(&scene, notes).unwrap();
        }
    }

    // docs/spec/project.md#project-008
    #[test]
    fn connected_scene_id_change(prefix in "[a-z]{0,12}", quote in prop_oneof![Just("Mara"), Just("e\u{301}"), Just("🌊")], suffix in "[a-z]{0,12}") {
        let (old, target) = change_id(&prefix, quote, &suffix);
        prop_assert_ne!(old, target);
    }
}

fn change_id(prefix: &str, quote: &str, suffix: &str) -> (Slug, Slug) {
    let (_dir, mut p) = temp_project();
    let old = first_scene(&p);
    let chapter = p.document_parent(&old).unwrap().id.clone();
    let other = p.append_document(&chapter, "Other").unwrap();
    let prose = format!("At {prefix} {quote} by {suffix} the sea.");
    let start = prose.find(quote).unwrap();
    let passage = start..start + quote.len();
    p.save_document_prose(&old, &prose).unwrap();
    let mut notes = p.annotations(&old);
    let comment = notes.add(
        Annotation::new(Kind::Comment, "human"),
        Some(passage.clone()),
        &prose,
    );
    p.set_annotations(&old, notes).unwrap();
    let issue = p
        .create_issue(
            IssueKind::Contradiction,
            "Check this",
            "human",
            &[(old.clone(), passage.clone(), String::new())],
            vec![],
        )
        .unwrap();
    let event = p.create_record::<Event>("Arrival").unwrap();
    let mut record = p.record::<Event>(&event).unwrap().clone();
    record.depicted_in.push(old.clone());
    p.save_record(record).unwrap();
    let page = p.create_note(None, "Map", None).unwrap();
    p.relate(
        related::Kind::Scene,
        old.clone(),
        &ItemPath::from_note(&page).unwrap(),
        None,
    )
    .unwrap();
    let links = Links {
        comment,
        issue,
        event: event.clone(),
        passage,
    };
    let mut p = Project::open(p.root()).unwrap();
    links.check(&p, &old, &prose);
    let before = fs::read(p.document_path(&old)).unwrap();
    let unaffected = fs::read(p.document_path(&other)).unwrap();
    assert!(p.change_document_id(&old, &other).is_err());
    let mut p = Project::open(p.root()).unwrap();
    links.check(&p, &old, &prose);
    assert_eq!(fs::read(p.document_path(&old)).unwrap(), before);
    assert_eq!(fs::read(p.document_path(&other)).unwrap(), unaffected);

    let new = slug("crossing");
    p.change_document_id(&old, &new).unwrap();
    let p = Project::open(p.root()).unwrap();
    links.check(&p, &new, &prose);
    assert_eq!(p.reading_order(), [new, other.clone()]);
    assert!(!p.document_path(&old).exists() && !p.annotations_path(&old).exists());
    assert_eq!(fs::read(p.document_path(&other)).unwrap(), unaffected);
    let target = p
        .record::<Event>(&event)
        .unwrap()
        .depicted_in
        .first()
        .unwrap()
        .clone();
    (old, target)
}

#[test]
fn replay_connected_scene_with_minimal_context() {
    use proptest::test_runner::{RngSeed, TestError, TestRunner};

    // Model a comparison that forgot to retarget the event in its expected value.
    // Keep the real adapter free of injected faults and avoid local seed files.
    let config = ProptestConfig {
        cases: 1,
        max_shrink_iters: 64,
        rng_seed: RngSeed::Fixed(817),
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    let contexts = ("[a-z]{0,12}", "[a-z]{0,12}");
    let mismatch = "event still expected at old scene ID";
    let result = TestRunner::new(config).run(&contexts, |(prefix, suffix)| {
        let (old, target) = change_id(&prefix, "🌊", &suffix);
        if old != target {
            return Err(TestCaseError::fail(mismatch));
        }
        Ok(())
    });
    let Err(TestError::Fail(reason, (prefix, suffix))) = result else {
        panic!("expected a minimized case");
    };
    assert_eq!(reason.to_string(), mismatch);
    assert!(prefix.is_empty() && suffix.is_empty());
    let (_, target) = change_id("", "🌊", "");
    assert_eq!(target, slug("crossing"));
}
