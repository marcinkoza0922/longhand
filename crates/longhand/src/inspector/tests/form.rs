//! The scene's form: what is behind More, its compact summary, and the goal's progress.

use gpui::TestAppContext;
use longhand_core::scene::SceneMeta;

use super::*;

fn bare(id: &str) -> SceneInfo {
    let meta = SceneMeta::new(slug(id), "Untitled scene");
    SceneInfo { meta, show_title: true, ..scene(id, "") }
}

/// Which of the goal, the time and the threads are drawn.
fn drawn(cx: &mut VisualTestContext) -> [bool; 3] {
    redraw(cx);
    ["inspector-goal", "inspector-time", "inspector-threads"].map(|field| cx.debug_bounds(field).is_some())
}

#[gpui::test]
fn goal_time_and_threads_stay_behind_more_by_default(cx: &mut TestAppContext) {
    let mut info = bare("one");
    info.meta.goal_words = Some(1500);
    info.time = TimeShown::Own("14 Thaw 1182 AC".into());
    info.meta.threads = vec![slug("smuggling")];
    let (inspector, cx, events) = setup(cx, Subject::Scene(info));
    assert_eq!(drawn(cx), [false, false, false], "collapsed by default even when fields are set");

    click(cx, "inspector-more");
    assert_eq!(drawn(cx), [true, true, true]);
    assert!(matches!(last_event(&events), InspectorEvent::MoreToggled), "the workspace keeps it");
    assert!(inspector.read_with(cx, |i, _| i.shows_more()));

    // It stays open for the next scene, until Less.
    show(&inspector, Subject::Scene(bare("two")), cx);
    assert_eq!(drawn(cx), [true, true, true]);
    click(cx, "inspector-more");
    assert_eq!(drawn(cx), [false, false, false]);
    assert!(!inspector.read_with(cx, |i, _| i.shows_more()));
    assert_eq!(events.borrow().len(), 2, "the scene's metadata wasn't touched: {:?}", events.borrow());
}

#[gpui::test]
fn more_works_from_the_keyboard(cx: &mut TestAppContext) {
    let (inspector, cx, _) = setup(cx, Subject::Scene(bare("one")));
    let synopsis = inspector.read_with(cx, |i, _| i.synopsis.clone());
    cx.update(|window, cx| synopsis.update(cx, |s, cx| s.focus(window, cx)));
    cx.run_until_parked();
    cx.simulate_keystrokes("tab");
    press(cx, "enter");
    assert_eq!(drawn(cx), [true, true, true]);
    // The keyboard is still on it, after the fields it showed.
    press(cx, "enter");
    assert_eq!(drawn(cx), [false, false, false]);
    press(cx, "enter");
    cx.simulate_keystrokes("shift-tab");
    press(cx, "enter");
    assert_eq!(drawn(cx), [true, true, true], "shift-tab went back to the threads");
}

#[gpui::test]
fn invalid_time_surfaces_even_while_more_is_collapsed(cx: &mut TestAppContext) {
    let mut info = bare("one");
    info.time = TimeShown::Wrong("Unknown date".into());
    let (_inspector, cx, _) = setup(cx, Subject::Scene(info));
    assert_eq!(drawn(cx), [false, true, false]);
}

#[gpui::test]
fn the_words_against_the_goal_are_under_it(cx: &mut TestAppContext) {
    let mut info = bare("one");
    let (inspector, cx, _) = setup(cx, Subject::Scene(info.clone()));
    click(cx, "inspector-more");
    redraw(cx);
    assert!(cx.debug_bounds("scene-goal-progress").is_none(), "no goal, no progress");

    info.meta.goal_words = Some(2500);
    show(&inspector, Subject::Scene(info), cx);
    redraw(cx);
    let progress = cx.debug_bounds("scene-goal-progress").expect("the words against the goal");
    let goal = cx.debug_bounds("inspector-goal").unwrap();
    assert!(goal.contains(&progress.center()), "{progress:?} in {goal:?}");
}

#[test]
fn progress_in_words() {
    assert_eq!(super::super::form::progress_text(1200, 2500), "1,200 of 2,500 (48%)");
    assert_eq!(super::super::form::progress_text(2500, 2500), "2,500 of 2,500 — goal reached");
    assert_eq!(super::super::form::progress_text(3100, 2500), "3,100 of 2,500 — goal reached");
}
