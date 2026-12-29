//! Adding research (files and images) and the Large files actions.

use std::fs;
use std::path::Path;

use gpui::{AppContext as _, TestAppContext};
use longhand_core::research::{Convert, Downscale, Format, ImageSettings};

use super::{head_summary, setup};
use crate::config::Config;
use crate::large_files::LargeFileAction;
use crate::research_dialog::ResearchDialog;

fn write_png(path: &Path, width: u32, height: u32) {
    let image = image::RgbImage::from_fn(width, height, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, 90]));
    image.save(path).unwrap();
}

#[gpui::test]
fn other_files_are_copied_and_committed(cx: &mut TestAppContext) {
    let (dir, root, workspace, cx) = setup(cx);
    let source = dir.path().join("notes.pdf");
    fs::write(&source, "%PDF-1.4 notes").unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.add_research(vec![source.clone()], window, cx));
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(root.join("research/notes.pdf")).unwrap(), "%PDF-1.4 notes");
    assert!(source.exists(), "copied, never moved");
    assert_eq!(head_summary(&root), "Added notes.pdf to research");
}

#[gpui::test]
fn images_follow_settings_that_answer_both_questions(cx: &mut TestAppContext) {
    let (dir, root, workspace, cx) = setup(cx);
    cx.update(|_, cx| {
        cx.global_mut::<Config>().images =
            ImageSettings { convert: Convert::Webp, downscale: Downscale::Max(100), quality: 80 };
    });
    let source = dir.path().join("map.png");
    write_png(&source, 400, 200);
    workspace.update_in(cx, |ws, window, cx| ws.add_research(vec![source.clone()], window, cx));
    cx.run_until_parked();
    let added = root.join("research/map.webp");
    assert!(added.exists(), "converted to WebP without asking");
    let (w, h) = image::image_dimensions(&added).unwrap();
    assert_eq!((w, h), (100, 50));
    assert!(source.exists());
}

#[gpui::test]
fn the_image_dialog_converts_with_its_choices(cx: &mut TestAppContext) {
    let (dir, _root, _workspace, cx) = setup(cx);
    let source = dir.path().join("photo.png");
    write_png(&source, 3000, 1500);
    let dialog = cx.update(|_, cx| cx.new(|cx| ResearchDialog::new(vec![source.clone()], &ImageSettings::default(), false, cx)));
    cx.run_until_parked();
    let answer = dialog.read_with(cx, |d, _| d.result());
    assert_eq!(answer.choice.format, Format::Keep);
    assert_eq!(answer.choice.max_edge, None);
    let converted = answer.images.first().unwrap().1.as_ref().unwrap();
    assert_eq!((converted.width, converted.height), (3000, 1500));
}

#[gpui::test]
fn large_files_can_be_committed_anyway_or_left_out(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let versioning = longhand_core::manifest::Versioning { max_file_mb: 0.001, ..Default::default() };
    workspace.update(cx, |ws, _| ws.project.set_versioning(versioning).unwrap());
    fs::create_dir_all(root.join("research")).unwrap();
    fs::write(root.join("research/big.bin"), vec![1u8; 4096]).unwrap();
    fs::write(root.join("research/huge.bin"), vec![2u8; 8192]).unwrap();
    workspace.update(cx, |ws, cx| ws.commit_blocking(None, cx));
    let held: Vec<String> = workspace.read_with(cx, |ws, _| ws.held_back().iter().map(|h| h.path.clone()).collect());
    assert_eq!(held, ["research/huge.bin", "research/big.bin"], "largest first");

    workspace.update_in(cx, |ws, window, cx| ws.large_file_action("research/big.bin", LargeFileAction::CommitAnyway, window, cx));
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, _| ws.versioning().allow_large.contains(&"research/big.bin".to_owned())));
    workspace.update_in(cx, |ws, window, cx| ws.large_file_action("research/huge.bin", LargeFileAction::LeaveOut, window, cx));
    cx.run_until_parked();
    assert!(fs::read_to_string(root.join(".gitignore")).unwrap().contains("/research/huge.bin"));
    assert!(workspace.read_with(cx, |ws, _| ws.held_back().is_empty()));
    assert!(root.join("research/huge.bin").exists(), "left in the folder");
    let repo = gix::open(&root).unwrap();
    let tree = repo.head_commit().unwrap().tree().unwrap();
    assert!(tree.lookup_entry_by_path("research/big.bin").unwrap().is_some());
    assert!(tree.lookup_entry_by_path("research/huge.bin").unwrap().is_none());
}

#[gpui::test]
fn shrinking_the_cover_keeps_it_the_cover(cx: &mut TestAppContext) {
    super::init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = longhand_core::Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let (workspace, cx) = super::open_with_root(cx, &root, crate::ui_state::UiStateStore::none());
    fs::create_dir_all(root.join("research")).unwrap();
    write_png(&root.join("research/cover.png"), 400, 600);
    write_png(&root.join("research/map.png"), 400, 200);
    let manifest = root.join("longhand.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(&manifest, format!("# My novel\n{text}\n[export]\ncover = \"./research/cover.png\"\n")).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();

    let cover = |ws: &crate::workspace::Workspace| ws.project.manifest.export.cover.clone().unwrap();
    for (path, expected) in [
        ("research/map.png", "./research/cover.png"),
        ("research/cover.png", "research/cover.webp"),
    ] {
        workspace.update_in(cx, |ws, window, cx| ws.large_file_action(path, LargeFileAction::Shrink, window, cx));
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(!root.join(path).exists(), "{path} was converted");
        assert_eq!(workspace.read_with(cx, |ws, _| cover(ws)), expected);
    }
    assert!(root.join("research/cover.webp").exists());
    let text = fs::read_to_string(&manifest).unwrap();
    assert!(text.contains("cover = \"research/cover.webp\""), "{text}");
    assert!(text.starts_with("# My novel\n"), "the rest of the file is kept: {text}");
}

fn details(ws: &super::Workspace, cx: &gpui::App) -> (String, String, String) {
    let Some(super::super::Doc::Research(view)) = ws.pane.open.as_ref().map(|o| &o.doc) else { panic!("research") };
    let (size, cover, coverage) = view.read(cx).details();
    (size.to_owned(), cover.to_owned(), coverage.to_owned())
}

#[gpui::test]
fn research_filters_opens_beside_the_draft_and_refreshes_after_a_move(cx: &mut TestAppContext) {
    use crate::binder::BinderRef;
    let (_dir, root, workspace, cx) = setup(cx);
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(900.)));
    let labels = |cx: &mut gpui::VisualTestContext| workspace.read_with(cx, |ws, cx| {
        let tree = ws.binder.read(cx);
        (0..).map_while(|i| tree.entry(i).map(|e| e.item().label.to_string())).collect::<Vec<_>>()
    });
    assert!(!labels(cx).iter().any(|name| name == "Research"));
    let folder = "research/Coast/Ports";
    let file = "research/Coast/Ports/map.png";
    fs::create_dir_all(root.join(folder)).unwrap();
    write_png(&root.join(file), 400, 235);
    fs::write(root.join(folder).join("Guide.xyz"), [0, 255, 1]).unwrap();
    let original = fs::read(root.join(file)).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.simulate_keystrokes("ctrl-1 ctrl-f");
    cx.simulate_input("Coast");
    cx.run_until_parked();
    assert_eq!(labels(cx), ["Research", "Coast", "Ports", "Guide.xyz", "map.png"]);
    cx.simulate_keystrokes("escape ctrl-f");
    cx.simulate_input("map.png");
    cx.run_until_parked();
    assert_eq!(labels(cx), ["Research", "Coast", "Ports", "map.png"]);
    cx.simulate_keystrokes("escape");
    workspace.update_in(cx, |ws, window, cx| {
        ws.write_novel_setting("export.cover", Some(&toml::Value::String(format!("./{file}"))), cx).unwrap();
        ws.open_to_side(BinderRef::Research(file.into()), window, cx);
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("research-image").is_some());
    workspace.read_with(cx, |ws, cx| {
        assert!(matches!(ws.beside.as_ref().unwrap().target(), Some(BinderRef::Scene(_))));
        let (size, cover, status) = details(ws, cx);
        assert!(size.contains("400 × 235"), "{size}");
        assert_eq!(cover, "Project cover");
        let row = BinderRef::Research(file.to_owned()).id();
        assert_eq!(ws.research_labels()[&row].as_str(), "cover");
        assert!(status.contains("can recover"), "{status}");
        assert_eq!(ws.history_doc().unwrap().path, file);
    });
    assert_eq!(fs::read(root.join(file)).unwrap(), original);
    fs::rename(root.join(folder), root.join("research/Charts")).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| {
        assert!(!ws.exists(&BinderRef::Research(file.into())));
        assert_eq!(ws.research_labels()[&crate::binder::RESEARCH.id()].as_str(), "missing cover");
        assert!(ws.exists(&BinderRef::Research("research/Charts/map.png".into())));
        assert!(ws.open_scene_id().is_some());
    });
    assert_eq!(fs::read(root.join("research/Charts/Guide.xyz")).unwrap(), [0, 255, 1]);
}

#[gpui::test]
fn adding_to_the_selected_folder_keeps_both_images_and_reports_snapshot_omissions(cx: &mut TestAppContext) {
    use crate::binder::BinderRef;
    super::init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = longhand_core::Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let (workspace, cx) = super::open_with_root(cx, &root, crate::ui_state::UiStateStore::none());
    let folder = "research/Atlas";
    fs::create_dir_all(root.join(folder)).unwrap();
    let source = dir.path().join("map.png");
    write_png(&source, 30, 15);
    fs::write(root.join(folder).join("map.webp"), b"original").unwrap();
    cx.update(|_, cx| {
        cx.global_mut::<Config>().images =
            ImageSettings { convert: Convert::Webp, downscale: Downscale::Keep, quality: 80 };
    });
    workspace.update_in(cx, |ws, window, cx| {
        ws.refresh_from_disk(window, cx);
        ws.select_in_binder(&BinderRef::ResearchFolder(folder.into()), cx);
    });
    cx.dispatch_action(super::super::research::AddFiles);
    cx.run_until_parked();
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(move |_| Some(vec![source]));
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(image::image_dimensions(root.join(folder).join("map-2.webp")).unwrap(), (30, 15));
    assert_eq!(fs::read(root.join(folder).join("map.webp")).unwrap(), b"original");
    let pdf = "research/Atlas/large.pdf";
    fs::write(root.join(pdf), vec![0; 6000]).unwrap();
    workspace.update_in(cx, |ws, window, cx| {
        ws.project.set_versioning(longhand_core::manifest::Versioning { max_file_mb: 0.002, ..Default::default() }).unwrap();
        ws.refresh_from_disk(window, cx);
        ws.open_item(BinderRef::Research(pdf.into()), true, window, cx);
    });
    cx.run_until_parked();
    assert!(workspace.read_with(cx, details).2.contains("Held back"));
    assert!(cx.debug_bounds("research-image").is_none());
    longhand_core::vcs::ignore_file(&root, pdf).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    assert!(workspace.read_with(cx, details).2.contains("Excluded"));
    assert_eq!(fs::read(root.join(pdf)).unwrap(), vec![0; 6000]);
}

#[gpui::test]
fn research_pages_and_note_files_use_their_own_editors(cx: &mut TestAppContext) {
    use crate::binder::BinderRef;
    use crate::workspace::Doc;
    super::init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = longhand_core::Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let (workspace, cx) = super::open_with_root(cx, &root, crate::ui_state::UiStateStore::none());
    fs::write(root.join("notes/audio.ogg"), "bytes").unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.dispatch_action(crate::workspace::notes::NewResearchPage);
    cx.run_until_parked();
    cx.simulate_input("Interview");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(workspace.read_with(cx, |ws, _| ws.pane.target().unwrap().id().to_string()), "research-page:Interview.md");
    cx.simulate_input("A question");
    cx.executor().advance_clock(crate::workspace::AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(root.join("research/Interview.md")).unwrap(), "A question");
    workspace.update_in(cx, |ws, window, cx| ws.open_item(BinderRef::Research("notes/audio.ogg".into()), true, window, cx));
    cx.run_until_parked();
    assert_eq!(workspace.read_with(cx, |ws, _| ws.pane.target().unwrap().id().to_string()), "note-file:audio.ogg");
    workspace.read_with(cx, |ws, _| {
        assert!(matches!(ws.pane.open.as_ref().map(|open| &open.doc), Some(Doc::Research(_))));
    });
}

#[gpui::test]
fn removing_a_reference_folder_rechecks_hidden_files_before_deleting(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = super::setup_with_root(cx);
    let folder = "research/Interview";
    fs::create_dir_all(root.join(folder)).unwrap();
    let recording = root.join(folder).join("recording.ogg");
    fs::write(&recording, "keep").unwrap();
    fs::write(root.join(".gitignore"), "*.private\n").unwrap();
    workspace.update_in(cx, |ws, window, cx| {
        ws.project.enable_item_links().unwrap();
        ws.refresh_from_disk(window, cx);
        ws.ask_to_remove_research(folder.into(), true, window, cx);
    });
    cx.run_until_parked();
    let hidden = root.join(folder).join(".new.private");
    fs::write(&hidden, "secret").unwrap();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(&hidden).unwrap(), "secret");
    assert_eq!(fs::read_to_string(&recording).unwrap(), "keep");
    fs::remove_file(hidden).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.ask_to_remove_research(folder.into(), true, window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!root.join(folder).exists());
}

#[gpui::test]
fn image_details_from_keyboard_and_pointer_and_folder_navigation(cx: &mut TestAppContext) {
    use longhand_core::items::{ItemPath, records::Index};
    use longhand_core::research::visual::{Album, Kind};
    let (_dir, root, workspace, cx) = super::setup_with_root(cx);
    fs::create_dir_all(root.join("notes")).unwrap();
    let path = "notes/a.png";
    write_png(&root.join(path), 2400, 300);
    write_png(&root.join("notes/b.png"), 40, 20);
    workspace.update_in(cx, |ws, window, cx| {
        ws.project.enable_item_links().unwrap();
        ws.refresh_from_disk(window, cx);
        ws.open_research(path.into(), true, window, cx);
    });
    cx.run_until_parked();
    let center = cx.debug_bounds("research-image").unwrap().center();
    cx.simulate_click(center, gpui::Modifiers::none());
    cx.simulate_keystrokes("1 right p enter");
    cx.simulate_input("Ferry stop");
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    let index = Index::read(&root).unwrap();
    let id = index.find(&ItemPath::parse(path).unwrap()).unwrap();
    let album = Album::read(&index, id).unwrap();
    assert_eq!(album.details.len(), 1);
    let pin = &album.details[0];
    assert_eq!(pin.text, "Ferry stop");
    assert_eq!(pin.kind, Kind::Pin);
    assert!(pin.start.x > 0.5);
    cx.simulate_keystrokes("r");
    cx.run_until_parked();
    cx.simulate_keystrokes("v");
    cx.simulate_input("Dock");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let album = Album::read(&Index::read(&root).unwrap(), id).unwrap();
    assert_eq!(album.details[1].camera.turns, 1);
    cx.simulate_keystrokes("g");
    cx.run_until_parked();
    assert!(cx.debug_bounds("image-gallery").is_some());
    cx.simulate_keystrokes("right enter");
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| {
        assert!(details(ws, cx).0.contains("40 × 20"));
        assert!(ws.current_view_states(cx).contains_key(&format!("picture-{id}")));
    });
}

#[gpui::test]
fn crop_refreshes_the_other_pane_and_notes_images_follow_disk_changes(cx: &mut TestAppContext) {
    use crate::binder::BinderRef;
    use longhand_core::note::NotePath;

    let (_dir, root, workspace, cx) = super::setup_with_root(cx);
    fs::create_dir_all(root.join("notes")).unwrap();
    let image = "notes/map.png";
    let note = root.join("notes/page.md");
    write_png(&root.join(image), 400, 300);
    fs::write(&note, "Before").unwrap();
    workspace.update_in(cx, |ws, window, cx| {
        ws.project.enable_item_links().unwrap();
        ws.refresh_from_disk(window, cx);
        ws.open_note(NotePath::new("page.md").unwrap(), true, window, cx);
        ws.open_to_side(BinderRef::Research(image.into()), window, cx);
    });
    cx.run_until_parked();
    let center = cx.debug_bounds("research-image").unwrap().center();
    cx.simulate_click(center, gpui::Modifiers::none());
    cx.simulate_keystrokes("1 b enter right down enter");
    cx.simulate_input("Dock");
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    fs::write(&note, "Updated externally").unwrap();
    cx.simulate_keystrokes("c");
    cx.run_until_parked();
    assert!(root.join("notes/map-crop.png").exists());
    workspace.read_with(cx, |ws, cx| {
        let other = ws.beside.as_ref().unwrap().open.as_ref().unwrap();
        assert_eq!(other.prose(cx).unwrap().read(cx).text(cx), "Updated externally");
    });
    write_png(&root.join(image), 100, 80);
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    workspace.read_with(cx, |ws, cx| assert!(details(ws, cx).0.contains("100 × 80")));
}

mod actions;
mod pdf;

#[cfg(target_os = "linux")]
#[gpui::test]
fn recording_preview_marks_and_offline_edits(cx: &mut TestAppContext) {
    use longhand_core::items::{ItemPath, records::Index};
    use longhand_core::research::media::Marks;
    let (_dir, root, workspace, cx) = super::setup_with_root(cx);
    let path = "research/interview.ogg";
    fs::write(root.join(path), "interview").unwrap();
    let view = workspace.update_in(cx, |ws, window, cx| {
        ws.project.enable_item_links().unwrap();
        ws.refresh_from_disk(window, cx);
        ws.open_research(path.into(), false, window, cx);
        ws.focus_open(window,cx);
        let Some(super::super::Doc::Research(view)) = ws.pane.open.as_ref().map(|o| &o.doc) else {panic!("recording")};
        view.clone()
    });
    view.update(cx,|v,cx|v.fixture_clock(3456,cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("a");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    assert!(cx.update(gpui_kit::component::WindowExt::has_active_dialog));
    cx.simulate_input("The boat is Linnet");
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    let index=Index::read(&root).unwrap();
    let id=index.find(&ItemPath::parse(path).unwrap()).unwrap();
    let marks=Marks::read(&index,id).unwrap();
    assert_eq!(marks.observations.len(),1);
    assert_eq!(marks.observations[0].start_ms,3456);
    assert_eq!(marks.observations[0].text,"The boat is Linnet");
    drop(view);
    fs::remove_file(root.join(path)).unwrap();
    workspace.update_in(cx,|ws,window,cx|{
        ws.close_open(cx);
        ws.refresh_from_disk(window,cx);
        ws.open_research(path.into(),false,window,cx);
        ws.focus_open(window,cx);
    });
    cx.run_until_parked();
    let button=cx.debug_bounds("recording-find").unwrap();
    cx.simulate_click(button.center(),gpui::Modifiers::none());
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let more=cx.debug_bounds("recording-m").unwrap();
    cx.simulate_click(more.center(),gpui::Modifiers::none());
    cx.simulate_input("Edit observation");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_input("Earlier version");
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    let updated=Marks::read(&Index::read(&root).unwrap(),id).unwrap();
    assert_eq!(updated.observations[0].text,"Earlier version");
    assert_eq!(updated.observations[0].start_ms,3456);
    assert_eq!(updated.observations[0].digest,marks.observations[0].digest);
}

#[cfg(target_os = "linux")]
#[gpui::test]
fn recording_from_draft_preserves_selection(cx: &mut TestAppContext) {
    use crate::binder::BinderRef;
    use longhand_core::Slug;
    let (_dir, root, workspace, cx) = super::setup_with_root(cx);
    let path = "notes/interview.ogg";
    fs::write(root.join(path), "interview").unwrap();
    let view = workspace.update_in(cx, |ws, window, cx| {
        ws.project.enable_item_links().unwrap();
        ws.refresh_from_disk(window, cx);
        ws.open_research(path.into(), false, window, cx);
        let Some(super::super::Doc::Research(view)) = ws.pane.open.as_ref().map(|o| &o.doc) else {
            panic!("recording")
        };
        let view = view.clone();
        ws.open_to_side(BinderRef::Scene(Slug::new("untitled-scene").unwrap()), window, cx);
        ws.focus_open(window, cx);
        view
    });
    cx.run_until_parked();
    cx.simulate_input("Linnet");
    cx.simulate_keystrokes("shift-left shift-left");
    let editor = workspace.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap());
    assert_eq!(editor.read_with(cx, |e, cx| e.selection(cx)), 4..6);
    view.update(cx, |v, cx| v.fixture_clock(3456, cx));
    cx.update(|window, cx| {
        let action = cx.build_action("workspace::RecordingObservation", None).unwrap();
        window.dispatch_action(action, cx);
    });
    cx.run_until_parked();
    assert!(cx.update(gpui_kit::component::WindowExt::has_active_dialog));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(editor.read_with(cx, |e, cx| e.selection(cx)), 4..6);
    cx.simulate_input("a");
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), "Linna");
}

#[gpui::test]
fn file_notes_leave_the_original_alone(cx: &mut TestAppContext) {
    use longhand_core::items::{ItemPath, records::Index};
    let (_dir, root, workspace, cx) = super::setup_with_root(cx);
    let path = "research/Survey.bin";
    fs::create_dir_all(root.join("research")).unwrap();
    fs::write(root.join(path), b"original").unwrap();
    workspace.update_in(cx, |ws, window, cx| {
        ws.refresh_from_disk(window, cx);
        ws.open_research(path.into(), true, window, cx);
    });
    cx.run_until_parked();
    let card = cx.debug_bounds("source-card").unwrap();
    let pane = cx.debug_bounds("research-view").unwrap();
    assert!((card.center() - pane.center()).magnitude() <= 1.);
    assert!(card.size.height < pane.size.height);
    let button = cx.debug_bounds("edit-file-notes").unwrap();
    cx.simulate_click(button.center(), gpui::Modifiers::none());
    cx.simulate_input("Check the survey date");
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    let index = Index::read(&root).unwrap();
    let id = index.find(&ItemPath::parse(path).unwrap()).unwrap();
    assert_eq!(index.file_notes(id).unwrap(), "Check the survey date");
    assert!(cx.debug_bounds("source-card").unwrap().size.height > card.size.height);
    assert_eq!(fs::read(root.join(path)).unwrap(), b"original");
}
