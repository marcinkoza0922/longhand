//! Tests for the record sheets of events, facts and threads.
use std::cell::RefCell;
use std::fs;
use std::rc::Rc;

use gpui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};
use gpui_kit::component::select::SelectEvent;
use longhand_core::entity::Provenance;
use longhand_core::story::records::{Anchor, KnowledgeState, ThreadKind};
use longhand_core::story::time::{DateText, TimeSpec};
use longhand_core::story::{Event, Fact, RecordRef, Thread};
use longhand_core::{Project, Slug};

// Not `use super::*`: that would import GPUI's `test` attribute through
// `gpui_kit::*`, and `#[gpui::test]` expands to a plain `#[test]`.
use super::{FocusForm, Form, LeaveField, ListField, MoveItemDown, RecordSheet, RemoveItem};
use crate::binder::BinderRef;
use crate::story::{AnyRecord, StoryEvent};

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A project with two characters, a place, a calendar, three events (one
/// stale, one relative), a thread and a fact.
fn project(dir: &tempfile::TempDir) -> Project {
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let write = |path: &str, text: &str| {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write("bible/characters/mara-voss.md", "---\nid: mara-voss\ntype: character\nname: Mara Voss\n---\n");
    write("bible/characters/tobin.md", "---\nid: tobin\ntype: character\nname: Tobin\n---\n");
    write("bible/locations/dockside.md", "---\nid: dockside\ntype: location\nname: Dockside\n---\n");
    write(
        "timeline/calendars/calder.toml",
        "name = \"Calder\"\nepoch_label = \"AC\"\n[[month]]\nname = \"Thaw\"\ndays = 100\n[[month]]\nname = \"Frost\"\ndays = 265\n",
    );
    write(
        "timeline/events/the-wedding.toml",
        "id = \"the-wedding\"\ntitle = \"The wedding\"\ntime = { at = \"1181-09-01\", mood = \"grim\" }\n\
         participants = [\"mara-voss\"]\nthreads = [\"the-inheritance\"]\nprovenance = \"agent\"\n\
         source_hashes = { untitled-scene = \"b3:0000000000000000\" }\nweather = \"rain\"\n",
    );
    write(
        "timeline/events/the-letter.toml",
        "id = \"the-letter\"\ntitle = \"The letter\"\ntime = { after = { event = \"the-wedding\", offset = \"2d\" } }\n\
         threads = [\"the-inheritance\"]\n",
    );
    write("timeline/events/tobin-leaves.toml", "id = \"tobin-leaves\"\ntitle = \"Tobin leaves\"\n");
    write(
        "threads/the-inheritance.toml",
        "id = \"the-inheritance\"\ntitle = \"The Inheritance\"\nkind = \"main\"\ncolor = \"thread-1\"\n\
         events = [\"tobin-leaves\", \"the-wedding\"]\n",
    );
    write(
        "knowledge/a-secret.toml",
        "id = \"a-secret\"\nstatement = \"Mara is the heir.\"\n\n[[state]]\nwho = \"mara-voss\"\nchanges = [\n  \
         { state = \"unaware\", from = \"start\" },\n  { state = \"knows\", at_event = \"the-letter\", note = \"kept\" },\n]\n",
    );
    let project = Project::open(&root).unwrap();
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    project
}

type Log = Rc<RefCell<Vec<String>>>;

struct Fixture<'a> {
    _dir: tempfile::TempDir,
    project: Project,
    sheet: Entity<RecordSheet>,
    log: Log,
    cx: &'a mut VisualTestContext,
}

/// A sheet for a record of the fixture project, in a window with GPUI Kit's
/// `Root` (pickers need it), and a log of the events it emits.
fn open(cx: &mut TestAppContext, item: BinderRef) -> Fixture<'_> {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
        cx.set_reduce_motion(true);
    });
    let dir = tempfile::tempdir().unwrap();
    let project = project(&dir);
    let record = match &item {
        BinderRef::Event(id) => AnyRecord::Event(project.record::<Event>(id).unwrap().clone()),
        BinderRef::Fact(id) => AnyRecord::Fact(project.record::<Fact>(id).unwrap().clone()),
        BinderRef::Thread(id) => AnyRecord::Thread(project.record::<Thread>(id).unwrap().clone()),
        _ => panic!("not a record"),
    };
    let slot = Rc::new(RefCell::new(None));
    let log: Log = Rc::default();
    let opened = Project::open(project.root()).unwrap();
    let (_, cx) = cx.add_window_view({
        let (slot, log) = (slot.clone(), log.clone());
        move |window, cx| {
            let sheet = cx.new(|cx| RecordSheet::new(record, &opened, window, cx));
            cx.subscribe(&sheet, move |_, _, event: &StoryEvent, _| {
                log.borrow_mut().push(match event {
                    StoryEvent::Changed => "changed".into(),
                    StoryEvent::Open(item) => format!("open {}", item.id()),
                    StoryEvent::MarkUpToDate(record) => format!("up to date {}", record.id()),
                    other => format!("{other:?}"),
                });
            })
            .detach();
            *slot.borrow_mut() = Some(sheet.clone());
            gpui_kit::base::Root::new(sheet, window, cx)
        }
    });
    cx.run_until_parked();
    let sheet = slot.borrow_mut().take().unwrap();
    log.borrow_mut().clear();
    Fixture { _dir: dir, project, sheet, log, cx }
}

impl Fixture<'_> {
    fn record(&mut self) -> AnyRecord {
        self.sheet.read_with(self.cx, |s, cx| s.record(cx))
    }

    fn event(&mut self) -> Event {
        match self.record() {
            AnyRecord::Event(e) => e,
            _ => panic!("not an event"),
        }
    }

    fn thread(&mut self) -> Thread {
        match self.record() {
            AnyRecord::Thread(t) => t,
            _ => panic!("not a thread"),
        }
    }

    fn fact(&mut self) -> Fact {
        match self.record() {
            AnyRecord::Fact(f) => f,
            _ => panic!("not a fact"),
        }
    }

    /// How many `Changed` were emitted since last asked; clears the log.
    fn changes(&mut self) -> usize {
        let n = self.log.borrow().iter().filter(|e| *e == "changed").count();
        self.log.borrow_mut().clear();
        n
    }

    /// Replace the text of the field with focus by typing.
    fn retype(&mut self, text: &str) {
        self.cx.simulate_keystrokes("ctrl-a backspace");
        if !text.is_empty() {
            self.cx.simulate_input(text);
        }
        self.cx.run_until_parked();
    }

    fn type_time(&mut self, text: &str) {
        self.sheet.update_in(self.cx, |s, window, cx| s.focus(window, cx));
        self.retype(text);
    }

    /// The time's status line: the resolved date, or what's wrong.
    fn time_status(&mut self) -> Result<String, String> {
        self.sheet.read_with(self.cx, |s, _| match &s.form {
            Form::Event(f) => match (&f.time_error, &f.resolved) {
                (Some(e), _) => Err(e.clone()),
                (None, Some(r)) => r.clone(),
                (None, None) => Ok("undated".into()),
            },
            _ => panic!("not an event"),
        })
    }

    /// Pick the first match for `query` in the picker that's open.
    fn pick(&mut self, query: &str) {
        self.cx.run_until_parked();
        self.cx.simulate_input(query);
        self.cx.simulate_keystrokes("enter");
        self.cx.run_until_parked();
    }
}

#[gpui::test]
fn opening_changes_nothing_and_keeps_unknown_keys(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Event(slug("the-wedding")));
    let loaded = f.project.record::<Event>(&slug("the-wedding")).unwrap().clone();
    assert_eq!(f.record(), AnyRecord::Event(loaded.clone()));
    assert_eq!(loaded.extra.get("weather").and_then(|v| v.as_str()), Some("rain"));

    // An edit elsewhere keeps the event's and the time's unknown keys.
    f.type_time("1181-09-02");
    let event = f.event();
    assert_eq!(event.extra.get("weather").and_then(|v| v.as_str()), Some("rain"));
    assert_eq!(event.time.as_ref().unwrap().extra.get("mood"), Some(&serde_json::json!("grim")));
    assert_eq!(event.time.unwrap().at, Some(DateText("1181-09-02".into())));
}

#[gpui::test]
fn the_time_is_typed_as_text_and_resolved(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Event(slug("the-letter")));
    // As stored, and resolved through the event it follows.
    let text = f.sheet.read_with(f.cx, |s, cx| match &s.form {
        Form::Event(form) => form.time.read(cx).value().to_string(),
        _ => panic!(),
    });
    assert_eq!(text, "after the-wedding + 2d");
    assert_eq!(f.time_status(), Ok("3 September 1181".into()));

    f.type_time("1182-03-14T18:00");
    assert_eq!(f.event().time, Some(TimeSpec::at("1182-03-14T18:00")));
    assert_eq!(f.time_status(), Ok("14 March 1182, 18:00".into()));
    assert!(f.changes() > 0);

    // A range, in another calendar, with a label.
    f.type_time("2 to 3 in calder \"early days\"");
    let time = f.event().time.unwrap();
    assert_eq!((time.from.unwrap().0, time.to.unwrap().0), ("2".into(), "3".into()));
    assert_eq!(time.label.as_deref(), Some("early days"));
    assert_eq!(f.time_status(), Ok("2 – 3 (2 – 3 AC)".into()));

    // What parses but doesn't resolve is applied, and says why.
    f.type_time("1182-13");
    assert_eq!(f.event().time, Some(TimeSpec::at("1182-13")));
    assert!(f.time_status().unwrap_err().contains("no month 13"), "{:?}", f.time_status());

    // What doesn't parse isn't applied, and says why.
    f.changes();
    f.cx.simulate_input("x");
    f.cx.run_until_parked();
    assert!(f.time_status().unwrap_err().contains("isn't a date"));
    assert_eq!(f.event().time, Some(TimeSpec::at("1182-13")));
    assert_eq!(f.changes(), 0);
    f.type_time("after the-letter");
    assert!(f.time_status().unwrap_err().contains("relative to itself"));
    f.type_time("after nowhere");
    assert!(f.time_status().unwrap_err().contains("There's no event nowhere"));
    f.type_time("1182 in nowhere");
    assert!(f.time_status().unwrap_err().contains("no calendar nowhere"));

    // A bare id that only a scene has is the scene.
    f.type_time("before untitled-scene - 1d");
    let before = f.event().time.unwrap().before.unwrap();
    assert_eq!((before.event, before.scene), (None, Some(slug("untitled-scene"))));
    assert!(f.time_status().unwrap_err().contains("scene untitled-scene has no time"));

    // Clearing it makes the event undated.
    f.type_time("");
    assert_eq!(f.event().time, None);
    assert_eq!(f.time_status(), Ok("undated".into()));
}

#[gpui::test]
fn title_and_summary(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Event(slug("tobin-leaves")));
    f.sheet.update_in(f.cx, |s, window, cx| s.focus_title(window, cx));
    f.retype("");
    assert_eq!(f.event().title, "Tobin leaves", "an empty title keeps the last one");
    assert_eq!(f.changes(), 0);
    f.cx.simulate_input("Tobin sails");
    f.cx.run_until_parked();
    assert_eq!(f.event().title, "Tobin sails");
    assert!(f.changes() > 0);

    // Tab goes on to the time, then the summary.
    f.cx.simulate_keystrokes("tab tab");
    f.cx.simulate_input("He goes south. ");
    f.cx.run_until_parked();
    assert_eq!(f.event().summary, "He goes south.");
    assert_eq!(f.event().time, None);
}

#[gpui::test]
fn references_are_picked_removed_and_opened(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Event(slug("the-letter")));
    f.sheet.update_in(f.cx, |s, window, cx| s.pick(ListField::Participants, window, cx));
    f.pick("tobin");
    f.sheet.update_in(f.cx, |s, window, cx| s.pick(ListField::Participants, window, cx));
    f.pick("mara");
    assert_eq!(f.event().participants, [slug("tobin"), slug("mara-voss")]);
    assert_eq!(f.changes(), 2);

    // Already there: not offered again (so "tobin" finds nothing to pick).
    f.sheet.update_in(f.cx, |s, window, cx| s.pick(ListField::Participants, window, cx));
    f.pick("tobin");
    f.cx.simulate_keystrokes("escape");
    f.cx.run_until_parked();
    assert_eq!(f.event().participants.len(), 2);

    f.sheet.update(f.cx, |s, cx| s.remove_id(ListField::Participants, &slug("tobin"), cx));
    assert_eq!(f.event().participants, [slug("mara-voss")]);

    // One location; None clears it.
    f.sheet.update_in(f.cx, |s, window, cx| s.pick(ListField::Location, window, cx));
    f.pick("dockside");
    assert_eq!(f.event().location, Some(slug("dockside")));
    f.sheet.update_in(f.cx, |s, window, cx| s.pick(ListField::Location, window, cx));
    f.pick("none");
    assert_eq!(f.event().location, None);

    // Scenes, threads, events; an event can't lead to itself.
    f.sheet.update_in(f.cx, |s, window, cx| s.pick(ListField::DepictedIn, window, cx));
    f.pick("untitled");
    f.sheet.update_in(f.cx, |s, window, cx| s.pick(ListField::LeadsTo, window, cx));
    f.pick("the letter");
    f.cx.simulate_keystrokes("escape");
    f.cx.run_until_parked();
    assert!(f.event().leads_to.is_empty());
    f.sheet.update_in(f.cx, |s, window, cx| s.pick(ListField::LeadsTo, window, cx));
    f.pick("tobin leaves");
    let event = f.event();
    assert_eq!(event.depicted_in, [slug("untitled-scene")]);
    assert_eq!(event.leads_to, [slug("tobin-leaves")]);

    // Names come from the project; what's missing says so.
    let label = f.sheet.read_with(f.cx, |s, _| s.lookup.label(super::Target::Event, "gone"));
    assert_eq!(label, ("gone (missing)".into(), false));
    f.log.borrow_mut().clear();
    f.sheet.update(f.cx, |s, cx| s.open(super::Target::Scene, &slug("untitled-scene"), cx));
    assert_eq!(*f.log.borrow(), ["open scene:untitled-scene"]);
}

#[gpui::test]
fn a_threads_events_in_order(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Thread(slug("the-inheritance")));
    // The Letter names the thread but isn't in its list.
    assert_eq!(f.sheet.read_with(f.cx, |s, _| s.naming_only()), [slug("the-letter")]);

    f.sheet.update(f.cx, |s, cx| s.move_id(ListField::Events, &slug("the-wedding"), -1, cx));
    assert_eq!(f.thread().events, [slug("the-wedding"), slug("tobin-leaves")]);
    f.sheet.update(f.cx, |s, cx| s.move_id(ListField::Events, &slug("the-wedding"), -1, cx));
    assert_eq!(f.thread().events, [slug("the-wedding"), slug("tobin-leaves")], "already first");
    assert_eq!(f.changes(), 1);

    // Putting a naming event in the order.
    f.sheet.update(f.cx, |s, cx| s.add_id(ListField::Events, slug("the-letter"), cx));
    assert_eq!(f.thread().events.len(), 3);
    assert!(f.sheet.read_with(f.cx, |s, _| s.naming_only()).is_empty());

    // From the keyboard: Tab to an item, then move it and remove it.
    let handle = f.sheet.update(f.cx, |s, cx| s.item_focus(ListField::Events, &slug("the-wedding"), cx));
    f.cx.update(|window, cx| handle.focus(window, cx));
    f.cx.dispatch_action(MoveItemDown);
    f.cx.run_until_parked();
    assert_eq!(f.thread().events, [slug("tobin-leaves"), slug("the-wedding"), slug("the-letter")]);
    f.cx.simulate_keystrokes("alt-down");
    f.cx.run_until_parked();
    assert_eq!(f.thread().events, [slug("tobin-leaves"), slug("the-letter"), slug("the-wedding")]);
    f.cx.dispatch_action(RemoveItem);
    f.cx.run_until_parked();
    assert_eq!(f.thread().events, [slug("tobin-leaves"), slug("the-letter")]);
    // Focus went to the item before; delete removes that too.
    f.cx.simulate_keystrokes("delete");
    f.cx.run_until_parked();
    assert_eq!(f.thread().events, [slug("tobin-leaves")]);

    // Adding from the picker, which leaves out what's listed.
    f.sheet.update_in(f.cx, |s, window, cx| s.pick(ListField::Events, window, cx));
    f.pick("wedding");
    assert_eq!(f.thread().events, [slug("tobin-leaves"), slug("the-wedding")]);
}

#[gpui::test]
fn a_threads_kind_and_color(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Thread(slug("the-inheritance")));
    let (kind, color) = f.sheet.read_with(f.cx, |s, _| match &s.form {
        Form::Thread(t) => (t.kind.clone(), t.color.clone()),
        _ => panic!(),
    });
    kind.update(f.cx, |_, cx| cx.emit(SelectEvent::Confirm(Some(Some("arc".into())))));
    color.update(f.cx, |_, cx| cx.emit(SelectEvent::Confirm(Some(Some("thread-4".into())))));
    f.cx.run_until_parked();
    let thread = f.thread();
    assert_eq!((thread.kind, thread.color.as_deref()), (ThreadKind::Arc, Some("thread-4")));
    color.update(f.cx, |_, cx| cx.emit(SelectEvent::Confirm(Some(None))));
    f.cx.run_until_parked();
    assert_eq!(f.thread().color, None, "automatic");
    assert_eq!(f.changes(), 3);
}

#[gpui::test]
fn a_facts_characters_and_changes(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Fact(slug("a-secret")));
    let truth = f.sheet.read_with(f.cx, |s, _| s.fact().unwrap().truth.clone());
    truth.update(f.cx, |_, cx| cx.emit(SelectEvent::Confirm(Some(Some("false".into())))));
    f.cx.run_until_parked();
    assert!(!f.fact().truth);

    // A change's state, belief and source.
    let (state, belief, source) = f.sheet.read_with(f.cx, |s, _| {
        let row = &s.fact().unwrap().rows[0][1];
        (row.state.clone(), row.belief.clone(), row.source.clone())
    });
    state.update(f.cx, |_, cx| cx.emit(SelectEvent::Confirm(Some(Some("suspects".into())))));
    f.cx.update(|window, cx| belief.update(cx, |i, cx| i.focus(window, cx)));
    f.retype("She is a bastard. ");
    f.cx.update(|window, cx| source.update(cx, |i, cx| i.focus(window, cx)));
    f.retype("tobin");
    let change = f.fact().states[0].changes[1].clone();
    assert_eq!(change.state, KnowledgeState::Suspects);
    assert_eq!(change.belief.as_deref(), Some("She is a bastard."));
    assert_eq!(change.source.as_deref(), Some("tobin"));
    assert_eq!(change.note.as_deref(), Some("kept"), "what the form doesn't show stays");
    assert_eq!(change.anchor(), Some(Anchor::Event(slug("the-letter"))));
    let label = f.sheet.read_with(f.cx, |s, _| s.anchor_label(&change));
    assert_eq!(label, ("At event: The letter".into(), true));

    // The source from a picker of entities.
    f.sheet.update_in(f.cx, |s, window, cx| s.pick_source(0, 1, window, cx));
    f.pick("mara");
    assert_eq!(f.fact().states[0].changes[1].source.as_deref(), Some("mara-voss"));
    assert_eq!(source.read_with(f.cx, |i, _| i.value().to_string()), "mara-voss");

    // The anchor: start, a scene or an event.
    f.sheet.update_in(f.cx, |s, window, cx| s.pick_anchor(0, 1, window, cx));
    f.pick("untitled");
    assert_eq!(f.fact().states[0].changes[1].anchor(), Some(Anchor::Scene(slug("untitled-scene"))));

    // A new change asks where it happens.
    f.sheet.update_in(f.cx, |s, window, cx| s.add_change(0, window, cx));
    f.pick("wedding");
    let changes = f.fact().states[0].changes.clone();
    assert_eq!(changes.len(), 3);
    assert_eq!(
        (changes[2].state, changes[2].anchor()),
        (KnowledgeState::Knows, Some(Anchor::Event(slug("the-wedding"))))
    );
    f.sheet.update_in(f.cx, |s, window, cx| s.remove_change(0, 0, window, cx));
    assert_eq!(f.fact().states[0].changes.len(), 2);
    // The rows were made again, and still edit the right change.
    let state = f.sheet.read_with(f.cx, |s, _| s.fact().unwrap().rows[0][1].state.clone());
    state.update(f.cx, |_, cx| cx.emit(SelectEvent::Confirm(Some(Some("forgot".into())))));
    f.cx.run_until_parked();
    assert_eq!(f.fact().states[0].changes[1].state, KnowledgeState::Forgot);

    // Characters: the reader is offered, and those present aren't.
    f.sheet.update_in(f.cx, |s, window, cx| s.pick_character(window, cx));
    f.pick("reader");
    f.sheet.update_in(f.cx, |s, window, cx| s.pick_character(window, cx));
    f.pick("tobin");
    let fact = f.fact();
    let whos: Vec<&str> = fact.states.iter().map(|s| s.who.as_str()).collect();
    assert_eq!(whos, ["mara-voss", "@reader", "tobin"]);
    assert_eq!(fact.states[2].changes[0].anchor(), Some(Anchor::Start));
    assert_eq!(fact.states[2].changes[0].state, KnowledgeState::Unaware);
    f.sheet.update_in(f.cx, |s, window, cx| s.remove_character(1, window, cx));
    let whos: Vec<String> = f.fact().states.iter().map(|s| s.who.clone()).collect();
    assert_eq!(whos, ["mara-voss", "tobin"]);
    assert!(f.sheet.read_with(f.cx, |s, _| s.fact().unwrap().rows.len()) == 2);
}

#[gpui::test]
fn the_header_shows_staleness_and_marks_up_to_date(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Event(slug("the-wedding")));
    let stale = f.sheet.read_with(f.cx, |s, _| s.lookup.stale.clone());
    assert_eq!(stale.len(), 1);
    assert_eq!((stale[0].0.as_str(), stale[0].1.as_str()), ("untitled-scene", "Untitled scene"));
    f.sheet.update(f.cx, |s, cx| s.mark_up_to_date(cx));
    assert_eq!(*f.log.borrow(), ["up to date the-wedding"]);

    // Once the project has done it (and the agent's record is reviewed),
    // the sheet follows.
    f.project.mark_up_to_date(&RecordRef::Event(slug("the-wedding"))).unwrap();
    f.project.set_record_provenance::<Event>(&slug("the-wedding"), Provenance::Confirmed).unwrap();
    let project = &f.project;
    f.sheet.update(f.cx, |s, cx| s.project_changed(project, cx));
    assert!(f.sheet.read_with(f.cx, |s, _| s.lookup.stale.is_empty()));
    let event = f.event();
    assert_eq!(event.provenance, Provenance::Confirmed);
    assert_eq!(&event.source_hashes, &f.project.record::<Event>(&slug("the-wedding")).unwrap().source_hashes);
}

#[gpui::test]
fn the_resolved_time_follows_the_project(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Event(slug("the-letter")));
    assert_eq!(f.time_status(), Ok("3 September 1181".into()));
    let mut wedding = f.project.record::<Event>(&slug("the-wedding")).unwrap().clone();
    wedding.time = Some(TimeSpec::at("1185"));
    f.project.save_record(wedding).unwrap();
    let project = &f.project;
    f.sheet.update(f.cx, |s, cx| s.project_changed(project, cx));
    assert_eq!(f.time_status(), Ok("3 January 1185 – 2 January 1186".into()));
}

#[gpui::test]
fn keys_move_in_and_out_of_fields(cx: &mut TestAppContext) {
    let mut f = open(cx, BinderRef::Event(slug("the-wedding")));
    let in_time = |f: &mut Fixture| {
        f.sheet.update_in(f.cx, |s, window, cx| match &s.form {
            Form::Event(e) => e.time.read(cx).focus_handle(cx).is_focused(window),
            _ => false,
        })
    };
    f.sheet.update_in(f.cx, |s, window, cx| s.focus_title(window, cx));
    f.cx.dispatch_action(FocusForm);
    f.cx.run_until_parked();
    assert!(in_time(&mut f));

    // Escape leaves the field for the sheet (still focused, so its keys work).
    f.cx.simulate_keystrokes("escape");
    f.cx.run_until_parked();
    assert!(!in_time(&mut f));
    assert!(f.sheet.update_in(f.cx, |s, window, cx| s.is_focused(window, cx) && s.focus.is_focused(window)));
    f.cx.dispatch_action(FocusForm);
    f.cx.dispatch_action(LeaveField);
    assert!(!in_time(&mut f));
}
