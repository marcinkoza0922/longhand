//! Local sources, protected replacement and checkpoints.
use super::*;
use longhand_core::note::bookmark::Bookmark;
use longhand_core::vcs::history;

fn source(author: &str) -> Bookmark {
    Bookmark {
        address: "https://EXAMPLE.org/Calder".into(),
        author: author.into(),
        excerpt: "Calder -->\nwater".into(),
        ..Bookmark::default()
    }
}

#[gpui::test]
fn every_source_edit_has_a_recoverable_predecessor(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(&[], cx);
    workspace.update(cx, |ws, cx| {
        for research in [false, true] {
            let path = ws
                .project
                .create_bookmark(None, "Water", research, source("One"))
                .unwrap();
            for (old, new) in [("One", "Two"), ("Two", "Three")] {
                ws.save_source(&path, &source(old), source(new), cx)
                    .unwrap();
            }
            let file = path.to_project();
            let log = history::log(&root, Some(&file), 10).unwrap();
            assert_eq!(log.commits.len(), 2);
            for (commit, author) in log.commits.iter().zip(["Two", "One"]) {
                let bytes = history::file_at(&root, &commit.id, &file).unwrap().unwrap();
                let note =
                    longhand_core::note::Note::parse(&path, std::str::from_utf8(&bytes).unwrap());
                assert_eq!(note.bookmark(), Some(&source(author)));
            }
            let vcs = ws.vcs.take();
            assert!(
                ws.save_source(&path, &source("Three"), source("Four"), cx)
                    .is_err()
            );
            assert_eq!(
                ws.project.note(&path).unwrap().bookmark(),
                Some(&source("Three"))
            );
            ws.vcs = vcs;
        }
    });
}

#[gpui::test]
fn replace_only_observations(cx: &mut TestAppContext) {
    let header = "<!-- longhand-bookmark {\"address\":\"https://example.org/Calder\",\"excerpt\":\"Calder\"} -->\n";
    let page = format!("{header}Calder");
    let damaged = "<!-- longhand-bookmark {Calder} -->\nCalder";
    let (_dir, root, workspace, cx) =
        setup(&[("A.md", &page), ("B.md", &page), ("C.md", damaged)], cx);
    open_item(&workspace, note("A.md"), cx);
    assert_eq!(text(&workspace, cx), "Calder");
    cx.simulate_keystrokes("ctrl-shift-f");
    cx.simulate_input("Calder");
    workspace.update(cx, |ws, cx| {
        ws.search.panel.update(cx, |panel, cx| {
            panel.set_scope(longhand_core::search::Scope::Everything, cx)
        })
    });
    cx.executor().advance_clock(SEARCH_DELAY * 2);
    cx.run_until_parked();
    workspace.update_in(cx, |ws, window, cx| {
        assert_eq!(ws.search.panel.read(cx).results().total, 2);
        ws.search
            .panel
            .update(cx, |panel, cx| panel.set_replacement("Kade", window, cx));
        ws.replace_all(window, cx);
    });
    cx.run_until_parked();
    for file in ["notes/A.md", "notes/B.md"] {
        assert_eq!(read(&root, file), format!("{header}Kade"));
    }
    assert_eq!(read(&root, "notes/C.md"), damaged);
}

#[gpui::test]
fn add_web_page_from_keyboard(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(&[], cx);
    select(&workspace, &NOTES, cx);
    cx.simulate_keystrokes("ctrl-1");
    cx.run_until_parked();
    run(crate::workspace::notes::AddWebPage, cx);
    answer("https://example.org/Book", cx);
    assert!(asking(cx), "a title is required");
    cx.simulate_keystrokes("tab");
    cx.simulate_input("Reading");
    cx.simulate_keystrokes("shift-tab enter");
    cx.run_until_parked();
    assert_eq!(open_id(&workspace, cx), "note:Reading.md");
    cx.simulate_input("My thoughts");
    autosave(cx);
    let saved = read(&root, "notes/Reading.md");
    assert!(saved.contains("https://example.org/Book"));
    assert!(saved.ends_with("My thoughts"));
}

#[gpui::test]
fn edit_provider_details_beside_observations(cx: &mut TestAppContext) {
    let video =
        "<!-- longhand-bookmark {\"address\":\"https://youtu.be/abcdef_-123?t=1\"} -->\nBell";
    let article = "<!-- longhand-bookmark {\"address\":\"https://en.wikipedia.org/wiki/Dover#Port\"} -->\nHarbour";
    let (_dir, root, workspace, cx) = setup(&[("Video.md", video), ("Port.md", article)], cx);
    open_item(&workspace, note("Video.md"), cx);
    cx.run_until_parked();
    let edit = cx.debug_bounds("edit-moments").unwrap().center();
    cx.simulate_click(edit, gpui::Modifiers::none());
    cx.run_until_parked();
    cx.simulate_input("1:90");
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    assert!(asking(cx));
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("1:30 Ring");
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    assert!(!asking(cx));
    let saved = read(&root, "notes/Video.md");
    assert!(saved.contains("\"seconds\":90"));
    assert!(saved.ends_with("Bell"));
    open_item(&workspace, note("Port.md"), cx);
    cx.run_until_parked();
    let pin = cx.debug_bounds("set-revision").unwrap().center();
    cx.simulate_click(pin, gpui::Modifiers::none());
    cx.run_until_parked();
    answer("https://en.wikipedia.org/wiki/Dover?oldid=42", cx);
    assert!(!asking(cx));
    let saved = read(&root, "notes/Port.md");
    assert!(saved.contains("oldid=42"));
    assert!(saved.ends_with("Harbour"));
}

#[gpui::test]
fn a_saved_moment_stays_with_its_video_in_both_sections(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(&[], cx);
    workspace.update(cx, |ws, cx| {
        for research in [false, true] {
            let mut original = source("Dock worker");
            original.address = "https://youtu.be/abcdef_-123".into();
            let path = ws
                .project
                .create_bookmark(None, "Bell", research, original.clone())
                .unwrap();
            let mut timed = original.clone();
            timed.moments = timed.video().unwrap().moments("90 Bell").unwrap();
            ws.save_source(&path, &original, timed.clone(), cx).unwrap();
            let mut other = timed.clone();
            other.address = "https://youtu.be/abcdef_-124".into();
            assert!(ws.save_source(&path, &timed, other, cx).is_err());
            assert_eq!(ws.project.note(&path).unwrap().bookmark(), Some(&timed));
            ws.save_source(&path, &timed, original, cx).unwrap();
            let head = history::head_id(&root).unwrap();
            let saved = history::file_at(&root, &head, &path.to_project())
                .unwrap()
                .unwrap();
            let older =
                longhand_core::note::Note::parse(&path, std::str::from_utf8(&saved).unwrap());
            assert_eq!(older.bookmark(), Some(&timed));
        }
    });
}

#[gpui::test]
fn scrolling_moments_keeps_edit_available(cx: &mut TestAppContext) {
    let moments = (0..100)
        .map(|seconds| format!(r#"{{"seconds":{seconds},"label":"Bell"}}"#))
        .collect::<Vec<_>>()
        .join(",");
    let video = format!(
        r#"<!-- longhand-bookmark {{"address":"https://youtu.be/abcdef_-123","moments":[{moments}]}} -->
Observations"#
    );
    let (_dir, _root, workspace, cx) = setup(&[("Video.md", &video)], cx);
    open_item(&workspace, note("Video.md"), cx);
    cx.run_until_parked();
    let edit = cx.debug_bounds("edit-moments").unwrap();
    let first = cx.debug_bounds("moment-0").unwrap();
    cx.simulate_event(gpui::ScrollEvent {
        position: first.center(),
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(-5000.))),
        touch_phase: gpui::TouchPhase::Moved,
        ..Default::default()
    });
    cx.run_until_parked();
    let last = cx.debug_bounds("moment-99").unwrap();
    assert!(last.bottom() <= first.top() + gpui::px(140.));
    assert_eq!(cx.debug_bounds("edit-moments"), Some(edit));
}

#[gpui::test]
fn bookmark_card_fits_the_notes_and_stays_in_its_pane(cx: &mut TestAppContext) {
    let page = "<!-- longhand-bookmark {\"address\":\"https://example.org\"} -->\n";
    let (_dir, _, workspace, cx) = setup(&[("A.md", page)], cx);
    open_item(&workspace, note("A.md"), cx);
    let desk = cx.debug_bounds("source-desk").unwrap();
    let small = cx.debug_bounds("source-card").unwrap();
    assert!((small.center() - desk.center()).magnitude() <= 1.);
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("More observations about the harbour. ".repeat(10)));
    cx.simulate_keystrokes("ctrl-v");
    cx.run_until_parked();
    let medium = cx.debug_bounds("source-card").unwrap();
    assert!(medium.size.height > small.size.height, "{small:?} {medium:?}");
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("Another line.\n".repeat(100)));
    cx.simulate_keystrokes("ctrl-v");
    cx.run_until_parked();
    let large = cx.debug_bounds("source-card").unwrap();
    assert!(large.size.height > medium.size.height && large.size.height < desk.size.height);
    let caret = workspace.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap().read(cx).caret_bounds(cx).unwrap());
    assert!(large.contains(&caret.center()), "{large:?} {caret:?}");
    cx.simulate_keystrokes("ctrl-a backspace");
    cx.run_until_parked();
    assert_eq!(cx.debug_bounds("source-card"), Some(small));
}
