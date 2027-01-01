//! Opening the sample novel, changing it, and putting it back.

use std::path::{Path, PathBuf};

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use longhand_core::{Project, Slug};

use super::{OpenSampleNovel, ResetSampleNovel};
use crate::app::{LonghandApp, Screen};
use crate::config::Config;
use crate::workspace::Workspace;

const SCENE: &str = "manuscript/scenes/untitled-scene.html";

/// The welcome screen, with the sample's copy to be kept in `dir`.
fn welcome<'a>(dir: &Path, cx: &'a mut TestAppContext) -> (Entity<LonghandApp>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(Config::default(), None, cx);
        cx.set_reduce_motion(true);
    });
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let (_, cx) = cx.add_window_view({
        let (slot, dir) = (slot.clone(), dir.to_path_buf());
        move |window, cx| {
            use gpui::AppContext as _;
            let app = cx.new(|cx| {
                let mut app = LonghandApp::new(None, window, cx);
                app.ui_state = |_| crate::ui_state::UiStateStore::none();
                app.sample_dir = Some(dir);
                app
            });
            *slot.borrow_mut() = Some(app.clone());
            gpui_kit::base::Root::new(app, window, cx)
        }
    });
    cx.run_until_parked();
    let app = slot.borrow_mut().take().expect("made above");
    (app, cx)
}

fn workspace(app: &Entity<LonghandApp>, cx: &mut VisualTestContext) -> Entity<Workspace> {
    app.read_with(cx, |app, _| match &app.screen {
        Screen::Workspace(workspace) => workspace.clone(),
        Screen::Welcome => panic!("no project is open: {:?}", app.error),
    })
}

fn root(app: &Entity<LonghandApp>, cx: &mut VisualTestContext) -> PathBuf {
    workspace(app, cx).read_with(cx, |ws, _| ws.root().canonicalize().unwrap())
}

#[gpui::test]
fn the_welcome_screen_opens_a_copy_to_change(cx: &mut TestAppContext) {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("longhand/Harbour.longhand");
    let (app, cx) = welcome(&dir, cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let button = cx.debug_bounds("open-sample").expect("the button is drawn");
    cx.simulate_click(button.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(root(&app, cx), dir.canonicalize().unwrap());
    assert!(!home.path().join("longhand/Harbour.new").exists(), "made in one go");

    // What the writer does to it stays, when it is opened again.
    cx.simulate_input("Gulls. ");
    cx.dispatch_action(OpenSampleNovel);
    cx.run_until_parked();
    let scene = Project::open(&dir).unwrap().document(&Slug::new("untitled-scene").unwrap()).unwrap().prose().to_owned();
    assert!(scene.contains("Gulls. "), "{scene}");
}

#[gpui::test]
fn it_can_be_put_back_as_it_was(cx: &mut TestAppContext) {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("Harbour");
    let (app, cx) = welcome(&dir, cx);
    cx.dispatch_action(OpenSampleNovel);
    cx.run_until_parked();
    let before = std::fs::read_to_string(dir.join(SCENE)).unwrap();
    cx.simulate_input("Gulls. ");

    cx.dispatch_action(ResetSampleNovel);
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    let typed = workspace(&app, cx).read_with(cx, |ws, cx| ws.scene_text(cx));
    assert!(typed.contains("Gulls. "), "it asks first: {typed}");

    cx.dispatch_action(ResetSampleNovel);
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(std::fs::read_to_string(dir.join(SCENE)).unwrap(), before);
    assert_eq!(root(&app, cx), dir.canonicalize().unwrap(), "and it is open");
    let shown = workspace(&app, cx).read_with(cx, |ws, cx| ws.scene_text(cx));
    assert!(!shown.contains("Gulls. "), "{shown}");
}
