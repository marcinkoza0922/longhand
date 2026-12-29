//! Web page editing through the workspace, including retained editors.
mod capture;

use super::*;
mod recovery;
mod paste;
mod source;
mod excerpts;
mod search;
mod delete;

const HEADER: &str = "```longhand-web-v1\r\n{ \"url\":\"https://example.test\",\"extra\":42 }\r\n```\r\n";
const BODY: &str = "[https://example.test/label][missing] https://example.test/map";

fn web_menu(row: &'static str, plus: bool, cx: &mut VisualTestContext) {
    click_menu(row, plus, "menu-item-Add web page…", cx);
}

fn click_menu(row: &'static str, plus: bool, item: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(row).unwrap_or_else(|| panic!("Missing {row}"));
    let at = gpui::point(bounds.left() + gpui::px(60.), bounds.center().y);
    let modifiers = gpui::Modifiers::none();
    if plus {
        cx.simulate_mouse_move(at, None, modifiers);
        cx.run_until_parked();
        let button = Box::leak(row.replace("binder-row-", "binder-add-").into_boxed_str());
        let at = cx.debug_bounds(button).unwrap().center();
        cx.simulate_click(at, modifiers);
    } else {
        cx.simulate_mouse_down(at, gpui::MouseButton::Right, modifiers);
        cx.simulate_mouse_up(at, gpui::MouseButton::Right, modifiers);
    }
    cx.run_until_parked();
    assert!(cx.debug_bounds("menu-item-New page…").is_some());
    let add = cx.debug_bounds(item).unwrap();
    cx.simulate_click(add.center(), modifiers);
    cx.run_until_parked();
}

#[gpui::test]
fn binder_web_page_uses_the_clicked_row(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(&[("Draft.md", ""), ("A/B/Page.md", ""), ("A/B/Map.png", "")], cx);
    fs::create_dir_all(root.join("research/A/B")).unwrap();
    fs::write(root.join("research/A/B/Page.md"), "").unwrap();
    fs::write(root.join("research/A/B/Map.png"), "").unwrap();
    refresh(&ws, cx);
    open_item(&ws, note("Draft.md"), cx);
    ws.update_in(cx, |ws, window, cx| ws.open_to_side(note("A/B/Page.md"), window, cx));
    for (row, expected, folder) in [
        ("binder-row-group:notes", "Notes", true),
        ("binder-row-group:research", "Research", true),
        ("binder-row-note-folder:A/B", "Notes / A/B", true),
        ("binder-row-research-folder:A/B", "Research / A/B", true),
        ("binder-row-note:A/B/Page.md", "Notes / A/B", false),
        ("binder-row-research-page:A/B/Page.md", "Research / A/B", false),
        ("binder-row-note-file:A/B/Map.png", "Notes / A/B", false),
        ("binder-row-research:A/B/Map.png", "Research / A/B", false),
    ] {
        for plus in [false, true] {
            if plus && !folder { continue; }
            select(&ws, &note("A/B/Page.md"), cx);
            select(&ws, &BinderRef::Note(NotePath::page_path("research/A/B/Page.md").unwrap()), cx);
            select(&ws, &note("Draft.md"), cx);
            web_menu(row, plus, cx);
            assert_eq!(crate::picker::testing::rows(cx).first().map(String::as_str), Some(expected));
            cx.simulate_keystrokes("escape");
            cx.run_until_parked();
        }
    }
}

#[gpui::test]
fn web_page_collision_retry_and_reveal(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(&[("A/B/Map.md", "Existing")], cx);
    open_item(&ws, note("A/B/Map.md"), cx);
    cx.simulate_keystrokes("ctrl-1 ctrl-f");
    cx.simulate_input("Map");
    cx.run_until_parked();
    web_menu("binder-row-note:A/B/Map.md", false, cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_input("https://example.test/port");
    cx.simulate_keystrokes("tab");
    answer("map", cx);
    assert_eq!(read(&root, "notes/A/B/Map.md"), "Existing");
    assert!(!root.join("notes/A/B/map.md").exists());
    cx.simulate_keystrokes("ctrl-a");
    answer("Port", cx);
    assert!(read(&root, "notes/A/B/Port.md").contains("https://example.test/port"));
    assert!(notice(&ws, cx).contains("notes/A/B/Port.md"));
    assert!(ws.read_with(cx, |ws, cx| ws.binder_filter.read(cx).value() == "Map"));
    let reveal = cx.debug_bounds("clear-binder-filter").unwrap();
    cx.simulate_click(reveal.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert!(rows(&ws, cx).contains(&"note:A/B/Port.md".to_owned()));
}

#[gpui::test]
fn web_page_cancels_stale_submissions(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(&[("Draft.md", ""), ("Other.md", "")], cx);
    open_item(&ws, note("Draft.md"), cx);
    ws.update_in(cx, |ws, window, cx| ws.open_to_side(note("Other.md"), window, cx));
    cx.run_until_parked();
    for shutdown in [false, true] {
        run(crate::workspace::notes::AddWebPage, cx);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        cx.simulate_input("https://example.test");
        cx.simulate_keystrokes("tab");
        cx.simulate_input("Stale");
        ws.update(cx, |ws, cx| {
            if shutdown { ws.shutdown(cx); } else { ws.lead_other(cx); }
        });
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(!root.join("notes/Stale.md").exists());
        assert!(!asking(cx));
    }
}

#[gpui::test]
fn web_replacement_tracks_live_fences_in_both_panes(cx: &mut TestAppContext) {
    check_repair(cx, "```longhand-web-v2\nHarbor\nbroken\nHarbor\n```\nHarbor");
}

#[gpui::test]
fn web_replacement_protects_erased_opening_versions(cx: &mut TestAppContext) {
    check_repair(cx, "```\nHarbor\n```\nHarbor");
}

fn check_repair(cx: &mut TestAppContext, shifted: &str) {
    use longhand_core::search::{DocRef, Field, Replacement, SearchIn};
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

#[gpui::test]
fn web_replacement_keeps_repaired_offsets_during_a_rename(cx: &mut TestAppContext) {
    let raw = "```longhand-web-v1\n{}\n```\nHarbor";
    let (_dir, root, ws, cx) = setup(&[("Harbor.md", raw)], cx);
    open_item(&ws, note("Harbor.md"), cx);
    let fixed = format!("{HEADER}Harbor");
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(fixed));
    cx.simulate_keystrokes("ctrl-a ctrl-v");
    autosave(cx);
    ws.update_in(cx, |ws, window, cx| {
        ws.search.panel.update(cx, |panel, cx| {
            panel.set_entire_project(true, window, cx);
            panel.set_scope(longhand_core::search::Scope::Everything, cx);
            panel.set_query("Harbor", window, cx);
            panel.set_replacement("Port", window, cx);
        });
        ws.replace_all(window, cx);
    });
    cx.run_until_parked();
    assert_eq!(read(&root, "notes/Port.md"), format!("{HEADER}Port"));
    assert_eq!(text(&ws, cx), format!("{HEADER}Port"));
}

#[gpui::test]
fn web_replacement_explains_protected_hits_beyond_the_display_limit(cx: &mut TestAppContext) {
    let header = format!("```longhand-web-v3\n{}\n```\n", "Harbor ".repeat(longhand_core::search::MAX_HITS));
    let (_dir, root, ws, cx) = setup(&[("a.md", &header), ("b.md", "Harbor")], cx);
    cx.simulate_keystrokes("ctrl-shift-f");
    cx.simulate_input("Harbor");
    ws.update_in(cx, |ws, window, cx| {
        ws.search.panel.update(cx, |panel, cx| {
            panel.set_scope(longhand_core::search::Scope::Everything, cx);
            panel.set_replacement("Port", window, cx);
        });
    });
    cx.executor().advance_clock(SEARCH_DELAY * 2);
    cx.run_until_parked();
    ws.update_in(cx, |ws, window, cx| {
        ws.replace_one(0, window, cx);
        assert_eq!(ws.replacement_title(cx).as_deref(), Some("Replace 1 match in 1 document?"));
        ws.confirm_replace_all(window, cx);
    });
    assert!(asking(cx));
    cx.simulate_keystrokes("escape");
    ws.update_in(cx, |ws, window, cx| ws.replace_all(window, cx));
    cx.run_until_parked();
    assert_eq!(read(&root, "notes/a.md"), header);
    assert_eq!(read(&root, "notes/b.md"), "Port");
    assert_eq!(head_summary(&root), "Replace “Harbor” with “Port”: 1 in 1 document");
    ws.update_in(cx, |ws, window, cx| ws.confirm_replace_all(window, cx));
    assert!(!asking(cx));
    assert!(notice(&ws, cx).contains("Repair"));
}

fn refresh(ws: &Entity<Workspace>, cx: &mut VisualTestContext) {
    ws.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
}

fn editor(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Entity<crate::editor::SceneEditor> {
    ws.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap())
}

#[gpui::test]
fn bookmark_history_shows_source_and_excerpt_changes_in_both_roots(cx: &mut TestAppContext) {
    use crate::history_view::DiffKind;
    let first = format!("{HEADER}{BODY}");
    let second = first.replace("extra\":42", "extra\":43").replace("```\r\n[", concat!(
        r#"{"id":"3dc30c85-d183-4a70-b778-4d8a877c99c6","text":"Tide","url":"https://example.test/old"}"#,
        "\r\n```\r\n["
    ));
    let (_dir, root, ws, cx) = setup(&[("map.md", &first)], cx);
    fs::write(root.join("research/chart.md"), &first).unwrap();
    refresh(&ws, cx);
    ws.update(cx, |ws, cx| assert!(ws.commit_blocking(Some("Before".into()), cx)));
    for path in ["notes/map.md", "research/chart.md"] {
        open_item(&ws, BinderRef::Note(NotePath::page_path(path).unwrap()), cx);
        let doc = ws.read_with(cx, |ws, _| ws.history_doc().unwrap());
        assert!(matches!(doc.kind, DiffKind::Lines));
        fs::write(root.join(path), &second).unwrap();
        refresh(&ws, cx);
        ws.update(cx, |ws, cx| assert!(ws.commit_blocking(Some("After".into()), cx)));
        let diff = longhand_core::diff::lines(&first, &second);
        let lines: Vec<_> = diff.hunks.iter().flat_map(|h| &h.lines).map(|line| line.text()).collect();
        assert!(lines.iter().any(|line| line.contains("extra\":43")));
        assert!(lines.iter().any(|line| line.contains("Tide")));
        let rows = longhand_core::vcs::history::log(&root, Some(path), 10).unwrap().commits;
        let revision = &rows[1].id;
        ws.update_in(cx, |ws, window, cx| ws.restore_version(revision, &doc, "then", window, cx));
        assert_eq!(read(&root, path), first);
        assert_eq!(text(&ws, cx), BODY);
    }
}

#[gpui::test]
fn web_observations_follow_header_changes_in_both_roots(cx: &mut TestAppContext) {
    let file = format!("{HEADER}{BODY}");
    let (_dir, root, ws, cx) = setup(&[("map.md", &file)], cx);
    let research = root.join("research/chart.md");
    fs::create_dir_all(root.join("research")).unwrap();
    fs::write(&research, &file).unwrap();
    refresh(&ws, cx);
    open_item(&ws, note("map.md"), cx);
    let first = editor(&ws, cx);
    assert_eq!(text(&ws, cx), BODY);
    first.read_with(cx, |e, _| assert_eq!(e.web_stats(), (1, 1)));
    cx.simulate_keystrokes("right left");
    cx.run_until_parked();
    first.read_with(cx, |e, _| assert_eq!(e.web_stats(), (1, 1)));
    assert_eq!(read(&root, "notes/map.md"), file);
    let chart = BinderRef::Note(NotePath::page_path("research/chart.md").unwrap());
    ws.update_in(cx, |ws, window, cx| ws.open_to_side(chart, window, cx));
    cx.run_until_parked();
    assert_eq!(text(&ws, cx), BODY);
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("New observations");
    autosave(cx);
    assert_eq!(fs::read_to_string(&research).unwrap(), format!("{HEADER}New observations"));
    let changed = file.replace("42", "123");
    write(&root, "map.md", &changed);
    refresh(&ws, cx);
    ws.read_with(cx, |ws, cx| {
        let beside = ws.beside.as_ref().unwrap().open.as_ref().unwrap();
        assert_ne!(beside.prose(cx).unwrap(), first);
    });
    assert_eq!(text(&ws, cx), "New observations");
    cx.simulate_input(" local");
    let local = text(&ws, cx);
    let external = changed.replace(BODY, "New observations");
    fs::write(&research, &external).unwrap();
    refresh(&ws, cx);
    ws.update(cx, |ws, cx| ws.keep_open(cx));
    assert_eq!(text(&ws, cx), local);
    assert_eq!(fs::read_to_string(&research).unwrap(), external);
    ws.read_with(cx, |ws, _| assert!(matches!(ws.pane.save_state, SaveState::Conflict)));
    ws.update_in(cx, |ws, window, cx| ws.reload_open(window, cx));
    assert_eq!(text(&ws, cx), "New observations");
    assert_eq!(read(&root, "notes/map.md"), changed);
}

#[gpui::test]
fn web_repair_stays_raw_until_reopened(cx: &mut TestAppContext) {
    let raw = format!("```longhand-web-v1\n{{}}\n```\n{BODY}");
    let (_dir, root, ws, cx) = setup(&[("a.md", &raw), ("b.md", "Other")], cx);
    open_item(&ws, note("a.md"), cx);
    assert_eq!(text(&ws, cx), raw);
    let original = editor(&ws, cx);
    original.read_with(cx, |e, _| assert_eq!(e.web_stats(), (0, 0)));
    let fixed = raw.replace("{}", r#"{"url":"https://example.test"}"#);
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(fixed.clone()));
    cx.simulate_keystrokes("ctrl-a ctrl-v");
    cx.run_until_parked();
    assert_eq!(text(&ws, cx), fixed);
    autosave(cx);
    cx.simulate_keystrokes("ctrl-z");
    autosave(cx);
    assert_eq!(read(&root, "notes/a.md"), raw);
    cx.simulate_keystrokes("ctrl-y");
    autosave(cx);
    assert_eq!(read(&root, "notes/a.md"), fixed);
    original.read_with(cx, |e, _| assert_eq!(e.web_stats(), (0, 0)));
    open_item(&ws, note("b.md"), cx);
    open_item(&ws, note("a.md"), cx);
    assert_eq!(text(&ws, cx), BODY);
    let retained = editor(&ws, cx);
    open_item(&ws, note("b.md"), cx);
    write(&root, "a.md", BODY);
    refresh(&ws, cx);
    open_item(&ws, note("a.md"), cx);
    assert_ne!(editor(&ws, cx), retained);
    assert_eq!(text(&ws, cx), BODY);
}

#[gpui::test]
fn web_actions_refuse_live_repairs_and_stale_pickers(cx: &mut TestAppContext) {
    use longhand_core::note::web::COPY_OBSERVATIONS;
    let raw = "```longhand-web-v1\n{}\n```\nMap";
    let (_dir, root, ws, cx) = setup(&[("a.md", raw), ("b.md", "Plain")], cx);
    open_item(&ws, note("a.md"), cx);
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(format!("{HEADER}Map")));
    cx.simulate_keystrokes("ctrl-a ctrl-v");
    cx.run_until_parked();
    for command in ["choose note template", "move to codex"] {
        cx.simulate_keystrokes("ctrl-shift-p");
        cx.run_until_parked();
        answer(command, cx);
        ws.read_with(cx, |ws, _| assert_eq!(ws.notice.as_deref(), Some(COPY_OBSERVATIONS)));
    }
    run(SetNoteTemplate, cx);
    run(MoveToCodex, cx);
    assert_eq!(read(&root, "notes/a.md"), raw);
    assert_eq!(text(&ws, cx), format!("{HEADER}Map"));
    open_item(&ws, note("b.md"), cx);
    for template in [true, false] {
        if template { run(SetNoteTemplate, cx); } else { run(MoveToCodex, cx); }
        write(&root, "b.md", HEADER);
        ws.update(cx, |ws, _| ws.project.reload_note(&path("b.md")).unwrap());
        answer("character", cx);
        ws.read_with(cx, |ws, _| assert_eq!(ws.notice.as_deref(), Some(COPY_OBSERVATIONS)));
        assert_eq!(read(&root, "notes/b.md"), HEADER);
        write(&root, "b.md", "Plain");
        ws.update(cx, |ws, _| ws.project.reload_note(&path("b.md")).unwrap());
    }
}

#[gpui::test]
fn web_inbox_keeps_records_for_open_and_closed_captures(cx: &mut TestAppContext) {
    let original = format!("{HEADER}Observations");
    let (_dir, root, ws, cx) = setup(&[("Inbox.md", &original), ("a.md", "Selection")], cx);
    open_item(&ws, note("a.md"), cx);
    cx.simulate_keystrokes("ctrl-a");
    run(crate::workspace::SendSelectionToNotes, cx);
    let closed = read(&root, "notes/Inbox.md");
    assert!(closed.starts_with(&original) && closed.ends_with("Selection\n"));
    open_item(&ws, note("Inbox.md"), cx);
    cx.simulate_keystrokes("ctrl-shift-j");
    cx.run_until_parked();
    cx.simulate_input("Quick capture");
    cx.simulate_keystrokes("ctrl-enter ctrl-s");
    cx.run_until_parked();
    let saved = read(&root, "notes/Inbox.md");
    assert!(saved.starts_with(&closed) && saved.ends_with("Quick capture\n"));
    assert_eq!(saved.strip_prefix(HEADER).unwrap(), text(&ws, cx));
}

mod changes;

#[gpui::test]
fn add_web_page_from_picker(cx: &mut TestAppContext) {
    use crate::workspace::notes::AddWebPage;
    let (_dir, root, ws, cx) = setup(&[("Maps/Port/Old.md", "")], cx);
    fs::remove_dir(root.join("research")).unwrap();
    assert!(!root.join("research").exists());
    let url = "HTTPS://Example.test:443/harbor#é";
    run(AddWebPage, cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    answer("invalid", cx);
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input(url);
    cx.simulate_keystrokes("tab");
    cx.simulate_input("Map.md");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(root.join("notes/Map.md").exists(), "{:?}", rows(&ws, cx));
    assert!(!root.join("research").exists());
    cx.simulate_input("Observation");
    assert_eq!(text(&ws, cx), "Observation");

    run(AddWebPage, cx);
    answer("Research", cx);
    cx.simulate_input(url);
    cx.simulate_keystrokes("tab");
    cx.simulate_input("Chart");
    cx.simulate_keystrokes("tab");
    cx.simulate_input("Ada");
    cx.simulate_keystrokes("tab tab");
    answer("2023-02-29", cx);
    assert!(!root.join("research").exists());
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("2024-02-29");
    cx.run_until_parked();
    let create = cx.debug_bounds("create-web-page").unwrap();
    cx.simulate_click(create.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    let saved = read(&root, "research/Chart.md");
    assert!(saved.contains(url) && saved.contains("Ada") && saved.contains("2024-02-29"));

    run(AddWebPage, cx);
    assert!(crate::picker::testing::rows(cx).iter().any(|row| row == "Notes / Maps/Port"));
    answer("Port", cx);
    cx.simulate_input(url);
    cx.simulate_keystrokes("tab");
    answer("New", cx);
    assert!(root.join("notes/Maps/Port/New.md").exists());
    assert_eq!(read(&root, "notes/Maps/Port/New.md"), read(&root, "notes/Map.md").replace("Observation", ""));
    run(AddWebPage, cx);
    answer("Notes", cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("create-web-page").is_none());
    assert!(cx.opened_url().is_none());
}

#[gpui::test]
fn add_web_page_from_palette_retains_entries_on_submit(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(&[], cx);
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.run_until_parked();
    answer("bookmark", cx);
    let destinations = crate::picker::testing::rows(cx);
    assert_eq!(destinations.first().map(String::as_str), Some("Notes"));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let url = "https://example.test/harbor";
    answer(url, cx);
    assert!(ws.read_with(cx, |ws, _| ws.open_note_path().is_none()));
    answer("bad/name", cx);
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("Harbor.MD");
    cx.simulate_keystrokes("tab");
    answer("Ada\u{2028}Lee", cx);
    assert!(!root.join("notes/Harbor.md").exists());
    cx.simulate_keystrokes("ctrl-a");
    answer("Ada Lee", cx);
    let saved = read(&root, "notes/Harbor.md");
    assert!(saved.contains(url) && saved.contains("Ada Lee"));
    assert!(!saved.contains("accessed") && !saved.contains("publication"));
    assert!(text(&ws, cx).is_empty());
}
