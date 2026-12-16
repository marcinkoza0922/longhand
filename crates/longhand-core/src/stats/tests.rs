//! Tests for writing sessions, goals and progress.
use std::fs;
use std::path::Path;

use jiff::civil::{Date, date};
use jiff::tz::{Offset, TimeZone};
use jiff::{SignedDuration, Timestamp};

use super::*;
use crate::manifest::Goals;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

/// A session starting at `start` that nets `net` words.
fn session(start: &str, net: i64) -> Session {
    let mut s = Session::start(at(start), None);
    s.touch(at(start).checked_add(SignedDuration::from_mins(40)).unwrap());
    if net >= 0 {
        s.record("a", 0, net as usize);
    } else {
        s.record("a", (-net) as usize, 0);
    }
    s
}

fn utc() -> TimeZone {
    TimeZone::UTC
}

/// Chicago in winter: UTC−6.
fn chicago() -> TimeZone {
    TimeZone::fixed(Offset::constant(-6))
}

#[test]
fn a_session_records_saves() {
    let mut s = Session::start(at("2026-12-14T09:02:11.734Z"), Some(500));
    assert_eq!(s.start, at("2026-12-14T09:02:11Z"), "to the second");
    s.record("dockside", 100, 400);
    s.record("dockside", 400, 380);
    s.record("customs-house", 50, 50);
    s.record("customs-house", 50, 0);
    s.touch(at("2026-12-14T10:15:40Z"));
    assert_eq!((s.added, s.removed, s.net()), (300, 70, 230));
    assert_eq!(s.scenes, BTreeMap::from([("customs-house".into(), -50), ("dockside".into(), 280)]));
    assert_eq!(s.duration(), SignedDuration::from_secs(73 * 60 + 29));
    assert_eq!(s.met_goal(), Some(false));

    // A scene back where it started has no net change.
    s.record("customs-house", 0, 50);
    assert!(!s.scenes.contains_key("customs-house"));
    assert!(!s.is_empty());
    assert!(Session::start(at("2026-12-14T09:00:00Z"), None).is_empty());
}

#[test]
fn a_session_ends_after_half_an_hour_idle() {
    let mut s = Session::start(at("2026-12-14T09:00:00Z"), None);
    s.touch(at("2026-12-14T09:10:00Z"));
    assert!(!s.is_idle(at("2026-12-14T09:39:59Z")));
    assert!(s.is_idle(at("2026-12-14T09:40:00Z")));
    // A change can't move the end back (a clock that jumped).
    s.touch(at("2026-12-14T09:05:00Z"));
    assert_eq!(s.end, at("2026-12-14T09:10:00Z"));
}

#[test]
fn lines_are_as_in_the_design() {
    let mut s = Session::start(at("2026-12-14T09:02:11Z"), Some(500));
    s.record("dockside", 0, 1190);
    s.record("dockside", 1190, 980);
    s.record("customs-house", 0, 130);
    s.touch(at("2026-12-14T10:15:40Z"));
    assert_eq!(serde_json::from_str::<Session>(&s.to_line()).unwrap(), s);
    let legacy = r#"{"start":"2026-12-14T09:02:11Z","end":"2026-12-14T10:15:40Z","added":1320,"removed":210,"scenes":{"customs-house":130,"dockside":980},"goal":500}"#;
    s.changes.clear();
    assert_eq!(s.to_line(), legacy);
    assert_eq!(serde_json::from_str::<Session>(legacy).unwrap(), s);
    let plain = Session::start(at("2026-12-14T09:02:11Z"), None);
    assert_eq!(
        plain.to_line(),
        r#"{"start":"2026-12-14T09:02:11Z","end":"2026-12-14T09:02:11Z","added":0,"removed":0}"#
    );
}

#[test]
fn bad_lines_are_reported_and_skipped() {
    let text = "\
{\"start\":\"2026-12-14T09:02:11Z\",\"end\":\"2026-12-14T10:15:40Z\",\"added\":10,\"removed\":2}

not json
{\"start\":\"yesterday\",\"end\":\"2026-12-14T10:15:40Z\",\"added\":1,\"removed\":0}
{\"start\":\"2026-12-15T09:00:00+01:00\",\"end\":\"2026-12-15T10:00:00+01:00\",\"added\":5,\"removed\":0,\"mood\":\"good\"}
";
    let (sessions, problems) = parse(text, Path::new("stats/sessions.jsonl"));
    assert_eq!(sessions.len(), 2, "keys it doesn't know are ignored");
    assert_eq!(sessions[1].start, at("2026-12-15T08:00:00Z"), "offsets are read");
    assert_eq!(problems.len(), 2);
    assert!(problems[0].message.starts_with("line 3: "), "{:?}", problems[0]);
    assert!(
        problems[1].message.starts_with("line 4: ") && problems[1].message.contains("yesterday"),
        "{:?}",
        problems[1]
    );
}

#[test]
fn appending_writes_whole_lines() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(read(dir.path()).unwrap(), (vec![], vec![]), "no file is no sessions");

    let one = session("2026-12-14T09:00:00Z", 300);
    let two = session("2026-12-14T15:00:00Z", -20);
    append(dir.path(), &one).unwrap();
    append(dir.path(), &two).unwrap();
    let path = sessions_path(dir.path());
    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(text, format!("{}\n{}\n", one.to_line(), two.to_line()));

    // A file that lost its last newline (a hand edit) gets one first.
    fs::write(&path, one.to_line()).unwrap();
    append(dir.path(), &two).unwrap();
    assert_eq!(read(dir.path()).unwrap().0, vec![one, two]);
}

#[test]
fn days_are_local_days_by_the_start() {
    // 03:30 UTC on the 15th is the evening of the 14th in Chicago; the
    // session runs past midnight there and still counts for the 14th.
    let late = session("2026-12-15T03:30:00Z", 400);
    let morning = session("2026-12-15T15:00:00Z", 100);
    let sessions = [late, morning];
    let local = by_day(&sessions, &chicago());
    assert_eq!(local.keys().copied().collect::<Vec<_>>(), [date(2026, 12, 14), date(2026, 12, 15)]);
    assert_eq!(local[&date(2026, 12, 14)].net(), 400);
    let utc_days = by_day(&sessions, &utc());
    assert_eq!(utc_days.len(), 1);
    assert_eq!(utc_days[&date(2026, 12, 15)], DayTotal { added: 500, removed: 0, sessions: 2 });
}

#[test]
fn last_days_fill_the_gaps() {
    let days = by_day(&[session("2026-12-12T10:00:00Z", 50)], &utc());
    let last = last_days(&days, date(2026, 12, 14), 4);
    let dates: Vec<Date> = last.iter().map(|(d, _)| *d).collect();
    assert_eq!(dates, [date(2026, 12, 11), date(2026, 12, 12), date(2026, 12, 13), date(2026, 12, 14)]);
    assert_eq!(last.iter().map(|(_, d)| d.net()).collect::<Vec<_>>(), [0, 50, 0, 0]);
    // Across a month and a year.
    let last = last_days(&days, date(2027, 1, 1), 2);
    assert_eq!(last[0].0, date(2026, 12, 31));
}

#[test]
fn the_streak_counts_days_meeting_the_daily_goal() {
    let sessions = [
        session("2026-12-09T10:00:00Z", 900),
        // A gap on the 10th.
        session("2026-12-11T10:00:00Z", 1200),
        session("2026-12-12T10:00:00Z", 600),
        session("2026-12-12T18:00:00Z", 500),
        session("2026-12-13T10:00:00Z", 1000),
        session("2026-12-14T10:00:00Z", 300),
    ];
    let days = by_day(&sessions, &utc());
    // Today (the 14th) isn't over: the streak runs to yesterday.
    assert_eq!(streak(&days, date(2026, 12, 14), Some(1000)), Streak { days: 3, includes_today: false });
    // Without a daily goal any writing counts, today too.
    assert_eq!(streak(&days, date(2026, 12, 14), None), Streak { days: 4, includes_today: true });
    assert_eq!(streak(&days, date(2026, 12, 14), Some(0)), Streak { days: 4, includes_today: true }, "0 is no goal");
    // Two days on, it's broken.
    assert_eq!(streak(&days, date(2026, 12, 16), None), Streak::default());
    // Meeting a small goal today counts today.
    assert_eq!(streak(&days, date(2026, 12, 14), Some(300)), Streak { days: 4, includes_today: true });
}

#[test]
fn pace_is_over_the_last_fourteen_days() {
    let sessions = [
        // Fifteen days back: outside the window.
        session("2026-11-30T10:00:00Z", 5000),
        session("2026-12-01T10:00:00Z", 1400),
        session("2026-12-10T10:00:00Z", 1000),
        session("2026-12-14T10:00:00Z", -200),
    ];
    let days = by_day(&sessions, &utc());
    assert_eq!(pace(&days, date(2026, 12, 14)), 2200. / 14.);
    assert_eq!(pace(&BTreeMap::new(), date(2026, 12, 14)), 0.);
}

#[test]
fn the_projected_finish_starts_today() {
    let today = date(2026, 12, 14);
    assert_eq!(projected_finish(1000, 500., today), Some(date(2026, 12, 15)), "today and tomorrow");
    assert_eq!(projected_finish(1001, 500., today), Some(date(2026, 12, 16)));
    assert_eq!(projected_finish(0, 0., today), Some(today), "done");
    assert_eq!(projected_finish(1000, 0., today), None);
    assert_eq!(projected_finish(1000, -3., today), None);
    assert_eq!(projected_finish(u64::MAX, 0.001, today), Some(date(2126, 11, 19)), "capped at a century");
}

#[test]
fn words_a_day_for_a_deadline() {
    let today = date(2026, 12, 14);
    assert_eq!(needed_per_day(1000, today, date(2026, 12, 14)), Some(1000), "today is a day");
    assert_eq!(needed_per_day(1000, today, date(2026, 12, 23)), Some(100));
    assert_eq!(needed_per_day(1001, today, date(2026, 12, 23)), Some(101));
    assert_eq!(needed_per_day(0, today, date(2026, 12, 23)), Some(0));
    assert_eq!(needed_per_day(1000, today, date(2026, 12, 13)), None, "passed");
    assert_eq!(parse_deadline(" 2027-06-30 "), Ok(date(2027, 6, 30)));
    assert!(parse_deadline("June").unwrap_err().contains("2027-06-30"));
    assert!(parse_deadline("2027-02-30").is_err());
}

#[test]
fn progress_puts_it_together() {
    let sessions = [session("2026-12-13T10:00:00Z", 700), session("2026-12-14T16:00:00Z", 700)];
    let goals = Goals {
        words: Some(90_000),
        deadline: Some("2026-12-23".into()),
        daily: Some(500),
        session: Some(250),
        ..Goals::default()
    };
    // 23:30 in Chicago on the 14th is the 15th in UTC.
    let now = at("2026-12-15T05:30:00Z");
    let p = progress(&sessions, &goals, 89_000, now, &chicago());
    assert_eq!(p.today, date(2026, 12, 14));
    assert_eq!(p.words_left, Some(1000));
    assert_eq!(p.days_to_deadline, Some(10));
    assert_eq!(p.needed_per_day, Some(100));
    assert_eq!(p.pace, 100.);
    assert_eq!(p.projected_finish, Some(date(2026, 12, 23)));
    assert_eq!(p.today_words, 700);
    assert_eq!(p.streak, Streak { days: 2, includes_today: true });

    let p = progress(&sessions, &Goals { words: Some(80_000), ..Goals::default() }, 89_000, now, &utc());
    assert_eq!(p.today, date(2026, 12, 15));
    assert_eq!((p.words_left, p.projected_finish), (Some(0), Some(p.today)), "past the target");
    assert_eq!((p.deadline, p.needed_per_day, p.daily), (None, None, None));
    assert_eq!(p.today_words, 0);

    let p = progress(&[], &Goals { deadline: Some("soon".into()), ..Goals::default() }, 10, now, &utc());
    assert!(matches!(p.deadline, Some(Err(_))));
    assert_eq!((p.target, p.words_left, p.projected_finish), (None, None, None));
}
