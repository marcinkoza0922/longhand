//! Writing sessions and progress towards the goals
//! (`docs/design/editor/writing-aids.md`).
//!
//! A session is a stretch of writing: it starts with the first change to a
//! scene's prose and ends after [`IDLE`] without one, or when the project
//! closes. Each ended session is one line of `stats/sessions.jsonl`, so the
//! file only grows by whole lines and merges cleanly in git:
//!
//! ```json
//! {"start":"2026-12-14T09:02:11Z","end":"2026-12-14T10:15:40Z","added":1320,"removed":210,"scenes":{"dockside":980,"customs-house":130},"goal":500}
//! ```
//!
//! `added` and `removed` sum each save's change in a scene's word count
//! (positive or negative); `scenes` holds each scene's net change. Days are
//! local days, by a session's start. The aggregates (words per day, the
//! streak, the pace, the projected finish, the words a day a deadline needs)
//! are plain functions of the sessions, a date and a time zone, so they can
//! be tested with any clock; [`progress`] puts them together for the app's
//! Progress view and the MCP server's `project_info`.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Span, Timestamp};
use serde::{Deserialize, Serialize};

use crate::manifest::Goals;
use crate::num::LossyFrom;
use crate::{Error, Problem, Result};

pub mod revision;

/// The session history, relative to the project root.
pub const SESSIONS_FILE: &str = "stats/sessions.jsonl";

/// How long writing must pause for a session to end.
pub const IDLE: SignedDuration = SignedDuration::from_mins(30);

/// How many days, today included, the pace is taken over.
pub const PACE_DAYS: i64 = 14;

/// One writing session: a line of `stats/sessions.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// The first change, to the second.
    #[serde(with = "rfc3339")]
    pub start: Timestamp,
    /// The last change, to the second.
    #[serde(with = "rfc3339")]
    pub end: Timestamp,
    /// Words added: the sum of the saves that made a scene longer.
    pub added: u64,
    /// Words removed: the sum of the saves that made a scene shorter.
    pub removed: u64,
    /// Each scene's net change, by scene id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scenes: BTreeMap<String, i64>,
    /// The session's goal, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<u64>,
    /// Changes between saves, including scenes whose net came back to zero.
    /// Earlier sessions only kept the project totals and per-scene net.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<SaveTotals>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveTotals {
    pub scene: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass: Option<String>,
    pub added: u64,
    pub removed: u64,
}

impl Session {
    /// A session whose first change is at `at`.
    pub fn start(at: Timestamp, goal: Option<u64>) -> Self {
        let at = to_second(at);
        Self { start: at, end: at, added: 0, removed: 0, scenes: BTreeMap::new(), goal, changes: Vec::new() }
    }

    /// Words added less words removed.
    pub fn net(&self) -> i64 {
        net_words(self.added, self.removed)
    }

    /// Nothing was added or removed: not worth a line.
    pub fn is_empty(&self) -> bool {
        self.added == 0 && self.removed == 0
    }

    /// A change at `at`: the session now ends there.
    pub fn touch(&mut self, at: Timestamp) {
        self.end = self.end.max(to_second(at));
    }

    /// A save took `scene` from `before` words to `after`.
    pub fn record(&mut self, scene: &str, before: usize, after: usize) {
        self.record_in_pass(scene, before, after, None);
    }

    pub fn record_in_pass(&mut self, scene: &str, before: usize, after: usize, pass: Option<&str>) {
        let delta = i64::lossy_from(after) - i64::lossy_from(before);
        if delta == 0 {
            return;
        }
        let change = match self.changes.iter_mut().find(|c| c.scene == scene && c.pass.as_deref() == pass) {
            Some(change) => change,
            None => {
                self.changes.push(SaveTotals {
                    scene: scene.to_owned(), pass: pass.map(str::to_owned), added: 0, removed: 0,
                });
                self.changes.last_mut().expect("just added")
            }
        };
        if delta > 0 {
            self.added += delta.unsigned_abs();
            change.added += delta.unsigned_abs();
        } else {
            self.removed += delta.unsigned_abs();
            change.removed += delta.unsigned_abs();
        }
        let net = self.scenes.entry(scene.to_owned()).or_default();
        *net += delta;
        if *net == 0 {
            self.scenes.remove(scene);
        }
    }

    /// Whether writing has paused long enough at `now` for the session to
    /// be over.
    pub fn is_idle(&self, now: Timestamp) -> bool {
        now.duration_since(self.end) >= IDLE
    }

    pub fn duration(&self) -> SignedDuration {
        self.end.duration_since(self.start)
    }

    /// Whether the session reached its goal (`None` without one).
    pub fn met_goal(&self) -> Option<bool> {
        self.goal.filter(|g| *g > 0).map(|g| self.net() >= i64::lossy_from(g))
    }

    /// The JSON line, without its newline.
    pub fn to_line(&self) -> String {
        serde_json::to_string(self).expect("a session serializes")
    }
}

pub(crate) fn to_second(at: Timestamp) -> Timestamp {
    Timestamp::from_second(at.as_second()).unwrap_or(at)
}

/// Timestamps as RFC 3339 text in UTC, to the second.
pub(crate) mod rfc3339 {
    use jiff::Timestamp;
    use serde::{Deserialize as _, Deserializer, Serializer, de};

    pub fn serialize<S: Serializer>(at: &Timestamp, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&super::to_second(*at))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Timestamp, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(|e| de::Error::custom(format!("{text:?} isn't a time: {e}")))
    }
}

// ---- The file -----------------------------------------------------------------

pub fn sessions_path(root: &Path) -> PathBuf {
    root.join(SESSIONS_FILE)
}

/// Read the sessions in `text`, the contents of `path`. Lines that don't
/// parse are skipped and reported; blank lines are skipped.
pub fn parse(text: &str, path: &Path) -> (Vec<Session>, Vec<Problem>) {
    parse_lines(text, path)
}

pub(crate) fn parse_lines<T: serde::de::DeserializeOwned>(text: &str, path: &Path) -> (Vec<T>, Vec<Problem>) {
    let mut records = Vec::new();
    let mut problems = Vec::new();
    for (ix, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match serde_json::from_str(line) {
            Ok(record) => records.push(record),
            Err(e) => problems.push(Problem { path: path.to_path_buf(), message: format!("line {}: {e}", ix + 1) }),
        }
    }
    (records, problems)
}

/// The project's sessions, in the file's order, and the lines that didn't
/// parse. No file is no sessions.
pub fn read(root: &Path) -> Result<(Vec<Session>, Vec<Problem>)> {
    let path = sessions_path(root);
    match fs::read_to_string(&path) {
        Ok(text) => Ok(parse(&text, &path)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok((Vec::new(), Vec::new())),
        Err(e) => Err(Error::io(path, e)),
    }
}

/// Add `session` as the file's last line, after a newline if the file
/// doesn't end with one (a hand edit, a merge).
pub fn append(root: &Path, session: &Session) -> Result<()> {
    append_line(&sessions_path(root), &session.to_line())
}

pub(crate) fn append_line(path: &Path, record: &str) -> Result<()> {
    let io = |e| Error::io(path, e);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    }
    let mut file = fs::File::options().read(true).append(true).create(true).open(path).map_err(io)?;
    let len = file.metadata().map_err(io)?.len();
    let mut line = String::new();
    if len > 0 {
        let mut last = [0u8];
        file.seek(SeekFrom::Start(len - 1)).map_err(io)?;
        file.read_exact(&mut last).map_err(io)?;
        if last[0] != b'\n' {
            line.push('\n');
        }
    }
    line.push_str(record);
    line.push('\n');
    file.write_all(line.as_bytes()).map_err(io)?;
    file.sync_all().map_err(io)
}

// ---- Aggregates ---------------------------------------------------------------

/// The local day `at` falls on.
pub fn local_date(at: Timestamp, tz: &TimeZone) -> Date {
    at.to_zoned_datetime(tz.clone()).date()
}

/// `date` moved by `days` (negative: back).
pub fn add_days(date: Date, days: i64) -> Option<Date> {
    date.checked_add(Span::new().days(days)).ok()
}

/// Days from `from` to `to`: 0 for the same day, negative if `to` is earlier.
pub fn days_between(from: Date, to: Date) -> i64 {
    to.duration_since(from).as_secs() / 86_400
}

/// One day's writing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DayTotal {
    pub added: u64,
    pub removed: u64,
    pub sessions: usize,
}

impl DayTotal {
    pub fn net(&self) -> i64 {
        net_words(self.added, self.removed)
    }
}

/// `added - removed`, each saturated to `i64` first.
fn net_words(added: u64, removed: u64) -> i64 {
    i64::lossy_from(added) - i64::lossy_from(removed)
}

/// The writing of each day that has any, by the local day of each
/// session's start.
pub fn by_day(sessions: &[Session], tz: &TimeZone) -> BTreeMap<Date, DayTotal> {
    let mut days: BTreeMap<Date, DayTotal> = BTreeMap::new();
    for session in sessions {
        let day = days.entry(local_date(session.start, tz)).or_default();
        day.added += session.added;
        day.removed += session.removed;
        day.sessions += 1;
    }
    days
}

/// The `n` days ending with `today`, oldest first, with what was written on
/// each (nothing for days without sessions).
pub fn last_days(days: &BTreeMap<Date, DayTotal>, today: Date, n: i64) -> Vec<(Date, DayTotal)> {
    (0..n)
        .rev()
        .filter_map(|back| add_days(today, -back))
        .map(|date| (date, days.get(&date).copied().unwrap_or_default()))
        .collect()
}

/// Days in a row of writing that count: meeting the daily goal, or with
/// any session if there is no daily goal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Streak {
    pub days: u32,
    /// Today counts already. If not, the streak ends yesterday: today isn't
    /// over, so it isn't broken yet.
    pub includes_today: bool,
}

pub fn streak(days: &BTreeMap<Date, DayTotal>, today: Date, daily: Option<u64>) -> Streak {
    let daily = daily.filter(|d| *d > 0);
    let counts = |date: Date| {
        days.get(&date).is_some_and(|day| match daily {
            Some(goal) => day.net() >= i64::lossy_from(goal),
            None => day.sessions > 0,
        })
    };
    let includes_today = counts(today);
    let mut date = if includes_today { Some(today) } else { add_days(today, -1) };
    let mut streak = 0;
    while let Some(day) = date.filter(|d| counts(*d)) {
        streak += 1;
        date = add_days(day, -1);
    }
    Streak { days: streak, includes_today }
}

/// Net words a day over the last [`PACE_DAYS`] days, today included.
pub fn pace(days: &BTreeMap<Date, DayTotal>, today: Date) -> f64 {
    let total: i64 = last_days(days, today, PACE_DAYS).iter().map(|(_, day)| day.net()).sum();
    f64::lossy_from(total) / f64::lossy_from(PACE_DAYS)
}

/// The day `words_left` would be written at `pace` words a day, starting
/// today: `None` without a positive pace. Done already is today.
pub fn projected_finish(words_left: u64, pace: f64, today: Date) -> Option<Date> {
    if words_left == 0 {
        return Some(today);
    }
    if pace.is_nan() || pace <= 0. {
        return None;
    }
    // Today is the first of the days; a hundred years is "never".
    let days = i64::lossy_from((f64::lossy_from(words_left) / pace).ceil().min(36_500.));
    add_days(today, days - 1)
}

/// Words a day, from today to `deadline` (both included), to write
/// `words_left`: `None` once the deadline has passed.
pub fn needed_per_day(words_left: u64, today: Date, deadline: Date) -> Option<u64> {
    let days = u64::try_from(days_between(today, deadline) + 1).ok().filter(|d| *d > 0)?;
    Some(words_left.div_ceil(days))
}

/// `[goals] deadline` as a date (`YYYY-MM-DD`).
pub fn parse_deadline(text: &str) -> std::result::Result<Date, String> {
    let text = text.trim();
    text.parse::<Date>().map_err(|_| format!("“{text}” isn't a date like 2027-06-30"))
}

/// Everything the Progress view and `project_info` show, at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    pub today: Date,
    /// Words in the placed scenes.
    pub manuscript: u64,
    /// `[goals] words`, if set (and not 0).
    pub target: Option<u64>,
    /// Words still to write towards the target (0 once it's reached).
    pub words_left: Option<u64>,
    /// `[goals] deadline`, as a date, or why it isn't one.
    pub deadline: Option<std::result::Result<Date, String>>,
    /// Days from today to the deadline, both included; 0 or less once
    /// it has passed.
    pub days_to_deadline: Option<i64>,
    /// With a target and a deadline still ahead: words a day needed.
    pub needed_per_day: Option<u64>,
    /// Net words a day over the last [`PACE_DAYS`] days.
    pub pace: f64,
    /// With a target and a positive pace: the day it would be reached.
    pub projected_finish: Option<Date>,
    /// `[goals] daily`, if set (and not 0).
    pub daily: Option<u64>,
    /// Today's net words.
    pub today_words: i64,
    pub streak: Streak,
    /// Every day with writing.
    pub days: BTreeMap<Date, DayTotal>,
}

/// Work out the progress at `now` in time zone `tz`, from the sessions
/// (the running one included, if it should count), the goals and the
/// manuscript's words.
pub fn progress(sessions: &[Session], goals: &Goals, manuscript: usize, now: Timestamp, tz: &TimeZone) -> Progress {
    let today = local_date(now, tz);
    let days = by_day(sessions, tz);
    let manuscript = u64::lossy_from(manuscript);
    let target = goals.words.filter(|w| *w > 0);
    let words_left = target.map(|t| t.saturating_sub(manuscript));
    let deadline = goals.deadline.as_deref().filter(|d| !d.trim().is_empty()).map(parse_deadline);
    let deadline_date = deadline.as_ref().and_then(|d| d.as_ref().ok()).copied();
    let days_to_deadline = deadline_date.map(|d| days_between(today, d) + 1);
    let needed = match (words_left, deadline_date) {
        (Some(left), Some(deadline)) => needed_per_day(left, today, deadline),
        _ => None,
    };
    let pace = pace(&days, today);
    let daily = goals.daily.filter(|d| *d > 0);
    Progress {
        today,
        manuscript,
        target,
        words_left,
        deadline,
        days_to_deadline,
        needed_per_day: needed,
        pace,
        projected_finish: words_left.and_then(|left| projected_finish(left, pace, today)),
        daily,
        today_words: days.get(&today).map_or(0, DayTotal::net),
        streak: streak(&days, today, daily),
        days,
    }
}

#[cfg(test)]
mod tests;
