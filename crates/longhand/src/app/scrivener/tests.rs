//! Import Scrivener project…: from the fixture to the opened project, the
//! preview's Cancel, a destination with files refused, a folder that isn't
//! a Scrivener project, and the welcome screen's palette.

use std::path::{Path, PathBuf};

use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use longhand_core::import::scrivener;

use crate::app::{ImportScrivener, LonghandApp, Screen};
use crate::ui_state::UiStateStore;

/// The Scrivener 3 fixture, `Harbour.scriv`.
fn harbour() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../longhand-core/tests/fixtures/scrivener/Harbour.scriv")
}

/// The welcome screen in a window with GPUI Kit's root view, which
/// dialogs need; projects it opens keep no UI state.
fn welcome(cx: &mut TestAppContext) -> (Entity<LonghandApp>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
        cx.set_reduce_motion(true);
    });
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let (_, cx) = cx.add_window_view({
        let slot = slot.clone();
        move |window, cx| {
            let app = cx.new(|cx| {
                let mut app = LonghandApp::new(None, window, cx);
                app.ui_state = |_| UiStateStore::none();
                app
            });
            *slot.borrow_mut() = Some(app.clone());
            gpui_kit::base::Root::new(app, window, cx)
        }
    });
    cx.run_until_parked();
    let app = slot.borrow_mut().take().unwrap();
    (app, cx)
}

/// Run Import Scrivener project… and pick `folder`.
fn pick_scrivener(app: &Entity<LonghandApp>, folder: &Path, cx: &mut VisualTestContext) {
    app.update_in(cx, |_, window, cx| window.dispatch_action(Box::new(ImportScrivener), cx));
    cx.run_until_parked();
    assert!(cx.did_prompt_for_paths(), "asks for the .scriv folder");
    let folder = folder.to_path_buf();
    cx.simulate_path_prompt_response(move |options| {
        assert!(options.directories && !options.files, "a .scriv is a folder");
        Some(vec![folder])
    });
    cx.run_until_parked();
}

fn error(app: &Entity<LonghandApp>, cx: &mut VisualTestContext) -> Option<String> {
    app.read_with(cx, |app, _| app.error.as_ref().map(|e| e.to_string()))
}

fn summaries(root: &Path) -> Vec<String> {
    let repo = gix::open(root).unwrap();
    let head = repo.head_commit().unwrap();
    head.ancestors()
        .all()
        .unwrap()
        .map(|info| {
            let commit = repo.find_commit(info.unwrap().id).unwrap();
            commit.message().unwrap().summary().to_string()
        })
        .collect()
}

#[gpui::test]
fn a_scrivener_project_becomes_a_new_project(cx: &mut TestAppContext) {
    let (app, cx) = welcome(cx);
    let plan = scrivener::plan(&harbour()).unwrap();
    pick_scrivener(&app, &harbour(), cx);
    let preview = app.read_with(cx, |app, _| app.scrivener_preview.as_ref().and_then(|p| p.upgrade()));
    let preview = preview.expect("the preview is open");
    preview.read_with(cx, |preview, _| {
        assert_eq!(preview.title, "Harbour");
        assert_eq!(preview.source, "Harbour.scriv");
        assert_eq!(preview.plan, plan);
    });

    // Import asks where, beside the .scriv.
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.did_prompt_for_new_path(), "Import asks where to create the project");
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("Harbour.longhand");
    let mut folder = None;
    cx.simulate_new_path_selection(|suggested| {
        folder = Some(suggested.to_path_buf());
        Some(dest.clone())
    });
    cx.run_until_parked();
    assert_eq!(folder.as_deref(), harbour().parent(), "beside the .scriv");

    let message = format!("Imported {} scenes from Harbour.scriv", plan.scene_count());
    assert_eq!(summaries(&dest), [message.clone(), "Created project".to_owned()], "the import is one commit");
    app.read_with(cx, |app, cx| {
        let Screen::Workspace(workspace) = &app.screen else { panic!("the project isn't open") };
        let ws = workspace.read(cx);
        assert_eq!(ws.project().title(), "Harbour");
        assert_eq!(ws.project().chapters().count(), plan.chapters.len());
        assert_eq!(ws.info_message(), Some(message));
        assert!(ws.open_document_id().is_some(), "its first scene is open");
    });
}

#[gpui::test]
fn cancelling_the_preview_imports_nothing(cx: &mut TestAppContext) {
    let (app, cx) = welcome(cx);
    pick_scrivener(&app, &harbour(), cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!cx.did_prompt_for_new_path());
    app.read_with(cx, |app, _| assert!(matches!(app.screen, Screen::Welcome) && app.error.is_none()));
}

#[gpui::test]
fn a_folder_with_files_is_refused(cx: &mut TestAppContext) {
    let (app, cx) = welcome(cx);
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("Taken.longhand");
    std::fs::create_dir(&dest).unwrap();
    std::fs::write(dest.join("notes.txt"), "mine").unwrap();
    pick_scrivener(&app, &harbour(), cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_new_path_selection(|_| Some(dest.clone()));
    cx.run_until_parked();
    let error = error(&app, cx).expect("refused, with a message");
    assert!(error.starts_with("Taken.longhand already has files in it."), "{error}");
    assert_eq!(std::fs::read_dir(&dest).unwrap().count(), 1, "nothing written");
    app.read_with(cx, |app, _| assert!(matches!(app.screen, Screen::Welcome)));
}

#[gpui::test]
fn a_folder_that_isnt_a_scrivener_project_is_reported(cx: &mut TestAppContext) {
    let (app, cx) = welcome(cx);
    let dir = tempfile::tempdir().unwrap();
    pick_scrivener(&app, dir.path(), cx);
    let error = error(&app, cx).expect("an error");
    assert!(error.starts_with("Couldn't import ") && error.contains("isn't a Scrivener project"), "{error}");
    app.read_with(cx, |app, _| assert!(app.scrivener_preview.is_none()));
}

#[gpui::test]
fn the_welcome_palette_imports_from_scrivener(cx: &mut TestAppContext) {
    let (_app, cx) = welcome(cx);
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.run_until_parked();
    cx.simulate_input("scrivener");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.did_prompt_for_paths(), "the command ran from the welcome screen's palette");
}
