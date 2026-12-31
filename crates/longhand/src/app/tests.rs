//! Tests of the window's root view: opening archives and projects.

use gpui::TestAppContext;

use super::{LonghandApp, Screen, is_archive};

impl LonghandApp {
    pub(crate) fn shot_inspector(&self, cx: &gpui::App) -> gpui::Entity<crate::inspector::Inspector> {
        let Screen::Workspace(workspace) = &self.screen else { panic!("open a project first") };
        workspace.read(cx).shot_inspector()
    }

    pub(crate) fn shot_binder(&self, cx: &gpui::App) -> gpui::Entity<gpui_kit::component::tree::TreeState> {
        let Screen::Workspace(workspace) = &self.screen else { panic!("open a project first") };
        workspace.read(cx).shot_binder()
    }
}

#[cfg(target_os = "linux")]
impl LonghandApp {
    pub(crate) fn walkthrough_state(&self, dialog: bool, window: &gpui::Window, cx: &gpui::App) -> serde_json::Value {
        match &self.screen {
            Screen::Welcome => serde_json::json!({"welcome": true, "manual": self.manual.is_some()}),
            Screen::Workspace(ws) => ws.read(cx).walkthrough_state(dialog, window, cx),
        }
    }
}

#[test]
fn only_longhand_zip_files_are_archives() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("Harbour.longhand.zip");
    std::fs::write(&archive, "PK").unwrap();
    assert!(is_archive(&archive));
    let upper = dir.path().join("Harbour.LONGHAND.ZIP");
    std::fs::write(&upper, "PK").unwrap();
    assert!(is_archive(&upper));
    let unrelated = dir.path().join("Harbour.zip");
    std::fs::write(&unrelated, "PK").unwrap();
    assert!(!is_archive(&unrelated));
    let folder = dir.path().join("Harbour.longhand");
    std::fs::create_dir(&folder).unwrap();
    assert!(!is_archive(&folder));
    let directory = dir.path().join("Folder.longhand.zip");
    std::fs::create_dir(&directory).unwrap();
    assert!(!is_archive(&directory));
    assert!(!is_archive(&dir.path().join("Missing.longhand.zip")));
    let toml = dir.path().join("longhand.toml");
    std::fs::write(&toml, "").unwrap();
    assert!(!is_archive(&toml));
}

#[gpui::test]
fn launch_reads_the_last_project_but_an_explicit_path_takes_priority(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let project = longhand_core::Project::create(dir.path().join("The Harbour.longhand"), "The Harbour").unwrap();
    let startup = cx.update(|cx| {
        gpui_kit::init(cx);
        let mut config = crate::config::Config::default();
        config.startup.launch = crate::config::Launch::LastProject;
        crate::app::init_with(config, None, cx);
        crate::recent_projects::opened(&project, cx);
        super::Startup::begin(None, cx)
    });
    let super::Startup::Opening(opening) = startup else { panic!("expected a background open") };
    assert_eq!(opening.recv().unwrap().unwrap().manifest.id, project.manifest.id);

    let missing = dir.path().join("missing");
    let startup = cx.update(|cx| super::Startup::begin(Some(missing), cx));
    let (app, cx) = cx.add_window_view(move |window, cx| LonghandApp::start(startup, window, cx));
    cx.run_until_parked();
    app.read_with(cx, |app, _| {
        assert!(matches!(app.screen, Screen::Welcome));
        assert!(app.error.as_deref().is_some_and(|e| e.contains("missing")));
    });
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
    let archive = dir.path().join("Harbour.longhand.zip");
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
        assert!(error.starts_with("Couldn't unpack Harbour.longhand.zip: "), "{error}");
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

/// Modals default to a snappy in-place fade (no vertical slide from or toward
/// the top edge) and restore focus once the short exit finishes.
#[gpui::test]
fn modals_fade_in_place_and_restore_focus_promptly(cx: &mut TestAppContext) {
    use gpui::{Context, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px, size};
    use gpui_kit::component::WindowExt as _;
    use std::time::Duration;

    struct Host {
        focus: FocusHandle,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().track_focus(&self.focus)
        }
    }

    cx.update(|cx| {
        gpui_kit::init(cx);
        cx.set_reduce_motion(false);
    });
    let background = cx.update(|cx| cx.focus_handle());
    let (_, cx) = cx.add_window_view({
        let focus = background.clone();
        move |window, cx| {
            let host = gpui::AppContext::new(cx, |_| Host { focus });
            gpui_kit::base::Root::new(host, window, cx)
        }
    });
    cx.simulate_resize(size(px(1000.), px(800.)));
    cx.update(|window, cx| background.focus(window, cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));

    cx.update(|window, cx| {
        window.open_dialog(cx, |dialog, _, _| dialog.title("Quick").margin_top(px(120.)).child("Body").on_ok(|_, _, _| true));
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let start_top = cx.debug_bounds("dialog-0").expect("dialog painted on first frame").top();
    assert!(start_top >= px(120.), "starts in place, not at the top of the window ({start_top:?})");

    cx.background_executor.advance_clock(Duration::from_millis(55));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(cx.debug_bounds("dialog-0").expect("mid-enter").top(), start_top, "does not drift during enter");

    cx.background_executor.advance_clock(Duration::from_millis(65));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(cx.debug_bounds("dialog-0").expect("entered").top(), start_top);

    // Confirm triggers a deferred close; the dialog stays in place while
    // fading out and gives focus back right after its 75 ms exit.
    cx.simulate_keystrokes("enter");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(cx.debug_bounds("dialog-0").expect("mid-exit").top(), start_top, "does not slide up on exit");

    cx.background_executor.advance_clock(Duration::from_millis(80));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("dialog-0").is_none(), "unmounted after the 75 ms exit");
    cx.update(|window, _| assert!(background.is_focused(window), "focus restored right after the 75 ms exit"));
}
