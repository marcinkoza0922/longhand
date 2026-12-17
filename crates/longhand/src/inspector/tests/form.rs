//! The scene's form: what is behind More, and the goal's progress.

use gpui::TestAppContext;
use longhand_core::scene::SceneMeta;

use super::*;

/// A scene with nothing filled in, in a novel that uses none of the fields
/// behind More.
fn bare(id: &str) -> SceneInfo {
    let meta = SceneMeta::new(slug(id), "Untitled scene");
    SceneInfo { meta, used: MoreFields::default(), ..scene(id, "") }
}

/// Which of the goal, the time and the threads are drawn.
fn drawn(cx: &mut VisualTestContext) -> [bool; 3] {
    redraw(cx);
    ["inspector-goal", "inspector-time", "inspector-threads"].map(|field| cx.debug_bounds(field).is_some())
}

fn more(cx: &mut VisualTestContext) -> bool {
    redraw(cx);
    cx.debug_bounds("inspector-more").is_some()
}

#[gpui::test]
fn the_fields_no_scene_uses_are_behind_more(cx: &mut TestAppContext) {
    let (inspector, cx, events) = setup(cx, Subject::Scene(bare("one")));
    assert_eq!(drawn(cx), [false, false, false]);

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
fn a_field_some_scene_uses_is_always_shown(cx: &mut TestAppContext) {
    let used = MoreFields { goal: true, ..MoreFields::default() };
    let (inspector, cx, _) = setup(cx, Subject::Scene(SceneInfo { used, ..bare("one") }));
    assert_eq!(drawn(cx), [true, false, false]);

    // This scene's own, and the threads its events are in.
    let mut own = bare("two");
    own.meta.threads = vec![slug("smuggling")];
    show(&inspector, Subject::Scene(own), cx);
    assert_eq!(drawn(cx), [false, false, true]);
    let event_threads = vec![slug("smuggling")];
    show(&inspector, Subject::Scene(SceneInfo { event_threads, ..bare("three") }), cx);
    assert_eq!(drawn(cx), [false, false, true]);

    // With every field in use there is nothing to show more of.
    let used = MoreFields { goal: true, time: true, threads: true };
    show(&inspector, Subject::Scene(SceneInfo { used, ..bare("four") }), cx);
    assert_eq!(drawn(cx), [true, true, true]);
    assert!(!more(cx));
}

#[gpui::test]
fn emptying_a_field_doesnt_take_it_away(cx: &mut TestAppContext) {
    let mut info = bare("one");
    info.meta.goal_words = Some(2500);
    let (inspector, cx, events) = setup(cx, Subject::Scene(info));
    assert_eq!(drawn(cx), [true, false, false]);
    let goal = inspector.read_with(cx, |i, _| i.goal.clone());
    cx.update(|window, cx| goal.update(cx, |s, cx| s.focus(window, cx)));
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-a backspace");
    assert!(events.borrow().is_empty(), "clearing the input is still a draft");
    press(cx, "enter");
    assert_eq!(last_meta(&events).goal_words, None);

    // The workspace shows the scene again after each change.
    let mut info = bare("one");
    show(&inspector, Subject::Scene(info.clone()), cx);
    assert_eq!(drawn(cx), [true, false, false]);
    cx.simulate_input("1800");
    press(cx, "enter");
    info.meta = last_meta(&events);
    assert_eq!(info.meta.goal_words, Some(1800), "the keyboard never left the field");

    // Another scene, and the novel has no goals: it goes.
    show(&inspector, Subject::Scene(bare("two")), cx);
    assert_eq!(drawn(cx), [false, false, false]);
}

#[gpui::test]
fn the_words_against_the_goal_are_under_it(cx: &mut TestAppContext) {
    let used = MoreFields { goal: true, ..MoreFields::default() };
    let mut info = SceneInfo { used, ..bare("one") };
    let (inspector, cx, _) = setup(cx, Subject::Scene(info.clone()));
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
    use super::super::form::progress_text;
    assert_eq!(progress_text(1200, 2500), "1,200 of 2,500 (48%)");
    assert_eq!(progress_text(0, 2500), "0 of 2,500 (0%)");
    assert_eq!(progress_text(2499, 2500), "2,499 of 2,500 (99%)");
    assert_eq!(progress_text(2500, 2500), "2,500 of 2,500 — goal reached");
}
