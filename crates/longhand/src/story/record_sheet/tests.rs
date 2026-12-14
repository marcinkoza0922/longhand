//! Tests for the record sheets of events, facts and threads.
use std::cell::RefCell;
use std::fs;
use std::rc::Rc;

use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use longhand_core::story::{Event, Fact, Thread};
use longhand_core::{Project, Slug};

// Not `use super::*`: that would import GPUI's `test` attribute through
// `gpui_kit::*`, and `#[gpui::test]` expands to a plain `#[test]`.
use super::{Form, RecordSheet};
use crate::binder::BinderRef;
use crate::story::{AnyRecord, StoryEvent};

mod event;
mod fact;
mod sheet;
mod thread;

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
