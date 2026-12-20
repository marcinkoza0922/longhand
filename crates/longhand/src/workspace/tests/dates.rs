//! Choosing a date in its panel from each place that has one: a scene's
//! details, an event's sheet, and a Codex entry's date field.

use std::fs;
use std::path::PathBuf;

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use gpui_kit::component::WindowExt as _;
use longhand_core::story::TimeSpec;
use longhand_core::{Project, Slug};

use super::{init, open_with_root};
use crate::binder::BinderRef;
use crate::date_panel::{DatePanel, Way};
use crate::ui_state::UiStateStore;
use crate::workspace::{AUTOSAVE_DELAY, Workspace};

fn slug(id: &str) -> Slug {
    Slug::new(id).unwrap()
}

/// A novel with a dated scene, an event, and a character.
fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let mut scene = project.scene(&slug("untitled-scene")).unwrap().meta().clone();
    scene.time = Some(TimeSpec::at("1182-01-14"));
    project.set_scene_meta(scene).unwrap();
    let root = project.root().to_path_buf();
    drop(project);
    for (path, text) in [
        ("codex/events/trial.md", "---\nid: trial\ntype: event\nname: The trial\n---\n"),
        (
            "codex/types/person.toml",
            "name = \"Person\"\nplural = \"people\"\n[[field]]\nkey = \"born\"\nkind = \"date\"\n",
        ),
        ("codex/people/mara.md", "---\nid: mara\ntype: person\nname: Mara\nborn: \"1158\"\n---\n"),
    ] {
        fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
        fs::write(root.join(path), text).unwrap();
    }
    let (workspace, cx) = open_with_root(cx, &root, UiStateStore::none());
    keys(cx, "ctrl-alt-i");
    (dir, root, workspace, cx)
}

fn open(workspace: &Entity<Workspace>, item: BinderRef, cx: &mut VisualTestContext) {
    workspace.update_in(cx, |ws, window, cx| ws.open_item(item, true, window, cx));
    cx.run_until_parked();
}

/// Click the button beside the field; the panel that opens.
fn press(workspace: &Entity<Workspace>, button: &'static str, cx: &mut VisualTestContext) -> Entity<DatePanel> {
    let bounds = cx.debug_bounds(button).unwrap_or_else(|| panic!("no {button}"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(cx.update(|window, cx| window.has_active_dialog(cx)), "the panel is open");
    workspace.read_with(cx, |ws, _| ws.date_panel.as_ref().and_then(|panel| panel.upgrade()).unwrap())
}

fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

/// The file once what changed is saved.
fn saved(root: &std::path::Path, path: &str, cx: &mut VisualTestContext) -> String {
    assert!(!cx.update(|window, cx| window.has_active_dialog(cx)), "the panel has closed");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    fs::read_to_string(root.join(path)).unwrap()
}

#[gpui::test]
fn a_scenes_time(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    open(&workspace, BinderRef::Scene(slug("untitled-scene")), cx);
    let more = cx.debug_bounds("inspector-more").expect("no inspector-more");
    cx.simulate_click(more.center(), Modifiers::default());
    cx.run_until_parked();
    press(&workspace, "scene-time-choose", cx);
    // The year has the keyboard.
    keys(cx, "ctrl-a 1 1 9 0 enter");
    let text = saved(&root, "manuscript/scenes/untitled-scene.html", cx);
    assert!(text.contains("1190-01-14"), "{text}");
}

#[gpui::test]
fn an_events_time(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    open(&workspace, BinderRef::Entity(slug("trial")), cx);
    let panel = press(&workspace, "sheet-choose-time", cx);
    // Nothing to go on with yet: the panel stays.
    keys(cx, "enter");
    assert!(cx.update(|window, cx| window.has_active_dialog(cx)));
    panel.update(cx, |panel, cx| panel.set_way(Way::Relative, cx));
    // The only other thing there is, the scene, from the list.
    panel.update_in(cx, |panel, window, cx| panel.focus_first(window, cx));
    cx.run_until_parked();
    keys(cx, "enter down enter");
    assert!(panel.read_with(cx, |panel, cx| panel.time(cx).is_ok()), "a scene is chosen");
    let ok = cx.debug_bounds("date-ok").expect("the panel's button");
    cx.simulate_click(ok.center(), Modifiers::default());
    cx.run_until_parked();
    let text = saved(&root, "codex/events/trial.md", cx);
    assert!(text.contains("scene: untitled-scene"), "{text}");
}

#[gpui::test]
fn a_codex_entrys_date(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    open(&workspace, BinderRef::Entity(slug("mara")), cx);
    // Mara has a birth date so she opens in View mode; `e` enters Edit mode.
    keys(cx, "e");
    press(&workspace, "sheet-choose-born", cx);
    keys(cx, "escape");
    let text = saved(&root, "codex/people/mara.md", cx);
    assert!(text.contains("1158"), "closing it changes nothing: {text}");
    press(&workspace, "sheet-choose-born", cx);
    keys(cx, "ctrl-a 1 1 6 0 enter");
    let text = saved(&root, "codex/people/mara.md", cx);
    assert!(text.contains("1160") && !text.contains("calendar"), "{text}");
}
