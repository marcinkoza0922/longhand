//! Export from the workspace: the Export dialog's options from config and
//! the project, a Markdown export end to end, errors in the status bar,
//! the project archive.

use std::fs;
use std::path::{Path, PathBuf};

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::export::{Format, ManuscriptFont, PageSize};
use longhand_core::scene::DocumentStatus;

use super::setup_with_root;
use crate::config::{Config, ConfigDir, ExportConfig, FontConfig, PageConfig};
use crate::export::ExportDialog;
use crate::workspace::Workspace;

/// Open the Export dialog with its key, and return it.
fn open_dialog(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Entity<ExportDialog> {
    cx.simulate_keystrokes("ctrl-shift-x");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| ws.export_dialog.as_ref().and_then(|d| d.upgrade()).expect("the dialog is open"))
}

#[gpui::test]
fn contact_settings_opens_from_the_keyboard_without_exporting(cx: &mut TestAppContext) {
    use gpui::{Modifiers, px, size};

    for key in ["enter", "space"] {
        let (_dir, _root, workspace, cx) = setup_with_root(cx);
        cx.simulate_resize(size(px(1280.), px(820.)));
        let _dialog = open_dialog(&workspace, cx);
        let contact = cx.debug_bounds("export-contact").unwrap();
        cx.simulate_click(contact.center(), Modifiers::none());
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
        assert!(!cx.did_prompt_for_new_path(), "{key} should leave Export");
        cx.update(|window, cx| {
            let ws = workspace.read(cx);
            let (view, _) = ws.settings.as_ref().expect("Settings");
            assert_eq!(view.read(cx).query(), "export.contact");
            assert!(view.read(cx).search_focus(cx).is_focused(window));
        });
    }
}

/// Press Enter in the dialog, then answer the save dialog with `name` in
/// the folder it opened in; returns that folder.
fn export_as(name: &str, cx: &mut VisualTestContext) -> PathBuf {
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.did_prompt_for_new_path(), "Export asks for the file");
    let mut folder = None;
    cx.simulate_new_path_selection(|dir| {
        folder = Some(dir.to_path_buf());
        Some(dir.join(name))
    });
    cx.run_until_parked();
    folder.unwrap()
}

fn notice(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<String> {
    workspace.read_with(cx, |ws, _| ws.notice.as_ref().map(|n| n.to_string()))
}

fn info(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<(String, Option<String>)> {
    workspace.read_with(cx, |ws, _| ws.info.as_ref().map(|(m, d)| (m.to_string(), d.as_ref().map(|d| d.to_string()))))
}

#[gpui::test]
fn export_shows_options_and_count_conventions_before_scrolling(cx: &mut TestAppContext) {
    use gpui::{px, size};

    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1024.), px(690.)));
    cx.simulate_input("The ship came in.");
    let _dialog = open_dialog(&workspace, cx);
    let options = cx.debug_bounds("export-options-title").unwrap();
    let summary = cx.debug_bounds("export-summary").unwrap();
    let convention = cx.debug_bounds("export-count-note").unwrap();
    assert!(options.top() < px(400.) && options.right() < summary.left(), "{options:?}");
    assert!(convention.top() > summary.top() && convention.bottom() < px(470.), "{convention:?}");
}

#[gpui::test]
fn the_dialog_starts_from_config_and_the_project(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    cx.update(|_, cx| {
        cx.global_mut::<Config>().export = ExportConfig {
            legal_name: "Margaret Hale".into(),
            contact: vec!["1 Quay Street".into(), "mh@example.com".into()],
            page: Some(PageConfig::A4),
            font: FontConfig::Courier,
        };
    });
    workspace.update(cx, |ws, _| {
        ws.project.manifest.export.include = Some(DocumentStatus::Revised);
        ws.project.manifest.export.cover = Some("research/cover.png".into());
    });
    let dialog = open_dialog(&workspace, cx);
    dialog.read_with(cx, |dialog, cx| {
        let request = dialog.request(cx);
        assert_eq!(request.format, Format::Docx, "the first format, at first");
        assert_eq!(request.min_status, Some(DocumentStatus::Revised), "the project's [export] include");
        assert_eq!(request.manuscript.contact.legal_name, "Margaret Hale");
        assert_eq!(request.manuscript.contact.lines, ["1 Quay Street", "mh@example.com"]);
        assert_eq!(request.manuscript.page, PageSize::A4);
        assert_eq!(request.manuscript.font, ManuscriptFont::Courier);
        assert_eq!(request.cover, Some(root.join("research/cover.png")));
        // The new project's one scene is a draft: nothing is revised yet.
        assert_eq!(dialog.summary(cx), "0 chapters, 0 scenes, 0 words");
        assert!(dialog.config_changes(cx).is_empty(), "nothing to save until something changes");
    });
}

#[gpui::test]
fn exporting_at_draft_and_complete_preserves_status_without_feedback(cx: &mut TestAppContext) {
    use longhand_core::{Project, Slug, levels::Stage};
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let scene = Slug::new("untitled-scene").unwrap();
    let status = Project::open(&root).unwrap().document(&scene).unwrap().meta().status;
    cx.simulate_input("The ship came in.");
    for stage in [Stage::Draft, Stage::Complete] {
        if stage == Stage::Complete {
            let mut project = Project::open(&root).unwrap();
            let manifest = fs::read_to_string(root.join("longhand.toml")).unwrap();
            let text = longhand_core::manifest::set_key(&manifest, "manuscript.stage", Some(&stage.key().into())).unwrap();
            project.write_manifest_text(&text).unwrap();
            workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
            cx.run_until_parked();
        }
        let dialog = open_dialog(&workspace, cx);
        dialog.update(cx, |dialog, cx| dialog.set_format(Format::Markdown, cx));
        let folder = export_as(stage.key(), cx);
        let text = fs::read_to_string(folder.join(format!("{}.md", stage.key()))).unwrap();
        assert!(text.contains("The ship came in."));
        let project = Project::open(&root).unwrap();
        assert_eq!(project.effective_stage(None), stage);
        assert_eq!(project.document(&scene).unwrap().meta().status, status);
        assert!(project.review(None).0.is_empty());
    }
}

#[gpui::test]
fn markdown_exports_to_the_projects_exports_folder(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let config = tempfile::tempdir().unwrap();
    cx.update(|_, cx| cx.set_global(ConfigDir(Some(config.path().to_path_buf()))));
    cx.simulate_input("The ship came in.");
    let dialog = open_dialog(&workspace, cx);
    dialog.update_in(cx, |dialog, window, cx| {
        dialog.set_format(Format::Markdown, cx);
        dialog.set_contact("Margaret Hale", "1 Quay Street\n\nmh@example.com\n", window, cx);
    });
    dialog.read_with(cx, |dialog, cx| assert_eq!(dialog.summary(cx), "1 chapter, 1 scene, 4 words"));

    let folder = export_as("Novel", cx);
    assert_eq!(folder, root.join("exports"), "the project's exports/, at first");
    let file = root.join("exports/Novel.md");
    let text = fs::read_to_string(&file).expect("exported, with the extension added");
    assert!(text.contains("title: \"Novel\"") && text.contains("The ship came in."), "{text}");
    assert!(fs::read_to_string(root.join(".gitignore")).unwrap().lines().any(|l| l == "exports/"));
    assert_eq!(notice(&workspace, cx), None);
    assert_eq!(info(&workspace, cx), Some(("Exported 4 words to Novel.md".into(), Some(file.display().to_string()))));

    // The contact block was saved in config.toml, for every project.
    let saved = fs::read_to_string(config.path().join("config.toml")).unwrap();
    assert!(saved.contains("legal_name = \"Margaret Hale\""), "{saved}");
    assert!(saved.contains("contact = [\"1 Quay Street\", \"mh@example.com\"]"), "{saved}");
    cx.update(|_, cx| assert_eq!(cx.global::<Config>().export.legal_name, "Margaret Hale"));

    // The format and the folder are remembered.
    workspace.read_with(cx, |ws, _| {
        assert_eq!(ws.export_state.format.as_deref(), Some("md"));
        assert_eq!(ws.export_state.folder.as_deref(), Some(root.join("exports").as_path()));
    });
    let dialog = open_dialog(&workspace, cx);
    dialog.read_with(cx, |dialog, cx| assert_eq!(dialog.request(cx).format, Format::Markdown));
}

#[gpui::test]
fn conflict_stops_manuscript_and_archive_before_the_dialog(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    cx.simulate_input("My edit.");
    fs::write(root.join(super::SCENE), "<body><p>Another edit.</p></body>").unwrap();
    cx.simulate_keystrokes("ctrl-shift-x");
    cx.run_until_parked();
    assert!(notice(&workspace, cx).unwrap().starts_with("Export stopped"));
    workspace.read_with(cx, |ws, _| assert!(ws.export_dialog.is_none()));
    cx.dispatch_action(crate::export::ExportArchive);
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| assert!(ws.archive_dialog.is_none()));
    assert_eq!(super::editor_text(&workspace, cx), "My edit.");
}

#[gpui::test]
fn rechecks_edits_before_overwriting_a_file(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let file = root.join("Sent.docx");
    fs::write(&file, "Previous draft").unwrap();
    open_dialog(&workspace, cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.did_prompt_for_new_path());
    cx.simulate_input("New text.");
    fs::write(root.join(super::SCENE), "<body><p>External edit.</p></body>").unwrap();
    cx.simulate_new_path_selection(|_| Some(file.clone()));
    cx.run_until_parked();
    assert!(notice(&workspace, cx).unwrap().starts_with("Export stopped"));
    assert_eq!(fs::read_to_string(&file).unwrap(), "Previous draft");
    let archive = root.join("Draft.longhand.zip");
    workspace.update(cx, |ws, cx| ws.archive_to(archive.clone(), false, false, cx));
    cx.run_until_parked();
    assert!(!archive.exists());
}

#[gpui::test]
fn a_failed_export_is_reported_and_writes_nothing(cx: &mut TestAppContext) {
    let (dir, _root, workspace, cx) = setup_with_root(cx);
    // A folder that can't be made: its parent is a file.
    let blocker = dir.path().join("not-a-folder");
    fs::write(&blocker, "").unwrap();
    let dialog = open_dialog(&workspace, cx);
    dialog.update(cx, |dialog, cx| dialog.set_format(Format::Markdown, cx));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_new_path_selection(|_| Some(blocker.join("Novel.md")));
    cx.run_until_parked();
    let notice = notice(&workspace, cx).expect("the error is in the status bar");
    assert!(notice.starts_with("Couldn't export Novel.md: "), "{notice}");
    assert_eq!(info(&workspace, cx), None, "the “Exporting…” report is replaced");
}

#[gpui::test]
fn adding_the_extension_never_replaces_a_file_without_asking(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let file = root.join("exports/Novel.md");
    fs::create_dir_all(root.join("exports")).unwrap();
    fs::write(&file, "An editor's comments.").unwrap();
    let export = |name: &str, cx: &mut VisualTestContext| {
        let dialog = open_dialog(&workspace, cx);
        dialog.update(cx, |dialog, cx| dialog.set_format(Format::Markdown, cx));
        export_as(name, cx);
    };

    export("Novel", cx);
    assert_eq!(fs::read_to_string(&file).unwrap(), "An editor's comments.", "asks first");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(&file).unwrap(), "An editor's comments.", "cancelled");
    assert_eq!(info(&workspace, cx), None);

    export("Novel", cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(fs::read_to_string(&file).unwrap().contains("title: \"Novel\""), "replaced");

    // The save dialog already asked about a name typed in full.
    fs::write(&file, "An editor's comments.").unwrap();
    export("Novel.md", cx);
    assert!(fs::read_to_string(&file).unwrap().contains("title: \"Novel\""), "replaced without asking again");
}

#[gpui::test]
fn a_missing_cover_is_reported(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    workspace.update(cx, |ws, cx| {
        ws.write_novel_setting("export.cover", Some(&"research/cover.jpg".into()), cx).unwrap();
    });
    let dialog = open_dialog(&workspace, cx);
    dialog.update(cx, |dialog, cx| dialog.set_format(Format::Epub, cx));
    export_as("Novel.epub", cx);
    let notice = notice(&workspace, cx).expect("the error is in the status bar");
    assert!(notice.starts_with("Couldn't export Novel.epub: the cover "), "{notice}");
    assert!(!root.join("exports/Novel.epub").exists());
}

#[gpui::test]
fn cancelling_the_save_dialog_exports_nothing(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    open_dialog(&workspace, cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_new_path_selection(|_| None);
    cx.run_until_parked();
    assert_eq!(notice(&workspace, cx), None);
    assert_eq!(info(&workspace, cx), None);
    assert_eq!(fs::read_dir(root.join("exports")).unwrap().count(), 0);
}

#[gpui::test]
fn f1_in_the_dialog_opens_its_section(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup_with_root(cx);
    open_dialog(&workspace, cx);
    cx.simulate_keystrokes("f1");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| match &ws.pane.open.as_ref().unwrap().doc {
        crate::workspace::Doc::Manual(view) => assert_eq!(view.read(cx).location(), "export.md#the-export-dialog"),
        _ => panic!("the manual isn't open"),
    });
}

#[gpui::test]
fn the_project_archive_asks_for_its_file(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    workspace.update_in(cx, |_, window, cx| window.dispatch_action(Box::new(crate::export::ExportArchive), cx));
    cx.run_until_parked();
    let dialog = workspace.read_with(cx, |ws, _| ws.archive_dialog.as_ref().and_then(|d| d.upgrade()).unwrap());
    dialog.update(cx, |dialog, cx| {
        assert!(!dialog.include_history, "without the history by default");
        dialog.include_history = true;
        cx.notify();
    });
    let folder = export_as("Novel", cx);
    assert_eq!(folder, root.join("exports"));
    workspace.read_with(cx, |ws, _| assert!(ws.export_state.archive_history, "remembered"));
    let archive = root.join("exports/Novel.longhand.zip");
    assert!(archive.is_file());
    let (message, path) = info(&workspace, cx).unwrap();
    assert!(message.starts_with("Exported the project to Novel.longhand.zip ("), "{message}");
    assert_eq!(path.as_deref().map(Path::new), Some(archive.as_path()));
}

#[gpui::test]
fn epub_follows_cover_changes_even_before_exporting(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup_with_root(cx);
    let dialog = open_dialog(&workspace, cx);
    let path = root.join("picture.png");
    image::RgbImage::new(24, 36).save(&path).unwrap();
    dialog.update(cx, |d, cx| {
        d.set_format(Format::Epub, cx);
        cx.emit(crate::export::ExportEvent::Cover(Some("picture.png".into())));
    });
    cx.run_until_parked();
    assert_eq!(dialog.read_with(cx, |d, cx| d.request(cx).cover), Some(path.clone()));
    assert!(fs::read_to_string(root.join("longhand.toml")).unwrap().contains("picture.png"));
    dialog.update(cx, |_, cx| cx.emit(crate::export::ExportEvent::Cover(None)));
    cx.run_until_parked();
    assert!(dialog.read_with(cx, |d, cx| d.request(cx).cover).is_none());
    assert!(path.is_file());
}

mod submissions;
mod returned;
mod selection;
#[cfg(feature = "pdf")]
mod editions;
