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
    assert_eq!(answer.choice.format, Format::Webp, "WebP is the default");
    assert_eq!(answer.choice.max_edge, Some(1920), "1920 px is the default");
    let converted = answer.images[0].1.clone().expect("converted in the background");
    assert_eq!((converted.width, converted.height), (1920, 960));
    assert_eq!(converted.extension, "webp");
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
