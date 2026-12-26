//! Decisions across days, IDs and book boundaries, and old session lines.

use super::*;
use crate::issue::IssueKind;

fn at(day: u8) -> Timestamp {
    format!("2026-12-{day:02}T20:00:00Z").parse().unwrap()
}

fn slug(id: &str) -> Slug {
    Slug::new(id).unwrap()
}

fn report(p: &Project) -> Report {
    Scope::new(p, None).report(&[], &TimeZone::UTC)
}

#[test]
fn reviews_follow_ids_and_flag_edits_and_splits_without_erasing_the_decision() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Harbour").unwrap();
    let a = slug("untitled-scene");
    let prose = "One two. Three four.";
    p.save_scene_prose(&a, prose).unwrap();
    assert!(p.set_scene_review(&a, true, at(12)).unwrap());
    p.rename_scene(&a, "Departure").unwrap();
    let scene = slug("departure");
    p.change_scene_id(&a, &scene).unwrap();
    let mut p = Project::open(dir.path()).unwrap();
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    assert!(!p.set_scene_review(&scene, true, at(13)).unwrap());
    assert_eq!(report(&p).scenes[0].state, ReviewState::Reviewed);
    assert_eq!(report(&p).days[&local_date(at(12), &TimeZone::UTC)].counts.reviewed, 1);
    p.save_scene_prose(&scene, "Same count. Other words.").unwrap();
    assert_eq!(report(&p).scenes[0].state, ReviewState::Changed);
    p.save_scene_prose(&scene, prose).unwrap();
    assert_eq!(report(&p).scenes[0].state, ReviewState::Reviewed);
    let b = p.split_scene(&scene, prose.find("Three").unwrap(), "Later").unwrap();
    let mut p = Project::open(dir.path()).unwrap();
    let r = report(&p);
    assert_eq!(r.total.reviewed, 1);
    assert_eq!(r.scenes[0].state, ReviewState::Changed);
    assert_eq!(r.scenes[1].state, ReviewState::Pending);
    assert!(p.set_scene_review(&scene, false, at(13)).unwrap());
    let mut p = Project::open(dir.path()).unwrap();
    assert_eq!(report(&p).total.reviewed, 0);
    assert!(!p.set_scene_review(&scene, false, at(13)).unwrap());
    assert!(p.set_scene_review(&scene, true, at(13)).unwrap());
    p.merge_scenes(&scene, &b, false).unwrap();
    assert_eq!(report(&p).scenes[0].state, ReviewState::Changed);
    assert!(p.set_scene_review(&scene, true, at(14)).unwrap());
    assert_eq!(report(&p).total.reviewed, 1);
    assert_eq!(Project::open(dir.path()).unwrap().scene_review(&scene).unwrap().0, at(14));
}

#[test]
fn a_shared_finding_counts_once_per_scope_and_only_while_closed() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Harbour").unwrap();
    p.convert_to_series("Harbour").unwrap();
    let first = p.manuscripts().next().unwrap().id.clone();
    let second = p.create_section(&slug("manuscript"), "After", None).unwrap();
    let chapter = p.create_section(&slug("chapter"), "Two", Some(&second)).unwrap();
    let a = slug("untitled-scene");
    let b = p.create_scene(&chapter, "Arrival").unwrap();
    for id in [&a, &b] {
        p.save_scene_prose(id, "It was dark.").unwrap();
    }
    let passages = [(a.clone(), 0..2, String::new()), (a.clone(), 3..6, String::new()), (b.clone(), 7..11, String::new())];
    let f = p.create_finding(IssueKind::PlotHole, "When?", "human", &passages, vec![]).unwrap();
    p.set_finding_status_at(&f, IssueStatus::Resolved, None, at(12)).unwrap();
    let mut p = Project::open(dir.path()).unwrap();
    p.set_finding_status_at(&f, IssueStatus::Resolved, None, at(13)).unwrap();
    for book in [None, Some(&first), Some(&second)] {
        let scope = Scope::new(&p, book);
        assert_eq!(scope.report(&[], &TimeZone::UTC).total.resolved, 1);
        assert_eq!(scope.on_day(local_date(at(12), &TimeZone::UTC), &TimeZone::UTC).resolved, 1);
    }
    p.set_finding_status(&f, IssueStatus::Open, None).unwrap();
    let mut p = Project::open(dir.path()).unwrap();
    assert_eq!(report(&p).total.resolved, 0);
    p.set_finding_status_at(&f, IssueStatus::Dismissed, Some("intentional"), at(14)).unwrap();
    assert_eq!(report(&p).total, Counts { dismissed: 1, ..Counts::default() });

    let mut session = Session::start(at(12), None);
    session.record(a.as_str(), 800, 0);
    session.record(b.as_str(), 0, 20);
    session.record(b.as_str(), 20, 0);
    let today = local_date(at(12), &TimeZone::UTC);
    let day = |book, session| Scope::new(&p, book).report(&[session], &TimeZone::UTC).days[&today].clone();
    assert_eq!(day(None, session.clone()).words, Words::known(20, 820));
    assert_eq!(day(Some(&first), session.clone()).words, Words::known(0, 800));
    assert_eq!(day(Some(&second), session.clone()).words, Words::known(20, 20));
    let mut missing = session.clone();
    missing.record("gone", 30, 0);
    assert_eq!(day(Some(&first), missing.clone()).words.net, None);
    assert_eq!(day(None, missing).words.net, Some(-830));
    let recent = session.clone();
    session.changes.clear();
    assert_eq!(day(None, session.clone()).words, Words::known(20, 820));
    assert_eq!(day(Some(&first), session.clone()).words, Words { added: None, removed: None, net: Some(-800) });
    let mixed = Scope::new(&p, Some(&first)).report(&[session.clone(), recent], &TimeZone::UTC);
    assert_eq!(mixed.days[&today].words, Words { added: None, removed: None, net: Some(-1600) });
    session.scenes.clear();
    assert_eq!(day(Some(&first), session).words.net, None);
}

#[test]
fn watcher_and_reopen_keep_good_lines_and_report_bad_ones() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Harbour").unwrap();
    let scene = slug("untitled-scene");
    let mut other = Project::open(dir.path()).unwrap();
    p.set_scene_review(&scene, true, at(12)).unwrap();
    assert!(p.refresh().is_empty());
    assert!(other.refresh().reviews);
    assert_eq!(report(&other).total.reviewed, 1);
    let path = p.reviews_path(&scene);
    std::fs::write(&path, "invalid").unwrap();
    assert!(other.refresh().reviews);
    assert_eq!(other.problems[0].path, path);
    other.set_scene_review(&scene, true, at(13)).unwrap();
    let p = Project::open(dir.path()).unwrap();
    assert_eq!(p.problems.len(), 1);
    assert_eq!(report(&p).total.reviewed, 1);
}

#[test]
fn last_valid_decision_wins_across_old_passes() {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path(), "Harbour").unwrap();
    let scene = slug("untitled-scene");
    let path = project.reviews_path(&scene);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let history = concat!(
        "{\"pass\":\"a\",\"at\":\"2026-12-12T20:00:00Z\",\"decision\":\"finished\",\"hash\":\"old\"}\n",
        "{\"pass\":\"b\",\"at\":\"2026-12-12T20:00:00Z\",\"decision\":\"reopened\"}\n",
        "unknown\n"
    );
    std::fs::write(&path, history).unwrap();
    let mut project = Project::open(dir.path()).unwrap();
    assert_eq!(project.problems.len(), 1);
    assert!(project.scene_review(&scene).is_none());
    project.set_scene_review(&scene, true, at(12)).unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.starts_with(history));
    assert!(!text[history.len()..].contains("pass"));
    assert_eq!(report(&project).total.reviewed, 1);
}

#[test]
fn only_the_latest_completion_gets_credit_even_after_an_external_edit() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path(), "Harbour").unwrap();
    let scene = slug("untitled-scene");
    project.set_scene_review(&scene, true, at(12)).unwrap();
    let mut external = Project::open(dir.path()).unwrap();
    external.save_scene_prose(&scene, "New text.").unwrap();
    assert!(project.set_scene_review(&scene, true, at(13)).is_err());
    assert_eq!(project.scene_review(&scene).unwrap().0, at(12));
    project.refresh();
    assert_eq!(report(&project).scenes[0].state, ReviewState::Changed);
    project.set_scene_review(&scene, true, at(13)).unwrap();
    let report = report(&Project::open(dir.path()).unwrap());
    assert_eq!(report.total.reviewed, 1);
    assert_eq!(report.days.len(), 1);
    assert_eq!(report.days[&local_date(at(13), &TimeZone::UTC)].counts.reviewed, 1);
}
