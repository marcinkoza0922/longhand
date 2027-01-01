//! The writer's revision day through the desktop, saved and reopened.

use gpui::{Action, Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};
use longhand_core::issue::IssueKind;
use longhand_core::stats::{self, revision::{Counts, ReviewState}};
use longhand_core::{Project, Slug};

use super::{init, open_with_root};
use crate::inspector::IssueAction;
use crate::progress::revision::{
    FinishSceneReview, Metric, NextSceneReview, ReopenSceneReview, ToggleRevisionProgress,
};
use crate::ui_state::UiStateStore;
use crate::workspace::{OpenProgress, Workspace};

fn act(cx: &mut VisualTestContext, action: impl Action) {
    cx.dispatch_action(action);
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let point = cx.debug_bounds(selector).unwrap_or_else(|| panic!("missing {selector}")).center();
    cx.simulate_mouse_down(point, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(point, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn goal(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> (String, bool) {
    ws.read_with(cx, |ws, cx| {
        let (label, _, met) = ws.goal_status(cx).unwrap();
        (label, met)
    })
}

#[gpui::test]
fn a_day_cutting_reviewing_and_resolving(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Harbour");
    let store = UiStateStore::at(dir.path().join("state/ui.toml"));
    let mut p = Project::create(&root, "Harbour").unwrap();
    let first = Slug::new("untitled-scene").unwrap();
    let chapter = p.structure.section_of(&first).unwrap().id.clone();
    let second = p.append_document(&chapter, "Evening").unwrap();
    let third = p.append_document(&chapter, "Later").unwrap();
    p.save_document_prose(&first, &format!("{}Night.", "word ".repeat(800))).unwrap();
    p.save_document_prose(&second, "At dawn.").unwrap();
    let finding = p.create_issue(IssueKind::PlotHole, "When?", "human",
        &[(second.clone(), 0..7, String::new())], vec![]).unwrap();
    p.set_goals(stats_goals()).unwrap();
    {
        let (ws, cx) = open_with_root(cx, &root, store.clone());
        assert_eq!(goal(&ws, cx).0, "Today: 0 / 600");
        act(cx, OpenProgress);
        click(cx, "progress-streak");
        click(cx, "progress-projection");
        click(cx, "progress-revision");
        click(cx, "progress-goal");
        keys(cx, "enter");
        cx.simulate_input("3");
        keys(cx, "enter");
        assert_eq!(goal(&ws, cx), ("Today · 0 / 3 reviewed".into(), false));
        click(cx, "progress-next");
        // `first` stayed open behind the modal, so Next advances to `second`.
        assert_eq!(ws.read_with(cx, |ws, _| ws.open_document_id().cloned()), Some(second.clone()));
        ws.update_in(cx, |ws, w, cx| ws.open_document(first.clone(), true, w, cx));
        cx.run_until_parked();
        assert_eq!(ws.read_with(cx, |ws, _| ws.open_document_id().cloned()), Some(first.clone()));
        keys(cx, "ctrl-a");
        cx.simulate_input("Night.");
        act(cx, FinishSceneReview);
        act(cx, FinishSceneReview);
        assert_eq!(goal(&ws, cx).0, "Today · 1 / 3 reviewed");
        ws.update(cx, |ws, cx| ws.shutdown(cx));
    }
    let p = Project::open(&root).unwrap();
    assert_eq!(p.document_word_count(&first), 1);
    let sessions = stats::read(&root).unwrap().0;
    assert_eq!((sessions.len(), sessions[0].net()), (1, -800));
    {
        let (ws, cx) = open_with_root(cx, &root, store.clone());
        assert_eq!(goal(&ws, cx).0, "Today · 1 / 3 reviewed");
        act(cx, ReopenSceneReview);
        assert_eq!(goal(&ws, cx).0, "Today · 0 / 3 reviewed");
        act(cx, FinishSceneReview);
        act(cx, NextSceneReview);
        assert_eq!(ws.read_with(cx, |ws, _| ws.open_document_id().cloned()), Some(second));
        act(cx, FinishSceneReview);
        ws.update_in(cx, |ws, w, cx| ws.on_issue_action(&IssueAction::Resolve(finding.clone()), w, cx));
        act(cx, NextSceneReview);
        assert_eq!(ws.read_with(cx, |ws, _| ws.open_document_id().cloned()), Some(third));
        act(cx, FinishSceneReview);
        assert_eq!(goal(&ws, cx), ("Today · 3 / 3 reviewed".into(), true));
        assert!(ws.read_with(cx, |ws, _| ws.writing.running.is_none()));
        ws.update(cx, |ws, cx| ws.shutdown(cx));
    }
    let (ws, cx) = open_with_root(cx, &root, store.clone());
    act(cx, OpenProgress);
    ws.read_with(cx, |ws, cx| {
        let data = ws.progress_view().unwrap().read(cx).data();
        let r = &data.revision.report;
        let today = &r.days[&data.progress.today];
        assert_eq!(today.counts, Counts { reviewed: 3, resolved: 1, dismissed: 0 });
        assert_eq!((today.words.added, today.words.removed, today.words.net), (Some(0), Some(800), Some(-800)));
        assert!(r.scenes.iter().all(|s| s.state == ReviewState::Reviewed));
        assert!(data.settings.hide_projection && data.settings.hide_streak);
    });
    keys(cx, "ctrl-alt-f down enter");
    cx.simulate_input("1");
    keys(cx, "enter");
    assert_eq!(store.load().progress.metric, Metric::Findings);
    assert_eq!(goal(&ws, cx), ("Today · 1 / 1 resolved".into(), true));
    ws.update_in(cx, |ws, w, cx| ws.on_issue_action(&IssueAction::Reopen(finding.clone()), w, cx));
    assert_eq!(goal(&ws, cx), ("Today · 0 / 1 resolved".into(), false));
    click(cx, "progress-words");
    assert_eq!(goal(&ws, cx).0, "Today: −800 / 600");
    assert_eq!(Project::open(&root).unwrap().manifest.goals, stats_goals());
    assert_eq!(stats::read(&root).unwrap().0, sessions);
}

fn stats_goals() -> longhand_core::manifest::Goals {
    longhand_core::manifest::Goals { daily: Some(600), ..Default::default() }
}

#[gpui::test]
fn switches_keep_pending_words_and_goals(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = super::setup_with_root(cx);
    cx.simulate_input("First draft. ");
    cx.run_until_parked();
    cx.simulate_input("More.");
    act(cx, FinishSceneReview);
    act(cx, OpenProgress);
    keys(cx, "ctrl-alt-f ctrl-a");
    cx.simulate_input("85000");
    click(cx, "progress-revision");
    cx.executor().advance_clock(super::AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    assert_eq!(Project::open(root).unwrap().manifest.goals.words, Some(85000));
    ws.read_with(cx, |ws, cx| {
        let data = ws.progress_view().unwrap().read(cx).data();
        let report = &data.revision.report;
        let day = &report.days[&data.progress.today];
        assert_eq!(day.words.added, Some(3));
        assert_eq!(report.total.reviewed, 1);
    });
}

#[gpui::test]
fn review_waits_for_a_save_conflict_to_be_resolved(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = super::setup_with_root(cx);
    cx.simulate_input("My draft.");
    let mut disk = Project::open(&root).unwrap();
    let scene = Slug::new("untitled-scene").unwrap();
    disk.save_document_prose(&scene, "Other draft.").unwrap();
    act(cx, FinishSceneReview);
    assert!(!disk.reviews_path(&scene).exists());
    ws.read_with(cx, |ws, _| assert!(matches!(ws.pane.save_state, super::SaveState::Conflict)));
}

#[gpui::test]
fn next_review_and_goal_use_the_selected_book_after_reopening(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Series");
    let store = UiStateStore::at(dir.path().join("ui.toml"));
    let mut p = Project::create(&root, "Harbour").unwrap();
    p.convert_to_series("Harbour").unwrap();
    let book = p.create_section(&Slug::new("manuscript").unwrap(), "Open Water", None).unwrap();
    let chapter = p.create_section(&Slug::new("chapter").unwrap(), "One", Some(&book)).unwrap();
    let scene = p.append_document(&chapter, "Storm").unwrap();
    {
        let (ws, cx) = open_with_root(cx, &root, store.clone());
        act(cx, FinishSceneReview);
        act(cx, ToggleRevisionProgress);
        assert_eq!(goal(&ws, cx).0, "Today · 1 reviewed");
        click(cx, "progress-scope");
        cx.simulate_input("Open Water");
        keys(cx, "enter");
        assert_eq!(store.load().progress.book, Some(book));
        assert_eq!(goal(&ws, cx).0, "Today · 0 reviewed · Open Water");
        ws.update(cx, |ws, cx| ws.shutdown(cx));
    }
    let (ws, cx) = open_with_root(cx, &root, store);
    act(cx, NextSceneReview);
    assert_eq!(ws.read_with(cx, |ws, _| ws.open_document_id().cloned()), Some(scene));
    act(cx, FinishSceneReview);
    assert_eq!(goal(&ws, cx).0, "Today · 1 reviewed · Open Water");
    assert!(stats::read(&root).unwrap().0.is_empty());
}

#[gpui::test]
fn progress_stage_select_saves_and_resets_without_switching_detail(cx: &mut TestAppContext) {
    use longhand_core::levels::Stage;
    let (_dir, root, ws, cx) = super::setup_with_root(cx);
    act(cx, OpenProgress);
    click(cx, "progress-revision");
    click(cx, "progress-stage");
    keys(cx, "down enter");
    let stage = Project::open(&root).unwrap().effective_stage(None);
    assert_eq!(stage, Stage::Revision);
    ws.read_with(cx, |ws, cx| {
        let data = ws.progress_view().unwrap().read(cx).data();
        assert!(data.settings.revision);
        assert_eq!(data.stage, stage);
    });
    click(cx, "progress-reset-stage");
    assert_eq!(Project::open(&root).unwrap().manifest.manuscript.stage, None);
    keys(cx, "escape");
    assert!(ws.read_with(cx, |ws, _| ws.progress_view().is_none()));
}

#[gpui::test]
fn continuous_draft_reviews_the_active_scene_and_undo_restores_the_review(cx: &mut TestAppContext) {
    use crate::binder::BinderRef;
    let (_dir, root, ws, cx) = super::setup_with_root(cx);
    let chapter = ws.read_with(cx, |ws, _| ws.project.chapters().next().unwrap().id.clone());
    let scene = ws.update(cx, |ws, _| {
        let id = ws.project.append_document(&chapter, "Harbour").unwrap();
        ws.project.save_document_prose(&id, "Lights in the fog.").unwrap();
        id
    });
    ws.update_in(cx, |ws, window, cx| ws.open_item(BinderRef::Section(chapter), true, window, cx));
    cx.run_until_parked();
    let bounds = cx.debug_bounds("reading-scene-harbour").unwrap();
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
    act(cx, FinishSceneReview);
    assert!(Project::open(&root).unwrap().document_review(&scene).is_some());
    let state = |cx: &mut VisualTestContext| ws.read_with(cx, |ws, cx| {
        let (_, editor) = ws.annotated_document(cx).unwrap();
        ws.project.review_state(&scene, editor.read(cx).text_str())
    });
    cx.simulate_input("Blue ");
    cx.run_until_parked();
    assert_eq!(state(cx), ReviewState::Changed);
    keys(cx, "ctrl-z");
    assert_eq!(state(cx), ReviewState::Reviewed);
}
