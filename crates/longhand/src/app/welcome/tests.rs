//! Tests of the welcome screen.

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use longhand_core::Project;

use crate::app::{LonghandApp, Screen};
use crate::config::{Config, Launch};
use crate::recent_projects;

/// The welcome screen, with `projects` opened before, the last one first.
fn welcome<'a>(projects: &[&Project], cx: &'a mut TestAppContext) -> (Entity<LonghandApp>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(Config::default(), None, cx);
        for project in projects {
            recent_projects::add(project.root(), cx);
            recent_projects::note(project, cx);
        }
    });
    let (app, cx) = cx.add_window_view(|window, cx| {
        let mut app = LonghandApp::new(None, window, cx);
        app.ui_state = |_| crate::ui_state::UiStateStore::none();
        app
    });
    cx.run_until_parked();
    (app, cx)
}

fn click(selector: &'static str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is drawn"));
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn a_recent_project_opens_with_a_click(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let one = Project::create(dir.path().join("one"), "One").unwrap();
    let two = Project::create(dir.path().join("two"), "Two").unwrap();
    let (app, cx) = welcome(&[&one, &two], cx);
    let names = cx.update(|_, cx| recent_projects::entries(cx).iter().map(|r| r.name()).collect::<Vec<_>>());
    assert_eq!(names, ["Two", "One"], "by title, most recent first");

    click("recent-project-1", cx);
    app.read_with(cx, |app, cx| {
        let Screen::Workspace(workspace) = &app.screen else { panic!("a project is open") };
        assert!(workspace.read(cx).open_scene_id().is_some());
    });
    let first = cx.update(|_, cx| recent_projects::entries(cx).remove(0));
    assert_eq!(first.name(), "One", "now the most recent");
}

#[gpui::test]
fn clearing_the_list_forgets_the_projects_not_their_folders(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let (_app, cx) = welcome(&[&project], cx);
    click("clear-recent", cx);
    assert!(cx.update(|_, cx| recent_projects::list(cx)).is_empty());
    assert!(project.root().join("longhand.toml").is_file());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("clear-recent").is_none(), "nothing left to clear");
}

#[gpui::test]
fn the_checkbox_sets_what_longhand_starts_with(cx: &mut TestAppContext) {
    let (_app, cx) = welcome(&[], cx);
    let launch = |cx: &mut VisualTestContext| cx.update(|_, cx| cx.global::<Config>().startup.launch);
    assert_eq!(launch(cx), Launch::Welcome);
    click("welcome-launch", cx);
    assert_eq!(launch(cx), Launch::LastProject);
    click("welcome-launch", cx);
    assert_eq!(launch(cx), Launch::Welcome);
}

#[gpui::test]
fn the_projects_stay_inside_a_narrow_window(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let (_app, cx) = welcome(&[&project], cx);
    // Side by side, just side by side, and the narrowest the window goes.
    for width in [1280., 960., 640.] {
        cx.simulate_resize(gpui::size(gpui::px(width), gpui::px(1000.)));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let row = cx.debug_bounds("recent-project-0").expect("the project is drawn");
        assert!(row.left() >= gpui::px(0.) && row.right() <= gpui::px(width), "at {width}: {row:?}");
        assert!(row.size.width > gpui::px(300.), "at {width}: {row:?}");
    }
}
