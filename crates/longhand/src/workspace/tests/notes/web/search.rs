//! Desktop search across saved snapshots and live observations.

use super::*;
use longhand_core::search::{DocRef, Field, Replacement, SearchIn, WebPart};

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
fn bookmark_search_switches_from_raw_to_fields_on_reopen(cx: &mut TestAppContext) {
    let raw = "```longhand-web-v99\nHarbor";
    let (_dir, root, ws, cx) = setup(&[("a.md", raw), ("b.md", "Other")], cx);
    open_item(&ws, note("a.md"), cx);
    find(&ws, "Harbor", false, cx);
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
