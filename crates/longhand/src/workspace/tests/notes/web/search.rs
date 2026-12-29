//! Desktop search across saved snapshots and live observations.

use super::*;
use longhand_core::search::{DocRef, Field, Replacement, SearchIn, WebPart};
use longhand_core::items::Section;

fn find(ws: &Entity<Workspace>, query: &str, project: bool, cx: &mut VisualTestContext) {
    ws.update_in(cx, |ws, window, cx| {
        ws.open_search(false, project, window, cx);
        ws.search.panel.update(cx, |panel, cx| {
            panel.set_areas(SearchIn::ALL, cx);
            panel.set_query(query, window, cx);
            panel.set_replacement("Port", window, cx);
        });
    });
    cx.executor().advance_clock(SEARCH_DELAY * 2);
    cx.run_until_parked();
}

fn selected(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    ws.read_with(cx, |ws, cx| ws.panels.excerpts.selected_text(cx).unwrap())
}

#[gpui::test]
fn bookmark_search_keyboard_and_pointer(cx: &mut TestAppContext) {
    let suffix = format!("/{}/港🌊", "a".repeat(3500));
    let raw = excerpts::fixture(2, "First line\n海 港🌊 here")
        .replace("#map", &suffix)
        .replace("current.test", &format!("current.test{suffix}"))
        .replace("Ada", "Zoë 港🌊");
    let (_dir, root, ws, cx) = setup(&[("a.md", &raw), ("draft.md", "Draft")], cx);
    cx.simulate_resize(gpui::size(gpui::px(1280.), gpui::px(820.)));
    open_item(&ws, note("draft.md"), cx);
    find(&ws, "港🌊", true, cx);
    ws.update_in(cx, |ws, window, cx| ws.set_inspector_shown(false, window, cx));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(selected(&ws, cx), "港🌊");
    assert!(cx.debug_bounds("source-details").is_some());
    excerpts::click("search-row-1", cx);
    assert_eq!(selected(&ws, cx), "港🌊");
    assert!(cx.debug_bounds("source-details").is_none());
    let first = ws.read_with(cx, |ws, _| ws.panels.excerpts.selection().to_owned());
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    assert_eq!(selected(&ws, cx), "港🌊");
    assert!(ws.read_with(cx, |ws, cx| ws.panels.excerpts.snapshot(cx).unwrap().1.contains("old0")));
    cx.simulate_keystrokes("f4 f4");
    cx.run_until_parked();
    assert_eq!(selected(&ws, cx), "港🌊");
    assert_ne!(ws.read_with(cx, |ws, _| ws.panels.excerpts.selection().to_owned()), first);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.update(|window, cx| ws.read(cx).prose_editor(cx).unwrap().read(cx).text_focused(window, cx)));
    cx.simulate_keystrokes("shift-f4");
    cx.run_until_parked();
    assert_eq!(selected(&ws, cx), "港🌊");
    assert!(cx.update(|window, cx| ws.read(cx).inspector_has_focus(window, cx)));
    find(&ws, "old1", false, cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(selected(&ws, cx), "old1");
    assert_eq!(text(&ws, cx), "Tide");
    assert_eq!(read(&root, "notes/a.md"), raw);
    assert!(cx.opened_url().is_none());
    for (back, name) in [(true, "draft.md"), (false, "a.md")] {
        ws.update_in(cx, |ws, window, cx| {
            ws.travel(back, true, window, cx);
            assert!(ws.is_open(&note(name)));
        });
    }
}

#[gpui::test]
fn bookmark_search_rechecks_moved_and_reused_paths(cx: &mut TestAppContext) {
    let raw = excerpts::fixture(1, "Harbor");
    let (_dir, root, ws, cx) = setup(&[("a.md", &raw), ("draft.md", "Draft")], cx);
    open_item(&ws, note("draft.md"), cx);
    find(&ws, "Harbor", true, cx);
    let path = NotePath::page_path("notes/a.md").unwrap();
    ws.update_in(cx, |ws, window, cx| {
        ws.move_to_item_folder(&path, None, Section::Research, cx);
        ws.open_search_hit(0, true, window, cx);
        assert!(ws.is_open(&note("draft.md")));
    });
    cx.executor().advance_clock(SEARCH_DELAY * 2);
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(selected(&ws, cx), "Harbor");
    assert_eq!(ws.read_with(cx, |ws, _| ws.open_note_path().unwrap().to_project()), "research/a.md");
    open_item(&ws, note("draft.md"), cx);
    let file = root.join("research/a.md");
    for revised in [raw.replace("current.test", "revised.test"), excerpts::fixture(1, "Harbor")] {
        fs::write(&file, revised).unwrap();
        refresh(&ws, cx);
        ws.update_in(cx, |ws, window, cx| {
            ws.open_search_hit(0, true, window, cx);
            assert!(ws.is_open(&note("draft.md")));
        });
        cx.run_until_parked();
    }
    fs::remove_file(file).unwrap();
    refresh(&ws, cx);
    ws.update_in(cx, |ws, window, cx| {
        ws.open_search_hit(0, true, window, cx);
        assert!(ws.is_open(&note("draft.md")));
    });
    assert!(cx.opened_url().is_none());
}

#[gpui::test]
fn bookmark_search_keeps_both_editors_and_rechecks_restore(cx: &mut TestAppContext) {
    use crate::workspace::notes::bookmark::Change;
    use longhand_core::note::web::Source;
    use longhand_core::vcs::history::head_id;

    let raw = excerpts::fixture(1, "Harbor");
    let (_dir, root, ws, cx) = setup(&[("a.md", &raw), ("b.md", "Draft")], cx);
    open_item(&ws, note("a.md"), cx);
    let page = editor(&ws, cx);
    let source = Source {
        url: "https://new.example".into(), author: None, publication: None, accessed: None,
    };
    ws.update(cx, |ws, cx| {
        let mut origin = ws.bookmark_origin(cx).unwrap();
        ws.save_bookmark(&mut origin, &Change::Source(source), cx).unwrap();
    });
    let previous = head_id(&root).unwrap();
    find(&ws, "Harbor", true, cx);
    ws.update_in(cx, |ws, window, cx| {
        let doc = ws.history_doc().unwrap();
        ws.restore_version(&previous, &doc, "then", window, cx);
        ws.open_search_hit(0, true, window, cx);
        assert!(ws.panels.excerpts.snapshot(cx).is_none());
    });
    assert_eq!(read(&root, "notes/a.md"), raw);
    let restored = editor(&ws, cx);
    assert_ne!(page, restored);
    ws.update_in(cx, |ws, window, cx| ws.open_to_side(note("b.md"), window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("Unsaved draft");
    cx.run_until_parked();
    let other = editor(&ws, cx);
    let selection = other.read_with(cx, |editor, cx| editor.selection(cx));
    find(&ws, "Harbor", true, cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(selected(&ws, cx), "Harbor");
    assert_eq!(editor(&ws, cx), restored);
    ws.update_in(cx, |ws, window, cx| ws.switch_pane(window, cx));
    assert_eq!(editor(&ws, cx), other);
    assert_eq!(text(&ws, cx), "Unsaved draft");
    assert_eq!(other.read_with(cx, |editor, cx| editor.selection(cx)), selection);
    assert!(cx.opened_url().is_none());
}

#[gpui::test]
fn bookmark_search_failed_save_to_leave(cx: &mut TestAppContext) {
    let raw = excerpts::fixture(1, "Harbor");
    let (_dir, root, ws, cx) = setup(&[("a.md", &raw), ("draft.md", "")], cx);
    open_item(&ws, note("draft.md"), cx);
    cx.simulate_input("Unsaved");
    find(&ws, "Harbor", true, cx);
    fs::write(root.join("notes/draft.md"), "Changed").unwrap();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(asking(cx));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(text(&ws, cx), "Unsaved");
    assert_eq!(read(&root, "notes/a.md"), raw);
    assert!(cx.opened_url().is_none());
}

#[gpui::test]
fn bookmark_search_reveals_each_saved_field_without_editing(cx: &mut TestAppContext) {
    let raw = excerpts::fixture(2, "Port Port").replace("current.test", "port.test");
    let (_dir, root, ws, cx) = setup(&[("Port.md", &raw)], cx);
    open_item(&ws, note("Port.md"), cx);
    cx.simulate_resize(gpui::size(gpui::px(1280.), gpui::px(820.)));
    find(&ws, "Port", false, cx);
    let results = ws.read_with(cx, |ws, cx| ws.search.panel.read(cx).results().clone());
    assert_eq!(results.total, 8);
    for index in 0..results.total {
        let (_, hit) = results.hit(index).unwrap();
        let Field::Web(web) = &hit.field else { continue };
        ws.update_in(cx, |ws, window, cx| {
            ws.open_search_hit(index, true, window, cx);
            ws.replace_one(index, window, cx);
        });
        cx.run_until_parked();
        assert!(notice(&ws, cx).contains("source details"));
        ws.read_with(cx, |ws, cx| assert_eq!(ws.panels.excerpts.selected_text(cx).as_deref(), Some(hit.snippet.matched.as_str())));
        if let Some(id) = &web.excerpt_id {
            ws.read_with(cx, |ws, _| assert_eq!(ws.panels.excerpts.selection(), id));
            assert!(cx.debug_bounds("excerpt-detail").is_some());
        } else {
            assert!(cx.debug_bounds("source-details").is_some());
        }
        assert_eq!(text(&ws, cx), "Tide");
        assert_eq!(read(&root, "notes/Port.md"), raw);
    }
    find(&ws, "Ada", true, cx);
    ws.update_in(cx, |ws, window, cx| ws.confirm_replace_all(window, cx));
    assert!(!asking(cx));
    assert!(notice(&ws, cx).contains("excerpts"));
}

#[gpui::test]
fn bookmark_search_substitutes_both_panes_and_preserves_headers(cx: &mut TestAppContext) {
    let raw = excerpts::fixture(2, "Harbor");
    let header = raw.strip_suffix("Tide").unwrap();
    let (_dir, root, ws, cx) = setup(&[("map.md", &raw), ("closed.md", &raw)], cx);
    let research = root.join("research/map.md");
    fs::create_dir_all(research.parent().unwrap()).unwrap();
    fs::write(&research, &raw).unwrap();
    refresh(&ws, cx);
    open_item(&ws, note("map.md"), cx);
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("Harbor west");
    cx.run_until_parked();
    let side = BinderRef::Note(NotePath::page_path("research/map.md").unwrap());
    ws.update_in(cx, |ws, window, cx| ws.open_to_side(side, window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("Harbor east");
    cx.run_until_parked();
    find(&ws, "Harbor", true, cx);
    ws.update_in(cx, |ws, window, cx| {
        let corpus = ws.search_corpus(SearchIn::ALL, true, cx);
        assert_eq!(ws.search.panel.read(cx).results().total, 8);
        for (path, body) in [("notes/map.md", "Harbor west"), ("research/map.md", "Harbor east")] {
            let target = DocRef::Note(path.into());
            let doc = corpus.doc(&target).unwrap();
            assert_eq!(doc.text(&Field::Prose), Some(body));
            let field = doc.fields.iter().find(|(field, _)| matches!(field, Field::Web(web) if web.part == WebPart::Text)).unwrap().0.clone();
            let edits = [
                Replacement { field: Field::Name, range: 0..3, found: "map".into(), with: "new".into() },
                Replacement { field: Field::Prose, range: 0..6, found: "Harbor".into(), with: "Port".into() },
                Replacement { field, range: 0..6, found: "Harbor".into(), with: "Port".into() },
            ];
            assert!(ws.apply_replacements(&target, &edits, window, cx).is_err());
            assert_eq!(ws.search_corpus(SearchIn::ALL, true, cx).doc(&target).unwrap().text(&Field::Prose), Some(body));
        }
        ws.search.panel.update(cx, |panel, cx| panel.set_show_replace(true, cx));
        assert_eq!(ws.replacement_title(cx).as_deref(), Some("Replace 1 match in 1 document?"));
        ws.replace_all(window, cx);
    });
    cx.run_until_parked();
    assert_eq!(read(&root, "notes/map.md"), format!("{header}Port west"));
    assert_eq!(read(&root, "notes/closed.md"), raw);
    assert_eq!(read(&root, "research/map.md"), format!("{header}Harbor east"));
    assert_eq!(head_summary(&root), "Replace “Harbor” with “Port”: 1 in 1 document");
    ws.update_in(cx, |ws, window, cx| {
        ws.search.panel.update(cx, |panel, cx| panel.set_areas(SearchIn::ALL, cx));
        assert_eq!(ws.replacement_title(cx).as_deref(), Some("Replace 1 match in 1 document?"));
        ws.replace_all(window, cx);
    });
    cx.run_until_parked();
    assert_eq!(read(&root, "research/map.md"), format!("{header}Port east"));
}

#[gpui::test]
fn bookmark_search_counts_beyond_the_display_limit(cx: &mut TestAppContext) {
    let quote = "Harbor ".repeat(longhand_core::search::MAX_HITS);
    let raw = excerpts::fixture(1, &quote);
    let (_dir, root, ws, cx) = setup(&[("a.md", &raw), ("b.md", "Harbor Harbor"), ("c.md", "Harbor")], cx);
    find(&ws, "Harbor", true, cx);
    ws.update_in(cx, |ws, window, cx| {
        let results = ws.search.panel.read(cx).results();
        assert_eq!(results.total, longhand_core::search::MAX_HITS + 3);
        assert_eq!(results.listed(), longhand_core::search::MAX_HITS);
        assert_eq!(ws.replacement_title(cx).as_deref(), Some("Replace 3 matches in 2 documents?"));
        ws.replace_all(window, cx);
    });
    cx.run_until_parked();
    assert_eq!(read(&root, "notes/a.md"), raw);
    assert_eq!(read(&root, "notes/b.md"), "Port Port");
    assert_eq!(read(&root, "notes/c.md"), "Port");
    assert_eq!(head_summary(&root), "Replace “Harbor” with “Port”: 3 in 2 documents");
    ws.update_in(cx, |ws, window, cx| ws.confirm_replace_all(window, cx));
    assert!(!asking(cx));
}

#[gpui::test]
fn bookmark_search_invalidates_source_after_publication(cx: &mut TestAppContext) {
    let raw = excerpts::fixture(1, "Tide");
    let (_dir, root, ws, cx) = setup(&[("map.md", &raw)], cx);
    open_item(&ws, note("map.md"), cx);
    for (url, author) in [("https://current.test", "Ada"), ("https://port.test", "Ada")] {
        find(&ws, "current.test", false, cx);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(cx.debug_bounds("source-details").is_some());
        run(crate::workspace::notes::EditBookmarkSource, cx);
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input(url);
        cx.simulate_keystrokes("tab ctrl-a");
        cx.simulate_input(author);
        source::click("save-web-source", cx);
        assert!(!ws.read_with(cx, |ws, _| ws.panels.excerpts.has_source_match()));
        let saved = read(&root, "notes/map.md");
        assert!(saved.contains(url) && saved.contains(author));
    }
}

#[gpui::test]
fn bookmark_search_protects_edited_opening_fences(cx: &mut TestAppContext) {
    let raw = "```longhand-web-v1\n{\"url\":\"https://harbor.test\"}\n{\"text\":\"Harbor\"}\n```\nHarbor";
    let (_dir, root, ws, cx) = setup(&[("map.md", raw)], cx);
    let research = root.join("research/map.md");
    fs::create_dir_all(research.parent().unwrap()).unwrap();
    fs::write(&research, raw).unwrap();
    refresh(&ws, cx);
    open_item(&ws, note("map.md"), cx);
    let broken = raw.strip_prefix('`').unwrap();
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(broken.into()));
    cx.simulate_keystrokes("ctrl-a ctrl-v");
    cx.run_until_parked();
    let side = BinderRef::Note(NotePath::page_path("research/map.md").unwrap());
    ws.update_in(cx, |ws, window, cx| ws.open_to_side(side, window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-a ctrl-v");
    cx.run_until_parked();
    find(&ws, "Harbor", true, cx);
    ws.update_in(cx, |ws, window, cx| {
        ws.search.panel.update(cx, |panel, cx| {
            panel.set_show_replace(true, cx);
            panel.set_areas(SearchIn::ALL, cx);
        });
        let corpus = ws.search_corpus(SearchIn::ALL, true, cx);
        for path in ["notes/map.md", "research/map.md"] {
            let doc = corpus.doc(&DocRef::Note(path.into())).unwrap();
            assert_eq!(doc.text(&Field::Prose), Some(broken));
            assert_eq!(doc.protected_end, broken.len() - "Harbor".len());
        }
        assert_eq!(ws.replacement_title(cx).as_deref(), Some("Replace 2 matches in 2 documents?"));
        ws.replace_all(window, cx);
    });
    cx.run_until_parked();
    let expected = broken.strip_suffix("Harbor").unwrap().to_owned() + "Port";
    for path in ["notes/map.md", "research/map.md"] {
        assert_eq!(read(&root, path), expected);
    }
}

#[gpui::test]
fn bookmark_search_switches_from_raw_to_fields_on_reopen(cx: &mut TestAppContext) {
    let raw = "```longhand-web-v99\nHarbor";
    let (_dir, root, ws, cx) = setup(&[("a.md", raw), ("b.md", "Other")], cx);
    open_item(&ws, note("a.md"), cx);
    find(&ws, "Harbor", false, cx);
    cx.simulate_keystrokes("enter escape");
    cx.run_until_parked();
    assert_eq!(editor(&ws, cx).read_with(cx, |editor, cx| editor.selection(cx)), raw.len() - 6..raw.len());
    ws.update_in(cx, |ws, window, cx| {
        ws.replace_one(0, window, cx);
        assert!(ws.replacement_title(cx).is_none());
        ws.focus_open(window, cx);
    });
    let repaired = excerpts::fixture(1, "Harbor");
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(repaired.clone()));
    cx.simulate_keystrokes("ctrl-a ctrl-v");
    autosave(cx);
    assert_eq!(read(&root, "notes/a.md"), repaired);
    let field = |ws: &Workspace, cx: &gpui::App| {
        ws.search.panel.read(cx).results().hit(0).unwrap().1.field.clone()
    };
    find(&ws, "Harbor", false, cx);
    assert_eq!(ws.read_with(cx, field), Field::Prose);
    open_item(&ws, note("b.md"), cx);
    open_item(&ws, note("a.md"), cx);
    find(&ws, "Harbor", false, cx);
    assert!(matches!(ws.read_with(cx, field), Field::Web(web) if web.part == WebPart::Text));
}

#[gpui::test]
fn web_replacement_tracks_live_fences_in_both_panes(cx: &mut TestAppContext) {
    check_repair(cx, "```longhand-web-v2\nHarbor\nbroken\nHarbor\n```\nHarbor");
}

#[gpui::test]
fn web_replacement_protects_shifted_opener(cx: &mut TestAppContext) {
    check_repair(cx, "\n```\nHarbor\n```\nHarbor");
}

#[gpui::test]
fn web_replacement_protects_erased_opening_versions(cx: &mut TestAppContext) {
    check_repair(cx, "```\nHarbor\n```\nHarbor");
}

fn check_repair(cx: &mut TestAppContext, shifted: &str) {
    let raw = "```longhand-web-v2\nHarbor\n```\nHarbor";
    let (_dir, root, ws, cx) = setup(&[("map.md", raw), ("closed.md", raw)], cx);
    let research = root.join("research/chart.md");
    fs::create_dir_all(root.join("research")).unwrap();
    fs::write(&research, raw).unwrap();
    refresh(&ws, cx);
    open_item(&ws, note("map.md"), cx);
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(shifted.to_owned()));
    cx.simulate_keystrokes("ctrl-a ctrl-v");
    cx.run_until_parked();
    let chart = BinderRef::Note(NotePath::page_path("research/chart.md").unwrap());
    ws.update_in(cx, |ws, window, cx| ws.open_to_side(chart, window, cx));
    cx.run_until_parked();
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(shifted.to_owned()));
    cx.simulate_keystrokes("ctrl-a ctrl-v");
    cx.run_until_parked();
    let target = DocRef::Note("research/chart.md".into());
    ws.update_in(cx, |ws, window, cx| {
        let corpus = ws.search_corpus(SearchIn::ALL, true, cx);
        let current = corpus.doc(&target).unwrap();
        assert_eq!(current.text(&Field::Prose), Some(shifted));
        assert_eq!(current.protected_end, shifted.len() - "Harbor".len());
        let stale = shifted.rfind("Harbor\n").unwrap();
        let edits = [
            Replacement { field: Field::Name, range: 0..5, found: "chart".into(), with: "new".into() },
            Replacement { field: Field::Prose, range: stale..stale + 6, found: "Harbor".into(), with: "Port".into() },
        ];
        assert!(ws.apply_replacements(&target, &edits, window, cx).is_err());
        assert_eq!(fs::read_to_string(&research).unwrap(), raw);
        ws.search.panel.update(cx, |panel, cx| {
            panel.set_entire_project(true, window, cx);
            panel.set_areas(SearchIn { research: false, ..SearchIn::ALL }, cx);
            panel.set_query("Harbor", window, cx);
            panel.set_replacement("Port", window, cx);
        });
        assert_eq!(ws.replacement_title(cx).as_deref(), Some("Replace 2 matches in 2 documents?"));
        ws.replace_all(window, cx);
    });
    cx.run_until_parked();
    let expected = format!("{}Port", shifted.strip_suffix("Harbor").unwrap());
    assert_eq!(read(&root, "notes/map.md"), expected);
    assert_eq!(read(&root, "notes/closed.md"), "```longhand-web-v2\nHarbor\n```\nPort");
    assert_eq!(text(&ws, cx), shifted);
    ws.update_in(cx, |ws, window, cx| {
        let target = DocRef::Note("notes/map.md".into());
        let edits = [
            Replacement { field: Field::Name, range: 0..3, found: "map".into(), with: "new".into() },
            Replacement { field: Field::Prose, range: 0..3, found: "```".into(), with: "bad".into() },
        ];
        assert!(ws.apply_replacements(&target, &edits, window, cx).is_err());
        ws.search.panel.update(cx, |panel, cx| panel.set_areas(SearchIn::ALL, cx));
        assert_eq!(ws.replacement_title(cx).as_deref(), Some("Replace 1 match in 1 document?"));
        ws.replace_all(window, cx);
    });
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(research).unwrap(), expected);
}
