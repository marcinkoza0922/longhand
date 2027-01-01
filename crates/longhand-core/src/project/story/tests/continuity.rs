//! Scene knowledge across flashbacks, missing evidence, moves and review.

use super::*;
use crate::story::continuity::{Answer, Continuity};
use crate::story::records::READER;
use crate::vcs::{Author, Vcs, history};
use KnowledgeState::{Knows, Suspects, Unaware};

fn history_for(who: &str, changes: Vec<Change>) -> CharacterStates {
    CharacterStates { who: who.into(), changes, extra: toml::Table::new() }
}

#[test]
fn a_flashback_and_its_reader_follow_different_orders() {
    let (_dir, mut p) = project();
    let (dock, letter) = (slug("dockside"), slug("the-letter"));
    set_scene_time(&mut p, "dockside", TimeSpec::at("1935"));
    set_scene_time(&mut p, "the-letter", TimeSpec::at("1934"));
    let reveal = record::<Event>(&mut p, "Reveal", |event| {
        event.time = Some(TimeSpec::at("1933"));
        event.depicted_in = vec![letter.clone()];
    });
    let id = record::<Fact>(&mut p, "A secret", |f| {
        let change = Change::new(Knows, Anchor::Event(reveal));
        f.states = vec![history_for("mara-voss", vec![change.clone()]), history_for(READER, vec![change])];
    });
    let facts = Continuity::new(&p, &p.timeline());
    let fact = p.record::<Fact>(&id).unwrap();
    let pov = facts.position(&dock, "mara-voss").unwrap();
    assert_eq!(pov.order(), Order::Story);
    assert_eq!(pov.evidence(fact, "mara-voss").answer, Answer::State(Knows));
    assert_eq!(pov.evidence(fact, "tobin").answer, Answer::Unknown);
    let reader = facts.position(&dock, READER).unwrap();
    assert_eq!(reader.order(), Order::Reading);
    assert_eq!(reader.evidence(fact, READER).answer, Answer::State(Unaware));
    let here = facts.position(&letter, READER).unwrap();
    assert_eq!(here.evidence(fact, READER).scene, Some(&letter));
    assert!(here.evidence(fact, READER).here);

    let mut meta = p.document(&dock).unwrap().meta().clone();
    meta.time = None;
    let edited = Continuity::new(&p, &p.timeline_with_document(&meta));
    assert_eq!(edited.position(&dock, "mara-voss").unwrap().order(), Order::Reading);
    p.place_document(&dock, None).unwrap();
    let unplaced = Continuity::new(&p, &p.timeline());
    assert!(unplaced.position(&dock, READER).is_none());
    assert!(unplaced.position(&dock, "mara-voss").is_some());
}

#[test]
fn distinguish_unknown_from_conflicting_changes_and_an_explicit_state() {
    let (_dir, mut p) = project();
    let dock = slug("dockside");
    let id = record::<Fact>(&mut p, "Secret", |f| {
        let missing = Change::new(Knows, Anchor::Scene(slug("gone")));
        f.states = vec![
            history_for("mara-voss", vec![missing.clone()]),
            history_for("tobin", vec![Change::new(Unaware, Anchor::Start), missing]),
            history_for(
                READER,
                vec![
                    Change::new(Suspects, Anchor::Scene(dock.clone())),
                    Change::new(Knows, Anchor::Scene(dock.clone())),
                ],
            ),
        ];
    });
    let facts = Continuity::new(&p, &p.timeline());
    let fact = p.record::<Fact>(&id).unwrap();
    let at = facts.position(&dock, READER).unwrap();
    assert_eq!(at.evidence(fact, READER).answer, Answer::Conflict);
    assert_eq!(at.evidence(fact, "mara-voss").answer, Answer::Unknown);
    assert_eq!(at.evidence(fact, "tobin").answer, Answer::State(Unaware));
    assert_eq!(at.evidence(fact, "tobin").unplaced, 1);
}

#[test]
fn preview_includes_crossed_scenes_and_first_depiction_and_writes_nothing() {
    let (_dir, mut p) = project();
    let (dock, letter) = (slug("dockside"), slug("the-letter"));
    let mut meta = p.document(&dock).unwrap().meta().clone();
    meta.pov = Some(slug("mara-voss"));
    p.set_document_meta(meta).unwrap();
    let reveal = record::<Event>(&mut p, "Reveal", |event| event.depicted_in = vec![letter.clone()]);
    record::<Fact>(&mut p, "Secret", |f| {
        f.states = vec![
            history_for("mara-voss", vec![Change::new(Suspects, Anchor::Scene(letter.clone()))]),
            history_for(READER, vec![Change::new(Knows, Anchor::Event(reveal))]),
        ];
    });
    let before = p.structure.clone();
    let chapter = before.sections[0].id.clone();
    let proposed = p.plan_document_placement(&letter, Some((&chapter, 1))).unwrap();
    let changes = p.continuity_changes(&proposed);
    assert_eq!(changes.len(), 2);
    assert_eq!(changes[0].scene, dock);
    assert_eq!(changes[0].who, READER);
    assert_eq!(changes[0].before, Answer::State(Unaware));
    assert_eq!(changes[0].after, Answer::State(Knows));
    assert_eq!(changes[1].after, Answer::State(Suspects));
    assert!(p.continuity_changes(&before).is_empty());
    assert_eq!(p.structure, before);
    let mut external = Project::open(p.root()).unwrap();
    assert_eq!(external.structure, before);
    external.create_chapter("Elsewhere").unwrap();
    assert!(matches!(p.apply_move(&before, proposed), Err(Error::ChangedOnDisk(_))));
    assert_eq!(p.structure, before);
    assert_eq!(Project::open(p.root()).unwrap().structure, external.structure);
}

#[test]
fn review_matches_the_recorded_prose_even_after_several_commits() {
    let (_dir, mut p) = project();
    let dock = slug("dockside");
    let fact = p.create_record::<Fact>("A ship arrives").unwrap();
    let target = RecordRef::Fact(fact.clone());
    let mut vcs = Vcs::open_or_init(p.root()).unwrap();
    let author = Author { name: "Novelist".into(), email: "novelist@example.org".into() };
    p.track_fact_source(&fact, &dock, true).unwrap();
    let hash = p.document_hash(&dock).unwrap();
    for prose in ["The ship came in.", "A ship.", "It sank."] {
        p.save_document_prose(&dock, prose).unwrap();
        vcs.commit_all(None, &author, &Default::default()).unwrap();
    }
    p.track_fact_source(&fact, &dock, true).unwrap();
    assert!(p.staleness(&target).is_some());
    assert_eq!(history::source_prose(p.root(), &dock, &hash).unwrap().as_deref(), Some("The ship came in."));
    assert_eq!(history::source_prose(p.root(), &dock, "uncommitted").unwrap(), None);
    p.mark_up_to_date(&target).unwrap();
    assert!(p.staleness(&target).is_none());
    let saved = p.record::<Fact>(&fact).unwrap();
    assert_eq!(saved.provenance, Provenance::Human);
    assert_eq!(saved.source_hashes[&dock], p.document_hash(&dock).unwrap());
    p.track_fact_source(&fact, &dock, false).unwrap();
    assert!(p.based_on(&dock).is_empty());
}

#[test]
fn review_does_not_certify_unseen_prose_or_recreate_a_deleted_fact() {
    let (_dir, mut p) = project();
    let dock = slug("dockside");
    let fact = p.create_record::<Fact>("The ship arrives").unwrap();
    let target = RecordRef::Fact(fact.clone());
    p.track_fact_source(&fact, &dock, true).unwrap();
    let checked = p.document_hash(&dock).unwrap();
    p.save_document_prose(&dock, "A fog rolls in.").unwrap();
    let mut other = Project::open(p.root()).unwrap();
    other.save_document_prose(&dock, "No ship in sight.").unwrap();
    assert!(matches!(p.mark_up_to_date(&target), Err(Error::ChangedOnDisk(_))));
    assert_eq!(p.record::<Fact>(&fact).unwrap().source_hashes[&dock], checked);

    p.reload_document(&dock).unwrap();
    other.delete_record::<Fact>(&fact).unwrap();
    assert!(matches!(p.mark_up_to_date(&target), Err(Error::ChangedOnDisk(_))));
    assert!(!p.record_path::<Fact>(&fact).exists());
}

#[test]
fn moving_a_chapter_past_a_reveal_respects_story_time_and_hidden_scenes() {
    let (_dir, mut p) = project();
    let dock = slug("dockside");
    let letter = slug("the-letter");
    let mut meta = p.document(&dock).unwrap().meta().clone();
    meta.pov = Some(slug("mara-voss"));
    p.set_document_meta(meta).unwrap();
    set_scene_time(&mut p, "dockside", TimeSpec::at("1935"));
    set_scene_time(&mut p, "the-letter", TimeSpec::at("1934"));
    let next = p.create_chapter("Later").unwrap();
    p.place_document(&letter, Some((&next, 0))).unwrap();
    record::<Fact>(&mut p, "Secret", |f| {
        let change = Change::new(Knows, Anchor::Scene(letter.clone()));
        f.states = vec![history_for("mara-voss", vec![change.clone()]), history_for(READER, vec![change])];
    });
    let mut moved = p.structure.clone();
    assert!(moved.step_section(&next, true, p.levels()));
    let changes = p.continuity_changes(&moved);
    assert_eq!(changes.len(), 2, "the reader in the opening and Dockside, never Mara");
    assert!(changes.iter().all(|c| c.who == READER && c.after == Answer::State(Knows)));
    assert_eq!(changes[1].scene, dock);
}

#[test]
fn tracked_prose_and_restore_follow_two_scene_ids_without_resurrecting_them() {
    let (_dir, mut p) = project();
    let (old, middle, current) = (slug("dockside"), slug("docks"), slug("arrival"));
    let fact = p.create_record::<Fact>("The ship arrives").unwrap();
    p.track_fact_source(&fact, &old, true).unwrap();
    let hash = p.document_hash(&old).unwrap();
    let mut vcs = Vcs::open_or_init(p.root()).unwrap();
    let author = vcs.author("Writer");
    let mut commit = || vcs.commit_all(None, &author, &Default::default()).unwrap().commit.unwrap();
    let first = commit();
    p.change_document_id(&old, &middle).unwrap();
    commit();
    p.save_document_prose(&middle, "She missed the ship.").unwrap();
    commit();
    p.change_document_id(&middle, &current).unwrap();
    commit();
    let path = "manuscript/scenes/arrival.html";
    let versions = history::log(p.root(), Some(path), 10).unwrap();
    assert_eq!(versions.commits.len(), 4);
    let movement = versions.commits[0].version.as_ref().unwrap();
    assert_eq!(movement.moved_from.as_deref(), Some("manuscript/scenes/docks.html"));
    assert_eq!(movement.path, path);
    assert_eq!(history::source_prose(p.root(), &current, &hash).unwrap().as_deref(), Some("The ship came in."));
    assert_eq!(history::restore_document(p.root(), &first, path).unwrap(), history::Restoration::Restored);
    let reopened = Project::open(p.root()).unwrap();
    let scene = reopened.document(&current).unwrap();
    assert_eq!(scene.meta().id, current);
    assert_eq!(scene.prose(), "The ship came in.");
    assert!(reopened.structure.position(&current).is_some());
    assert!(!reopened.document_path(&old).exists() && !reopened.document_path(&middle).exists());
    assert_eq!(reopened.record::<Fact>(&fact).unwrap().source_hashes[&current], hash);
    assert!(reopened.staleness(&RecordRef::Fact(fact)).is_none());
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
}

#[test]
fn changed_references_offer_a_copy_instead_of_overwriting_the_moved_file() {
    let (_dir, mut p) = project();
    let (old, now) = (slug("dockside"), slug("arrival"));
    let mut meta = p.document(&old).unwrap().meta().clone();
    meta.pov = Some(slug("mara-voss"));
    p.set_document_meta(meta).unwrap();
    let mut vcs = Vcs::open_or_init(p.root()).unwrap();
    let author = vcs.author("Writer");
    let mut commit = || vcs.commit_all(None, &author, &Default::default()).unwrap().commit.unwrap();
    let first = commit();
    p.change_document_id(&old, &now).unwrap();
    commit();
    p.change_entity_id(&slug("mara-voss"), &slug("captain")).unwrap();
    commit();
    let path = "manuscript/scenes/arrival.html";
    let before = file(&p, path);
    assert_eq!(history::restore_document(p.root(), &first, path).unwrap(), history::Restoration::InspectCopy);
    assert_eq!(file(&p, path), before);
    let copy = crate::vcs::snapshot::open_revision(p.root(), &first, "Old", &_dir.path().join("copy")).unwrap();
    assert_eq!(copy.document(&old).unwrap().meta().pov, Some(slug("mara-voss")));
}

#[test]
fn restore_keeps_the_current_entry_and_fact_ids() {
    let (_dir, mut p) = project();
    let old = slug("mara-voss");
    let fact = p.create_record::<Fact>("The tide turns").unwrap();
    let mut vcs = Vcs::open_or_init(p.root()).unwrap();
    let author = vcs.author("Writer");
    let mut commit = || vcs.commit_all(None, &author, &Default::default()).unwrap().commit.unwrap();
    let first = commit();
    let (captain, flood) = (slug("captain"), slug("flood"));
    p.change_entity_id(&old, &captain).unwrap();
    p.change_record_id::<Fact>(&fact, &flood).unwrap();
    commit();
    let mut revised = p.record::<Fact>(&flood).unwrap().clone();
    revised.statement = "The tide falls".into();
    p.save_record(revised).unwrap();
    p.save_entity(p.entity(&captain).unwrap().meta().clone(), "An addition.").unwrap();
    commit();
    for path in ["codex/facts/flood.toml", "codex/characters/captain.md"] {
        assert_eq!(history::restore_document(p.root(), &first, path).unwrap(), history::Restoration::Restored);
        commit();
    }
    let reopened = Project::open(p.root()).unwrap();
    assert!(reopened.problems.is_empty());
    assert_eq!(reopened.record::<Fact>(&flood).unwrap().statement, "The tide turns");
    assert_eq!(reopened.entity(&captain).unwrap().prose(), "");
}
