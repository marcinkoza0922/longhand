//! Headless tests of the knowledge matrix, on a small project made here:
//! scenes One, Two (a flashback, earlier in story time) and Three (dated
//! by the event it depicts), events Party (depicted in Three), Secret
//! (dated, depicted nowhere) and Rumour (undated, depicted nowhere), and
//! two facts about Ana, Ben and the reader.
//!
//! Reading order: Start, One, Two, Three. Story order: Start, Two,
//! Secret, One, Three, Party.

use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::rc::Rc;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::story::Fact;
use longhand_core::story::knowledge::Step;
use longhand_core::story::records::KnowledgeState;
use longhand_core::{Project, Slug};

use super::KnowledgeView;
use crate::binder::BinderRef;
use crate::story::StoryEvent;

mod cells;
mod keys;
mod state;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

const RING: &str = "ben-stole-the-ring";
const CURSE: &str = "the-ring-is-cursed";

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn scene(id: &str, title: &str, time: Option<&str>) -> String {
    let time = time.map(|t| format!("time: {{ at: \"{t}\" }}\n")).unwrap_or_default();
    format!("<html><head><template id='longhand'>id: {id}\ntitle: {title}\n{time}</template></head><body><p>Text.\n</p></body></html>")
}

/// The project described at the top, on disk.
fn fixture(dir: &Path) -> std::path::PathBuf {
    let root = Project::create(dir.join("novel"), "Novel").unwrap().root().to_path_buf();
    fs::remove_file(root.join("manuscript/scenes/untitled-scene.html")).unwrap();
    write(
        &root,
        "manuscript/structure.toml",
        "[[section]]\nlevel = \"chapter\"\nid = \"c1\"\ntitle = \"Part One\"\nscenes = [\"one\", \"two\", \"three\"]\n",
    );
    write(&root, "manuscript/scenes/one.html", &scene("one", "One", Some("1200-01-01")));
    write(&root, "manuscript/scenes/two.html", &scene("two", "Two", Some("1199-01")));
    write(&root, "manuscript/scenes/three.html", &scene("three", "Three", None));
    write(
        &root,
        "codex/events/party.md",
        "---\nid: party\ntype: event\nname: Party\ntime: { at: \"1200-06-01\" }\ndepicted_in: [three]\n---\n",
    );
    write(&root, "codex/events/secret.md", "---\nid: secret\ntype: event\nname: Secret\ntime: { at: \"1199-06\" }\n---\n");
    write(&root, "codex/events/rumour.md", "---\nid: rumour\ntype: event\nname: Rumour\n---\n");
    write(&root, "codex/characters/ana.md", "---\nid: ana\ntype: character\nname: Ana\n---\n");
    write(&root, "codex/characters/ben.md", "---\nid: ben\ntype: character\nname: Ben\n---\n");
    write(
        &root,
        &format!("codex/facts/{RING}.toml"),
        &format!(
            r#"id = "{RING}"
statement = "Ben stole the ring."

[[state]]
who = "ana"
changes = [
  {{ state = "unaware", from = "start" }},
  {{ state = "suspects", at_scene = "two", belief = "Someone in the house took it.", source = "ben" }},
  {{ state = "knows", at_event = "party" }},
  {{ state = "forgot", at_event = "rumour" }},
]

[[state]]
who = "ben"
changes = [ {{ state = "knows", from = "start" }} ]

[[state]]
who = "@reader"
changes = [ {{ state = "knows", at_scene = "two" }} ]
"#
        ),
    );
    write(
        &root,
        &format!("codex/facts/{CURSE}.toml"),
        &format!(
            r#"id = "{CURSE}"
statement = "The ring is cursed."
truth = false

[[state]]
who = "ben"
changes = [ {{ state = "believes_false", at_event = "secret", belief = "It's lucky." }} ]
"#
        ),
    );
    root
}

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
    });
}

/// A view on the fixture, focused, with the events it emits.
struct Setup {
    _dir: tempfile::TempDir,
    project: Project,
    view: Entity<KnowledgeView>,
    events: Rc<RefCell<Vec<StoryEvent>>>,
}

fn setup(cx: &mut TestAppContext) -> (Setup, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let project = Project::open(fixture(dir.path())).unwrap();
    let (view, cx) = cx.add_window_view(|window, cx| KnowledgeView::new(&project, window, cx));
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    cx.update(|window, cx| {
        cx.subscribe(&view, move |_, event: &StoryEvent, _| sink.borrow_mut().push(event.clone())).detach();
        view.update(cx, |v, cx| v.focus(window, cx));
    });
    cx.run_until_parked();
    (Setup { _dir: dir, project, view, events }, cx)
}

impl Setup {
    /// Save the facts the view asked to save, as the workspace does, and
    /// show the project as it is then.
    fn save(&mut self, cx: &mut VisualTestContext) -> Vec<Fact> {
        let saved: Vec<Fact> = (self.events.borrow_mut().drain(..))
            .filter_map(|e| match e {
                StoryEvent::SaveFact(fact) => Some(*fact),
                _ => None,
            })
            .collect();
        for fact in &saved {
            self.project.save_record(fact.clone()).unwrap();
        }
        self.view.update(cx, |v, cx| v.project_changed(&self.project, cx));
        cx.run_until_parked();
        saved
    }

    fn opened(&self) -> Vec<BinderRef> {
        (self.events.borrow().iter())
            .filter_map(|e| match e {
                StoryEvent::Open(item) => Some(item.clone()),
                _ => None,
            })
            .collect()
    }
}

fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

#[gpui::test]
fn revealing_an_existing_fact_marks_its_header_without_editing_the_fact(cx: &mut TestAppContext) {
    let (setup, cx) = setup(cx);
    let fact = slug(CURSE);
    let row = setup.view.read_with(cx, |view, _| view.matrix.fact_index(&fact).unwrap());
    let header = if row == 0 { "knowledge-fact-0" } else { "knowledge-fact-1" };
    assert!(cx.debug_bounds("arrival-highlight").is_none());
    setup.view.update(cx, |view, cx| view.reveal(&fact, true, cx));
    cx.run_until_parked();
    let cue = cx.debug_bounds("arrival-highlight").unwrap();
    assert!(cx.debug_bounds(header).unwrap().contains(&cue.center()));
    assert!(!setup.events.borrow().iter().any(|event| matches!(event, StoryEvent::SaveFact(_))));
    keys(cx, if row == 0 { "down" } else { "up" });
    assert!(cx.debug_bounds("arrival-highlight").is_none());
}

/// The state of `who` regarding `fact` at the view's step.
fn state(view: &Entity<KnowledgeView>, fact: &str, who: &str, cx: &mut VisualTestContext) -> KnowledgeState {
    view.read_with(cx, |v, _| {
        let row = v.matrix.fact_index(&slug(fact)).unwrap();
        let col = v.matrix.character_index(who).unwrap();
        v.matrix.cell(v.order, row, col, v.step).state
    })
}

/// `who`'s state of `fact` at every step, stepping with `]` from Home.
fn walk(view: &Entity<KnowledgeView>, fact: &str, who: &str, cx: &mut VisualTestContext) -> Vec<KnowledgeState> {
    keys(cx, "home");
    let steps = view.read_with(cx, |v, _| v.steps_len());
    let mut out = vec![state(view, fact, who, cx)];
    for _ in 1..steps {
        keys(cx, "]");
        out.push(state(view, fact, who, cx));
    }
    out
}

fn step(view: &Entity<KnowledgeView>, cx: &mut VisualTestContext) -> Step {
    view.read_with(cx, |v, _| v.current_step().unwrap().clone())
}

fn drawn(cx: &mut VisualTestContext, selector: String) -> bool {
    cx.debug_bounds(Box::leak(selector.into_boxed_str())).is_some()
}
