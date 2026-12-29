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
