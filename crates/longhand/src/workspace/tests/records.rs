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

const WEDDING: &str = "timeline/events/the-wedding.toml";
const LETTER: &str = "timeline/events/the-letter.toml";
const THREAD: &str = "threads/the-inheritance.toml";
const FACT: &str = "knowledge/a-secret.toml";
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
        "id = \"the-wedding\"\ntitle = \"The wedding\"\ntime = { at = \"1181\", calendar = \"calder\" }\n\
         participants = [\"mara-voss\"]\nprovenance = \"agent\"\nsource_hashes = { untitled-scene = \"b3:0000000000000000\" }\n",
    );
    write(
        &root,
        LETTER,
        "id = \"the-letter\"\ntitle = \"The letter\"\ntime = { after = { event = \"the-wedding\", offset = \"2d\" } }\n",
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
            "timeline/events/tobin-leaves.toml",
            BinderRef::Event(slug("tobin-leaves")),
        ),
        (
            Box::new(super::super::NewFact),
            "Tobin owes money.",
            "knowledge/tobin-owes-money.toml",
            BinderRef::Fact(slug("tobin-owes-money")),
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

    // A new event is typed into from its time field.
    cx.dispatch_action(super::super::NewEvent);
    cx.run_until_parked();
    cx.simulate_input("Supper");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_input("1182-01-14");
    pause(cx);
    assert!(read(&root, "timeline/events/supper.toml").contains("time = { at = \"1182-01-14\" }"));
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
    go_to(&workspace, BinderRef::Event(slug("the-wedding")), cx);
    let sheet = sheet(&workspace, cx);
    sheet.update_in(cx, |s, window, cx| s.focus_title(window, cx));
    cx.simulate_keystrokes("end");
    cx.simulate_input(" at Saint Aldric");
    cx.run_until_parked();
    assert!(!read(&root, WEDDING).contains("Saint Aldric"), "saved before the pause");
    pause(cx);
    let text = read(&root, WEDDING);
    assert!(text.contains("title = \"The wedding at Saint Aldric\""), "{text}");
    assert!(text.contains("provenance = \"human\""), "edited in the app: {text}");
    assert!(text.contains("source_hashes = { untitled-scene = \"b3:0000000000000000\" }"), "hashes kept: {text}");
    assert_eq!(sheet.read_with(cx, |s, cx| s.record(cx)).id(), &slug("the-wedding"));
    match sheet.read_with(cx, |s, cx| s.record(cx)) {
        crate::story::AnyRecord::Event(e) => assert_eq!(e.provenance, Provenance::Human, "the header follows"),
        _ => panic!(),
    }
    workspace.read_with(cx, |ws, _| {
        assert_eq!(ws.project.record::<Event>(&slug("the-wedding")).unwrap().title, "The wedding at Saint Aldric");
    });
}

#[gpui::test]
fn renaming_records(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    // Not open: a prompt.
    go_to(&workspace, BinderRef::Event(slug("the-wedding")), cx);
    select(&workspace, BinderRef::Fact(slug("a-secret")), cx);
    cx.simulate_keystrokes("f2 ctrl-a");
    cx.simulate_input("Mara is the true heir.");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(read(&root, FACT).contains("statement = \"Mara is the true heir.\""));
    assert_eq!(notice(&workspace, cx), None);

    // Open: its title field.
    go_to(&workspace, BinderRef::Thread(slug("the-inheritance")), cx);
    select(&workspace, BinderRef::Thread(slug("the-inheritance")), cx);
    cx.simulate_keystrokes("f2 ctrl-a");
    cx.simulate_input("The Will");
    pause(cx);
    assert!(read(&root, THREAD).contains("title = \"The Will\""));
}

#[gpui::test]
fn changing_a_record_id_updates_references(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    go_to(&workspace, BinderRef::Event(slug("the-wedding")), cx);
    select(&workspace, BinderRef::Event(slug("the-wedding")), cx);
    cx.simulate_keystrokes("shift-f2");
    cx.simulate_input("wedding");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(notice(&workspace, cx), None);
    assert!(!root.join(WEDDING).exists());
    assert!(read(&root, "timeline/events/wedding.toml").contains("id = \"wedding\""));
    assert!(read(&root, LETTER).contains("event = \"wedding\""));
    assert!(read(&root, THREAD).contains("events = [\"wedding\", \"the-letter\"]"));
    assert!(read(&root, FACT).contains("at_event = \"wedding\""));
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Event(slug("wedding"))));
    assert_eq!(sheet(&workspace, cx).read_with(cx, |s, _| s.id().clone()), slug("wedding"));

    // The open thread's form shows the new id (it's opened again).
    go_to(&workspace, BinderRef::Thread(slug("the-inheritance")), cx);
    select(&workspace, BinderRef::Event(slug("the-letter")), cx);
    cx.simulate_keystrokes("shift-f2");
    cx.simulate_input("letter");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let events = sheet(&workspace, cx).read_with(cx, |s, _| s.ids(crate::story::record_sheet::ListField::Events));
    assert_eq!(events, [slug("wedding"), slug("letter")]);
}

#[gpui::test]
fn deleting_a_record_asks_and_leaves_references(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    go_to(&workspace, BinderRef::Event(slug("the-wedding")), cx);
    select(&workspace, BinderRef::Event(slug("the-wedding")), cx);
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

    // Facts and threads too.
    for (item, path) in
        [(BinderRef::Fact(slug("a-secret")), FACT), (BinderRef::Thread(slug("the-inheritance")), THREAD)]
    {
        select(&workspace, item, cx);
        cx.simulate_keystrokes("delete");
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(!root.join(path).exists(), "{path}");
    }
}

#[gpui::test]
fn marking_records_reviewed(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    go_to(&workspace, BinderRef::Fact(slug("a-secret")), cx);
    select(&workspace, BinderRef::Fact(slug("a-secret")), cx);
    cx.simulate_keystrokes("ctrl-alt-enter");
    cx.run_until_parked();
    assert!(read(&root, FACT).contains("provenance = \"confirmed\""));
    assert_eq!(notice(&workspace, cx), None);
    match sheet(&workspace, cx).read_with(cx, |s, cx| s.record(cx)) {
        crate::story::AnyRecord::Fact(f) => assert_eq!(f.provenance, Provenance::Confirmed, "the open sheet follows"),
        _ => panic!(),
    }

    // Only generated records.
    select(&workspace, BinderRef::Event(slug("the-letter")), cx);
    cx.simulate_keystrokes("ctrl-alt-enter");
    cx.run_until_parked();
    assert!(notice(&workspace, cx).unwrap().contains("Nothing to review"));
}

#[gpui::test]
fn mark_up_to_date_from_the_sheet(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    go_to(&workspace, BinderRef::Event(slug("the-wedding")), cx);
    let sheet = sheet(&workspace, cx);
    assert_eq!(sheet.read_with(cx, |s, _| s.stale_scenes().len()), 1);
    sheet.update(cx, |s, cx| s.mark_up_to_date(cx));
    cx.run_until_parked();
    let hash = workspace.read_with(cx, |ws, _| ws.project.scene_hash(&slug("untitled-scene")).unwrap());
    let text = read(&root, WEDDING);
    assert!(text.contains(&format!("source_hashes = {{ untitled-scene = \"{hash}\" }}")), "{text}");
    assert!(text.contains("provenance = \"agent\""), "provenance stays: {text}");
    assert!(sheet.read_with(cx, |s, _| s.stale_scenes().is_empty()), "the header follows");
}

#[gpui::test]
fn a_record_changed_outside_with_unsaved_edits_is_a_conflict(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    go_to(&workspace, BinderRef::Event(slug("the-letter")), cx);
    let sheet = sheet(&workspace, cx);
    sheet.update_in(cx, |s, window, cx| s.focus_title(window, cx));
    cx.simulate_keystrokes("end");
    cx.simulate_input(" arrives");
    cx.run_until_parked();
    let theirs = read(&root, LETTER).replace("The letter", "Their letter");
    write(&root, LETTER, &theirs);
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    assert_eq!(save_state(&workspace, cx), "Conflict");
    pause(cx);
    assert_eq!(read(&root, LETTER), theirs, "autosave waits");

    // Keep mine.
    workspace.update(cx, |ws, cx| ws.keep_open(cx));
    cx.run_until_parked();
    assert_eq!(save_state(&workspace, cx), "Saved");
    assert!(read(&root, LETTER).contains("title = \"The letter arrives\""));

    // Reload.
    cx.simulate_input(" late");
    cx.run_until_parked();
    write(&root, LETTER, &theirs);
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    assert_eq!(save_state(&workspace, cx), "Conflict");
    workspace.update_in(cx, |ws, window, cx| ws.reload_open(window, cx));
    cx.run_until_parked();
    let title = match self::sheet(&workspace, cx).read_with(cx, |s, cx| s.record(cx)) {
        crate::story::AnyRecord::Event(e) => e.title,
        _ => panic!(),
    };
    assert_eq!(title, "Their letter");

    // Without unsaved edits, a change outside just reopens the sheet.
    write(&root, LETTER, &theirs.replace("Their letter", "A letter"));
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    cx.run_until_parked();
    assert_eq!(save_state(&workspace, cx), "Saved");
    let title = match self::sheet(&workspace, cx).read_with(cx, |s, cx| s.record(cx)) {
        crate::story::AnyRecord::Event(e) => e.title,
        _ => panic!(),
    };
    assert_eq!(title, "A letter");
}

#[gpui::test]
fn the_story_event_from_a_view_opens_records(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    go_to(&workspace, BinderRef::Event(slug("the-wedding")), cx);
    let sheet = sheet(&workspace, cx);
    sheet.update(cx, |_, cx| cx.emit(StoryEvent::Open(BinderRef::Fact(slug("a-secret")))));
    cx.run_until_parked();
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Fact(slug("a-secret"))));
}

#[gpui::test]
fn calendars_are_edited_as_text_and_saved_while_valid(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    go_to(&workspace, BinderRef::Calendar(slug("calder")), cx);
    let editor = calendar_editor(&workspace, cx);
    assert!(editor.read_with(cx, |e, cx| e.can_save(cx)));
    editor.update_in(cx, |e, window, cx| {
        e.set_mode(crate::story::calendar_editor::EditorMode::Toml, window, cx);
        e.focus(window, cx);
    });
    cx.simulate_keystrokes("ctrl-end");
    cx.simulate_input("\n[[month]]\nname = \"Frost\"\ndays = ");
    pause(cx);
    assert!(!editor.read_with(cx, |e, cx| e.can_save(cx)));
    assert!(!read(&root, CALDER).contains("Frost"), "not saved while invalid");
    assert!(save_state(&workspace, cx).starts_with("Failed(\"not saved: "), "{}", save_state(&workspace, cx));

    // Opening something else asks before dropping what was typed.
    go_to(&workspace, BinderRef::Event(slug("the-wedding")), cx);
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Calendar(slug("calder"))));
    assert!(cx.update(gpui_kit::component::WindowExt::has_active_dialog));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    editor.update_in(cx, |e, window, cx| {
        e.set_mode(crate::story::calendar_editor::EditorMode::Toml, window, cx);
        e.focus(window, cx);
    });

    cx.simulate_input("30\n");
    pause(cx);
    let text = read(&root, CALDER);
    assert!(text.starts_with("# Port Calder's reckoning.\n"), "kept as typed: {text}");
    assert!(text.ends_with("name = \"Frost\"\ndays = 30\n"), "{text}");
    let days = workspace.read_with(cx, |ws, _| ws.project.calendars().get(&slug("calder")).unwrap().months.len());
    assert_eq!(days, 2);
}

#[gpui::test]
fn the_built_in_gregorian_is_read_only(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    go_to(&workspace, BinderRef::Calendar(slug("gregorian")), cx);
    let editor = calendar_editor(&workspace, cx);
    assert!(editor.read_with(cx, |e, _| e.is_read_only()));
    editor.update_in(cx, |e, window, cx| {
        e.set_mode(crate::story::calendar_editor::EditorMode::Toml, window, cx);
        e.focus(window, cx);
    });
    let before = editor.read_with(cx, |e, cx| e.text(cx));
    cx.simulate_input("x");
    pause(cx);
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), before);
    assert!(!root.join("codex/calendars/gregorian.toml").exists());

    // It can't be renamed, renumbered or deleted.
    select(&workspace, BinderRef::Calendar(slug("gregorian")), cx);
    cx.simulate_keystrokes("f2");
    cx.run_until_parked();
    assert!(notice(&workspace, cx).unwrap().contains("built-in"));
}

#[gpui::test]
fn calendar_commands(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    cx.dispatch_action(super::super::NewCalendar);
    cx.run_until_parked();
    // Pick "Fictional / custom calendar" (first option in the preset picker).
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_input("Sea Reckoning");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(read(&root, "codex/calendars/sea-reckoning.toml").contains("name = \"Sea Reckoning\""));
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Calendar(slug("sea-reckoning"))));

    // Adding a real-world preset (Chinese) creates and syncs it automatically.
    cx.dispatch_action(super::super::NewCalendar);
    cx.run_until_parked();
    cx.simulate_input("chinese");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(read(&root, "codex/calendars/chinese.toml").contains("system = \"chinese\""));
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Calendar(slug("chinese"))));

    // Rename keeps the rest of the text as typed.
    go_to(&workspace, BinderRef::Event(slug("the-letter")), cx);
    select(&workspace, BinderRef::Calendar(slug("calder")), cx);
    cx.simulate_keystrokes("f2 ctrl-a");
    cx.simulate_input("Calder Reckoning");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let text = read(&root, CALDER);
    assert!(text.starts_with("# Port Calder's reckoning.\nname = \"Calder Reckoning\"\n"), "{text}");

    // A new id is written where times name it.
    select(&workspace, BinderRef::Calendar(slug("calder")), cx);
    cx.simulate_keystrokes("shift-f2");
    cx.simulate_input("port");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(notice(&workspace, cx), None);
    assert!(read(&root, WEDDING).contains("calendar = \"port\""));
    assert!(root.join("codex/calendars/port.toml").is_file());

    select(&workspace, BinderRef::Calendar(slug("port")), cx);
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!root.join("codex/calendars/port.toml").exists());
    workspace.read_with(cx, |ws, _| assert!(ws.project.calendars().get(&slug("port")).is_none()));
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
