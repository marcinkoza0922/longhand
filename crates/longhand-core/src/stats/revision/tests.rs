//! Decisions across days, IDs and book boundaries, and old session lines.

use super::*;
use crate::finding::FindingKind;
use crate::structure::schema::LevelChange;

fn at(day: u8) -> Timestamp {
    format!("2026-12-{day:02}T20:00:00Z").parse().unwrap()
}

fn slug(id: &str) -> Slug {
    Slug::new(id).unwrap()
}

fn report(p: &Project, pass: &Slug) -> Report {
    Scope::new(p, Some(pass), None).report(&[], &TimeZone::UTC)
}

#[test]
fn reviews_follow_ids_and_flag_edits_and_splits_without_erasing_the_decision() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Harbour").unwrap();
    let pass = p.add_revision_pass("Dialogue").unwrap();
    let other = p.add_revision_pass("Pacing").unwrap();
    let a = slug("untitled-scene");
    let prose = "One two. Three four.";
    p.save_scene_prose(&a, prose).unwrap();
    assert!(p.set_scene_review(&a, &pass, true, at(12)).unwrap());
    p.rename_scene(&a, "Departure").unwrap();
    let scene = slug("departure");
    p.change_scene_id(&a, &scene).unwrap();
    let mut p = Project::open(dir.path()).unwrap();
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    assert!(!p.set_scene_review(&scene, &pass, true, at(13)).unwrap());
    assert_eq!(report(&p, &pass).scenes[0].state, ReviewState::Reviewed);
    assert_eq!(report(&p, &other).total.reviewed, 0);
    assert_eq!(report(&p, &pass).days[&local_date(at(12), &TimeZone::UTC)].counts.reviewed, 1);
    p.save_scene_prose(&scene, "Same count. Other words.").unwrap();
    assert_eq!(report(&p, &pass).scenes[0].state, ReviewState::Changed);
    p.save_scene_prose(&scene, prose).unwrap();
    assert_eq!(report(&p, &pass).scenes[0].state, ReviewState::Reviewed);
    let b = p.split_scene(&scene, prose.find("Three").unwrap(), "Later").unwrap();
    let mut p = Project::open(dir.path()).unwrap();
    let r = report(&p, &pass);
    assert_eq!(r.total.reviewed, 1);
    assert_eq!(r.scenes[0].state, ReviewState::Changed);
    assert_eq!(r.scenes[1].state, ReviewState::Pending);
    assert!(p.set_scene_review(&scene, &pass, false, at(13)).unwrap());
    let mut p = Project::open(dir.path()).unwrap();
    assert_eq!(report(&p, &pass).total.reviewed, 0);
    assert!(!p.set_scene_review(&scene, &pass, false, at(13)).unwrap());
    assert!(p.set_scene_review(&scene, &pass, true, at(13)).unwrap());
    p.merge_scenes(&scene, &b, false).unwrap();
    assert_eq!(report(&p, &pass).scenes[0].state, ReviewState::Changed);
    assert!(p.set_scene_review(&scene, &pass, true, at(14)).unwrap());
    assert_eq!(report(&p, &pass).total.reviewed, 1);
    p.delete_revision_pass(pass.as_str(), None).unwrap();
    let mut p = Project::open(dir.path()).unwrap();
    assert_ne!(p.add_revision_pass("Dialogue").unwrap(), pass);
}

#[test]
fn a_shared_finding_counts_once_per_scope_and_only_while_closed_in_that_pass() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Harbour").unwrap();
    p.change_levels(&LevelChange::Series { title: "Harbour".into() }).unwrap();
    let first = p.manuscripts().next().unwrap().id.clone();
    let second = p.create_section(&slug("manuscript"), "After", None).unwrap();
    let chapter = p.create_section(&slug("chapter"), "Two", Some(&second)).unwrap();
    let a = slug("untitled-scene");
    let b = p.create_scene(&chapter, "Arrival").unwrap();
    let pass = p.add_revision_pass("Plot").unwrap();
    let other = p.add_revision_pass("Dialogue").unwrap();
    for id in [&a, &b] {
        p.save_scene_prose(id, "It was dark.").unwrap();
    }
    let passages = [(a.clone(), 0..2, String::new()), (a.clone(), 3..6, String::new()), (b.clone(), 7..11, String::new())];
    let f = p.create_finding(FindingKind::PlotHole, "When?", "human", &passages, vec![]).unwrap();
    p.set_finding_status_in_pass(&f, FindingStatus::Resolved, None, Some(&pass), at(12)).unwrap();
    let mut p = Project::open(dir.path()).unwrap();
    p.set_finding_status_in_pass(&f, FindingStatus::Resolved, None, Some(&other), at(13)).unwrap();
    for book in [None, Some(&first), Some(&second)] {
        let scope = Scope::new(&p, Some(&pass), book);
        assert_eq!(scope.report(&[], &TimeZone::UTC).total.resolved, 1);
        assert_eq!(scope.on_day(local_date(at(12), &TimeZone::UTC), &TimeZone::UTC).resolved, 1);
    }
    assert_eq!(report(&p, &other).total.resolved, 0);
    p.set_finding_status(&f, FindingStatus::Open, None).unwrap();
    let mut p = Project::open(dir.path()).unwrap();
    assert_eq!(report(&p, &pass).total.resolved, 0);
    p.set_finding_status_in_pass(&f, FindingStatus::Dismissed, Some("intentional"), Some(&other), at(14)).unwrap();
    assert_eq!(report(&p, &other).total, Counts { dismissed: 1, ..Counts::default() });

    let mut session = Session::start(at(12), None);
    session.record_in_pass(a.as_str(), 800, 0, Some(pass.as_str()));
    session.record_in_pass(b.as_str(), 0, 20, Some(other.as_str()));
    session.record_in_pass(b.as_str(), 20, 0, Some(pass.as_str()));
    let today = local_date(at(12), &TimeZone::UTC);
    let day = |book, session| Scope::new(&p, Some(&pass), book).report(&[session], &TimeZone::UTC).days[&today].clone();
    assert_eq!(day(None, session.clone()).words, Words::known(20, 820));
    assert_eq!(day(Some(&first), session.clone()).words, Words::known(0, 800));
    assert_eq!(day(Some(&second), session.clone()).words, Words::known(20, 20));
    assert_eq!(day(Some(&second), session.clone()).pass_words, Words::known(0, 20));
    let mut missing = session.clone();
    missing.record("gone", 30, 0);
    assert_eq!(day(Some(&first), missing.clone()).words.net, None);
    assert_eq!(day(None, missing).words.net, Some(-830));
    let recent = session.clone();
    session.changes.clear();
    assert_eq!(day(None, session.clone()).words, Words::known(20, 820));
    assert_eq!(day(None, session.clone()).pass_words.net, None);
    assert_eq!(day(Some(&first), session.clone()).words, Words { added: None, removed: None, net: Some(-800) });
    let mixed = Scope::new(&p, Some(&pass), Some(&first)).report(&[session.clone(), recent], &TimeZone::UTC);
    assert_eq!(mixed.days[&today].words, Words { added: None, removed: None, net: Some(-1600) });
    assert_eq!(mixed.days[&today].pass_words.net, None);
    session.scenes.clear();
    assert_eq!(day(Some(&first), session).words.net, None);
}

#[test]
fn watcher_and_reopen_keep_good_lines_and_report_bad_ones() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Harbour").unwrap();
    let pass = p.add_revision_pass("Dialogue").unwrap();
    let scene = slug("untitled-scene");
    let mut other = Project::open(dir.path()).unwrap();
    p.set_scene_review(&scene, &pass, true, at(12)).unwrap();
    assert!(p.refresh().is_empty());
    assert!(other.refresh().reviews);
    assert_eq!(report(&other, &pass).total.reviewed, 1);
    let path = p.reviews_path(&scene);
    std::fs::write(&path, "invalid").unwrap();
    assert!(other.refresh().reviews);
    assert_eq!(other.problems[0].path, path);
    other.set_scene_review(&scene, &pass, true, at(13)).unwrap();
    let p = Project::open(dir.path()).unwrap();
    assert_eq!(p.problems.len(), 1);
    assert_eq!(report(&p, &pass).total.reviewed, 1);
}
