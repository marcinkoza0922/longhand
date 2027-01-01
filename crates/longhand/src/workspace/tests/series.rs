//! A series through the desktop, including a cancelled conversion and a
//! cross-book move with no facts to trigger the usual continuity preview.

use std::fs;
use std::path::PathBuf;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::{Project, Slug};

use super::{init, open_with_root, setup_with_root};
use crate::binder::{BinderRef, ManuscriptView};
use crate::settings::registry::{self, Scope};
use crate::ui_state::UiStateStore;
use crate::workspace::{NewScene, Workspace, binder_undo::UndoBinder};

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn series(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Harbour");
    let mut p = Project::create(&root, "Harbour").unwrap();
    p.save_document_prose(&slug("untitled-scene"), "The tide turned.").unwrap();
    let title = p.title().to_owned();
    p.convert_to_series(&title).unwrap();
    let second = p.create_section(&slug("manuscript"), "Open Water", None).unwrap();
    let chapter = p.create_section(&slug("chapter"), "Chapter 1", Some(&second)).unwrap();
    let scene = p.append_document(&chapter, "Departure").unwrap();
    p.save_document_prose(&scene, "Mara sailed.").unwrap();
    let (ws, cx) = open_with_root(cx, &root, UiStateStore::none());
    (dir, root, ws, cx)
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let pos = cx.debug_bounds(selector).unwrap_or_else(|| panic!("missing {selector}")).center();
    cx.simulate_click(pos, gpui::Modifiers::none());
    cx.run_until_parked();
}

fn submit(cx: &mut VisualTestContext, title: &str) {
    cx.simulate_input(title);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

#[gpui::test]
fn permanent_plus_starts_in_the_current_folder_and_offers_the_top_level(cx: &mut TestAppContext) {
    let (_dir, root, _ws, cx) = setup_with_root(cx);
    let files = || ["longhand.toml", "manuscript/structure.toml"].map(|path| fs::read(root.join(path)).unwrap());
    let original = files();
    click(cx, "binder-add-top-level");
    click(cx, "menu-item-New folder…");
    click(cx, "new-item-create");
    assert!(cx.debug_bounds("new-item-folder").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(files(), original);
    click(cx, "binder-add-top-level");
    click(cx, "menu-item-New document…");
    submit(cx, "Second");
    let p = Project::open(&root).unwrap();
    assert_eq!(p.document_parent(&slug("second")).unwrap().id, slug("chapter-1"));
    click(cx, "binder-add-top-level");
    click(cx, "menu-item-New folder…");
    cx.simulate_input("Sequel");
    click(cx, "new-item-folder");
    cx.simulate_keystrokes("up enter");
    cx.run_until_parked();
    click(cx, "new-item-create");
    let p = Project::open(&root).unwrap();
    assert_eq!(p.structure.section(&slug("sequel")).unwrap().parent, None);
    click(cx, "binder-add-section:sequel");
    click(cx, "menu-item-New document…");
    submit(cx, "Opening");
    let p = Project::open(&root).unwrap();
    assert_eq!(p.document_parent(&slug("opening")).unwrap().id, slug("sequel"));
}

#[gpui::test]
fn permanent_plus_distinguishes_identical_chapter_titles_across_books(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = series(cx);
    ws.update_in(cx, |ws, w, cx| ws.open_document(slug("departure"), true, w, cx));
    cx.run_until_parked();
    click(cx, "binder-add-top-level");
    click(cx, "menu-item-New document…");
    submit(cx, "At sea");
    let p = Project::open(&root).unwrap();
    let chapter = p.document_parent(&slug("departure")).unwrap();
    assert_eq!(p.document_parent(&slug("at-sea")).unwrap().id, chapter.id);
    assert_eq!(chapter.parent, Some(slug("open-water")));
    click(cx, "binder-add-top-level");
    click(cx, "menu-item-New document…");
    cx.simulate_input("At home");
    click(cx, "new-item-folder");
    cx.simulate_keystrokes("up up enter");
    cx.run_until_parked();
    click(cx, "new-item-create");
    let p = Project::open(&root).unwrap();
    assert_eq!(p.document_parent(&slug("at-home")).unwrap().parent, Some(slug("harbour")));
}

#[gpui::test]
fn collation_hint_cancel_preserves_files_and_undo_reverts_hint(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    let read = || ["longhand.toml", "manuscript/structure.toml"].map(|path| fs::read(root.join(path)).unwrap());
    let before = read();
    cx.simulate_keystrokes("ctrl-1");
    ws.update(cx, |ws, cx| ws.select_in_binder(&BinderRef::Section(slug("chapter-1")), cx));
    for key in ["escape", "enter"] {
        cx.dispatch_action(crate::workspace::SetHint);
        cx.run_until_parked();
        cx.simulate_input("volume");
        assert_eq!(before, read());
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
    }
    let saved = Project::open(&root).unwrap();
    assert_eq!(saved.manifest.format, longhand_core::manifest::REVIEW_FORMAT);
    assert_eq!(
        saved.structure.section(&slug("chapter-1")).unwrap().hint,
        Some(longhand_core::structure::CollationHint::Volume)
    );
    cx.dispatch_action(UndoBinder);
    cx.run_until_parked();
    assert_eq!(Project::open(&root).unwrap().structure.section(&slug("chapter-1")).unwrap().hint, None);
}

#[gpui::test]
fn project_and_book_planning_keep_different_scopes(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = series(cx);
    let book = BinderRef::Section(slug("open-water"));
    ws.update_in(cx, |ws, w, cx| ws.open_item(book.clone(), true, w, cx));
    cx.run_until_parked();
    for key in ["ctrl-alt-v c", "ctrl-alt-v o"] {
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
        if key == "ctrl-alt-v c" {
            let toggle = cx.debug_bounds("filter-missing").unwrap().center();
            cx.simulate_mouse_down(toggle, gpui::MouseButton::Left, gpui::Modifiers::none());
            cx.simulate_mouse_up(toggle, gpui::MouseButton::Left, gpui::Modifiers::none());
            cx.run_until_parked();
        }
        ws.read_with(cx, |ws, cx| {
            assert_eq!(ws.pane.target(), Some(&book));
            let view = ws.manuscript().unwrap();
            assert!(view.shows(&slug("departure"), cx));
            assert!(!view.shows(&slug("untitled-scene"), cx));
            assert_eq!(ws.word_counts(cx).manuscript, 2);
        });
    }
    ws.update_in(cx, |ws, w, cx| ws.open_manuscript(ManuscriptView::Corkboard, true, w, cx));
    cx.run_until_parked();
    ws.read_with(cx, |ws, cx| {
        let view = ws.manuscript().unwrap();
        assert!(view.shows(&slug("departure"), cx) && view.shows(&slug("untitled-scene"), cx));
        assert_eq!(ws.word_counts(cx).manuscript, 5);
        assert_eq!(ws.word_counts(cx).by_item[&crate::binder::MANUSCRIPT.id()], 5);
    });
}

#[gpui::test]
fn preview_move_undo_and_reopen(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = series(cx);
    let owner = || Project::open(&root).unwrap().document_manuscript(&slug("untitled-scene")).unwrap().id.clone();
    for key in ["escape", "enter"] {
        ws.update_in(cx, |ws, w, cx| {
            ws.move_into(&BinderRef::Section(slug("chapter-1")), Some(&slug("open-water")), w, cx);
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("continuity-preview").is_some());
        assert_eq!(owner(), slug("harbour"));
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
    }
    assert_eq!(owner(), slug("open-water"));
    ws.update_in(cx, |ws, w, cx| ws.on_undo_binder(&UndoBinder, w, cx));
    cx.run_until_parked();
    assert_eq!(owner(), slug("harbour"));
}

#[gpui::test]
fn new_scene_and_import_stay_in_the_selected_book(cx: &mut TestAppContext) {
    let (dir, root, ws, cx) = series(cx);
    ws.update_in(cx, |ws, w, cx| {
        ws.select_in_binder(&BinderRef::Section(slug("harbour")), cx);
        ws.on_new_scene(&NewScene, w, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let draft = dir.path().join("draft.md");
    fs::write(&draft, "# New chapter\n\nOnly in the first book.").unwrap();
    ws.update_in(cx, |ws, w, cx| ws.import_manuscript_from(draft, w, cx));
    cx.run_until_parked();
    ws.read_with(cx, |ws, cx| {
        let view = ws.import_view().unwrap();
        assert_eq!(view.read(cx).destination.as_deref(), Some("Harbour (harbour)"));
    });
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    let p = Project::open(&root).unwrap();
    assert_eq!(p.structure.documents_in(&slug("harbour")).count(), 3);
    assert_eq!(p.structure.documents_in(&slug("open-water")).count(), 1);
}

#[gpui::test]
fn export_selects_the_active_book_then_follows_a_new_choice(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = series(cx);
    ws.update_in(cx, |ws, w, cx| ws.open_document(slug("departure"), true, w, cx));
    cx.simulate_keystrokes("ctrl-shift-x");
    cx.run_until_parked();
    check_export_selection(&root, &ws, cx);
}

#[gpui::test]
fn collating_the_whole_series_follows_the_book_chosen_in_export(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = series(cx);
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(960.)));
    ws.update_in(cx, |ws, w, cx| ws.open_document(slug("departure"), true, w, cx));
    cx.dispatch_action(crate::workspace::OpenCollate);
    cx.run_until_parked();
    click(cx, "collate-export");
    check_export_selection(&root, &ws, cx);
}

fn check_export_selection(root: &std::path::Path, ws: &Entity<Workspace>, cx: &mut VisualTestContext) {
    let dialog = ws.read_with(cx, |ws, _| ws.export_dialog.as_ref().unwrap().upgrade().unwrap());
    dialog.update_in(cx, |dialog, w, cx| {
        assert_eq!(dialog.book_id(cx), Some(slug("open-water")));
        assert_eq!(dialog.summary(cx), "1 chapter, 1 scene, 2 words");
        dialog.selector.update(cx, |select, cx| select.set_selected_value(&Some(slug("harbour")), w, cx));
        assert_eq!(dialog.summary(cx), "1 chapter, 1 scene, 3 words");
        dialog.set_format(longhand_core::export::Format::Markdown, cx);
    });
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_new_path_selection(|dir| Some(dir.join("first.md")));
    cx.run_until_parked();
    let text = fs::read_to_string(root.join("exports/first.md")).unwrap();
    assert!(text.contains("The tide turned.") && !text.contains("Mara sailed."), "{text}");
}

#[gpui::test]
fn book_goal_survives_delete_and_undo(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = series(cx);
    cx.simulate_keystrokes("ctrl-k ,");
    cx.run_until_parked();
    let settings = ws.read_with(cx, |ws, _| ws.novel_settings_view().unwrap());
    settings.update_in(cx, |view, w, cx| view.show_page("Goals", w, cx));
    cx.run_until_parked();
    let menu = cx.debug_bounds("settings-manuscript").unwrap();
    cx.simulate_click(menu.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    settings.update(cx, |view, cx| {
        view.write(registry::find(Scope::Novel, "goals.words").unwrap(), Some(12345_i64.into()), cx);
    });
    cx.run_until_parked();
    let saved = || Project::open(&root).unwrap();
    let first = slug("harbour");
    assert_eq!(saved().book_goals(Some(&first)).words, Some(12345));
    assert_eq!(saved().manifest.goals.words, None);
    ws.update_in(cx, |ws, w, cx| {
        ws.close_novel_settings(w, cx);
        ws.ask_to_delete_section(first.clone(), w, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(saved().manuscript(&first).is_none());
    assert!(saved().book_settings(Some(&first)).is_none());
    ws.update_in(cx, |ws, w, cx| ws.on_undo_binder(&UndoBinder, w, cx));
    cx.run_until_parked();
    assert!(saved().manuscript(&first).is_some());
    assert_eq!(saved().book_goals(Some(&first)).words, Some(12345));
}

#[gpui::test]
fn daily_counts_follow_the_book_across_sessions(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = series(cx);
    ws.update_in(cx, |ws, w, cx| {
        ws.open_document(slug("departure"), true, w, cx);
        ws.scene_prose_changed(cx);
        ws.count_session_words("departure", 2, 7, cx);
        ws.count_session_words("untitled-scene", 3, 6, cx);
        assert_eq!(ws.today_words(cx), 5);
        ws.end_session(cx);
        assert_eq!(ws.today_words(cx), 5);
        ws.open_document(slug("untitled-scene"), true, w, cx);
        assert_eq!(ws.today_words(cx), 3);
        ws.open_manuscript(ManuscriptView::Corkboard, true, w, cx);
        assert_eq!(ws.today_words(cx), 8);
    });
}

#[gpui::test]
fn creating_from_project_waits_for_a_destination(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = series(cx);
    ws.update_in(cx, |ws, w, cx| {
        ws.open_manuscript(ManuscriptView::Corkboard, true, w, cx);
        ws.select_in_binder(&crate::binder::MANUSCRIPT, cx);
        assert_eq!(ws.active_book(cx), None);
        ws.on_new_scene(&NewScene, w, cx);
    });
    cx.run_until_parked();
    assert_eq!(Project::open(&root).unwrap().structure.documents().count(), 2);
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let saved = Project::open(&root).unwrap();
    assert_eq!(saved.structure.documents_in(&slug("harbour")).count(), 1);
    assert_eq!(saved.structure.documents_in(&slug("open-water")).count(), 2);
}

#[gpui::test]
fn editing_an_excluded_book_only_changes_scene_and_selection_counts(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = series(cx);
    ws.update_in(cx, |ws, window, cx| {
        ws.project.set_section_excluded(&slug("open-water"), true).unwrap();
        ws.structure_changed(cx);
        ws.open_document(slug("departure"), true, window, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("end");
    cx.simulate_input(" At dawn.");
    cx.simulate_keystrokes("ctrl-a");
    cx.run_until_parked();
    ws.read_with(cx, |ws, cx| {
        let counts = ws.word_counts(cx);
        assert_eq!(counts.scene, Some(4));
        assert_eq!(counts.selection, 4);
        assert_eq!(counts.chapter.unwrap().1, 0);
        assert_eq!(counts.manuscript, 0);
        assert_eq!(counts.by_item[&crate::binder::MANUSCRIPT.id()], 3);
    });
}
