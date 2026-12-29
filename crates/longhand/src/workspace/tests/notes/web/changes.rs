//! Checkpoint and retry structured edits without advancing the idle clock.

use super::*;
use crate::workspace::notes::bookmark::Change;
use longhand_core::items::Section;
use longhand_core::note::web::Source;
use longhand_core::vcs::history::{file_at, head_id};

fn source(url: &str, author: Option<&str>) -> Source {
    Source { url: url.into(), author: author.map(str::to_owned), publication: None, accessed: None }
}

fn recorded(root: &Path, file: &str, head: &str) -> String {
    String::from_utf8(file_at(root, head, file).unwrap().unwrap()).unwrap()
}

#[gpui::test]
fn bookmark_change_checkpoints_each_previous_page(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(&[], cx);
    for section in [Section::Notes, Section::Research] {
        let url = "https://example.test/a";
        let a = source(url, None);
        let path = ws.update(cx, |ws, cx| ws.create_bookmark(section, None, "Map", &a, cx).unwrap());
        let file = path.to_project();
        open_item(&ws, BinderRef::Note(path.clone()), cx);
        cx.simulate_input("Tide");
        cx.simulate_keystrokes("shift-left");
        cx.run_until_parked();
        ws.update(cx, |ws, cx| {
            let editor = ws.prose_editor(cx).unwrap();
            let before = (editor.read(cx).selection(cx), editor.read(cx).scroll_y(cx));
            let mut origin = ws.bookmark_origin(cx).unwrap();
            let b = Change::Source(source(url, Some("Ada")));
            ws.save_bookmark(&mut origin, &b, cx).unwrap();
            assert!(ws.save_bookmark(&mut origin, &b, cx).is_err());
            let first = head_id(&root).unwrap();
            let expected = format!("{}Tide", longhand_core::note::web::Bookmark::new(&a).unwrap().header());
            assert_eq!(recorded(&root, &file, &first), expected);
            let previous = read(&root, &file);
            assert!(previous.contains("Ada"));
            let mut origin = ws.bookmark_origin(cx).unwrap();
            let c = Change::Source(source("https://example.test/c", None));
            let history = ws.vcs.take();
            assert!(ws.save_bookmark(&mut origin, &c, cx).is_err());
            ws.vcs = history;
            assert_eq!(read(&root, &file), previous);
            ws.save_bookmark(&mut origin, &c, cx).unwrap();
            let second = head_id(&root).unwrap();
            assert_ne!(first, second);
            assert_eq!(recorded(&root, &file, &second), previous);
            assert_eq!(recorded(&root, &file, &first), expected);
            assert_eq!(read(&root, &file), format!("{}Tide", longhand_core::note::web::Bookmark::new(&source("https://example.test/c", None)).unwrap().header()));
            assert_eq!(before, (editor.read(cx).selection(cx), editor.read(cx).scroll_y(cx)));
            assert!(ws.idle_commit.is_some());
        });
        cx.simulate_keystrokes("ctrl-z");
        cx.run_until_parked();
        assert_eq!(text(&ws, cx), "");
        ws.update(cx, |ws, cx| assert!(ws.commit_blocking(None, cx)));
        assert_eq!(recorded(&root, &file, &head_id(&root).unwrap()), read(&root, &file));
    }
}

#[gpui::test]
fn bookmark_change_add_delete_and_retry(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(&[("map.md", HEADER)], cx);
    open_item(&ws, note("map.md"), cx);
    let file = "notes/map.md";
    ws.update(cx, |ws, cx| {
        let mut origin = ws.bookmark_origin(cx).unwrap();
        let add = Change::Add("Passage".into());
        assert!(ws.save_bookmark(&mut origin, &Change::Add("x".repeat(65537)), cx).is_err());
        ws.save_bookmark(&mut origin, &add, cx).unwrap();
        assert!(ws.save_bookmark(&mut origin, &add, cx).is_err());
        let mut origin = ws.bookmark_origin(cx).unwrap();
        ws.save_bookmark(&mut origin, &add, cx).unwrap();
        let page = ws.project.note(&path("map.md")).unwrap().bookmark().unwrap();
        let id = page.excerpts().first().unwrap().id.clone();
        let keep = page.excerpts().last().unwrap().id.clone();
        let before = read(&root, file);
        let mut origin = ws.bookmark_origin(cx).unwrap();
        let delete = Change::Delete(id);
        let limit = ws.project.manifest.versioning.max_file_mb;
        ws.project.manifest.versioning.max_file_mb = 0.0;
        assert!(ws.save_bookmark(&mut origin, &delete, cx).is_err());
        assert_eq!(read(&root, file), before);
        ws.project.manifest.versioning.max_file_mb = limit;
        ws.save_bookmark(&mut origin, &delete, cx).unwrap();
        assert_eq!(recorded(&root, file, &head_id(&root).unwrap()), before);
        assert!(read(&root, file).contains(&keep));
        let mut origin = ws.bookmark_origin(cx).unwrap();
        let head = head_id(&root);
        ws.save_bookmark(&mut origin, &Change::Source(source("https://example.test", None)), cx).unwrap();
        assert_eq!(head_id(&root), head);
        let mut origin = ws.bookmark_origin(cx).unwrap();
        write(&root, "map.md", HEADER);
        assert!(ws.save_bookmark(&mut origin, &add, cx).is_err());
        assert_eq!(read(&root, file), HEADER);
    });
}

#[gpui::test]
fn bookmark_change_failed_flush_and_second_checkpoint(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(&[], cx);
        for section in [Section::Notes, Section::Research] {
        let a = source("https://example.test/a", None);
        let page = ws.update(cx, |ws, cx| ws.create_bookmark(section, None, "map", &a, cx).unwrap());
        let file = page.to_project();
        let initial_page = read(&root, &file);
        open_item(&ws, BinderRef::Note(page), cx);
        cx.simulate_input("Tide");
        cx.run_until_parked();
        ws.update(cx, |ws, cx| {
            let file = file.as_str();
            let mut origin = ws.bookmark_origin(cx).unwrap();
            let b = Change::Source(source("https://example.test/b", None));
            let sidecar = root.join("annotations").join(format!("{file}.jsonl"));
            fs::create_dir_all(sidecar.parent().unwrap()).unwrap();
            fs::create_dir_all(&sidecar).unwrap();
            let initial = head_id(&root);
            assert!(ws.save_bookmark(&mut origin, &b, cx).is_err());
            assert_eq!(head_id(&root), initial);
            assert_eq!(read(&root, file), format!("{initial_page}Tide"));
            fs::remove_dir(&sidecar).unwrap();
            ws.save_bookmark(&mut origin, &b, cx).unwrap();
            let previous = read(&root, file);
            let mut origin = ws.bookmark_origin(cx).unwrap();
            let c = Change::Source(source("https://example.test/c", None));
            let journal = root.join(".git/longhand-update.json");
            fs::write(&journal, "{}").unwrap();
            assert!(ws.save_bookmark(&mut origin, &c, cx).is_err());
            assert_eq!(read(&root, file), previous);
            fs::remove_file(journal).unwrap();
            ws.save_bookmark(&mut origin, &c, cx).unwrap();
            assert_eq!(recorded(&root, file, &head_id(&root).unwrap()), previous);
            assert!(ws.save_bookmark(&mut origin, &c, cx).is_err());
        });
    }
}

#[gpui::test]
fn bookmark_change_rejects_stale_origins_and_read_only_files(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(&[("map.md", HEADER), ("other.md", HEADER)], cx);
    open_item(&ws, note("map.md"), cx);
    let add = Change::Add("Tide".into());
    let mut origin = ws.update(cx, |ws, cx| ws.bookmark_origin(cx).unwrap());
    cx.simulate_input("x");
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    ws.update(cx, |ws, cx| assert!(ws.save_bookmark(&mut origin, &add, cx).is_err()));
    let mut origin = ws.update(cx, |ws, cx| ws.bookmark_origin(cx).unwrap());
    ws.update_in(cx, |ws, window, cx| ws.open_to_side(note("other.md"), window, cx));
    cx.run_until_parked();
    ws.update(cx, |ws, cx| {
        assert!(ws.save_bookmark(&mut origin, &add, cx).is_err());
        let mut origin = ws.bookmark_origin(cx).unwrap();
        let file = root.join("notes/other.md");
        let original = fs::metadata(&file).unwrap().permissions();
        let mut readonly = original.clone();
        readonly.set_readonly(true);
        fs::set_permissions(&file, readonly).unwrap();
        assert!(ws.save_bookmark(&mut origin, &add, cx).is_err());
        fs::set_permissions(&file, original).unwrap();
        let editor = ws.prose_editor(cx).unwrap();
        editor.update(cx, |body, cx| body.set_read_only(true, cx));
        assert!(ws.save_bookmark(&mut origin, &add, cx).is_err());
        editor.update(cx, |body, cx| body.set_read_only(false, cx));
    });
    let mut origin = ws.update(cx, |ws, cx| ws.bookmark_origin(cx).unwrap());
    let changed = HEADER.replace("example.test", "example.test/new");
    write(&root, "other.md", &changed);
    refresh(&ws, cx);
    ws.update(cx, |ws, cx| assert!(ws.save_bookmark(&mut origin, &add, cx).is_err()));
    assert_eq!(read(&root, "notes/other.md"), changed);
}

#[gpui::test]
fn bookmark_change_cannot_retarget_another_project_or_reference(cx: &mut TestAppContext) {
    let (_dir, root, ws, first_cx) = setup(&[("map.md", HEADER)], cx);
    open_item(&ws, note("map.md"), first_cx);
    let mut origin = ws.update(first_cx, |ws, cx| ws.bookmark_origin(cx).unwrap());
    let (other, other_cx) = open_with_root(cx, &root, UiStateStore::none());
    open_item(&other, note("map.md"), other_cx);
    let change = Change::Add("Tide".into());
    other.update(other_cx, |ws, cx| assert!(ws.save_bookmark(&mut origin, &change, cx).is_err()));
    let records = root.join("item-links");
    fs::create_dir_all(&records).unwrap();
    let record = records.join(format!("{}.toml", uuid::Uuid::new_v4()));
    fs::write(record, "path = 'notes/map.md'\nstorage = 'local'\n").unwrap();
    ws.update(other_cx, |ws, cx| assert!(ws.save_bookmark(&mut origin, &change, cx).is_err()));
    assert_eq!(read(&root, "notes/map.md"), HEADER);
}

#[gpui::test]
fn bookmark_change_idle_and_close_without_typing(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(&[], cx);
    let page = ws.update(cx, |ws, cx| {
        ws.create_bookmark(Section::Research, None, "Map", &source("https://example.test", None), cx).unwrap()
    });
    let file = page.to_project();
    let idle = |cx: &mut VisualTestContext| {
        cx.executor().advance_clock(crate::workspace::IDLE_COMMIT_DELAY * 2);
        cx.run_until_parked();
        assert_eq!(recorded(&root, &file, &head_id(&root).unwrap()), read(&root, &file));
    };
    idle(cx);
    open_item(&ws, BinderRef::Note(page), cx);
    ws.update(cx, |ws, cx| {
        let mut origin = ws.bookmark_origin(cx).unwrap();
        ws.save_bookmark(&mut origin, &Change::Add("Tide".into()), cx).unwrap();
    });
    idle(cx);
    ws.update(cx, |ws, cx| {
        let mut origin = ws.bookmark_origin(cx).unwrap();
        let change = Change::Source(source("https://example.test", Some("Ada")));
        ws.save_bookmark(&mut origin, &change, cx).unwrap();
        assert!(ws.commit_blocking(None, cx));
    });
    assert_eq!(recorded(&root, &file, &head_id(&root).unwrap()), read(&root, &file));
}

#[gpui::test]
fn bookmark_change_restores_each_checkpoint_with_current_attachments(cx: &mut TestAppContext) {
    use longhand_core::items::ItemPath;
    use longhand_core::note::web::Bookmark;
    let (dir, root, ws, cx) = setup(&[], cx);
    let attachment = dir.path().join("chart.txt");
    fs::write(&attachment, "Harbor").unwrap();
    for section in [Section::Notes, Section::Research] {
        for restore_first in [true, false] {
            let a = source("https://example.test/a", None);
            let title = if restore_first { "First" } else { "Second" };
            let page = ws.update(cx, |ws, cx| ws.create_bookmark(section, None, title, &a, cx).unwrap());
            let file = page.to_project();
            open_item(&ws, BinderRef::Note(page.clone()), cx);
            ws.update(cx, |ws, cx| {
                let mut origin = ws.bookmark_origin(cx).unwrap();
                ws.save_bookmark(&mut origin, &Change::Add("Tide".into()), cx).unwrap();
            });
            let snapshot = read(&root, &file);
            cx.simulate_input("High");
            cx.run_until_parked();
            let mut b = source(&a.url, Some("Ada"));
            b.publication = Some("Port".into());
            b.accessed = Some("2024-02-29".into());
            let first = ws.update(cx, |ws, cx| {
                let mut origin = ws.bookmark_origin(cx).unwrap();
                let change = Change::Source(b.clone());
                let limit = ws.project.manifest.versioning.max_file_mb;
                ws.project.manifest.versioning.max_file_mb = 0.0;
                assert!(ws.save_bookmark(&mut origin, &change, cx).is_err());
                assert_eq!(read(&root, &file), format!("{snapshot}High"));
                ws.project.manifest.versioning.max_file_mb = limit;
                ws.save_bookmark(&mut origin, &change, cx).unwrap();
                head_id(&root).unwrap()
            });
            cx.simulate_input(" tide");
            cx.run_until_parked();
            let c = source("https://example.test/c", None);
            let second = ws.update(cx, |ws, cx| {
                let mut origin = ws.bookmark_origin(cx).unwrap();
                let change = Change::Source(c.clone());
                let journal = root.join(".git/longhand-update.json");
                fs::write(&journal, "{}").unwrap();
                assert!(ws.save_bookmark(&mut origin, &change, cx).is_err());
                fs::remove_file(journal).unwrap();
                assert_eq!(ws.project.note(&page).unwrap().bookmark().unwrap().source(), &b);
                ws.save_bookmark(&mut origin, &change, cx).unwrap();
                head_id(&root).unwrap()
            });
            let original = Bookmark::new(&a).unwrap();
            let record = snapshot.lines().nth(2).unwrap();
            let expected = |source: &Source, body: &str| {
                original.with_source(source).unwrap().header().replace("```\n", &format!("{record}\n```\n")) + body
            };
            assert_eq!(recorded(&root, &file, &first), format!("{snapshot}High"));
            assert_eq!(recorded(&root, &file, &second), expected(&b, "High tide"));
            assert_eq!(read(&root, &file), expected(&c, "High tide"));
            let revision = if restore_first { first } else { second };
            let bytes = recorded(&root, &file, &revision);
            ws.update_in(cx, |ws, window, cx| {
                ws.project.enable_item_links().unwrap();
                let path = longhand_core::research::copy_reference(&root, section.directory(), &attachment, None).unwrap();
                ws.project.refresh();
                ws.project.attach_files(&page, &[ItemPath::parse(&path).unwrap()]).unwrap();
                let attachments = ws.project.attachments(&page).unwrap();
                let doc = ws.history_doc().unwrap();
                ws.restore_version(&revision, &doc, "then", window, cx);
                assert_eq!(ws.project.attachments(&page).unwrap(), attachments);
            });
            assert_eq!(read(&root, &file), bytes);
        }
    }
}

#[gpui::test]
fn bookmark_change_reconciles_after_competing_write(cx: &mut TestAppContext) {
    use crate::workspace::notes::bookmark::AfterBookmarkWrite;
    let (_dir, root, ws, cx) = setup(&[("map.md", HEADER)], cx);
    open_item(&ws, note("map.md"), cx);
    let change = Change::Source(source("https://example.test/b", None));
    let competing = HEADER.replace("example.test", "example.test/other");
    ws.update(cx, |ws, cx| {
        let mut origin = ws.bookmark_origin(cx).unwrap();
        cx.set_global(AfterBookmarkWrite(|file| {
            assert!(fs::read_to_string(file).unwrap().contains("example.test/b"));
            fs::write(file, HEADER.replace("example.test", "example.test/other")).unwrap();
        }));
        let error = ws.save_bookmark(&mut origin, &change, cx).unwrap_err();
        assert!(error.to_string().contains("was saved"));
        assert!(ws.save_bookmark(&mut origin, &change, cx).is_err());
        assert_eq!(read(&root, "notes/map.md"), competing);
        cx.set_global(AfterBookmarkWrite(|_| {}));
    });
    ws.update_in(cx, |ws, window, cx| ws.reload_open(window, cx));
    cx.run_until_parked();
    ws.update(cx, |ws, cx| {
        let mut origin = ws.bookmark_origin(cx).unwrap();
        assert_eq!(ws.project.note(&path("map.md")).unwrap().bookmark().unwrap().source().url, "https://example.test/other");
        ws.save_bookmark(&mut origin, &change, cx).unwrap();
        assert_eq!(recorded(&root, "notes/map.md", &head_id(&root).unwrap()), competing);
    });
}

#[gpui::test]
fn bookmark_change_overflow_and_move_keep_original(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(&[("map.md", HEADER), ("Port/other.md", "")], cx);
    open_item(&ws, note("map.md"), cx);
    ws.update(cx, |ws, cx| {
        let mut origin = ws.bookmark_origin(cx).unwrap();
        let mut details = source("https://example.test/c", None);
        details.publication = Some("x".repeat(longhand_core::note::web::MAX_HEADER_BYTES));
        let initial = head_id(&root);
        let error = ws.save_bookmark(&mut origin, &Change::Source(details), cx).unwrap_err();
        assert!(error.to_string().contains("1 MiB"));
        assert_eq!(head_id(&root), initial);
        assert_eq!(read(&root, "notes/map.md"), HEADER);
        ws.move_note_into(&path("map.md"), Some(&path("Port")), cx);
        let change = Change::Source(source("https://example.test/c", None));
        assert!(ws.save_bookmark(&mut origin, &change, cx).is_err());
        assert_eq!(read(&root, "notes/Port/map.md"), HEADER);
    });
}
