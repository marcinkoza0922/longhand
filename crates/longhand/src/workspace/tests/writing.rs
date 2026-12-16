//! Writing sessions and the Progress view in the workspace: when sessions
//! start and end, what they count, crash recovery, the status bar, Set
//! session goal…, and Progress opening and saving the goals.

use std::fs;
use std::path::{Path, PathBuf};

use gpui::{Entity, TestAppContext, VisualTestContext};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use longhand_core::stats::{self, Session};
use longhand_core::{Project, Slug};

use super::super::writing::{Clock, session_label};
use super::super::{AUTOSAVE_DELAY, Doc, SetSessionGoal};
use super::{head_summary, init, open_with_root as open};
use crate::binder::{BinderRef, StoryView};
use crate::progress::GoalField;
use crate::ui_state::{UiState, UiStateStore};
use crate::workspace::Workspace;

const START: &str = "2026-12-14T09:00:00Z";
/// The idle check's delay in these tests: the clock jumps instead (see
/// `Writing::idle_after`).
const IDLE_CHECK: std::time::Duration = std::time::Duration::from_secs(10);

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn project(dir: &tempfile::TempDir, goals: &str) -> PathBuf {
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    if !goals.is_empty() {
        let manifest = root.join("longhand.toml");
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(&manifest, format!("{text}\n[goals]\n{goals}\n")).unwrap();
    }
    root
}

/// Open `root` with UI state kept in `dir`, the clock at [`START`] (moving
/// with the test executor's) and days in UTC.
fn open_at<'a>(
    cx: &'a mut TestAppContext,
    dir: &tempfile::TempDir,
    root: &Path,
) -> (Entity<Workspace>, &'a mut VisualTestContext, UiStateStore) {
    let store = UiStateStore::at(dir.path().join("ui.toml"));
    let (workspace, cx) = open(cx, root, store.clone());
    set_clock(&workspace, START, cx);
    (workspace, cx, store)
}

/// The workspace's clock reads `wall` now, and moves with the executor's.
fn set_clock(workspace: &Entity<Workspace>, wall: &str, cx: &mut VisualTestContext) {
    let now = cx.executor().now();
    workspace.update(cx, |ws, _| {
        ws.writing.clock = Clock::Executor { wall: at(wall), at: now };
        ws.writing.tz = TimeZone::UTC;
        ws.writing.idle_after = IDLE_CHECK;
    });
}

fn running(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<Session> {
    workspace.read_with(cx, |ws, _| ws.writing.running.clone())
}

fn sessions(root: &Path) -> Vec<Session> {
    let (sessions, problems) = stats::read(root).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    sessions
}

fn type_and_save(text: &str, cx: &mut VisualTestContext) {
    cx.simulate_input(text);
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
}

fn select_all_and_type(text: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("ctrl-a");
    type_and_save(text, cx);
}

#[gpui::test]
fn a_session_starts_with_a_change_and_counts_each_save(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir, "session = 500");
    let (workspace, cx, store) = open_at(cx, &dir, &root);
    assert_eq!(running(&workspace, cx), None, "opening isn't writing");

    cx.executor().advance_clock(std::time::Duration::from_secs(60));
    type_and_save("The ship came in at dawn.", cx);
    let session = running(&workspace, cx).expect("a session");
    assert_eq!(session.start, at("2026-12-14T09:01:00Z"));
    assert_eq!((session.added, session.removed, session.goal), (6, 0, Some(500)), "[goals] session is its goal");
    assert_eq!(session.scenes.get("untitled-scene"), Some(&6));

    set_clock(&workspace, "2026-12-14T09:06:00Z", cx);
    select_all_and_type("The ship came in.", cx);
    let session = running(&workspace, cx).unwrap();
    assert_eq!((session.added, session.removed, session.net()), (6, 2, 4));
    assert_eq!(session.end, at("2026-12-14T09:06:00Z"), "the end is the last change");
    // Kept in UI state with each save, for a crash.
    assert_eq!(store.load().session, Some(session.clone()));
    assert!(!root.join(stats::SESSIONS_FILE).exists(), "written when it ends");
    assert_eq!(session_label(session.net(), session.goal), "Session: 4 / 500");
}

#[gpui::test]
fn entity_sheets_dont_count(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir, "");
    fs::create_dir_all(root.join("codex/characters")).unwrap();
    fs::write(
        root.join("codex/characters/mara-voss.md"),
        "---\nid: mara-voss\ntype: character\nname: Mara Voss\n---\n\n",
    )
    .unwrap();
    let (workspace, cx, _) = open_at(cx, &dir, &root);
    workspace.update_in(cx, |ws, window, cx| {
        ws.open_item(BinderRef::Entity(Slug::new("mara-voss").unwrap()), true, window, cx)
    });
    cx.simulate_keystrokes("ctrl-alt-p");
    type_and_save("A smuggler's daughter.", cx);
    let prose = fs::read_to_string(root.join("codex/characters/mara-voss.md")).unwrap();
    assert!(prose.contains("smuggler"), "typed into the sheet: {prose}");
    assert_eq!(running(&workspace, cx), None);
}

#[gpui::test]
fn half_an_hour_idle_ends_the_session(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir, "");
    let (workspace, cx, store) = open_at(cx, &dir, &root);
    type_and_save("One two three.", cx);
    let first = running(&workspace, cx).unwrap();

    // The check comes, but it hasn't been half an hour.
    set_clock(&workspace, "2026-12-14T09:29:50Z", cx);
    cx.executor().advance_clock(IDLE_CHECK);
    cx.run_until_parked();
    assert!(running(&workspace, cx).is_some(), "not idle long enough yet");
    // Half an hour after the last change, it ends.
    set_clock(&workspace, "2026-12-14T09:30:00Z", cx);
    workspace.update(cx, |ws, cx| ws.end_idle_session(cx));
    assert_eq!(running(&workspace, cx), None);
    assert_eq!(sessions(&root), std::slice::from_ref(&first));
    assert_eq!(store.load().session, None);
    // The idle commit is due, and will take the line with it.
    assert!(workspace.read_with(cx, |ws, _| ws.idle_commit.is_some()));
    workspace.update(cx, |ws, cx| ws.commit_blocking(None, cx));
    let repo = gix::open(&root).unwrap();
    let tree = repo.head_commit().unwrap().tree().unwrap();
    assert!(tree.lookup_entry_by_path(stats::SESSIONS_FILE).unwrap().is_some(), "{}", head_summary(&root));

    // The next change starts another.
    set_clock(&workspace, "2026-12-14T09:45:00Z", cx);
    type_and_save(" Four.", cx);
    let second = running(&workspace, cx).unwrap();
    assert_eq!((second.start, second.added), (at("2026-12-14T09:45:00Z"), 1));

    // The timer ends it too.
    set_clock(&workspace, "2026-12-14T10:15:00Z", cx);
    cx.executor().advance_clock(IDLE_CHECK);
    cx.run_until_parked();
    assert_eq!(running(&workspace, cx), None);
    assert_eq!(sessions(&root), [first, second]);
}

#[gpui::test]
fn a_change_after_a_long_pause_starts_a_new_session(cx: &mut TestAppContext) {
    // The idle timer may not have run (the machine slept): the next change
    // ends the old session first.
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir, "");
    let (workspace, cx, _) = open_at(cx, &dir, &root);
    type_and_save("One two three.", cx);
    set_clock(&workspace, "2026-12-14T13:00:00Z", cx);
    type_and_save(" Four.", cx);
    let ended = sessions(&root);
    assert_eq!(ended.len(), 1);
    assert_eq!((ended[0].start, ended[0].added), (at(START), 3));
    let session = running(&workspace, cx).unwrap();
    assert_eq!((session.start, session.added), (at("2026-12-14T13:00:00Z"), 1));
}

#[gpui::test]
fn closing_ends_the_session_and_commits_it(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir, "");
    let (workspace, cx, store) = open_at(cx, &dir, &root);
    cx.simulate_input("Unsaved words.");
    workspace.update(cx, |ws, cx| ws.shutdown(cx));
    let ended = sessions(&root);
    assert_eq!(ended.len(), 1);
    assert_eq!(ended[0].added, 2, "the last save counts");
    assert_eq!(store.load().session, None);
    assert_eq!(head_summary(&root), "Edited scene untitled-scene; recorded writing sessions");
}

#[gpui::test]
fn typing_undone_before_a_save_isnt_a_session(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir, "");
    let (workspace, cx, _) = open_at(cx, &dir, &root);
    cx.simulate_input("x");
    cx.simulate_keystrokes("backspace");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    assert!(running(&workspace, cx).unwrap().is_empty());
    workspace.update(cx, |ws, cx| ws.shutdown(cx));
    assert!(!root.join(stats::SESSIONS_FILE).exists(), "nothing to record");
}

#[gpui::test]
fn a_session_left_by_a_crash_is_written_on_open(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir, "");
    let store = UiStateStore::at(dir.path().join("ui.toml"));
    let mut crashed = Session::start(at("2026-12-13T21:00:00Z"), Some(300));
    crashed.record("untitled-scene", 0, 420);
    crashed.touch(at("2026-12-13T22:10:00Z"));
    store.save(&UiState { session: Some(crashed.clone()), ..UiState::default() });
    // Kept as a table in ui.toml.
    let text = fs::read_to_string(dir.path().join("ui.toml")).unwrap();
    assert!(text.contains("[session]") && text.contains("start = \"2026-12-13T21:00:00Z\""), "{text}");

    let (workspace, cx) = open(cx, &root, store.clone());
    assert_eq!(sessions(&root), [crashed]);
    assert_eq!(store.load().session, None, "written once");
    assert_eq!(running(&workspace, cx), None);
}

#[gpui::test]
fn set_session_goal_asks_for_a_number(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir, "session = 500");
    let (workspace, cx, _) = open_at(cx, &dir, &root);
    let goal = |workspace: &Entity<Workspace>, cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, _| ws.writing.running.as_ref().map_or_else(|| ws.next_session_goal(), |s| s.goal))
    };

    // With no session running, it sets the next one's.
    cx.dispatch_action(SetSessionGoal);
    cx.run_until_parked();
    cx.simulate_input("750");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(goal(&workspace, cx), Some(750));
    type_and_save("Words.", cx);
    assert_eq!(running(&workspace, cx).unwrap().goal, Some(750));

    // Then the running one's: empty is none, and a word isn't a number.
    cx.dispatch_action(SetSessionGoal);
    cx.run_until_parked();
    cx.simulate_input("lots");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert!(ws.notice.as_ref().is_some_and(|n| n.contains("whole number"))));
    assert_eq!(goal(&workspace, cx), Some(750));
    cx.dispatch_action(SetSessionGoal);
    cx.run_until_parked();
    cx.simulate_keystrokes("backspace enter");
    cx.run_until_parked();
    assert_eq!(goal(&workspace, cx), None);
    // A goal set for a session doesn't change `[goals] session`.
    workspace.read_with(cx, |ws, _| assert_eq!(ws.project.manifest.goals.session, Some(500)));
}

#[gpui::test]
fn the_status_bar_says_the_session_words(cx: &mut TestAppContext) {
    assert_eq!(session_label(412, Some(500)), "Session: 412 / 500");
    assert_eq!(session_label(1234, None), "Session: 1,234 words");
    assert_eq!(session_label(-30, Some(1000)), "Session: −30 / 1,000");

    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir, "");
    let (workspace, cx, _) = open_at(cx, &dir, &root);
    let shown = |workspace: &Entity<Workspace>, cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, cx| ws.render_session_status(cx).is_some())
    };
    assert!(!shown(&workspace, cx), "no session and no goal: nothing");
    type_and_save("Words.", cx);
    assert!(shown(&workspace, cx));
}

/// A project with three days of sessions and goals, and Progress open.
fn progress_setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir, "words = 1000\ndaily = 2\nsession = 5");
    for (start, words) in [("2026-12-12T10:00:00Z", 3), ("2026-12-13T10:00:00Z", 1), ("2026-12-13T15:00:00Z", 2)] {
        let mut session = Session::start(at(start), None);
        session.record("untitled-scene", 0, words);
        stats::append(&root, &session).unwrap();
    }
    let (workspace, cx, _) = open_at(cx, &dir, &root);
    (dir, root, workspace, cx)
}

fn progress_data(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> crate::progress::Data {
    workspace.read_with(cx, |ws, cx| ws.progress_view().expect("Progress is open").read(cx).data().clone())
}

#[gpui::test]
fn progress_opens_from_its_key(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = progress_setup(cx);
    // A session running counts today.
    type_and_save("One two three four.", cx);
    cx.simulate_keystrokes("ctrl-alt-v p");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        let open = ws.pane.open.as_ref().unwrap();
        assert_eq!(open.target, BinderRef::View(StoryView::Progress));
        assert!(matches!(open.doc, Doc::Progress(_)));
        assert_eq!(
            ws.binder.read(cx).selected_item().map(|i| i.id.to_string()).as_deref(),
            Some("story:"),
            "the binder has one row for the Story document"
        );
    });
    let data = progress_data(&workspace, cx);
    let p = &data.progress;
    assert_eq!((p.manuscript, p.target, p.words_left), (4, Some(1000), Some(996)));
    assert_eq!(p.today_words, 4);
    assert_eq!(p.streak, stats::Streak { days: 3, includes_today: true });
    assert_eq!(data.sessions.len(), 4);
    assert!(data.sessions[0].1, "the running session first");

    // Escape goes to the binder, and Enter on the Story row opens it again: the
    // view shown last.
    cx.simulate_keystrokes("escape ctrl-1");
    workspace.update(cx, |ws, cx| ws.select_in_binder(&BinderRef::Scene(Slug::new("untitled-scene").unwrap()), cx));
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, _| ws.progress_view().is_none()));
    workspace.update(cx, |ws, cx| ws.select_in_binder(&BinderRef::Story, cx));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, _| ws.progress_view().is_some()));
}

#[gpui::test]
fn goals_are_edited_in_progress_and_saved(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = progress_setup(cx);
    cx.simulate_keystrokes("ctrl-alt-v p");
    cx.run_until_parked();
    // Ctrl+Alt+F goes to the target; Tab to the deadline.
    cx.simulate_keystrokes("ctrl-alt-f ctrl-a");
    cx.simulate_input("90,000");
    cx.simulate_keystrokes("tab");
    cx.simulate_input("2027-06-30");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    let manifest = fs::read_to_string(root.join("longhand.toml")).unwrap();
    assert!(manifest.contains("words = 90000") && manifest.contains("deadline = \"2027-06-30\""), "{manifest}");
    let data = progress_data(&workspace, cx);
    assert_eq!(data.progress.target, Some(90_000));
    assert!(data.progress.needed_per_day.is_some());

    // What doesn't read isn't saved, and the view says why.
    cx.simulate_keystrokes("tab ctrl-a");
    cx.simulate_input("lots");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        assert_eq!(ws.project.manifest.goals.daily, Some(2));
        let view = ws.progress_view().unwrap();
        assert!(view.read(cx).goals(cx).is_none());
        let daily = view.read(cx).field(GoalField::Daily).read(cx).value().to_string();
        assert_eq!(daily, "lots");
    });

    // A goal changed outside (an agent, a text editor) shows in the view.
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("3");
    cx.simulate_keystrokes("escape");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    let manifest = fs::read_to_string(root.join("longhand.toml")).unwrap();
    fs::write(root.join("longhand.toml"), manifest.replace("words = 90000", "words = 95000")).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        let view = ws.progress_view().unwrap();
        assert_eq!(view.read(cx).field(GoalField::Words).read(cx).value().to_string(), "95,000");
        assert_eq!(view.read(cx).data().progress.target, Some(95_000));
        assert_eq!(ws.project.manifest.goals.daily, Some(3));
    });
}

#[gpui::test]
fn the_apps_own_append_changes_nothing_else(cx: &mut TestAppContext) {
    // The folder watcher sees the append; the project finds no change.
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir, "");
    let (workspace, cx, _) = open_at(cx, &dir, &root);
    type_and_save("One two three.", cx);
    set_clock(&workspace, "2026-12-14T10:00:00Z", cx);
    cx.executor().advance_clock(IDLE_CHECK);
    cx.run_until_parked();
    assert_eq!(sessions(&root).len(), 1);
    let changes = workspace.update(cx, |ws, _| ws.project.refresh());
    assert!(changes.is_empty(), "{changes:?}");
    type_and_save(" Four.", cx);
    workspace.read_with(cx, |ws, _| assert!(matches!(ws.pane.save_state, super::super::SaveState::Saved)));
}

#[gpui::test]
fn goal_fields_type_in_vim(cx: &mut TestAppContext) {
    // The view's own keys (j, k, G, leader…) don't apply in a goal.
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = crate::config::Config {
            keymap: crate::config::KeymapConfig { preset: crate::config::Preset::Vim, ..Default::default() },
            ..Default::default()
        };
        crate::app::init_with(config, None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir, "");
    let (workspace, cx, _) = open_at(cx, &dir, &root);
    cx.dispatch_action(super::super::OpenProgress);
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-alt-f tab");
    cx.simulate_input("jk G: 1");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        let view = ws.progress_view().unwrap();
        assert_eq!(view.read(cx).field(GoalField::Deadline).read(cx).value().to_string(), "jk G: 1");
    });
}

#[gpui::test]
fn progress_scrolls_from_the_keys(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = progress_setup(cx);
    cx.simulate_keystrokes("ctrl-alt-v p");
    cx.run_until_parked();
    let offset = |workspace: &Entity<Workspace>, cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, cx| ws.progress_view().unwrap().read(cx).scroll_offset())
    };
    assert_eq!(offset(&workspace, cx), 0.);
    cx.simulate_keystrokes("end");
    cx.run_until_parked();
    let bottom = offset(&workspace, cx);
    assert!(bottom < 0., "scrolled down: {bottom}");
    cx.simulate_keystrokes("up");
    cx.run_until_parked();
    assert_eq!(offset(&workspace, cx), bottom + 40.);
    cx.simulate_keystrokes("home");
    cx.run_until_parked();
    assert_eq!(offset(&workspace, cx), 0.);
}

#[gpui::test]
fn today_includes_finished_sessions_and_yields_to_a_manual_goal(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir, "session = 500\ndaily = 4");
    let (ws, cx, _) = open_at(cx, &dir, &root);
    let status = |cx: &mut VisualTestContext| ws.read_with(cx, |ws, cx| ws.goal_status(cx).unwrap());
    assert_eq!(status(cx).0, "Today: 0 / 4");
    type_and_save("One two. ", cx);
    ws.update(cx, |ws, cx| ws.end_session(cx));
    type_and_save("Three four.", cx);
    let (label, hint, met) = status(cx);
    assert_eq!(label, "Today: 4 / 4");
    assert!(met && hint.contains("Session: 2 / 500"));
    ws.update(cx, |ws, _| assert_eq!(ws.info.take().unwrap().0.as_ref(), "Daily goal met"));
    select_all_and_type("One.", cx);
    select_all_and_type("One two three four.", cx);
    assert!(ws.read_with(cx, |ws, _| ws.info.is_none()));
    cx.dispatch_action(SetSessionGoal);
    cx.run_until_parked();
    cx.simulate_input("10");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(status(cx).0, "Session: 2 / 10");
    ws.update(cx, |ws, cx| ws.end_session(cx));
    assert_eq!(status(cx).0, "Today: 4 / 4");
    set_clock(&ws, "2026-12-15T00:01:00Z", cx);
    assert_eq!(status(cx).0, "Today: 0 / 4");
}
