//! Notes end to end: the binder's section and its divider, making, opening,
//! renaming, moving and deleting notes, templates, searching, changes from
//! outside, and the way to the Codex and back.

use std::fs;
use std::path::{Path, PathBuf};

use gpui::{Entity, TestAppContext, VisualTestContext};
use gpui_kit::Action;
use gpui_kit::component::WindowExt as _;
use longhand_core::entity::Provenance;
use longhand_core::note::NotePath;
use longhand_core::{Project, Slug};

use super::{head_summary, init, open_with_root};
use crate::binder::{BinderRef, NOTES, NOTES_DIVIDER};
use crate::search_panel::SEARCH_DELAY;
use crate::ui_state::UiStateStore;
use crate::workspace::doc::NoteDoc;
use crate::workspace::notes::{NewNote, NewNoteFolder, NewNoteFromTemplate, NewPage};
use crate::workspace::{
    AUTOSAVE_DELAY, Doc, MoveNote, MoveTo, MoveToCodex, MoveToNotes, RenameItem, SaveState, SetNoteTemplate, Workspace,
};

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn path(p: &str) -> NotePath {
    NotePath::new(p).unwrap()
}

fn note(p: &str) -> BinderRef {
    BinderRef::Note(path(p))
}

fn write(root: &Path, file: &str, text: &str) {
    let file = root.join("notes").join(file);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn read(root: &Path, file: &str) -> String {
    fs::read_to_string(root.join(file)).unwrap()
}

/// A novel with these notes, open.
fn setup<'a>(
    files: &[(&str, &str)],
    cx: &'a mut TestAppContext,
) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &'a mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    for (file, text) in files {
        write(&root, file, text);
    }
    let (workspace, cx) = open_with_root(cx, &root, UiStateStore::none());
    (dir, root, workspace, cx)
}

/// The binder's visible rows from the divider on.
fn rows(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<String> {
    let all: Vec<String> = workspace.read_with(cx, |ws, cx| {
        let tree = ws.binder.read(cx);
        (0..).map_while(|ix| tree.entry(ix).map(|e| e.item().id.to_string())).collect()
    });
    all.into_iter().skip_while(|id| id != NOTES_DIVIDER && *id != NOTES.id()).collect()
}

fn select(workspace: &Entity<Workspace>, item: &BinderRef, cx: &mut VisualTestContext) {
    workspace.update(cx, |ws, cx| ws.select_in_binder(item, cx));
    cx.run_until_parked();
}

fn run(action: impl Action, cx: &mut VisualTestContext) {
    cx.dispatch_action(action);
    cx.run_until_parked();
}

/// Type into a prompt or a picker, and press Enter.
fn answer(text: &str, cx: &mut VisualTestContext) {
    cx.simulate_input(text);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

fn autosave(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
}

fn open_item(workspace: &Entity<Workspace>, item: BinderRef, cx: &mut VisualTestContext) {
    workspace.update_in(cx, |ws, window, cx| ws.open_item(item, true, window, cx));
    cx.run_until_parked();
}

fn open_id(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    workspace.read_with(cx, |ws, _| ws.pane.open.as_ref().map(|open| open.target.id().to_string()).unwrap_or_default())
}

fn text(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    workspace.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap().read(cx).text(cx))
}

fn notice(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    workspace.read_with(cx, |ws, _| ws.notice.as_ref().map(|n| n.to_string())).unwrap_or_default()
}

fn asking(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| window.has_active_dialog(cx))
}

fn has_fields(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> bool {
    workspace.read_with(cx, |ws, _| matches!(ws.pane.open.as_ref().unwrap().doc, Doc::Note(NoteDoc::Fields { .. })))
}

#[gpui::test]
fn the_notes_tab_shows_notes_and_filters_across_sections(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(&[], cx);
    workspace.update(cx, |ws, cx| ws.set_binder_tab(crate::ui_state::BinderTab::Notes, cx));
    cx.run_until_parked();
    assert_eq!(rows(&workspace, cx), ["group:notes"], "shown even when empty");

    write(&root, "b.md", "");
    write(&root, "Act two/Sea.md", "");
    write(&root, "Act two/Deep/Ship.md", "");
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    assert_eq!(rows(&workspace, cx), ["group:notes", "note-folder:Act two", "note:b.md"]);

    // What the writer expands stays so when the rows are made again.
    select(&workspace, &BinderRef::NoteFolder(path("Act two")), cx);
    cx.simulate_keystrokes("ctrl-1 right");
    cx.run_until_parked();
    let expanded = rows(&workspace, cx);
    assert_eq!(expanded[1..], ["note-folder:Act two", "note-folder:Act two/Deep", "note:Act two/Sea.md", "note:b.md"]);
    workspace.update(cx, |ws, cx| ws.refresh_binder(cx));
    assert_eq!(rows(&workspace, cx), expanded);

    // A filter: no line above Notes when nothing else is left.
    let filter = |text: &str, cx: &mut VisualTestContext| {
        cx.simulate_keystrokes("ctrl-1 ctrl-f");
        cx.simulate_input(text);
        cx.run_until_parked();
    };
    filter("ship", cx);
    let found = ["group:notes", "note-folder:Act two", "note-folder:Act two/Deep", "note:Act two/Deep/Ship.md"];
    assert_eq!(rows(&workspace, cx), found);
    assert_ne!(open_id(&workspace, cx), "note:Act two/Deep/Ship.md", "typing filters without navigating");
    cx.simulate_keystrokes("enter enter");
    cx.run_until_parked();
    assert_eq!(open_id(&workspace, cx), "note:Act two/Deep/Ship.md", "the first match, not the folders");
    select(&workspace, &note("b.md"), cx);
    cx.simulate_keystrokes("ctrl-1 ctrl-f escape");
    cx.run_until_parked();
    assert_eq!(rows(&workspace, cx).first().map(String::as_str), Some("group:notes"));
}

#[gpui::test]
fn a_filter_never_selects_the_divider(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(&[("Events ideas.md", "")], cx);
    cx.simulate_keystrokes("ctrl-1 ctrl-f");
    cx.simulate_input("events");
    cx.run_until_parked();
    let all = workspace.read_with(cx, |ws, cx| {
        let tree = ws.binder.read(cx);
        (0..).map_while(|ix| tree.entry(ix).map(|e| e.item().id.to_string())).collect::<Vec<_>>()
    });
    assert!(all.contains(&"type:event".to_owned()) && all.contains(&NOTES_DIVIDER.to_owned()), "{all:?}");
    let selected = workspace.read_with(cx, |ws, cx| ws.binder.read(cx).selected_item().map(|i| i.id.to_string()));
    assert_ne!(selected.as_deref(), Some(NOTES_DIVIDER));
}

#[gpui::test]
fn new_notes_and_folders_go_where_the_selection_is(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(&[], cx);
    run(NewNoteFolder, cx);
    answer("Act two", cx);
    assert!(root.join("notes/Act two").is_dir());
    run(NewPage, cx);
    answer("Ideas", cx);
    assert_eq!(open_id(&workspace, cx), "note:Act two/Ideas.md");
    cx.simulate_input("The ship *burns*.");
    autosave(cx);
    assert_eq!(read(&root, "notes/Act two/Ideas.md"), "The ship *burns*.", "it has the keyboard, and no frontmatter");

    // Beside the note that is selected; a taken name gets a number.
    run(NewPage, cx);
    answer("ideas", cx);
    assert_eq!(open_id(&workspace, cx), "note:Act two/ideas 2.md");
    run(NewNote, cx);
    answer("Shortcut", cx);
    assert_eq!(open_id(&workspace, cx), "note:Shortcut.md");
    select(&workspace, &NOTES, cx);
    run(NewNote, cx);
    answer("At the top", cx);
    assert_eq!(open_id(&workspace, cx), "note:At the top.md");

    run(NewNote, cx);
    answer("Why?", cx);
    assert!(asking(cx) || notice(&workspace, cx).contains("can't hold “?”"));
    assert_eq!(fs::read_dir(root.join("notes")).unwrap().count(), 3, "nothing was made");
}

#[gpui::test]
fn renaming_and_moving_follow_the_open_note(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(&[("a/Ideas.md", "One."), ("b/x.md", "")], cx);
    open_item(&workspace, note("a/Ideas.md"), cx);
    cx.simulate_keystrokes("ctrl-end");
    cx.simulate_input(" Two.");
    run(RenameItem, cx);
    answer("Plans", cx);
    assert_eq!(open_id(&workspace, cx), "note:a/Plans.md");
    assert_eq!(read(&root, "notes/a/Plans.md"), "One. Two.", "with the edits not saved yet");
    assert!(!root.join("notes/a/Ideas.md").exists());

    // The folder it is in.
    select(&workspace, &BinderRef::NoteFolder(path("a")), cx);
    run(RenameItem, cx);
    answer("Act one", cx);
    assert_eq!(open_id(&workspace, cx), "note:Act one/Plans.md");
    run(MoveNote, cx);
    answer("b", cx);
    assert_eq!(open_id(&workspace, cx), "note:b/Act one/Plans.md");

    // Move to… does it too, for its key.
    select(&workspace, &note("b/Act one/Plans.md"), cx);
    run(MoveTo, cx);
    answer("in no folder", cx);
    assert_eq!(open_id(&workspace, cx), "note:Plans.md");
    cx.simulate_keystrokes("ctrl-2 ctrl-end");
    cx.simulate_input(" Three.");
    autosave(cx);
    assert_eq!(read(&root, "notes/Plans.md"), "One. Two. Three.");
    workspace.read_with(cx, |ws, _| {
        assert!(ws.recent_items.contains(&"note:Plans.md".to_owned()), "{:?}", ws.recent_items);
        assert!(!ws.recent_items.iter().any(|id| id.contains("Ideas")), "{:?}", ws.recent_items);
        assert!(matches!(ws.pane.save_state, SaveState::Saved));
    });
}

#[gpui::test]
fn opening_a_note_never_changes_it(cx: &mut TestAppContext) {
    let files = [
        ("own.md", "---\r\ntags: [a,  b] # mine\r\n---\r\nText.\r\n"),
        ("log.txt", "\tOne *two*\n\n\n"),
        ("fields.md", "---\ntemplate: character  # x\naliases: [a,  b]\nage: 061\nother: {a: 1}\n---\n\n\nProse.\r\n"),
        ("empty.md", ""),
    ];
    let (_dir, root, workspace, cx) = setup(&files, cx);
    for (file, _) in files {
        open_item(&workspace, note(file), cx);
        assert_eq!(open_id(&workspace, cx), format!("note:{file}"));
        workspace.update(cx, |ws, cx| ws.save_now(cx));
    }
    open_item(&workspace, BinderRef::Document(slug("untitled-scene")), cx);
    for (file, text) in files {
        assert_eq!(read(&root, &format!("notes/{file}")), text, "{file}");
    }
}

#[gpui::test]
fn plain_text_keeps_literal_markers_and_names_are_linked(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(&[("a.txt", "A *b*."), ("b.md", "Mara *waits*.")], cx);
    workspace.update(cx, |ws, cx| {
        ws.project.create_entity(&slug("character"), "Mara").unwrap();
        ws.codex_changed(cx);
    });
    let tokens = |cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap().read(cx).state().read(cx).tokens().len())
    };
    open_item(&workspace, note("b.md"), cx);
    assert_eq!(tokens(cx), 2);
    cx.simulate_keystrokes("ctrl-home f12");
    cx.run_until_parked();
    assert_eq!(open_id(&workspace, cx), "entity:mara");
    workspace.read_with(cx, |ws, _| assert!(ws.project.mentions().documents_mentioning(&slug("mara")).is_empty()));
    open_item(&workspace, note("a.txt"), cx);
    assert_eq!(tokens(cx), 0);
    assert_eq!(read(&root, "notes/b.md"), "Mara *waits*.");
}

#[gpui::test]
fn a_template_adds_a_form_that_saves(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(&[], cx);
    run(NewNoteFromTemplate, cx);
    answer("character", cx);
    answer("The ferryman", cx);
    assert_eq!(open_id(&workspace, cx), "note:The ferryman.md");
    assert!(has_fields(&workspace, cx) && cx.debug_bounds("sheet-note").is_some());
    cx.simulate_input("Maybe Tobin's father?");
    autosave(cx);
    let file = read(&root, "notes/The ferryman.md");
    assert!(file.starts_with("---\ntemplate: character\n---\n\nMaybe Tobin"), "{file}");
    workspace.read_with(cx, |ws, _| {
        assert!(ws.project.entities().next().is_none() && ws.project.linker().is_empty(), "not an entity");
    });

    // Another type's, then none: what was there stays in the file.
    run(SetNoteTemplate, cx);
    answer("location", cx);
    assert!(read(&root, "notes/The ferryman.md").starts_with("---\ntemplate: location\n"));
    run(SetNoteTemplate, cx);
    answer("no template", cx);
    assert!(!has_fields(&workspace, cx));
    assert!(read(&root, "notes/The ferryman.md").starts_with("Maybe Tobin"));
}

#[gpui::test]
fn a_template_that_is_no_type_is_read_only(cx: &mut TestAppContext) {
    let text = "---\ntemplate: Ship!\nmasts: 3\n---\n\nText.";
    let (_dir, root, workspace, cx) = setup(&[("a.md", text)], cx);
    open_item(&workspace, note("a.md"), cx);
    assert!(has_fields(&workspace, cx));
    cx.simulate_keystrokes("ctrl-end");
    cx.simulate_input(" More.");
    autosave(cx);
    assert_eq!(read(&root, "notes/a.md"), format!("{text} More."));
}

#[gpui::test]
fn deleting_a_folder_commits_it_first(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(&[("a/one.md", "One."), ("a/map.png", "x"), ("b.md", "")], cx);
    open_item(&workspace, note("a/one.md"), cx);
    cx.simulate_keystrokes("ctrl-end");
    cx.simulate_input(" Two.");
    let folder = BinderRef::NoteFolder(path("a"));
    workspace.update_in(cx, |ws, window, cx| ws.ask_to_delete(folder.clone(), window, cx));
    cx.run_until_parked();
    assert!(asking(cx));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!root.join("notes/a").exists() && root.join("notes/b.md").exists());
    assert_eq!(open_id(&workspace, cx), "", "the note in it is closed");
    let head = longhand_core::vcs::history::head_id(&root).unwrap();
    let was = longhand_core::vcs::history::file_at(&root, &head, "notes/a/one.md").unwrap().unwrap();
    assert_eq!(String::from_utf8(was).unwrap(), "One. Two.");
}

#[gpui::test]
fn what_git_leaves_out_isnt_deleted(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(&[("a/one.md", "One."), ("a/x.log", "x")], cx);
    fs::write(root.join(".gitignore"), "*.log\n").unwrap();
    let folder = BinderRef::NoteFolder(path("a"));
    workspace.update_in(cx, |ws, window, cx| ws.ask_to_delete(folder, window, cx));
    cx.run_until_parked();
    assert!(asking(cx), "says why not");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(root.join("notes/a/one.md").exists());
    // Nor if such a file came while the dialog was open.
    workspace.update(cx, |ws, cx| ws.delete_note(&path("a"), cx));
    assert!(root.join("notes/a/x.log").exists());
    assert!(notice(&workspace, cx).contains("notes/a/x.log"), "{}", notice(&workspace, cx));
}

#[gpui::test]
fn changes_from_outside_are_followed(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(&[("a.md", "Mine.")], cx);
    open_item(&workspace, note("a.md"), cx);
    let refresh = |cx: &mut VisualTestContext| {
        workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
        cx.run_until_parked();
    };
    write(&root, "a.md", "---\ntemplate: character\n---\n\nTheirs.");
    refresh(cx);
    assert_eq!(text(&workspace, cx), "Theirs.");
    assert!(has_fields(&workspace, cx), "with the form it has now");

    // With unsaved edits the writer chooses. Keep mine writes what is open.
    cx.simulate_input("Mine: ");
    write(&root, "a.md", "Plain again.");
    refresh(cx);
    workspace.read_with(cx, |ws, _| assert!(matches!(ws.pane.save_state, SaveState::Conflict)));
    workspace.update(cx, |ws, cx| ws.keep_open(cx));
    let kept = read(&root, "notes/a.md");
    assert!(kept.starts_with("---\ntemplate: character\n---\n\n") && kept.contains("Mine: "), "{kept}");

    write(&root, "a.md", "Plain.");
    refresh(cx);
    cx.simulate_input("x");
    write(&root, "a.md", "Plain again.");
    refresh(cx);
    workspace.update_in(cx, |ws, window, cx| ws.reload_open(window, cx));
    assert_eq!(text(&workspace, cx), "Plain again.");

    fs::rename(root.join("notes/a.md"), root.join("notes/b.md")).unwrap();
    refresh(cx);
    assert!(notice(&workspace, cx).contains("a.md was moved or deleted outside Longhand"));
    assert!(rows(&workspace, cx).contains(&"note:b.md".to_owned()));
}

#[gpui::test]
fn search_opens_notes_and_replaces_in_them(cx: &mut TestAppContext) {
    let fields = "---\ntemplate: character\naliases:\n- Calder\n---\n\nOld Calder.";
    let (_dir, root, workspace, cx) = setup(&[("a/Harbour.md", "The port of Calder."), ("Tobin.md", fields)], cx);
    cx.simulate_keystrokes("ctrl-shift-f");
    cx.simulate_input("calder");
    workspace.update(cx, |ws, cx| {
        ws.search.panel.update(cx, |panel, cx| panel.set_scope(longhand_core::search::Scope::Everything, cx));
    });
    cx.executor().advance_clock(SEARCH_DELAY * 2);
    cx.run_until_parked();
    let total = workspace.read_with(cx, |ws, cx| ws.search.panel.read(cx).results().total);
    assert_eq!(total, 3, "both notes, an alias included");
    let mut opened = Vec::new();
    for index in 0..total {
        workspace.update_in(cx, |ws, window, cx| ws.open_search_hit(index, false, window, cx));
        cx.run_until_parked();
        let selected = workspace.read_with(cx, |ws, cx| {
            let editor = ws.prose_editor(cx).unwrap();
            let editor = editor.read(cx);
            editor.text(cx)[editor.selection(cx)].to_owned()
        });
        opened.push((open_id(&workspace, cx), selected));
    }
    assert!(opened.contains(&("note:a/Harbour.md".into(), "Calder".into())), "{opened:?}");
    assert!(opened.contains(&("note:Tobin.md".into(), "Calder".into())), "{opened:?}");

    workspace.update_in(cx, |ws, window, cx| {
        ws.search.panel.update(cx, |panel, cx| panel.set_replacement("Kade", window, cx));
        ws.replace_all(window, cx);
    });
    cx.run_until_parked();
    assert_eq!(read(&root, "notes/a/Harbour.md"), "The port of Kade.");
    assert_eq!(read(&root, "notes/Tobin.md"), fields.replace("Calder", "Kade"));
}

#[gpui::test]
fn go_to_anything_and_history_know_notes(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(&[("Act two/The flood.md", "Water.")], cx);
    cx.simulate_keystrokes("ctrl-t");
    cx.run_until_parked();
    answer("flood", cx);
    assert_eq!(open_id(&workspace, cx), "note:Act two/The flood.md");
    let doc = workspace.read_with(cx, |ws, _| ws.history_doc().unwrap());
    assert_eq!((doc.path.as_str(), doc.label.as_str()), ("notes/Act two/The flood.md", "Note The flood"));
}

#[gpui::test]
fn to_the_codex_and_back(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) =
        setup(&[("Maybe/Tobin.md", "---\ntemplate: character\naliases: [the ferryman]\n---\n\nA boatman.")], cx);
    open_item(&workspace, note("Maybe/Tobin.md"), cx);
    cx.simulate_keystrokes("ctrl-end");
    cx.simulate_input(" Old.");
    run(MoveToCodex, cx);
    assert_eq!(open_id(&workspace, cx), "entity:tobin", "its template says the type");
    assert!(!root.join("notes/Maybe/Tobin.md").exists());
    assert_eq!(head_summary(&root), "Moved the note “Tobin” to the Codex");
    workspace.update(cx, |ws, cx| {
        let tobin = ws.project.entity(&slug("tobin")).unwrap();
        assert_eq!((tobin.prose(), tobin.meta().provenance), ("A boatman. Old.", Provenance::Human));
        assert_eq!(tobin.meta().aliases, ["the ferryman"]);
        let scene = slug("untitled-scene");
        let mut meta = ws.project.document(&scene).unwrap().meta().clone();
        meta.pov = Some(slug("tobin"));
        ws.project.set_document_meta(meta).unwrap();
        ws.structure_changed(cx);
    });

    // Back: a folder, then what it says about the reference.
    open_item(&workspace, BinderRef::Entity(slug("tobin")), cx);
    run(MoveToNotes, cx);
    answer("maybe", cx);
    assert!(asking(cx) && root.join("codex/characters/tobin.md").exists());
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(open_id(&workspace, cx), "note:Maybe/Tobin.md");
    assert!(!root.join("codex/characters/tobin.md").exists());
    assert_eq!(head_summary(&root), "Moved “Tobin” from the Codex to Notes");
    let history = longhand_core::vcs::history::log(&root, Some("notes/Maybe/Tobin.md"), 20).unwrap();
    assert_eq!(history.commits[0].version.as_ref().unwrap().moved_from.as_deref(), Some("codex/characters/tobin.md"));
    assert!(history.commits.iter().any(|row| row.version.as_ref().unwrap().moved_from.as_deref() == Some("notes/Maybe/Tobin.md")));

    run(MoveToCodex, cx);
    workspace.read_with(cx, |ws, _| assert_eq!(ws.project.entity_uses(&slug("tobin")).references, 1, "restored"));
}

#[gpui::test]
fn a_blank_note_asks_which_type_to_become(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(&[("The Gull.txt", "A ship.")], cx);
    cx.simulate_keystrokes("ctrl-1");
    select(&workspace, &note("The Gull.txt"), cx);
    run(MoveToCodex, cx);
    assert!(asking(cx), "for the type");
    assert!(root.join("notes/The Gull.txt").exists());
    answer("item", cx);
    assert_eq!(open_id(&workspace, cx), "entity:the-gull");
    assert_eq!(text(&workspace, cx), "A ship.");

    // Nothing refers to it and there are no folders: nothing to ask.
    run(MoveToNotes, cx);
    assert!(!asking(cx));
    assert_eq!(open_id(&workspace, cx), "note:The Gull.md");
}
mod bookmarks;
