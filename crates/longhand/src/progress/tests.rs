//! Tests for the Progress view.
use std::fs;

use jiff::civil::date;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use longhand_core::manifest::Goals;
use longhand_core::scene::DocumentMeta;
use longhand_core::stats::{self, Session, Streak};
use longhand_core::{Project, Slug};

// Not `use super::*`: that would import GPUI's `test` attribute.
use super::chart::nice_max;
use super::text::{duration, long_date, short_date, signed, streak_text, summary_lines};
use super::{Data, GoalField, RECENT_SESSIONS, parse_words};

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn session(start: &str, scene: &str, words: usize) -> Session {
    let mut s = Session::start(at(start), Some(500));
    s.record(scene, 0, words);
    s.touch(at(start).checked_add(SignedDuration::from_mins(50)).unwrap());
    s
}

#[test]
fn words_are_typed_with_or_without_separators() {
    assert_eq!(parse_words(""), Ok(None));
    assert_eq!(parse_words("  "), Ok(None));
    assert_eq!(parse_words("90,000"), Ok(Some(90_000)));
    assert_eq!(parse_words("90 000"), Ok(Some(90_000)));
    assert!(parse_words("0").is_err());
    assert!(parse_words("lots").is_err());
    assert!(parse_words("-5").is_err());
}

#[test]
fn goal_fields_read_and_write_goals() {
    let goals = Goals { words: Some(90_000), deadline: Some("2027-06-30".into()), ..Goals::default() };
    assert_eq!(GoalField::Words.text(&goals), "90,000");
    assert_eq!(GoalField::Deadline.text(&goals), "2027-06-30");
    assert_eq!(GoalField::Daily.text(&goals), "");
    let mut edited = goals.clone();
    GoalField::Daily.apply("1,000", &mut edited).unwrap();
    GoalField::Deadline.apply(" ", &mut edited).unwrap();
    assert_eq!((edited.daily, edited.deadline.as_deref()), (Some(1000), None));
    assert!(GoalField::Deadline.apply("next June", &mut edited).unwrap_err().contains("2027-06-30"));
}

#[test]
fn texts() {
    assert_eq!(duration(SignedDuration::from_secs(30)), "under a minute");
    assert_eq!(duration(SignedDuration::from_mins(25)), "25 min");
    assert_eq!(duration(SignedDuration::from_mins(120)), "2 h");
    assert_eq!(duration(SignedDuration::from_mins(73)), "1 h 13 min");
    assert_eq!(long_date(date(2027, 6, 3)), "3 June 2027");
    assert_eq!(short_date(date(2026, 12, 14)), "Mon 14 Dec");
    assert_eq!(signed(-1200), "−1,200");
    assert_eq!(nice_max(0.), 0.);
    assert_eq!(nice_max(1150.), 1250.);
    assert_eq!(nice_max(2600.), 3000.);
    assert_eq!(nice_max(90.), 100.);
    assert_eq!(
        streak_text(Streak { days: 0, includes_today: false }, None),
        "No streak yet: start one by writing today."
    );
    assert_eq!(
        streak_text(Streak { days: 3, includes_today: false }, Some(500)),
        "3 days in a row meeting the daily goal; today keeps it going."
    );
    assert_eq!(streak_text(Streak { days: 1, includes_today: true }, None), "1 day in a row writing, today included.");
}

#[test]
fn the_summary_says_what_is_left() {
    let sessions = [session("2026-12-10T10:00:00Z", "a", 1400)];
    let goals = Goals { words: Some(10_000), deadline: Some("2026-12-23".into()), ..Goals::default() };
    let p = stats::progress(&sessions, &goals, 9_000, at("2026-12-14T12:00:00Z"), &TimeZone::UTC);
    assert_eq!(
        summary_lines(&p, true),
        [
            "1,000 words left (90% written).",
            "Deadline 23 December 2026: 10 days to go, 100 words a day needed.",
            "At 100 words a day (the last 14 days), you'd finish on 23 December 2026.",
        ]
    );

    let goals = Goals { words: Some(10_000), deadline: Some("2026-12-01".into()), ..Goals::default() };
    let p = stats::progress(&[], &goals, 9_000, at("2026-12-14T12:00:00Z"), &TimeZone::UTC);
    assert_eq!(
        summary_lines(&p, true),
        [
            "1,000 words left (90% written).",
            "The deadline, 1 December 2026, has passed.",
            "No words written in the last 14 days to project a finish from.",
        ]
    );

    let p = stats::progress(&[], &Goals::default(), 9_000, at("2026-12-14T12:00:00Z"), &TimeZone::UTC);
    assert_eq!(summary_lines(&p, true), ["Set a manuscript target below to see the words left and a projected finish."]);
    assert_eq!(summary_lines(&p, false), ["Set a manuscript target below to see the words left."]);

    let goals = Goals { words: Some(5_000), deadline: Some("2026-12-23".into()), ..Goals::default() };
    let p = stats::progress(&[], &goals, 9_000, at("2026-12-14T12:00:00Z"), &TimeZone::UTC);
    assert_eq!(summary_lines(&p, true), ["Target of 5,000 words reached.", "Deadline 23 December 2026: 10 days to go."]);
}

#[test]
fn data_from_a_project() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let first = Slug::new("untitled-scene").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    let second = project.append_document(&chapter, "The lantern").unwrap();
    project.save_document_prose(&first, "One two three four.").unwrap();
    for (id, goal) in [(&first, 1000), (&second, 1500)] {
        let meta = DocumentMeta { goal_words: Some(goal), ..project.document(id).unwrap().meta().clone() };
        project.set_document_meta(meta).unwrap();
    }
    let other = project.create_chapter("Chapter 2").unwrap();

    let path = stats::sessions_path(project.root());
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut lines = String::new();
    for day in 1..=25 {
        lines.push_str(&session(&format!("2026-11-{day:02}T10:00:00Z"), "the-lantern", 100).to_line());
        lines.push('\n');
    }
    lines.push_str("garbage\n");
    fs::write(&path, lines).unwrap();

    let running = session("2026-12-14T09:00:00Z", "untitled-scene", 4);
    let data = Data::build(&project, Some(&running), at("2026-12-14T12:00:00Z"), TimeZone::UTC, Default::default());
    assert_eq!(data.chapters.len(), 2);
    assert_eq!((data.chapters[0].words, data.chapters[0].goal), (4, Some(2500)), "the scenes' goals add up");
    assert_eq!((&data.chapters[1].id, data.chapters[1].goal), (&other, None));
    assert_eq!(data.sessions.len(), RECENT_SESSIONS);
    assert_eq!(data.sessions[0], (running.clone(), true), "the running session comes first");
    assert_eq!(data.sessions[1].0.start, at("2026-11-25T10:00:00Z"), "then the newest");
    assert_eq!(data.problems.len(), 1);
    assert!(data.problems[0].starts_with("line 26: "), "{:?}", data.problems);
    assert_eq!(data.progress.today_words, 4, "the running session counts today");
    assert_eq!(data.document_titles.get("the-lantern").map(String::as_str), Some("The lantern"));

    // An empty running session isn't listed.
    let empty = Session::start(at("2026-12-14T11:00:00Z"), None);
    let data = Data::build(&project, Some(&empty), at("2026-12-14T12:00:00Z"), TimeZone::UTC, Default::default());
    assert!(!data.sessions[0].1);
    assert_eq!(data.progress.today_words, 0);
}

#[test]
fn progress_excludes_set_aside_words_and_goals_but_keeps_activity() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let first = Slug::new("untitled-scene").unwrap();
    let chapter = project.chapters().next().unwrap().id.clone();
    project.save_document_prose(&first, &"draft ".repeat(1000)).unwrap();
    let aside = project.new_document("Cut", Some(&chapter), None, None, &"cut ".repeat(400),
        |meta| meta.goal_words = Some(600)).unwrap();
    project.set_section_excluded(&aside, true).unwrap();
    let running = session("2026-12-14T09:00:00Z", aside.as_str(), 400);
    let data = Data::build(&project, Some(&running), at("2026-12-14T12:00:00Z"), TimeZone::UTC, Default::default());
    assert_eq!(project.document_word_count(&aside), 400);
    assert_eq!(data.progress.today_words, 400);
    assert_eq!((data.chapters[0].words, data.chapters[0].goal), (1000, None));
    assert_eq!(data.progress.manuscript, 1000);
    assert_eq!(data.document_words, 1000);
}
