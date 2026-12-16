//! A reader copy through both panes, the chooser, History and a failed
//! post-write commit. The saved text and source revision must stay paired.

use gpui::Modifiers;
use longhand_core::vcs::{
    history,
    snapshot::{self, submission},
};

use super::*;
use crate::binder::BinderRef;
use crate::workspace::ShowSnapshots;

#[gpui::test]
fn presets_are_independent_and_an_invalid_cap_blocks_the_chooser(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("A long line.\n\nMore of the draft.");
    let dialog = open_dialog(&ws, cx);
    dialog.update_in(cx, |d, window, cx| {
        d.set_contact("Legal name", "private@example.org", window, cx);
        d.select_preset(1, window, cx);
        assert!(d.request(cx).standard());
        d.set_format(Format::Odt, cx);
        d.limit.update(cx, |s, cx| s.set_value("2", window, cx));
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!cx.did_prompt_for_new_path());
    dialog.update_in(cx, |d, window, cx| {
        d.limit.update(cx, |s, cx| s.set_value("3", window, cx));
        d.select_preset(2, window, cx);
        let beta = d.request(cx);
        assert!(beta.manuscript.draft && beta.limit.is_empty());
        #[cfg(feature = "pdf")]
        assert_eq!(beta.format, Format::Pdf);
        d.set_format(Format::Docx, cx);
        assert_eq!(d.request(cx).manuscript.contact, Default::default());
        d.select_preset(1, window, cx);
        assert_eq!(d.request(cx).format, Format::Odt);
        assert_eq!(d.request(cx).limit, "3");
        assert_eq!(d.request(cx).manuscript.contact.lines, ["private@example.org"]);
    });
    cx.run_until_parked();
    export_as("Sample.odt", cx);
    assert!(root.join("exports/Sample.odt").is_file());
    let dialog = open_dialog(&ws, cx);
    dialog.update_in(cx, |d, window, cx| {
        assert!(d.request(cx).limit.is_empty());
        d.select_preset(1, window, cx);
        assert_eq!(d.request(cx).limit, "3");
        d.select_preset(2, window, cx);
        assert_eq!(d.request(cx).format, Format::Docx);
        assert_eq!(d.request(cx).manuscript.contact, Default::default());
    });
}

#[gpui::test]
fn record_matches_the_file_and_only_the_writer_marks_it_sent(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("One *fine* day.[^a]\n\n*Another long sentence.*\n\n[^a]: Keep me.");
    let dialog = open_dialog(&ws, cx);
    dialog.update_in(cx, |d, window, cx| {
        d.set_contact("Private legal name", "private@example.org", window, cx);
        d.select_preset(1, window, cx);
        d.set_format(Format::Markdown, cx);
        d.limit.update(cx, |s, cx| s.set_value("4", window, cx));
        d.record = true;
    });
    cx.run_until_parked();
    let proof = dialog.update(cx, |d, cx| d.confirmed(cx).unwrap());
    assert_eq!(proof.sample.book.word_count(), 3);
    export_as("Sample", cx);
    let file = fs::read(root.join("exports/Sample.md")).unwrap();
    assert_eq!(file, longhand_core::export::markdown(&proof.sample.book).as_bytes());
    let (draft, available) = snapshot::list(&root).unwrap().pop().unwrap();
    assert!(available);
    let record = submission::load(&root, draft.id).unwrap();
    assert_eq!(record.paragraphs, proof.sample.chapters);
    let summary = draft.submission.as_ref().unwrap();
    assert!(summary.partial && summary.sent_at.is_none());
    assert_eq!(summary.output_blake3, submission::fingerprint(&file));
    let sent = String::from_utf8(file).unwrap();
    assert!(sent.contains("*fine*") && sent.contains("Keep me.") && !sent.contains("Another"));
    let path = format!("submissions/{}.json", draft.id);
    let head = history::head_id(&root).unwrap();
    let committed = history::file_at(&root, &head, &path).unwrap().unwrap();
    let json = String::from_utf8(committed).unwrap();
    assert!(!json.contains("private@example") && !json.contains("Private legal") && !json.contains("Sample.md"));
    assert!(history::file_at(&root, &draft.commit, &path).unwrap().is_none());
    assert!(snapshot::compare(&root, &draft).unwrap().other.is_empty());
    cx.dispatch_action(ShowSnapshots);
    cx.run_until_parked();
    let button = cx.debug_bounds("mark-export-sent").unwrap();
    cx.simulate_click(button.center(), Modifiers::none());
    cx.run_until_parked();
    let after = submission::load(&root, draft.id).unwrap();
    assert!(after.draft.submission.unwrap().sent_at.is_some());
    assert_eq!(after.paragraphs, record.paragraphs);
    assert_eq!(after.draft.commit, draft.commit);
}

#[gpui::test]
fn saves_the_other_pane_then_requires_a_fresh_confirmation(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("First.");
    ws.update_in(cx, |ws, w, cx| {
        let chapter = ws.project.structure.sections[0].id.clone();
        let id = ws.project.create_scene(&chapter, "Beside").unwrap();
        ws.open_to_side(BinderRef::Scene(id), w, cx);
    });
    cx.simulate_input("Second.");
    let dialog = open_dialog(&ws, cx);
    dialog.update(cx, |d, cx| d.set_format(Format::Markdown, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.did_prompt_for_new_path());
    cx.simulate_keystrokes("f6");
    cx.simulate_input("Changed.");
    let path = root.join("exports/Old.md");
    fs::write(&path, "untouched").unwrap();
    cx.simulate_new_path_selection(|_| Some(path.clone()));
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(&path).unwrap(), "untouched");
    dialog.read_with(cx, |d, cx| {
        assert!(d.message.as_deref().unwrap().contains("changed"));
        assert_eq!(d.summary(cx), "1 chapter, 2 scenes, 2 words");
    });
    export_as("New.md", cx);
    assert!(fs::read_to_string(root.join("exports/New.md")).unwrap().contains("Changed."));
}

#[gpui::test]
fn cancelled_and_failed_writes_publish_nothing_and_record_retry_never_rewrites(cx: &mut TestAppContext) {
    let (dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Original.");
    let start = |cx: &mut VisualTestContext| {
        let dialog = open_dialog(&ws, cx);
        dialog.update(cx, |d, cx| {
            d.record = true;
            d.set_format(Format::Markdown, cx);
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
    };
    start(cx);
    cx.simulate_new_path_selection(|_| None);
    cx.run_until_parked();
    assert!(snapshot::list(&root).unwrap().is_empty());
    let blocker = dir.path().join("file");
    fs::write(&blocker, "blocked").unwrap();
    start(cx);
    cx.simulate_new_path_selection(|_| Some(blocker.join("sample.md")));
    cx.run_until_parked();
    assert!(snapshot::list(&root).unwrap().is_empty());
    fs::write(root.join("submissions"), "blocking file").unwrap();
    export_as("Sample.md", cx);
    let path = root.join("exports/Sample.md");
    let original = fs::read(&path).unwrap();
    assert!(notice(&ws, cx).unwrap().contains("file exists"));
    fs::remove_file(root.join("submissions")).unwrap();
    fs::write(&path, "Reader's changes").unwrap();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(path).unwrap(), "Reader's changes");
    let drafts = snapshot::list(&root).unwrap();
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].0.submission.as_ref().unwrap().output_blake3, submission::fingerprint(&original));
}

#[gpui::test]
fn both_presets_export_a_filtered_sequel_with_the_same_paragraph_map(cx: &mut TestAppContext) {
    use super::super::{init, open_with_root};
    use crate::ui_state::UiStateStore;
    use longhand_core::{Project, Slug, structure::schema::LevelChange};

    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path().join("series"), "Series").unwrap();
    let root = p.root().to_owned();
    p.change_levels(&LevelChange::Series { title: "Harbour".into() }).unwrap();
    let sequel = p.create_section(&Slug::new("manuscript").unwrap(), "Open Water", None).unwrap();
    let chapter = p.create_section(&Slug::new("chapter").unwrap(), "Departure", Some(&sequel)).unwrap();
    let first = p.create_scene(&chapter, "Prelude").unwrap();
    p.save_scene_prose(&first, "Held back.").unwrap();
    let second = p.create_scene(&chapter, "After").unwrap();
    p.save_scene_prose(&second, "Mára sailed.[^a]\n\n*Into a storm.*\n\n[^a]: Boundary.").unwrap();
    let mut meta = p.scene(&second).unwrap().meta().clone();
    meta.status = SceneStatus::Final;
    p.set_scene_meta(meta).unwrap();
    let store = UiStateStore::at(dir.path().join("state/ui.toml"));
    let (ws, cx) = open_with_root(cx, &root, store.clone());
    ws.update_in(cx, |ws, w, cx| {
        ws.open_scene(second.clone(), true, w, cx);
        ws.write_novel_setting("export.include", Some(&"final".into()), cx).unwrap();
    });
    for (index, name) in [(1, "For agent"), (2, "For reader")] {
        let dialog = open_dialog(&ws, cx);
        dialog.update_in(cx, |d, w, cx| {
            d.select_preset(index, w, cx);
            d.set_contact("Private name", "home@example.com", w, cx);
            d.limit.update(cx, |s, cx| s.set_value("3", w, cx));
            d.chapters.update(cx, |s, cx| s.set_value("1", w, cx));
            d.record = true;
        });
        cx.run_until_parked();
        let proof = dialog.update(cx, |d, cx| d.confirmed(cx).unwrap());
        assert_eq!(proof.sample.filtered, 1);
        assert_eq!(proof.sample.prose().next_back().unwrap().with_marks(), "Mára sailed.[1]");
        assert_eq!(proof.sample.book.notes.len(), 1);
        let folder = export_as(name, cx);
        let file = fs::read(folder.join(format!("{name}.{}", proof.request.format.extension()))).unwrap();
        #[cfg(feature = "pdf")]
        if index == 2 {
            assert_eq!(file, proof.pdf.as_ref().unwrap().bytes);
        }
        let drafts = snapshot::list(&root).unwrap();
        let (draft, available) = drafts.iter().find(|(draft, _)| draft.name.contains(proof.request.preset)).unwrap();
        assert!(available);
        let record = submission::load(&root, draft.id).unwrap();
        let header = draft.submission.as_ref().unwrap();
        assert_eq!(header.output_blake3, submission::fingerprint(&file));
        assert_eq!(header.manuscript.as_ref(), Some(&sequel));
        assert_eq!(header.contact_included, index == 1);
        assert!(header.partial);
        assert_eq!(record.paragraphs, proof.sample.chapters);
        let json = serde_json::to_string(&record).unwrap();
        assert!(!json.contains("Private name") && !json.contains("home@example") && !json.contains("For agent"));
    }
    let presets = store.load().export;
    assert_eq!(presets.submission.unwrap().limit, "3");
    assert!(!presets.beta.unwrap().contact);
}

#[gpui::test]
fn changed_contact_and_cover_require_another_decision(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("Ready.");
    let dialog = open_dialog(&ws, cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.update(|_, cx| cx.global_mut::<Config>().export.contact = vec!["New address".into()]);
    cx.simulate_new_path_selection(|dir| Some(dir.join("old.docx")));
    cx.run_until_parked();
    assert!(!root.join("exports/old.docx").exists());
    let cover = root.join("cover.png");
    image::RgbImage::new(2, 3).save(&cover).unwrap();
    dialog.update(cx, |d, cx| {
        assert_eq!(d.request(cx).manuscript.contact.lines, ["New address"]);
        d.set_format(Format::Epub, cx);
        cx.emit(crate::export::ExportEvent::Cover(Some("cover.png".into())));
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    image::RgbImage::new(3, 4).save(&cover).unwrap();
    cx.simulate_new_path_selection(|dir| Some(dir.join("old.epub")));
    cx.run_until_parked();
    assert!(!root.join("exports/old.epub").exists());
    export_as("new.epub", cx);
    assert!(root.join("exports/new.epub").exists());
}
