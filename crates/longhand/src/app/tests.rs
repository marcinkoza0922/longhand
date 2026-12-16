//! Tests of the window's root view: opening archives and projects.

use gpui::TestAppContext;

use super::{LonghandApp, Screen, is_archive};

#[test]
fn archives_are_longhand_files() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("Harbour.longhand");
    std::fs::write(&archive, "PK").unwrap();
    assert!(is_archive(&archive));
    let upper = dir.path().join("Harbour.LONGHAND");
    std::fs::write(&upper, "PK").unwrap();
    assert!(is_archive(&upper));
    // A folder named so is a project folder, and other files aren't archives.
    let folder = dir.path().join("Odd.longhand");
    std::fs::create_dir(&folder).unwrap();
    assert!(!is_archive(&folder));
    assert!(!is_archive(&dir.path().join("Missing.longhand")));
    let toml = dir.path().join("longhand.toml");
    std::fs::write(&toml, "").unwrap();
    assert!(!is_archive(&toml));
}

#[gpui::test]
fn opening_an_archive_asks_where_to_unpack_it(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    // Not a real archive: unpacking it fails, before archives are built
    // and after.
    let archive = dir.path().join("Harbour.longhand");
    std::fs::write(&archive, "not a zip file").unwrap();
    let (app, cx) = cx.add_window_view({
        let archive = archive.clone();
        move |window, cx| LonghandApp::new(Some(archive), window, cx)
    });
    cx.run_until_parked();
    assert!(cx.did_prompt_for_new_path(), "asks where to unpack it");
    let mut folder = None;
    cx.simulate_new_path_selection(|dir| {
        folder = Some(dir.to_path_buf());
        Some(dir.join("Harbour"))
    });
    cx.run_until_parked();
    assert_eq!(folder.as_deref(), Some(dir.path()), "beside the archive");
    app.read_with(cx, |app, _| {
        assert!(matches!(app.screen, Screen::Welcome));
        let error = app.error.as_deref().unwrap_or_default();
        assert!(error.starts_with("Couldn't unpack Harbour.longhand: "), "{error}");
    });
}

#[gpui::test]
fn starting_without_a_project_opens_the_last_one_only_if_asked(cx: &mut TestAppContext) {
    use crate::config::{Config, Launch};
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(Config::default(), None, cx);
        crate::recent_projects::add(dir.path(), cx);
        assert_eq!(super::projects::launch_project(cx), None, "the welcome screen by default");
        cx.global_mut::<Config>().startup.launch = Launch::LastProject;
        let last = super::projects::launch_project(cx).expect("the last project");
        assert_eq!(last, dir.path().canonicalize().unwrap());
    });
}

/// Closing the window, quitting or closing the project with edits that
/// can't be saved asks first.
#[gpui::test]
fn closing_with_unsaved_edits_asks_first(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
        cx.set_reduce_motion(true);
    });
    let dir = tempfile::tempdir().unwrap();
    let root = longhand_core::Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let (_, cx) = cx.add_window_view({
        let slot = slot.clone();
        move |window, cx| {
            let app = gpui::AppContext::new(cx, |cx| {
                let mut app = LonghandApp::new(None, window, cx);
                app.ui_state = |_| crate::ui_state::UiStateStore::none();
                app.open_path(&root, window, cx);
                app
            });
            *slot.borrow_mut() = Some(app.clone());
            gpui_kit::base::Root::new(app, window, cx)
        }
    });
    let app = slot.borrow_mut().take().unwrap();
    cx.run_until_parked();
    let asking = |cx: &mut gpui::VisualTestContext| cx.update(gpui_kit::component::WindowExt::has_active_dialog);

    cx.simulate_input("Mine.");
    let scene = dir.path().join("novel/manuscript/scenes/untitled-scene.html");
    std::fs::write(&scene, "<html><head><template id='longhand'>id: untitled-scene\ntitle: Theirs\n</template></head><body><p>Theirs.\n</p></body></html>").unwrap();

    cx.dispatch_action(super::Quit);
    cx.run_until_parked();
    assert!(asking(cx), "quitting asks");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    assert!(!cx.simulate_close(), "the window stays open");
    cx.run_until_parked();
    assert!(asking(cx), "closing the window asks");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    cx.dispatch_action(super::projects::CloseProject);
    cx.run_until_parked();
    assert!(asking(cx), "closing the project asks");
    app.read_with(cx, |app, _| assert!(matches!(app.screen, Screen::Workspace(_))));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    app.read_with(cx, |app, _| assert!(matches!(app.screen, Screen::Welcome), "closed once the edits are given up"));
    assert!(std::fs::read_to_string(&scene).unwrap().contains("Theirs.\n</p>"));
}
