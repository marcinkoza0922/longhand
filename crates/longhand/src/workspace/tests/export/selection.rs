//! Preview and actual export agree on included text, pictures and temporary binder choices.

use gpui::{Modifiers, px, size};
use longhand_core::annotation::{Annotation, Kind};
use longhand_core::vcs::snapshot;
use longhand_core::{Project, Slug};

use super::*;
use crate::ui_state::UiStateStore;
use crate::workspace::tests::{init, open_with_root};

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let point = cx.debug_bounds(selector).unwrap().center();
    cx.simulate_click(point, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn preview_drops_the_warning_when_the_word_limit_cuts_off_a_todo(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path(), "Harbour").unwrap();
    let id = Slug::new("untitled-scene").unwrap();
    let text = format!("{}\n\n{}\n\nTODO.", "one ".repeat(29), "two ".repeat(12));
    p.save_document_prose(&id, &text).unwrap();
    let prose = p.document(&id).unwrap().prose();
    let start = prose.find("TODO").unwrap();
    let mut marks = p.annotations(&id);
    marks.add(Annotation::new(Kind::Todo, "me"), Some(start..start + 4), prose);
    p.set_annotations(&id, marks).unwrap();
    let (ws, cx) = open_with_root(cx, dir.path(), UiStateStore::none());
    let dialog = open_dialog(&ws, cx);
    assert!(cx.debug_bounds("export-draft-marks").is_some());
    dialog.update_in(cx, |d, window, cx| d.limit.update(cx, |s, cx| s.set_value("40", window, cx)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("export-draft-marks").is_none());
    assert_eq!(dialog.update(cx, |d, cx| d.confirmed(cx).unwrap().sample.book.word_count()), 29);
}

#[gpui::test]
fn markdown_writes_only_selected_images_and_preserves_an_existing_destination_on_conflict(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut p = Project::create(root, "Harbour").unwrap();
    fs::create_dir_all(root.join("media")).unwrap();
    for name in ["map.png", "other.png"] {
        image::RgbImage::new(10, 16).save(root.join("media").join(name)).unwrap();
    }
    p.save_document_prose(
        &Slug::new("untitled-scene").unwrap(),
        "Here ![map](media/map.png).\n\nMore words ![other](media/other.png).",
    ).unwrap();
    let (ws, cx) = open_with_root(cx, root, UiStateStore::none());
    for record in [false, true] {
        let dialog = open_dialog(&ws, cx);
        dialog.update_in(cx, |d, window, cx| {
            d.set_format(Format::Markdown, cx);
            d.limit.update(cx, |s, cx| s.set_value("1", window, cx));
            d.record = record;
        });
        cx.run_until_parked();
        let folder = export_as("Reader.md", cx);
        let file = folder.join("Reader.md");
        let map = folder.join("media/map.png");
        if !record {
            assert!(fs::read_to_string(&file).unwrap().contains("media/map.png"));
            assert_eq!(fs::read(&map).unwrap(), fs::read(root.join("media/map.png")).unwrap());
            assert!(!folder.join("media/other.png").exists());
            fs::write(file, "Existing draft").unwrap();
            fs::write(map, "Different image").unwrap();
        } else {
            assert!(notice(&ws, cx).unwrap().contains("media/map.png"));
            assert_eq!(fs::read(file).unwrap(), b"Existing draft");
            assert_eq!(fs::read(map).unwrap(), b"Different image");
            assert!(snapshot::list(root).unwrap().is_empty());
        }
    }
}

#[gpui::test]
fn standard_manuscript_embedding_is_an_independent_preset_choice(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1400.), px(1100.)));
    cx.simulate_input("At sea.");
    let dialog = open_dialog(&ws, cx);
    dialog.update_in(cx, |d, window, cx| {
        d.select_preset(1, window, cx);
        d.record = true;
        assert!(!d.request(cx).manuscript.include_images);
    });
    cx.run_until_parked();
    click(cx, "embed-images");
    dialog.update_in(cx, |d, window, cx| {
        assert!(d.request(cx).manuscript.include_images && d.request(cx).standard());
        d.set_format(Format::Odt, cx);
        d.select_preset(2, window, cx);
        d.set_format(Format::Docx, cx);
        assert!(d.request(cx).manuscript.include_images && d.request(cx).manuscript.draft);
        d.select_preset(1, window, cx);
        assert!(d.request(cx).manuscript.include_images && d.request(cx).standard());
    });
    cx.run_until_parked();
    export_as("Reader.odt", cx);
    let (draft, _) = snapshot::list(&root).unwrap().pop().unwrap();
    assert_eq!(draft.submission.unwrap().include_images, Some(true));
}

#[gpui::test]
fn checking_a_document_beneath_an_unchecked_folder_exports_that_document_alone(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_resize(size(px(1400.), px(960.)));
    cx.simulate_input("Arrival.");
    ws.update(cx, |ws, _| {
        let second = ws.project.append_document(&Slug::new("chapter-1").unwrap(), "Later").unwrap();
        ws.project.save_document_prose(&second, "Leave this out.").unwrap();
    });
    let structure = || fs::read(root.join("manuscript/structure.toml")).unwrap();
    let before = structure();
    cx.dispatch_action(crate::workspace::OpenCollate);
    cx.run_until_parked();
    click(cx, "collate-inc-chapter-1");
    click(cx, "collate-inc-untitled-scene");
    click(cx, "collate-export");
    let dialog = ws.read_with(cx, |ws, _| ws.export_dialog.as_ref().unwrap().upgrade().unwrap());
    dialog.update(cx, |d, cx| d.set_format(Format::Markdown, cx));
    cx.run_until_parked();
    export_as("Selection.md", cx);
    let text = fs::read_to_string(root.join("exports/Selection.md")).unwrap();
    assert!(text.contains("Arrival.") && !text.contains("Leave this out."), "{text}");
    assert_eq!(structure(), before);
}
