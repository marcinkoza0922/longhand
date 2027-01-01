//! Events, facts, threads and calendars in the workspace: their sheets and
//! the calendar editor, saving, conflicts, and the commands that make,
//! rename, renumber, delete and review them.

use std::fs;
use std::path::{Path, PathBuf};

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::entity::Provenance;
use longhand_core::story::{Event, Fact, Thread};
use longhand_core::{Project, Slug};

use super::super::{AUTOSAVE_DELAY, Doc};
use super::{head_summary, init, open_with_root as open};
use crate::binder::BinderRef;
use crate::story::StoryEvent;
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

mod calendars;

const WEDDING: &str = "codex/events/the-wedding.md";
const LETTER: &str = "codex/events/the-letter.md";
const THREAD: &str = "threads/the-inheritance.toml";
const FACT: &str = "codex/facts/a-secret.toml";
const CALDER: &str = "codex/calendars/calder.toml";

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(root: &Path, path: &str) -> String {
    fs::read_to_string(root.join(path)).unwrap()
}

/// A project with a character, a calendar, two events (the wedding
/// generated and stale), a thread and a fact that refer to them.
fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    write(&root, "codex/characters/mara-voss.md", "---\nid: mara-voss\ntype: character\nname: Mara Voss\n---\n");
    write(&root, CALDER, "# Port Calder's reckoning.\nname = \"Calder\"\n\n[[month]]\nname = \"Thaw\"\ndays = 365\n");
    write(
        &root,
        WEDDING,
        "---\nid: the-wedding\ntype: event\nname: The wedding\ntime: { at: \"1181\", calendar: calder }\n\
         participants: [mara-voss]\nprovenance: agent\nsource_hashes: { untitled-scene: \"b3:0000000000000000\" }\n---\n",
    );
    write(
        &root,
        LETTER,
        "---\nid: the-letter\ntype: event\nname: The letter\ntime: { after: { event: the-wedding, offset: 2d } }\n---\n",
    );
    write(
        &root,
        THREAD,
        "id = \"the-inheritance\"\ntitle = \"The Inheritance\"\nevents = [\"the-wedding\", \"the-letter\"]\n",
    );
    write(
        &root,
        FACT,
        "id = \"a-secret\"\nstatement = \"Mara is the heir.\"\nprovenance = \"agent\"\n\n[[state]]\nwho = \"mara-voss\"\n\
         changes = [ { state = \"knows\", at_event = \"the-wedding\" } ]\n",
    );
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    (dir, root, workspace, cx)
}

fn open_target(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<BinderRef> {
    workspace.read_with(cx, |ws, _| ws.pane.open.as_ref().map(|open| open.target.clone()))
}

fn go_to(workspace: &Entity<Workspace>, item: BinderRef, cx: &mut VisualTestContext) {
    workspace.update_in(cx, |ws, window, cx| ws.open_item(item, true, window, cx));
    cx.run_until_parked();
}

/// Select an item in the binder, with focus in the binder.
fn select(workspace: &Entity<Workspace>, item: BinderRef, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("ctrl-1");
    workspace.update(cx, |ws, cx| ws.select_in_binder(&item, cx));
    cx.run_until_parked();
}

fn notice(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<String> {
    workspace.read_with(cx, |ws, _| ws.notice.as_ref().map(|n| n.to_string()))
}

fn save_state(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> String {
    workspace.read_with(cx, |ws, _| format!("{:?}", ws.pane.save_state))
}

fn sheet(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Entity<crate::story::record_sheet::RecordSheet> {
    workspace.read_with(cx, |ws, _| match ws.pane.open.as_ref().map(|o| &o.doc) {
        Some(Doc::Record(sheet)) => sheet.clone(),
        _ => panic!("no record sheet open"),
    })
}

fn calendar_editor(
    workspace: &Entity<Workspace>,
    cx: &mut VisualTestContext,
) -> Entity<crate::story::calendar_editor::CalendarEditor> {
    workspace.read_with(cx, |ws, _| match ws.pane.open.as_ref().map(|o| &o.doc) {
        Some(Doc::Calendar(editor)) => editor.clone(),
        _ => panic!("no calendar open"),
    })
}

fn pause(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
}

#[gpui::test]
fn new_records_ask_for_a_title_and_open_their_sheet(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    for (action, text, path, item) in [
        (
            Box::new(super::super::NewEvent) as Box<dyn gpui::Action>,
            "Tobin leaves",
            "codex/events/tobin-leaves.md",
            BinderRef::Entity(slug("tobin-leaves")),
        ),
        (Box::new(super::super::NewThread), "The Debt", "threads/the-debt.toml", BinderRef::Thread(slug("the-debt"))),
    ] {
        cx.update(|window, cx| window.dispatch_action(action, cx));
        cx.run_until_parked();
        cx.simulate_input(text);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(read(&root, path).contains(text), "{path}");
        assert_eq!(open_target(&workspace, cx), Some(item));
        assert_eq!(notice(&workspace, cx), None);
    }
    // A new thread gets the first color no thread has; it's focused, on its kind.
    assert!(read(&root, "threads/the-debt.toml").contains("color = \"thread-1\""));
    let focused = workspace.update_in(cx, |ws, window, cx| sheet_focused(ws, window, cx));
    assert!(focused);

    // NewFact opens the visual structured-fact builder; Freeform creates a statement fact and opens its sheet.
    cx.dispatch_action(super::super::NewFact);
    cx.run_until_parked();
    let freeform_tab = cx.debug_bounds("fb-tab-freeform").expect("freeform tab").center();
    cx.simulate_click(freeform_tab, gpui::Modifiers::none());
    cx.run_until_parked();
    cx.simulate_input("Tobin owes money.");
    cx.run_until_parked();
    let create_btn = cx.debug_bounds("fact-builder-create").expect("create fact button").center();
    cx.simulate_click(create_btn, gpui::Modifiers::none());
    cx.run_until_parked();
    assert!(read(&root, "codex/facts/tobin-owes-money.toml").contains("Tobin owes money."));
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Fact(slug("tobin-owes-money"))));
    assert_eq!(notice(&workspace, cx), None);

    // A new event opens as a first-class Codex entity sheet and saves its time field.
    cx.dispatch_action(super::super::NewEvent);
    cx.run_until_parked();
    cx.simulate_input("Supper");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Entity(slug("supper"))));
    assert!(read(&root, "codex/events/supper.md").contains("name: Supper"));
}

fn sheet_focused(ws: &Workspace, window: &gpui::Window, cx: &gpui::App) -> bool {
    match ws.pane.open.as_ref().map(|o| &o.doc) {
        Some(Doc::Record(sheet)) => sheet.read(cx).is_focused(window, cx),
        _ => false,
    }
}

#[gpui::test]
fn editing_a_sheet_autosaves_and_marks_it_human(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    go_to(&workspace, BinderRef::Entity(slug("the-wedding")), cx);
    let entity_sheet = workspace.read_with(cx, |ws, _| match ws.pane.open.as_ref().map(|o| &o.doc) {
        Some(Doc::Entity(sheet)) => sheet.clone(),
        _ => panic!("no entity sheet open"),
    });
    entity_sheet.update_in(cx, |s, window, cx| s.focus_name(window, cx));
    cx.simulate_keystrokes("end");
    cx.simulate_input(" at Saint Aldric");
    cx.run_until_parked();
    assert!(!read(&root, WEDDING).contains("Saint Aldric"), "saved before the pause");
    pause(cx);
    assert!(!read(&root, WEDDING).contains("Saint Aldric"), "codex entries must not autosave");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let text = read(&root, WEDDING);
    assert!(text.contains("name: The wedding at Saint Aldric"), "{text}");
    assert!(text.contains("provenance: human"), "edited in the app: {text}");
    assert!(text.contains("untitled-scene: b3:0000000000000000"), "hashes kept: {text}");
    assert_eq!(entity_sheet.read_with(cx, |s, cx| s.meta(cx)).provenance, Provenance::Human, "the header follows");
    workspace.read_with(cx, |ws, _| {
        assert_eq!(ws.project.record::<Event>(&slug("the-wedding")).unwrap().title, "The wedding at Saint Aldric");
    });
}

#[gpui::test]
fn renaming_records(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    // Open: a fact's statement field.
    go_to(&workspace, BinderRef::Fact(slug("a-secret")), cx);
    let fact_sheet = sheet(&workspace, cx);
    fact_sheet.update_in(cx, |s, window, cx| s.focus_title(window, cx));
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("Mara is the true heir.");
    pause(cx);
    assert!(read(&root, FACT).contains("statement = \"Mara is the true heir.\""));
    assert_eq!(notice(&workspace, cx), None);

    // Open: a thread's title field.
    go_to(&workspace, BinderRef::Thread(slug("the-inheritance")), cx);
    let thread_sheet = sheet(&workspace, cx);
    thread_sheet.update_in(cx, |s, window, cx| s.focus_title(window, cx));
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("The Will");
    pause(cx);
    assert!(read(&root, THREAD).contains("title = \"The Will\""));
}

#[gpui::test]
fn changing_a_record_id_updates_references(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    go_to(&workspace, BinderRef::Entity(slug("the-wedding")), cx);
    select(&workspace, BinderRef::Entity(slug("the-wedding")), cx);
    cx.simulate_keystrokes("shift-f2");
    cx.simulate_input("wedding");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(notice(&workspace, cx), None);
    assert!(!root.join(WEDDING).exists());
    assert!(read(&root, "codex/events/wedding.md").contains("id: wedding"));
    assert!(read(&root, LETTER).contains("event: wedding"));
    assert!(read(&root, THREAD).contains("events = [\"wedding\", \"the-letter\"]"));
    assert!(read(&root, FACT).contains("at_event = \"wedding\""));
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Entity(slug("wedding"))));

    // The open thread's form shows the new id (it's opened again).
    go_to(&workspace, BinderRef::Thread(slug("the-inheritance")), cx);
    workspace.update_in(cx, |ws, window, cx| ws.change_entity_id(slug("the-letter"), window, cx));
    cx.run_until_parked();
    cx.simulate_input("letter");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    go_to(&workspace, BinderRef::Thread(slug("the-inheritance")), cx);
    let events = sheet(&workspace, cx).read_with(cx, |s, _| s.ids(crate::story::record_sheet::ListField::Events));
    assert_eq!(events, [slug("wedding"), slug("letter")]);
}

#[gpui::test]
fn deleting_a_record_asks_and_leaves_references(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    go_to(&workspace, BinderRef::Entity(slug("the-wedding")), cx);
    select(&workspace, BinderRef::Entity(slug("the-wedding")), cx);
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    assert!(root.join(WEDDING).is_file(), "deleted without asking");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!root.join(WEDDING).exists());
    assert_ne!(head_summary(&root), "Created project", "a snapshot was committed first");
    assert!(read(&root, THREAD).contains("\"the-wedding\""), "references stay");
    workspace.read_with(cx, |ws, _| {
        assert!(ws.pane.open.is_none());
        assert!(ws.project.record::<Event>(&slug("the-wedding")).is_none());
    });
    assert_eq!(
        super::super::records::delete_description(3, None),
        "Longhand saves the file in project history before removing it. \
         3 references to it are left in place and will point nowhere."
    );

    // Facts and threads can be deleted via ask_to_delete.
    workspace.update_in(cx, |ws, window, cx| {
        ws.ask_to_delete(BinderRef::Fact(slug("a-secret")), window, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!root.join(FACT).exists(), "{FACT}");

    workspace.update_in(cx, |ws, window, cx| {
        ws.ask_to_delete(BinderRef::Thread(slug("the-inheritance")), window, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!root.join(THREAD).exists(), "{THREAD}");
}

#[gpui::test]
fn marking_records_reviewed(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    go_to(&workspace, BinderRef::Fact(slug("a-secret")), cx);
    cx.simulate_keystrokes("ctrl-alt-enter");
    cx.run_until_parked();
    assert!(read(&root, FACT).contains("provenance = \"confirmed\""));
    assert_eq!(notice(&workspace, cx), None);
    match sheet(&workspace, cx).read_with(cx, |s, cx| s.record(cx)) {
        crate::story::AnyRecord::Fact(f) => assert_eq!(f.provenance, Provenance::Confirmed, "the open sheet follows"),
        _ => panic!(),
    }

    // Only generated records.
    select(&workspace, BinderRef::Entity(slug("the-letter")), cx);
    cx.simulate_keystrokes("ctrl-alt-enter");
    cx.run_until_parked();
    assert!(notice(&workspace, cx).unwrap().contains("Nothing to review"));
}

#[gpui::test]
fn mark_up_to_date_from_the_sheet(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    go_to(&workspace, BinderRef::Entity(slug("the-wedding")), cx);
    let entity_sheet = workspace.read_with(cx, |ws, _| match ws.pane.open.as_ref().map(|o| &o.doc) {
        Some(Doc::Entity(sheet)) => sheet.clone(),
        _ => panic!("no entity sheet open"),
    });
    assert_eq!(entity_sheet.read_with(cx, |s, _| s.stale_documents().len()), 1);
    entity_sheet.update(cx, |_, cx| cx.emit(crate::sheet::EntitySheetEvent::MarkUpToDate(slug("the-wedding"))));
    cx.run_until_parked();
    let hash = workspace.read_with(cx, |ws, _| ws.project.document_hash(&slug("untitled-scene")).unwrap());
    let text = read(&root, WEDDING);
    assert!(text.contains(&format!("untitled-scene: {hash}")), "{text}");
    assert!(text.contains("provenance: agent"), "provenance stays: {text}");
    assert!(entity_sheet.read_with(cx, |s, _| s.stale_documents().is_empty()), "the header follows");
}

#[gpui::test]
fn a_record_changed_outside_with_unsaved_edits_is_a_conflict(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    go_to(&workspace, BinderRef::Thread(slug("the-inheritance")), cx);
    let sheet = sheet(&workspace, cx);
    sheet.update_in(cx, |s, window, cx| s.focus_title(window, cx));
    cx.simulate_keystrokes("end");
    cx.simulate_input(" Saga");
    cx.run_until_parked();
    let theirs = read(&root, THREAD).replace("The Inheritance", "Their Inheritance");
    write(&root, THREAD, &theirs);
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    assert_eq!(save_state(&workspace, cx), "Conflict");
    pause(cx);
    assert_eq!(read(&root, THREAD), theirs, "autosave waits");

    // Keep mine.
    workspace.update(cx, |ws, cx| ws.keep_open(cx));
    cx.run_until_parked();
    assert_eq!(save_state(&workspace, cx), "Saved");
    assert!(read(&root, THREAD).contains("title = \"The Inheritance Saga\""));

    // Reload.
    cx.simulate_input(" II");
    cx.run_until_parked();
    write(&root, THREAD, &theirs);
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    assert_eq!(save_state(&workspace, cx), "Conflict");
    workspace.update_in(cx, |ws, window, cx| ws.reload_open(window, cx));
    cx.run_until_parked();
    let title = match self::sheet(&workspace, cx).read_with(cx, |s, cx| s.record(cx)) {
        crate::story::AnyRecord::Thread(t) => t.title,
        _ => panic!(),
    };
    assert_eq!(title, "Their Inheritance");

    // Without unsaved edits, a change outside just reopens the sheet.
    write(&root, THREAD, &theirs.replace("Their Inheritance", "An Inheritance"));
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    assert_eq!(save_state(&workspace, cx), "Saved");
    let title = match self::sheet(&workspace, cx).read_with(cx, |s, cx| s.record(cx)) {
        crate::story::AnyRecord::Thread(t) => t.title,
        _ => panic!(),
    };
    assert_eq!(title, "An Inheritance");
}

#[gpui::test]
fn the_story_event_from_a_view_opens_records(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    go_to(&workspace, BinderRef::Thread(slug("the-inheritance")), cx);
    let sheet = sheet(&workspace, cx);
    sheet.update(cx, |_, cx| cx.emit(StoryEvent::Open(BinderRef::Fact(slug("a-secret")))));
    cx.run_until_parked();
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Fact(slug("a-secret"))));
}

#[gpui::test]
fn going_to_a_record_focuses_its_sheet(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    go_to(&workspace, BinderRef::Thread(slug("the-inheritance")), cx);
    let focused = workspace.update_in(cx, |ws, window, cx| sheet_focused(ws, window, cx));
    assert!(focused);
    workspace.read_with(cx, |ws, _| {
        assert!(ws.project.record::<Thread>(&slug("the-inheritance")).is_some());
        assert!(ws.project.record::<Fact>(&slug("a-secret")).is_some());
    });
}

#[gpui::test]
fn structured_facts_project_onto_codex_sheets_and_filter_knowledge_picker(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    let (mara, tobin, lira) = workspace.update(cx, |ws, cx| {
        let tobin = ws.project.create_entity(&slug("character"), "Tobin").unwrap();
        let lira = ws.project.create_entity(&slug("character"), "Lira").unwrap();
        ws.quick_add_structured_fact(
            slug("mara-voss"),
            slug("friends-with"),
            longhand_core::story::FactObject::Entity(tobin.clone()),
            None,
            cx,
        );
        ws.quick_add_structured_fact(
            slug("mara-voss"),
            slug("likes"),
            longhand_core::story::FactObject::Text("Burgers".into()),
            None,
            cx,
        );
        (slug("mara-voss"), tobin, lira)
    });
    cx.run_until_parked();

    // Mara's sheet groups relationships & likes separately and excludes them from Other facts.
    workspace.read_with(cx, |ws, _| {
        let mara_k = crate::sheet::SheetKnowledge::build(&ws.project, &mara, None);
        assert_eq!(mara_k.structured_sections["relationships"].len(), 1);
        assert_eq!(mara_k.structured_sections["relationships"][0].relation_label, "Friends with");
        assert_eq!(mara_k.structured_sections["relationships"][0].target_display, "Tobin");
        assert_eq!(mara_k.structured_sections["preferences"].len(), 1);
        assert_eq!(mara_k.structured_sections["preferences"][0].target_display, "Burgers");
        assert!(mara_k.subject_facts.is_empty(), "claimed structured facts stay out of Other facts");

        // Tobin sees the mirrored relationship automatically.
        let tobin_k = crate::sheet::SheetKnowledge::build(&ws.project, &tobin, None);
        assert_eq!(tobin_k.structured_sections["relationships"].len(), 1);
        assert_eq!(tobin_k.structured_sections["relationships"][0].target_display, "Mara Voss");
    });

    // Knowledge picker on Mara excludes her own relationship & preference; on Lira includes both.
    workspace.update_in(cx, |ws, window, cx| ws.set_entity_knowledge(mara.clone(), None, window, cx));
    cx.run_until_parked();
    let mara_rows = crate::picker::testing::rows(cx);
    assert!(!mara_rows.iter().any(|r| r.contains("friends") || r.contains("Burgers")), "{mara_rows:?}");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    workspace.update_in(cx, |ws, window, cx| ws.set_entity_knowledge(lira, None, window, cx));
    cx.run_until_parked();
    let lira_rows = crate::picker::testing::rows(cx);
    assert!(lira_rows.iter().any(|r| r == "Mara Voss and Tobin are friends."), "{lira_rows:?}");
    assert!(lira_rows.iter().any(|r| r == "Mara Voss likes Burgers."), "{lira_rows:?}");
}

#[gpui::test]
fn other_facts_quick_add_and_remove_unstructured_details(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());

    let mara = workspace.update(cx, |ws, _| ws.project.create_entity(&slug("character"), "Mara Voss").unwrap());
    workspace.update(cx, |ws, cx| {
        ws.quick_add_other_fact(mara.clone(), "Never sleeps with the lights off.".into(), cx);
    });
    cx.run_until_parked();

    let fact_id = workspace.read_with(cx, |ws, _| {
        let k = crate::sheet::SheetKnowledge::build(&ws.project, &mara, None);
        assert_eq!(k.subject_facts.len(), 1);
        assert_eq!(k.subject_facts[0].statement, "Never sleeps with the lights off.");
        k.subject_facts[0].id.clone()
    });

    workspace.update_in(cx, |ws, window, cx| ws.remove_subject_fact(&mara, &fact_id, window, cx));
    cx.run_until_parked();
    workspace.read_with(cx, |ws, _| {
        assert!(crate::sheet::SheetKnowledge::build(&ws.project, &mara, None).subject_facts.is_empty());
        assert!(ws.project.record::<Fact>(&fact_id).is_none(), "sole-subject other fact deleted cleanly");
    });
}
