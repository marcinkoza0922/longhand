//! External drops, selection and document conversion in all three binder sections.

use super::*;

fn drop_files(row: &'static str, down: f32, paths: Vec<PathBuf>, cx: &mut VisualTestContext) {
    use gpui::{ExternalPaths, FileDropEvent, InputEvent as _};
    cx.simulate_resize(gpui::size(gpui::px(1280.), gpui::px(820.)));
    cx.run_until_parked();
    let bounds = cx.debug_bounds(row).expect("binder row");
    let position = gpui::point(bounds.center().x, bounds.top() + bounds.size.height * down);
    let list = cx.debug_bounds("binder-rows").unwrap();
    assert!(list.contains(&position), "{row} at {bounds:?} outside {list:?}");
    let paths = ExternalPaths(paths.into_iter().collect());
    for event in [
        FileDropEvent::Entered { position, paths },
        FileDropEvent::Pending { position },
        FileDropEvent::Submit { position },
    ] {
        if matches!(event, FileDropEvent::Submit { .. }) {
            let mark = cx.debug_bounds("binder-drop-into").or_else(|| cx.debug_bounds("binder-drop-line"));
            assert!(mark.is_some(), "no mark for {row} at {bounds:?} in {list:?}");
        }
        cx.update(|window, cx| {
            window.dispatch_event(event.to_platform_input(), cx);
        });
        cx.run_until_parked();
    }
}

#[gpui::test]
fn dropping_on_a_document_inserts_siblings_in_one_commit(cx: &mut TestAppContext) {
    let (dir, root, ws, cx) = setup_with_root(cx);
    let before = commit_count(&root);
    let a = write_draft(dir.path(), "Interview.md", DRAFT);
    let b = write_draft(dir.path(), "Transcript.rtf", r"{\rtf1 The \i evening\i0  tide.}");
    drop_files("binder-row-scene:untitled-scene", 0.5, vec![a.clone(), b], cx);
    view(&ws, cx).read_with(cx, |v, _| {
        assert!(v.plan().flat);
        assert_eq!(v.plan().scene_count(), 2);
        assert_eq!(v.plan().chapters[0].scenes[0].title, "Interview");
        assert!(v.plan().chapters[0].scenes[0].prose.contains("# Chapter One"));
    });
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    let project = Project::open(&root).unwrap();
    assert_eq!(
        project.structure.documents().map(|s| s.as_str()).collect::<Vec<_>>(),
        ["untitled-scene", "interview", "transcript"]
    );
    assert_eq!(commit_count(&root), before + 1);
    assert_eq!(fs::read_to_string(a).unwrap(), DRAFT);
}

#[gpui::test]
fn convert_in_notes_keeps_an_original_and_reuses_it(cx: &mut TestAppContext) {
    use longhand_core::note::NotePath;
    let (dir, root, ws, cx) = setup_with_root(cx);
    let bytes = r"{\rtf1 The \i evening\i0  tide.}";
    let source = write_draft(dir.path(), "Interview.rtf", bytes);
    let text = write_draft(dir.path(), "Literal.txt", "*Literal*.");
    ws.update(cx, |ws, cx| ws.set_binder_tab(crate::ui_state::BinderTab::Notes, cx));
    cx.run_until_parked();
    drop_files("binder-row-group:notes", 0.5, vec![source.clone(), text], cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let page = NotePath::new("Interview.md").unwrap();
    let project = Project::open(&root).unwrap();
    assert_eq!(project.note(&page).unwrap().prose().trim(), "The *evening* tide.");
    assert_eq!(project.note(&NotePath::new("Literal.txt").unwrap()).unwrap().prose(), "*Literal*.");
    let original = project.attachments(&page).unwrap();
    assert_eq!(original.len(), 1);
    ws.update_in(cx, |ws, w, cx| ws.open_research("notes/Interview.rtf".into(), true, w, cx));
    cx.run_until_parked();
    let button = cx.debug_bounds("convert-reference").unwrap().center();
    cx.simulate_click(button, gpui::Modifiers::none());
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let mut project = Project::open(&root).unwrap();
    assert_eq!(project.attachments(&NotePath::new("Interview-2.md").unwrap()).unwrap(), original);
    project.save_note(&page, None, "Changed").unwrap();
    assert_eq!(fs::read_to_string(root.join("notes/Interview.rtf")).unwrap(), bytes);
    assert_eq!(fs::read_to_string(source).unwrap(), bytes);
    assert!(!root.join("notes/Interview-2.rtf").exists());
}

#[gpui::test]
fn gap_import_requires_removing_a_damaged_file_and_preserves_the_preview_order(cx: &mut TestAppContext) {
    let (dir, root, ws, cx) = setup_with_root(cx);
    let bad = write_draft(dir.path(), "Bad.docx", "broken");
    let a = write_draft(dir.path(), "Letter.md", "First.");
    let b = write_draft(dir.path(), "Letter.txt", "Second.");
    drop_files("binder-row-scene:untitled-scene", 0.05, vec![bad, a, b], cx);
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    assert!(!view(&ws, cx).read_with(cx, |v, _| v.ready()));
    for selector in ["source-remove-0", "source-down-1"] {
        let point = cx.debug_bounds(selector).unwrap().center();
        cx.simulate_click(point, gpui::Modifiers::none());
        cx.run_until_parked();
    }
    view(&ws, cx).read_with(cx, |v, _| {
        assert!(v.ready());
        assert_eq!(v.plan().chapters[0].scenes[0].prose.trim(), "Second.");
    });
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    let project = Project::open(&root).unwrap();
    let ids = project.structure.documents().collect::<Vec<_>>();
    assert_eq!(ids.len(), 3);
    assert_eq!(project.document(ids[0]).unwrap().prose().trim(), "Second.");
    assert_eq!(project.document(ids[1]).unwrap().prose().trim(), "First.");
    assert_eq!(ids[2].as_str(), "untitled-scene");
}

#[gpui::test]
fn file_commands_use_the_page_in_the_focused_pane(cx: &mut TestAppContext) {
    use crate::workspace::{NewDocument, NewManuscriptFolder};
    let (dir, root, ws, cx) = setup_with_root(cx);
    for research in [true, false] {
        let section = if research { "research" } else { "notes" };
        ws.update_in(cx, |ws, w, cx| {
            let folder = if research {
                ws.project.create_research_folder(None, "Archive")
            } else {
                ws.project.create_note_folder(None, "Archive")
            }
            .unwrap();
            let page = ws.project.create_note(Some(&folder), "One", None).unwrap();
            ws.refresh_binder(cx);
            ws.open_note(page, true, w, cx);
        });
        cx.run_until_parked();
        ws.update(cx, |ws, cx| ws.select_in_binder(&crate::binder::MANUSCRIPT, cx));
        cx.dispatch_action(NewDocument);
        cx.run_until_parked();
        cx.simulate_input("Two");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let folder = root.join(section).join("Archive");
        assert!(folder.join("Two.md").exists(), "{section}");
        cx.dispatch_action(NewManuscriptFolder);
        cx.run_until_parked();
        cx.simulate_input("Letters");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(folder.join("Letters").is_dir());
        cx.dispatch_action(crate::import::ImportManuscript);
        cx.run_until_parked();
        let path = write_draft(dir.path(), "Three.md", "# Kept");
        cx.simulate_path_prompt_response(move |_| Some(vec![path]));
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(fs::read_to_string(folder.join("Three.md")).unwrap(), "# Kept");
    }
}

#[gpui::test]
fn research_copies_originals_and_respects_the_preference_for_links(cx: &mut TestAppContext) {
    use crate::config::{Config, ImportPreference};
    use longhand_core::{items::links, note::NotePath};

    let (dir, root, ws, cx) = setup_with_root(cx);
    let rich = write_draft(dir.path(), "Interview.rtf", r"{\rtf1 A letter.}");
    let plain = write_draft(dir.path(), "Kept.txt", "*Literal*");
    let linked = write_draft(dir.path(), "Linked.md", "# Linked");
    let bad = write_draft(dir.path(), "Unreadable.docx", "broken");
    // With no Research row yet and focus on the draft, Files asks where to add them.
    cx.dispatch_action(crate::workspace::research::AddFiles);
    cx.run_until_parked();
    cx.simulate_input("research");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.did_prompt_for_paths());
    let files = vec![rich.clone(), plain, bad];
    cx.simulate_path_prompt_response(move |_| Some(files));
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(root.join("research/Interview.rtf").exists());
    assert!(!root.join("research/Interview.md").exists());
    let page = NotePath::page_path("research/Kept.txt").unwrap();
    assert_eq!(Project::open(&root).unwrap().note(&page).unwrap().prose(), "*Literal*");

    // An external drag can enter directly after a key press, without any mouse
    // motion in this window. The highlight and the eventual drop must agree.
    cx.update(|_, cx| cx.global_mut::<Config>().files.preferred = ImportPreference::Link);
    ws.update(cx, |ws, cx| ws.set_binder_tab(crate::ui_state::BinderTab::Notes, cx));
    cx.run_until_parked();
    drop_files("binder-row-group:research", 0.5, vec![linked.clone()], cx);
    assert!(
        cx.debug_bounds("add-documents-research").is_some(),
        "expected Research, got {:?}, {:?}",
        notice(&ws, cx),
        info(&ws, cx)
    );
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("add-documents-research").is_none());
    assert_eq!(notice(&ws, cx), None);
    assert_eq!(links::source(&root, "research/Linked.md").unwrap(), linked);
    assert!(!root.join("research/Linked.md").exists());

    ws.update_in(cx, |ws, w, cx| ws.open_research("research/Unreadable.docx".into(), true, w, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("open-file").is_some());
    assert!(cx.debug_bounds("convert-reference").is_some());
    ws.update_in(cx, |ws, w, cx| ws.open_research("research/Interview.rtf".into(), true, w, cx));
    cx.run_until_parked();
    let button = cx.debug_bounds("import-reference").unwrap().center();
    cx.simulate_click(button, gpui::Modifiers::none());
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(view(&ws, cx).read_with(cx, |view, _| view.plan().scene_count()), 1);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(fs::read(root.join("research/Interview.rtf")).unwrap(), fs::read(rich).unwrap());
}

#[gpui::test]
fn a_removed_destination_requires_a_new_position_and_confirmation(cx: &mut TestAppContext) {
    use longhand_core::structure::CollationHint;

    let (dir, root, ws, cx) = setup_with_root(cx);
    let folder = ws.update(cx, |ws, cx| {
        let part = ws.project.new_folder("Early", None, None, Some(CollationHint::Part)).unwrap();
        ws.project.set_section_excluded(&part, true).unwrap();
        let folder = ws.project.new_folder("Travel", Some(&part), None, None).unwrap();
        ws.refresh_binder(cx);
        ws.select_in_binder(&BinderRef::Section(folder.clone()), cx);
        folder
    });
    cx.run_until_parked();
    let path = write_draft(dir.path(), "Voyage.md", DRAFT);
    drop_files("binder-row-section:early", 0.5, vec![path.clone()], cx);
    assert!(!view(&ws, cx).read_with(cx, |v, _| v.plan().flat));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    drop_files("binder-row-section:travel", 0.5, vec![path.clone()], cx);
    let preview = view(&ws, cx);
    preview.read_with(cx, |v, _| {
        assert!(v.plan().flat);
        assert!(v.destination.as_deref().unwrap().contains("Excluded from draft"));
    });
    cx.simulate_keystrokes("ctrl-alt-f ctrl-a");
    cx.simulate_input("Return voyage");
    cx.run_until_parked();
    ws.update(cx, |ws, _| ws.project.delete_section(&folder).unwrap());
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    assert!(crate::picker::testing::rows(cx).contains(&"Manuscript".into()));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(Project::open(&root).unwrap().structure.documents().count(), 1);
    assert_eq!(preview.read_with(cx, |v, _| v.destination.clone()).as_deref(), Some("Manuscript"));
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    let project = Project::open(&root).unwrap();
    let added = project.structure.documents().last().unwrap();
    assert_eq!(added.as_str(), "return-voyage");
    assert!(project.structure.section_of(added).unwrap().parent.is_none());
    assert_eq!(fs::read_to_string(path).unwrap(), DRAFT);
}

#[gpui::test]
fn converting_without_attachment_leaves_only_the_page(cx: &mut TestAppContext) {
    use longhand_core::note::NotePath;

    let (dir, root, ws, cx) = setup_with_root(cx);
    let source = write_draft(dir.path(), "Letter.rtf", r"{\rtf1 Letter from Jo.}");
    ws.update(cx, |ws, cx| ws.set_binder_tab(crate::ui_state::BinderTab::Notes, cx));
    cx.run_until_parked();
    drop_files("binder-row-group:notes", 0.5, vec![source.clone()], cx);
    let checkbox = cx.debug_bounds("attach-original-0").unwrap().center();
    cx.simulate_click(checkbox, gpui::Modifiers::none());
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let page = NotePath::new("Letter.md").unwrap();
    let project = Project::open(&root).unwrap();
    assert_eq!(project.note(&page).unwrap().prose().trim(), "Letter from Jo.");
    assert!(project.attachments(&page).unwrap().is_empty());
    assert!(!root.join("notes/Letter.rtf").exists());
    assert!(source.exists());
}

#[gpui::test]
fn every_reader_uses_the_chosen_position_and_can_be_cancelled(cx: &mut TestAppContext) {
    let (dir, root, ws, cx) = setup_with_root(cx);
    let mut source = Project::create(dir.path().join("source"), "Harbour").unwrap();
    let scene = source.structure.documents().next().unwrap().clone();
    source.save_document_prose(&scene, "The ship came home.").unwrap();
    let book = Book::from_project(&source, None, &BookOptions::default()).unwrap();
    let options = ManuscriptOptions::default();
    let word = dir.path().join("Word.docx");
    let writer = dir.path().join("Writer.odt");
    fs::write(&word, export::docx(&book, &options).unwrap()).unwrap();
    fs::write(&writer, export::odt(&book, &options).unwrap()).unwrap();
    let paths = vec![
        write_draft(dir.path(), "Draft.md", DRAFT),
        write_draft(dir.path(), "Plain.txt", "The tide was high."),
        write_draft(dir.path(), "Rich.rtf", r"{\rtf1 A letter.}"),
        word,
        writer,
    ];
    let contents = || paths.iter().map(|path| fs::read(path).unwrap()).collect::<Vec<_>>();
    let originals = contents();
    ws.update(cx, |ws, cx| {
        let chapter = ws.project.chapters().next().unwrap().id.clone();
        let nested = ws.project.new_folder("Arrival", Some(&chapter), None, None).unwrap();
        ws.refresh_binder(cx);
        ws.select_in_binder(&BinderRef::Section(nested), cx);
    });
    cx.run_until_parked();
    let structure = || fs::read(root.join("manuscript/structure.toml")).unwrap();
    let before = structure();
    for (row, down, place) in [
        ("binder-row-group:manuscript", 0.5, "Manuscript"),
        ("binder-row-section:arrival", 0.5, "Arrival"),
        ("binder-row-scene:untitled-scene", 0.05, "before"),
        ("binder-row-scene:untitled-scene", 0.5, "after"),
    ] {
        drop_files(row, down, paths.clone(), cx);
        let preview = view(&ws, cx);
        preview.read_with(cx, |v, _| {
            assert!(v.ready());
            assert!(v.destination.as_deref().unwrap().contains(place));
            let plan = v.plan();
            assert_eq!(plan.flat, place != "Manuscript");
            if plan.flat {
                let titles = plan.chapters.iter().map(|c| c.scenes[0].title.as_str()).collect::<Vec<_>>();
                assert_eq!(titles, ["Draft", "Plain", "Rich", "Word", "Writer"]);
                assert_eq!(plan.scene_count(), 5);
            }
        });
        preview.update_in(cx, |v, w, cx| v.set_rules(&SplitRules::default(), w, cx));
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert_eq!(structure(), before);
    }
    assert_eq!(contents(), originals);
}
