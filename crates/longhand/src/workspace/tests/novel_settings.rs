//! Project settings in the workspace: opening the dialog, writing
//! `longhand.toml` with its comments kept, following what changed (Progress,
//! the checker), overrides of the writer's settings, a broken file, changes
//! on disk, and the way to and from Settings.

use std::fs;
use std::path::Path;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::research::Convert;

use super::setup_with_root;
use crate::binder::{BinderRef, StoryView};
use crate::settings::registry::{self, Scope, Setting};
use crate::settings::source::SettingsSource as _;
use crate::settings::{SettingsEvent, SettingsView};
use crate::workspace::novel_settings::ProjectConfigSource;
use crate::workspace::Workspace;

fn setting(key: &str) -> &'static Setting {
    registry::find(Scope::Novel, key).unwrap()
}

fn manifest_text(root: &Path) -> String {
    fs::read_to_string(root.join("longhand.toml")).unwrap()
}

/// Open Project settings with their key, and return the view.
fn open(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Entity<SettingsView> {
    cx.simulate_keystrokes("ctrl-k ,");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| ws.novel_settings_view()).expect("Project settings are open")
}

fn write(view: &Entity<SettingsView>, key: &str, value: Option<toml::Value>, cx: &mut VisualTestContext) {
    view.update(cx, |view, cx| view.write(setting(key), value, cx));
    cx.run_until_parked();
    view.read_with(cx, |view, _| assert_eq!(view.error(key), None, "{key}"));
}

#[gpui::test]
fn ctrl_k_comma_opens_them_and_escape_closes_them(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    let view = open(&workspace, cx);
    view.read_with(cx, |view, _| {
        assert_eq!(view.page(), "Manuscript");
        assert_eq!(view.visible().first().map(|s| s.key), Some("title"));
    });
    // The search field has the keyboard.
    cx.simulate_input("dictionary");
    cx.run_until_parked();
    view.read_with(cx, |view, _| assert_eq!(view.visible().first().map(|s| s.key), Some("language.dictionary")));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, _| ws.novel_settings_view()).is_some(), "the first Escape clears the search");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, _| ws.novel_settings_view()).is_none());
}

#[gpui::test]
fn version_control_settings_open_at_their_page(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.dispatch_action(crate::workspace::remote::VersionControlSettings);
    cx.run_until_parked();
    let view = workspace.read_with(cx, |ws, _| ws.novel_settings_view()).expect("open");
    view.read_with(cx, |view, _| assert_eq!(view.page(), "Version control"));
}

#[gpui::test]
fn changes_are_written_at_once_keeping_comments(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let text = manifest_text(&root).replace("title = ", "# The working title.\ntitle = ");
    fs::write(root.join("longhand.toml"), &text).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    let view = open(&workspace, cx);

    write(&view, "title", Some("Harbour".into()), cx);
    write(&view, "language.dictionary", Some(toml::Value::Array(vec!["Calder".into()])), cx);
    let saved = manifest_text(&root);
    assert!(saved.contains("# The working title.\ntitle = \"Harbour\""), "{saved}");
    assert!(saved.contains("[language]\ndictionary = [\"Calder\"]"), "{saved}");
    workspace.read_with(cx, |ws, _| {
        assert_eq!(ws.project.title(), "Harbour");
        assert_eq!(ws.project.manifest.language.dictionary, ["Calder"]);
    });

    // The default removes the key; the size limits read back as numbers.
    write(&view, "versioning.max_file_mb", Some(toml::Value::Float(25.)), cx);
    workspace.read_with(cx, |ws, _| assert_eq!(ws.project.manifest.versioning.max_file_mb, 25.));
    view.read_with(cx, |view, cx| assert!(view.is_changed(setting("versioning.max_file_mb"), cx)));
    view.update(cx, |view, cx| view.reset(setting("versioning.max_file_mb"), cx));
    assert!(!manifest_text(&root).contains("max_file_mb"));
    view.read_with(cx, |view, cx| {
        assert!(!view.is_changed(setting("versioning.max_file_mb"), cx), "10 MB is the default");
        assert!(!view.is_changed(setting("title"), cx), "the title has no default to go back to");
    });
}

#[gpui::test]
fn goals_are_the_ones_progress_shows(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    let view = open(&workspace, cx);
    write(&view, "goals.words", Some(toml::Value::Integer(80_000)), cx);

    // And the other way: what Progress saves, Project settings show.
    workspace.update(cx, |ws, cx| {
        let goals = longhand_core::manifest::Goals { daily: Some(1_000), ..ws.project.manifest.goals.clone() };
        ws.project.set_goals(goals).unwrap();
        cx.notify();
    });
    view.read_with(cx, |view, cx| {
        assert_eq!(view.value(setting("goals.daily"), cx), Some(toml::Value::Integer(1_000)));
        assert_eq!(view.value(setting("goals.words"), cx), Some(toml::Value::Integer(80_000)));
    });

    // A date that doesn't read is refused, and nothing is written.
    let deadline = setting("goals.deadline");
    view.update_in(cx, |view, window, cx| view.show_page("Goals", window, cx));
    cx.run_until_parked();
    view.update_in(cx, |view, window, cx| view.activate(deadline, window, cx));
    cx.simulate_input("next spring");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    view.read_with(cx, |view, _| assert!(view.error("goals.deadline").is_some()));
    workspace.read_with(cx, |ws, _| assert_eq!(ws.project.manifest.goals.deadline, None));

    // Close settings and verify Progress modal shows the saved goals.
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    workspace.update_in(cx, |ws, window, cx| ws.open_item(BinderRef::View(StoryView::Progress), true, window, cx));
    cx.run_until_parked();
    let progress = workspace.read_with(cx, |ws, _| ws.progress_view()).expect("Progress is open");
    progress.read_with(cx, |progress, cx| {
        assert_eq!(progress.goals(cx).and_then(|g| g.words), Some(80_000));
        assert_eq!(progress.goals(cx).and_then(|g| g.daily), Some(1_000));
    });
}

#[gpui::test]
fn overrides_offer_the_writers_setting_first(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    cx.update(|_, cx| cx.global_mut::<crate::config::Config>().images.convert = Convert::Webp);
    let view = open(&workspace, cx);
    let convert = setting("images.convert");
    view.read_with(cx, |view, cx| assert_eq!(view.label(convert, None, cx), "My default (WebP)"));

    write(&view, "images.convert", Some("jpeg".into()), cx);
    let mine = ProjectConfigSource { workspace: workspace.downgrade() };
    let note = cx.update(|_, cx| mine.overridden("images.convert", cx));
    assert_eq!(note.as_deref(), Some("This novel uses JPEG"));
    assert_eq!(cx.update(|_, cx| mine.overridden("prose.size", cx)), None);

    // "My default" takes the key out.
    write(&view, "images.convert", None, cx);
    assert!(!manifest_text(&root).contains("convert ="), "{}", manifest_text(&root));
    assert_eq!(cx.update(|_, cx| mine.overridden("images.convert", cx)), None);
}

#[gpui::test]
fn a_grammar_rule_is_named_only_where_it_differs_from_its_default(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let view = open(&workspace, cx);
    let rules = setting("language.disabled_rules");
    let curses = longhand_core::language::rules().iter().find(|r| r.name == "AvoidCurses").unwrap();
    view.update(cx, |view, cx| view.set_rule(rules, curses, true, cx));
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert_eq!(ws.project.manifest.language.enabled_rules, ["AvoidCurses"]));
    view.read_with(cx, |view, cx| assert!(view.is_changed(rules, cx)));
    view.update(cx, |view, cx| view.set_rule(rules, curses, false, cx));
    cx.run_until_parked();
    assert!(!manifest_text(&root).contains("AvoidCurses"));
    view.read_with(cx, |view, cx| assert!(!view.is_changed(rules, cx)));
}

#[gpui::test]
fn a_broken_file_is_read_only_until_restored_from_history(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let view = open(&workspace, cx);
    let good = manifest_text(&root);
    // Creating the project committed it; break it since.
    let broken = good.replace("title = ", "title == ");
    fs::write(root.join("longhand.toml"), &broken).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    view.update(cx, |view, cx| view.write(setting("author"), Some("Mara".into()), cx));
    view.read_with(cx, |view, _| assert!(view.error("author").is_some(), "read-only"));
    assert_eq!(manifest_text(&root), broken, "what was typed is kept");

    workspace.update_in(cx, |ws, window, cx| ws.restore_manifest(window, cx));
    cx.run_until_parked();
    assert_eq!(manifest_text(&root), good);
    write(&view, "author", Some("Mara".into()), cx);
    workspace.read_with(cx, |ws, _| assert_eq!(ws.project.manifest.author, "Mara"));
}

#[gpui::test]
fn a_change_on_disk_shows_in_them(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let view = open(&workspace, cx);
    let text = format!("{}\n[goals]\nsession = 500\n", manifest_text(&root));
    fs::write(root.join("longhand.toml"), text).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    view.read_with(cx, |view, cx| assert_eq!(view.value(setting("goals.session"), cx), Some(toml::Value::Integer(500))));
}

#[gpui::test]
fn settings_and_novel_settings_point_at_each_other(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    workspace.update_in(cx, |ws, window, cx| ws.open_settings(Some("dictionary"), true, window, cx));
    cx.run_until_parked();
    let settings = workspace.read_with(cx, |ws, _| ws.settings.as_ref().unwrap().0.clone());
    settings.update(cx, |_, cx| cx.emit(SettingsEvent::OpenOther("dictionary".into())));
    cx.run_until_parked();
    let novel = workspace.read_with(cx, |ws, _| ws.novel_settings_view()).expect("Project settings opened");
    novel.read_with(cx, |view, _| {
        assert_eq!(view.query(), "dictionary");
        assert_eq!(view.visible().first().map(|s| s.key), Some("language.dictionary"));
    });

    novel.update(cx, |_, cx| cx.emit(SettingsEvent::OpenOther("leading".into())));
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, _| ws.novel_settings_view()).is_none(), "the dialog closed");
    let settings = workspace.read_with(cx, |ws, _| ws.settings.as_ref().unwrap().0.clone());
    settings.read_with(cx, |view, _| assert_eq!(view.query(), "leading"));
}

#[gpui::test]
fn choosing_a_cover_copies_only_external_files_and_keeps_comments(cx: &mut TestAppContext) {
    let (dir, root, workspace, cx) = setup_with_root(cx);
    let external = dir.path().join("art.png");
    image::RgbImage::new(12, 18).save(&external).unwrap();
    fs::create_dir_all(root.join("research")).unwrap();
    fs::write(root.join("research/art.png"), "Already here").unwrap();
    let manifest = format!("{}\n# keep this\n[export]\nbyline = \"A\" # pen name\n", manifest_text(&root));
    fs::write(root.join("longhand.toml"), &manifest).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    let view = open(&workspace, cx);
    let cover = setting("export.cover");
    let choose = |file: &Path, cx: &mut VisualTestContext| {
        view.update_in(cx, |v, w, cx| v.activate(cover, w, cx));
        assert!(cx.did_prompt_for_paths());
        cx.simulate_path_prompt_response(|_| Some(vec![file.to_owned()]));
        cx.run_until_parked();
        view.read_with(cx, |v, _| assert_eq!(v.error(cover.key), None));
    };
    choose(&external, cx);
    let copy = root.join("research/art-2.png");
    assert_eq!(fs::read(&copy).unwrap(), fs::read(external).unwrap());
    assert_eq!(fs::read_to_string(root.join("research/art.png")).unwrap(), "Already here");
    choose(&copy, cx);
    assert!(!root.join("research/art-2-2.png").exists());
    let text = manifest_text(&root);
    assert!(text.contains("# keep this") && text.contains("# pen name") && text.contains("research/art-2.png"), "{text}");
    write(&view, cover.key, None, cx);
    assert!(copy.is_file());
    assert_eq!(manifest_text(&root), manifest);
}

#[gpui::test]
fn numbering_scope_is_undoable(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    let view = open(&ws, cx);
    let key = "manuscript.numbering_scope";
    assert_eq!(view.read_with(cx, |view, cx| view.value(setting(key), cx)), Some("whole_manuscript".into()));
    write(&view, key, Some("direct_parent".into()), cx);
    assert!(manifest_text(&root).contains("numbering_scope = \"direct_parent\""));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.dispatch_action(crate::workspace::binder_undo::UndoBinder);
    cx.run_until_parked();
    assert!(!manifest_text(&root).contains("numbering_scope"));
}

#[gpui::test]
fn stage_round_trips_and_conflicts_keep_the_external_value(cx: &mut TestAppContext) {
    use longhand_core::levels::Stage;
    let (_dir, root, ws, cx) = setup_with_root(cx);
    let view = open(&ws, cx);
    let path = root.join("longhand.toml");
    assert!(!manifest_text(&root).contains("stage ="));
    for stage in Stage::ALL.into_iter().chain([Stage::Draft]) {
        write(&view, "manuscript.stage", Some(stage.key().into()), cx);
        assert_eq!(longhand_core::Project::open(&root).unwrap().effective_stage(None), stage);
    }
    let text = manifest_text(&root).replace("stage = \"draft\"", "stage = \"editing\"");
    fs::write(&path, &text).unwrap();
    view.update(cx, |view, cx| view.write(setting("manuscript.stage"), Some("plan".into()), cx));
    assert!(view.read_with(cx, |view, _| view.error("manuscript.stage").is_some()));
    assert_eq!(manifest_text(&root), text);
    ws.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, cx| view.value(setting("manuscript.stage"), cx)), Some("editing".into()));
    view.update(cx, |view, cx| view.reset(setting("manuscript.stage"), cx));
    assert!(!manifest_text(&root).contains("stage ="));
    assert_eq!(longhand_core::Project::open(&root).unwrap().effective_stage(None), Stage::Draft);
}
