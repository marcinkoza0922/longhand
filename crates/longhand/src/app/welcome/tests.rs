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
        cx.set_reduce_motion(true);
        for project in projects {
            recent_projects::add(project.root(), cx);
            recent_projects::note(project, cx);
        }
    });
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let (_, cx) = cx.add_window_view({
        let slot = slot.clone();
        move |window, cx| {
            let app = gpui::AppContext::new(cx, |cx| {
                let mut app = LonghandApp::new(None, window, cx);
                app.ui_state = |_| crate::ui_state::UiStateStore::none();
                app
            });
            *slot.borrow_mut() = Some(app.clone());
            gpui_kit::base::Root::new(app, window, cx)
        }
    });
    let app = slot.borrow_mut().take().unwrap();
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
fn the_palette_distinguishes_a_blank_novel_from_project_setup(cx: &mut TestAppContext) {
    let (_app, cx) = welcome(&[], cx);
    for (query, expected) in [
        ("start writing", "Start writing…"),
        ("Quick start", "Start writing…"),
        ("new project", "Customize project…"),
    ] {
        cx.simulate_keystrokes("ctrl-shift-p");
        cx.run_until_parked();
        cx.simulate_input(query);
        cx.run_until_parked();
        let rows = crate::picker::testing::rows(cx);
        assert_eq!(rows.first().map(String::as_str), Some(expected), "search for {query}");
        cx.simulate_keystrokes("escape");
    }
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
        assert!(workspace.read(cx).open_document_id().is_some());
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

fn create_through_dialog(
    dir: &std::path::Path,
    name: &str,
    preset: Option<&'static str>,
    specials: &[&'static str],
    cx: &mut VisualTestContext,
) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("new-project-dialog").is_some(), "new project dialog is open");
    cx.simulate_input(name);
    cx.run_until_parked();
    click("new-project-choose-location", cx);
    assert!(cx.did_prompt_for_paths());
    let folder = dir.to_path_buf();
    cx.simulate_path_prompt_response(move |options| {
        assert!(!options.files && options.directories);
        Some(vec![folder])
    });
    cx.run_until_parked();
    if let Some(sel) = preset {
        click(sel, cx);
    }
    for &sel in specials {
        click(sel, cx);
    }
    click("confirm-new-project", cx);
}

#[gpui::test]
fn start_writing_has_the_keyboard_and_a_rail_for_details(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Quiet.longhand");
    let (app, cx) = welcome(&[], cx);
    cx.update(|_, cx| cx.global_mut::<Config>().startup.open = longhand_core::manifest::StartupOpen::Timeline);
    cx.simulate_keystrokes("ctrl-shift-n");
    cx.run_until_parked();
    create_through_dialog(dir.path(), "Quiet", None, &[], cx);
    cx.simulate_input("Mara waited.");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let project = Project::open(&root).unwrap();
    let hints: Vec<_> = project.structure.sections.iter().map(|s| s.hint.map(|h| h.name())).collect();
    assert_eq!(hints, [Some("Act"), Some("Chapter"), None]);
    let first = project.structure.documents().next().unwrap();
    assert_eq!(project.document(first).unwrap().prose(), "Mara waited.");
    assert_eq!(project.title(), "Quiet");
    click("inspector-rail", cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("inspector-rail").is_none());
    // The explicit choice applied just once. The writer's setting still works.
    app.update_in(cx, |app, window, cx| app.open_path(&root, window, cx));
    cx.run_until_parked();
    app.read_with(cx, |app, cx| {
        let Screen::Workspace(ws) = &app.screen else { panic!("the project is open") };
        assert!(ws.read(cx).open_document_id().is_none());
    });
}

#[gpui::test]
fn new_project_dialog_uses_documents_dir_and_supports_presets_and_special_leaves(cx: &mut TestAppContext) {
    if let Some(home) = std::env::var_os("HOME") {
        let expected = std::path::PathBuf::from(home).join("Documents").join("Longhand Projects");
        assert_eq!(crate::config::StartupConfig::default_projects_dir(), expected);
    }

    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Trilogy.longhand");
    let (_app, cx) = welcome(&[], cx);
    cx.simulate_keystrokes("ctrl-shift-n");
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("new-project-preset-5").is_some(), "6 presets (0..=5)");
    assert!(cx.debug_bounds("new-project-preset-6").is_none(), "no extra preset");

    // Preset 3 is Series (Volume › Act › Chapter › Scene), plus Foreword, Preface and Afterword.
    create_through_dialog(
        dir.path(),
        "Trilogy",
        Some("new-project-preset-3"),
        &[
            "new-project-special-afterword",
            "new-project-special-foreword",
            "new-project-special-preface",
        ],
        cx,
    );
    let project = Project::open(&root).unwrap();
    assert_eq!(project.manifest.format, longhand_core::manifest::REVIEW_FORMAT);
    let hints: Vec<_> = project.structure.sections.iter().map(|s| s.hint.map(|h| h.name())).collect();
    assert_eq!(
        hints,
        [Some("Book"), Some("Foreword"), Some("Preface"), Some("Act"), Some("Chapter"), None, Some("Afterword")]
    );
    let titles: Vec<&str> = project.structure.sections.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(titles, ["Trilogy", "Foreword", "Preface", "Act 1", "Chapter 1", "Untitled scene", "Afterword"]);
}

fn choose_file(path: &std::path::Path, cx: &mut VisualTestContext) {
    cx.dispatch_action(crate::import::ImportManuscript);
    cx.run_until_parked();
    assert!(cx.did_prompt_for_paths());
    let file = path.to_owned();
    cx.simulate_path_prompt_response(move |options| {
        assert!(options.files && !options.directories);
        Some(vec![file])
    });
    cx.run_until_parked();
}

#[gpui::test]
fn split_before_creating_and_keep_the_rules_through_help_and_a_refused_folder(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let draft = dir.path().join("Letters.md");
    let text = "# Arrival\n\nThe ship came in.\n\n***\n\nMara waited.\n\n# Departure\n\nShe left.";
    std::fs::write(&draft, text).unwrap();
    let (app, cx) = welcome(&[], cx);
    choose_file(&draft, cx);
    let preview = app.read_with(cx, |app, _| app.manuscript.as_ref().unwrap().0.clone());
    preview.update_in(cx, |view, window, cx| {
        assert_eq!(view.plan().scene_count(), 3);
        let mut rules = view.rules(cx);
        rules.scene_at_breaks = false;
        view.set_rules(&rules, window, cx);
        assert_eq!(view.plan().scene_count(), 2);
    });
    assert!(!cx.did_prompt_for_new_path());
    cx.simulate_keystrokes("f1");
    cx.run_until_parked();
    app.read_with(cx, |app, cx| {
        assert_eq!(app.manual.as_ref().unwrap().read(cx).location(), "export.md#importing-a-manuscript");
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    let taken = dir.path().join("Draft.longhand");
    std::fs::write(&taken, "keep me").unwrap();
    for dest in [None, Some(taken)] {
        cx.simulate_keystrokes("ctrl-enter");
        cx.run_until_parked();
        assert!(cx.did_prompt_for_new_path());
        cx.simulate_new_path_selection(|suggested| {
            assert_eq!(suggested, dir.path());
            dest
        });
        cx.run_until_parked();
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    }
    app.read_with(cx, |app, _| assert!(app.error.as_deref().unwrap().contains("already has files")));

    let root = dir.path().join("Book.longhand");
    std::fs::create_dir(&root).unwrap();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_new_path_selection(|_| Some(dir.path().join("Book")));
    cx.run_until_parked();
    app.read_with(cx, |app, cx| {
        assert!(app.manuscript.is_none());
        let Screen::Workspace(ws) = &app.screen else { panic!("the project is open") };
        let ws = ws.read(cx);
        assert_eq!(ws.open_document_id(), ws.project().structure.documents().next());
        assert_eq!(ws.info_message().as_deref(), Some("Imported 2 scenes from Letters.md"));
    });
    let project = Project::open(&root).unwrap();
    assert_eq!(project.title(), "Letters");
    assert_eq!(project.documents().count(), 2);
    assert_eq!(project.chapters().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Arrival", "Departure"]);
    assert_eq!(std::fs::read_to_string(draft).unwrap(), text);
    let repo = gix::open(root).unwrap();
    assert_eq!(repo.head_commit().unwrap().message().unwrap().summary().to_string(), "Imported 2 scenes from Letters.md");
}

#[gpui::test]
fn cancelling_or_failing_to_read_a_manuscript_leaves_no_project(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let draft = dir.path().join("Opening.txt");
    let (app, cx) = welcome(&[], cx);
    choose_file(&draft, cx);
    app.read_with(cx, |app, _| assert!(app.error.as_deref().unwrap().contains("Opening.txt")));
    std::fs::write(&draft, "A winter morning.").unwrap();
    choose_file(&draft, cx);
    cx.simulate_resize(gpui::size(gpui::px(640.), gpui::px(400.)));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let buttons = cx.debug_bounds("import-buttons").expect("the actions are visible in the smallest window");
    assert!(buttons.bottom() <= gpui::px(400.));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!cx.did_prompt_for_new_path());
    app.read_with(cx, |app, _| assert!(app.error.is_none() && app.manuscript.is_none()));
    assert!(cx.update(|_, cx| recent_projects::list(cx)).is_empty());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

fn switch_world(cx: &mut VisualTestContext) {
    use gpui_kit::test::TestWindowExt as _;

    // The switch sits between two labels of different widths.
    cx.update(|window, cx| {
        window.render_frame(cx);
        window.click("toggle", cx);
    });
    cx.run_until_parked();
}

#[gpui::test]
fn new_project_codex_list_shows_scrollbar_and_scrolls(cx: &mut TestAppContext) {
    let (_, cx) = welcome(&[], cx);
    cx.simulate_keystrokes("ctrl-shift-n");
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    click("new-project-step-1", cx);
    click("new-project-genre-1", cx);
    switch_world(cx);
    click("new-project-step-2", cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));

    assert!(cx.debug_bounds("scrollbar-overlay").is_some(), "codex list renders a scrollbar");
    let first = cx.debug_bounds("new-project-codex-row-0").expect("first codex type is drawn");
    let last_before = cx.debug_bounds("new-project-codex-row-10").expect("eleventh codex type is laid out");
    cx.simulate_event(gpui::ScrollEvent {
        position: first.center(),
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(-200.))),
        ..Default::default()
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let last_after = cx.debug_bounds("new-project-codex-row-10").expect("eleventh codex type is laid out");
    assert!(last_after.origin.y < last_before.origin.y, "codex list scrolls vertically");
}

#[gpui::test]
fn customize_structure_world_and_genre_from_the_keyboard(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (_, cx) = welcome(&[], cx);
    cx.update(|_, cx| cx.global_mut::<Config>().startup.projects_dir = Some(dir.path().into()));
    let keys = |keys: &'static str, cx: &mut VisualTestContext| {
        for key in keys.split_whitespace() {
            cx.simulate_keystrokes(key);
            cx.simulate_event(gpui::KeyUpEvent { keystroke: gpui::Keystroke::parse(key).unwrap() });
            cx.run_until_parked();
        }
    };
    keys("ctrl-shift-n", cx);
    cx.simulate_input("Trilogy");
    keys("tab tab down down down enter", cx); // Folder, structure, Series.
    assert!(cx.debug_bounds("new-project-preset-3").is_some());
    keys("shift-tab shift-tab shift-tab shift-tab enter", cx); // Step 2.
    assert!(cx.debug_bounds("new-project-world").is_some());
    keys("tab tab space tab down enter", cx); // Another world, Fantasy.
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    keys("tab tab tab tab enter", cx); // Back, Next, Cancel, Create project.
    let project = Project::open(dir.path().join("Trilogy.longhand")).unwrap();
    let volume = project.structure.sections.first().unwrap();
    assert_eq!(volume.hint.map(|hint| hint.name()), Some("Book"));
    assert_eq!(volume.title, "Trilogy");
    let magic = longhand_core::Slug::new("magic").unwrap();
    assert!(project.entity_type(&magic).unwrap().is_shown_when_empty(&magic));
    assert!(project.entity_type(&longhand_core::Slug::new("concept-lore").unwrap()).is_some());
}

#[gpui::test]
fn changing_genre_and_world_keeps_codex_edits_and_applies_new_defaults(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (_, cx) = welcome(&[], cx);
    cx.update(|_, cx| cx.global_mut::<Config>().startup.projects_dir = Some(dir.path().into()));
    cx.simulate_keystrokes("ctrl-shift-n");
    cx.run_until_parked();
    click("new-project-step-2", cx);
    click("codex-type-character-main", cx);
    click("codex-type-character", cx);
    click("new-project-subtype-name", cx);
    cx.simulate_input("Spell");
    click("new-project-add-type", cx);
    click("new-project-step-1", cx);
    click("new-project-genre-1", cx);
    switch_world(cx);
    click("new-project-step-2", cx);
    click("confirm-new-project", cx);
    let project = Project::open(dir.path().join("My Novel.longhand")).unwrap();
    let kind = |key| project.entity_type(&longhand_core::Slug::new(key).unwrap());
    assert!(kind("character-main").is_none());
    assert_eq!(kind("character").unwrap().show_when_empty, Some(false));
    assert!(kind("concept-spell").is_some());
    assert_eq!(kind("magic").unwrap().show_when_empty, Some(true));
    assert!(kind("concept-lore").is_some());
}

#[gpui::test]
fn welcome_import_and_theme_open_their_choosers(cx: &mut TestAppContext) {
    let (_app, cx) = welcome(&[], cx);
    let dialog = |cx: &mut VisualTestContext| cx.update(gpui_kit::component::WindowExt::has_active_dialog);
    click("welcome-import", cx);
    assert!(dialog(cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("Rich Text (.rtf)").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!dialog(cx));
    click("welcome-import", cx);
    click("Rich Text (.rtf)", cx);
    assert!(!dialog(cx));
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.directories);
        None
    });
    cx.run_until_parked();
    click("welcome-theme", cx);
    assert!(dialog(cx));
}

#[gpui::test]
fn enter_on_welcome_asks_before_creating_anything(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (_, cx) = welcome(&[], cx);
    cx.update(|_, cx| cx.global_mut::<Config>().startup.projects_dir = Some(dir.path().into()));
    cx.simulate_keystrokes("enter");
    cx.simulate_event(gpui::KeyUpEvent { keystroke: gpui::Keystroke::parse("enter").unwrap() });
    cx.run_until_parked();
    click("cancel-new-project", cx);
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[gpui::test]
fn quick_start_and_open_use_the_configured_folder(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().to_path_buf();
    std::fs::create_dir(folder.join("Untitled Novel.longhand")).unwrap();
    let (_, cx) = welcome(&[], cx);
    cx.update(|_, cx| cx.global_mut::<Config>().startup.projects_dir = Some(folder.clone()));
    click("open-project", cx);
    cx.simulate_path_prompt_response(|options| {
        assert_eq!(options.directory.as_ref(), Some(&folder));
        None
    });
    cx.run_until_parked();
    click("quick-start-project", cx);
    let target = folder.join("Untitled Novel 2.longhand");
    assert!(!target.exists());
    click("cancel-new-project", cx);
    assert!(!target.exists());
    click("quick-start-project", cx);
    click("confirm-new-project", cx);
    assert_eq!(Project::open(target).unwrap().title(), "Untitled Novel 2");
}

#[gpui::test]
fn quick_start_updates_the_suggestion_in_a_different_folder(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().to_path_buf();
    std::fs::create_dir(folder.join("Untitled Novel.longhand")).unwrap();
    let (_, cx) = welcome(&[], cx);
    cx.update(|_, cx| cx.global_mut::<Config>().startup.projects_dir = Some(folder.join("other")));
    click("quick-start-project", cx);
    click("new-project-choose-location", cx);
    cx.simulate_path_prompt_response(|options| {
        assert_eq!(options.directory, Some(folder.join("other")));
        Some(vec![folder.clone()])
    });
    cx.run_until_parked();
    click("confirm-new-project", cx);
    assert_eq!(Project::open(folder.join("Untitled Novel 2.longhand")).unwrap().title(), "Untitled Novel 2");
}
