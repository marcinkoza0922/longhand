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

use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use longhand_core::story::Fact;
use longhand_core::story::knowledge::{Order, Step};
use longhand_core::story::records::{Anchor, Change, KnowledgeState, READER};
use longhand_core::{Project, Slug};

use super::{KnowledgeView, Selection};
use crate::binder::BinderRef;
use crate::story::StoryEvent;
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

use KnowledgeState::*;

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
    format!("---\nid: {id}\ntitle: {title}\n{time}---\n\nText.\n")
}

/// The project described at the top, on disk.
fn fixture(dir: &Path) -> std::path::PathBuf {
    let root = Project::create(dir.join("novel"), "Novel").unwrap().root().to_path_buf();
    fs::remove_file(root.join("manuscript/scenes/untitled-scene.md")).unwrap();
    write(
        &root,
        "manuscript/structure.toml",
        "[[chapter]]\nid = \"c1\"\ntitle = \"Part One\"\nscenes = [\"one\", \"two\", \"three\"]\n",
    );
    write(&root, "manuscript/scenes/one.md", &scene("one", "One", Some("1200-01-01")));
    write(&root, "manuscript/scenes/two.md", &scene("two", "Two", Some("1199-01")));
    write(&root, "manuscript/scenes/three.md", &scene("three", "Three", None));
    write(
        &root,
        "timeline/events/party.toml",
        "id = \"party\"\ntitle = \"Party\"\ntime = { at = \"1200-06-01\" }\ndepicted_in = [\"three\"]\n",
    );
    write(&root, "timeline/events/secret.toml", "id = \"secret\"\ntitle = \"Secret\"\ntime = { at = \"1199-06\" }\n");
    write(&root, "timeline/events/rumour.toml", "id = \"rumour\"\ntitle = \"Rumour\"\n");
    write(&root, "bible/characters/ana.md", "---\nid: ana\ntype: character\nname: Ana\n---\n");
    write(&root, "bible/characters/ben.md", "---\nid: ben\ntype: character\nname: Ben\n---\n");
    write(
        &root,
        &format!("knowledge/{RING}.toml"),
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
        &format!("knowledge/{CURSE}.toml"),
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
                StoryEvent::SaveFact(fact) => Some(fact),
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

#[gpui::test]
fn columns_and_rows(cx: &mut TestAppContext) {
    let (s, cx) = setup(cx);
    s.view.read_with(cx, |v, _| {
        let names: Vec<&str> = v.matrix.characters.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Ana", "Ben", "Reader"], "by name, the reader last");
        let facts: Vec<&str> = v.matrix.facts.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(facts, [RING, CURSE]);
        // A new view shows the end of the story.
        assert_eq!((v.order, v.step), (Order::Reading, 3));
    });
    assert!(drawn(cx, "knowledge-fact-1".into()));
    assert!(drawn(cx, "knowledge-cell-1-2".into()), "the reader's column");
}

#[gpui::test]
fn cells_at_each_step_in_reading_order(cx: &mut TestAppContext) {
    let (s, cx) = setup(cx);
    // At Party, so at Three, which depicts it; Rumour is never placed.
    assert_eq!(walk(&s.view, RING, "ana", cx), [Unaware, Unaware, Suspects, Knows]);
    assert_eq!(walk(&s.view, RING, "ben", cx), [Knows; 4]);
    assert_eq!(walk(&s.view, RING, READER, cx), [Unaware, Unaware, Knows, Knows]);
    // Secret is depicted nowhere: never placed in reading order.
    assert_eq!(walk(&s.view, CURSE, "ben", cx), [Unaware; 4]);
    assert_eq!(step(&s.view, cx), Step::Scene(slug("three")));
    keys(cx, "]");
    assert_eq!(step(&s.view, cx), Step::Scene(slug("three")), "] stops at the end");
}

#[gpui::test]
fn cells_at_each_step_in_story_order(cx: &mut TestAppContext) {
    let (s, cx) = setup(cx);
    keys(cx, "o");
    assert_eq!(s.view.read_with(cx, |v, _| v.order), Order::Story);
    let steps: Vec<Step> = s.view.read_with(cx, |v, _| v.matrix.order(Order::Story).knowledge.steps.clone());
    let scene = |id| Step::Scene(slug(id));
    let event = |id| Step::Event(slug(id));
    assert_eq!(steps, [Step::Start, scene("two"), event("secret"), scene("one"), scene("three"), event("party")]);
    assert_eq!(walk(&s.view, RING, "ana", cx), [Unaware, Suspects, Suspects, Suspects, Suspects, Knows]);
    assert_eq!(walk(&s.view, RING, READER, cx), [Unaware, Knows, Knows, Knows, Knows, Knows]);
    assert_eq!(
        walk(&s.view, CURSE, "ben", cx),
        [Unaware, Unaware, BelievesFalse, BelievesFalse, BelievesFalse, BelievesFalse]
    );
    keys(cx, "[");
    assert_eq!(step(&s.view, cx), scene("three"));
}

#[gpui::test]
fn switching_order_keeps_the_scene(cx: &mut TestAppContext) {
    let (s, cx) = setup(cx);
    keys(cx, "home ]");
    assert_eq!(step(&s.view, cx), Step::Scene(slug("one")));
    keys(cx, "o");
    assert_eq!(step(&s.view, cx), Step::Scene(slug("one")));
    assert_eq!(s.view.read_with(cx, |v, _| v.step), 3, "One is the third step in story order");
    // From an event, back in reading order: kept at its place, as
    // reading order has no events.
    keys(cx, "home ] ]");
    assert_eq!(step(&s.view, cx), Step::Event(slug("secret")));
    keys(cx, "o");
    assert_eq!(s.view.read_with(cx, |v, _| (v.order, v.step)), (Order::Reading, 2));
    let changes = s.events.borrow().iter().filter(|e| matches!(e, StoryEvent::StateChanged)).count();
    assert!(changes >= 4, "order and step changes are remembered");
}

#[gpui::test]
fn unplaced_changes_are_marked(cx: &mut TestAppContext) {
    let (s, cx) = setup(cx);
    let unplaced = |view: &Entity<KnowledgeView>, row, col, cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| v.matrix.cell(v.order, row, col, v.step).unplaced)
    };
    // Ana's change at Rumour (undated, depicted nowhere); Ben's at Secret
    // (depicted nowhere) only in reading order.
    assert_eq!(unplaced(&s.view, 0, 0, cx), 1);
    assert_eq!(unplaced(&s.view, 1, 1, cx), 1);
    assert!(drawn(cx, "knowledge-unplaced-0-0".into()));
    assert!(drawn(cx, "knowledge-unplaced-1-1".into()));
    assert!(!drawn(cx, "knowledge-unplaced-0-1".into()));
    keys(cx, "o");
    assert_eq!(unplaced(&s.view, 0, 0, cx), 1);
    assert_eq!(unplaced(&s.view, 1, 1, cx), 0);
    assert!(drawn(cx, "knowledge-unplaced-0-0".into()));
    assert!(!drawn(cx, "knowledge-unplaced-1-1".into()));
    // The history says why.
    s.view.read_with(cx, |v, _| {
        let row = v.matrix.fact_index(&slug(RING)).unwrap();
        let why = v.matrix.placement(Order::Story, row, "ana", 3);
        assert_eq!(why, super::Placement::Unplaced("the event has no story time".into()));
        let why = v.matrix.placement(Order::Reading, 1, "ben", 0);
        assert_eq!(why, super::Placement::Unplaced("no scene in the manuscript depicts the event".into()));
        assert_eq!(v.matrix.placement(Order::Reading, row, "ana", 2), super::Placement::At(3));
    });
}

#[gpui::test]
fn dramatic_irony_is_outlined(cx: &mut TestAppContext) {
    let (_s, cx) = setup(cx);
    // At Two the reader knows; Ana only suspects.
    keys(cx, "home ] ]");
    assert!(drawn(cx, "knowledge-irony-0-0".into()));
    assert!(!drawn(cx, "knowledge-irony-0-1".into()), "Ben knows");
    assert!(!drawn(cx, "knowledge-irony-0-2".into()), "not the reader's own cell");
    assert!(!drawn(cx, "knowledge-irony-1-0".into()), "Ana has no states for the curse");
    // At One the reader doesn't know yet; at Three Ana knows too.
    keys(cx, "[");
    assert!(!drawn(cx, "knowledge-irony-0-0".into()));
    keys(cx, "end");
    assert!(!drawn(cx, "knowledge-irony-0-0".into()));
}

#[gpui::test]
fn arrows_move_between_cells(cx: &mut TestAppContext) {
    let (s, cx) = setup(cx);
    let selection = |view: &Entity<KnowledgeView>, cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.selection);
    assert_eq!(selection(&s.view, cx), Selection { row: 0, col: Some(0) });
    keys(cx, "right right right");
    assert_eq!(selection(&s.view, cx), Selection { row: 0, col: Some(2) }, "stops at the reader");
    keys(cx, "down down");
    assert_eq!(selection(&s.view, cx), Selection { row: 1, col: Some(2) });
    keys(cx, "left left left");
    assert_eq!(selection(&s.view, cx), Selection { row: 1, col: None }, "the fact itself");
    keys(cx, "left up");
    assert_eq!(selection(&s.view, cx), Selection { row: 0, col: None });
    let selected: Vec<_> = (s.events.borrow().iter())
        .filter_map(|e| match e {
            StoryEvent::Selected(item) => Some(item.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(selected, [Some(BinderRef::Fact(slug(CURSE))), Some(BinderRef::Fact(slug(RING)))]);
}

#[gpui::test]
fn vim_keys_move_between_cells(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = crate::config::Config {
            keymap: crate::config::KeymapConfig { preset: crate::config::Preset::Vim, ..Default::default() },
            ..Default::default()
        };
        crate::app::init_with(config, None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let project = Project::open(fixture(dir.path())).unwrap();
    let (view, cx) = cx.add_window_view(|window, cx| KnowledgeView::new(&project, window, cx));
    cx.update(|window, cx| view.update(cx, |v, cx| v.focus(window, cx)));
    keys(cx, "l j");
    assert_eq!(view.read_with(cx, |v, _| v.selection), Selection { row: 1, col: Some(1) });
    keys(cx, "h h k");
    assert_eq!(view.read_with(cx, |v, _| v.selection), Selection { row: 0, col: None });
    keys(cx, "G");
    assert_eq!(view.read_with(cx, |v, _| v.selection.row), 1);
    keys(cx, "g g");
    assert_eq!(view.read_with(cx, |v, _| v.selection.row), 0);
}

#[gpui::test]
fn setting_a_state_from_the_menu(cx: &mut TestAppContext) {
    let (mut s, cx) = setup(cx);
    // Ana at One: unaware. The menu opens at her state.
    keys(cx, "home ] enter");
    assert_eq!(s.view.read_with(cx, |v, _| v.menu), Some(0));
    assert!(drawn(cx, "knowledge-menu".into()));
    assert!(!drawn(cx, "knowledge-menu-5".into()), "nothing to remove: no change at One");
    keys(cx, "down down enter");
    assert_eq!(s.view.read_with(cx, |v, _| v.menu), None);
    let saved = s.save(cx);
    assert_eq!(saved.len(), 1);
    let ana = &saved[0].states[0];
    assert_eq!(ana.who, "ana");
    assert_eq!(ana.changes[1], Change::new(Knows, Anchor::Scene(slug("one"))), "after the start, before Two");
    assert_eq!(ana.changes.len(), 5);
    assert_eq!(state(&s.view, RING, "ana", cx), Knows);
    let file = fs::read_to_string(s.project.record_path::<Fact>(&slug(RING))).unwrap();
    assert!(file.contains(r#"{ state = "knows", at_scene = "one" }"#), "{file}");

    // At Two her change is replaced, keeping its anchor and source; her
    // belief goes with a state that has none.
    keys(cx, "]");
    keys(cx, "enter");
    assert!(drawn(cx, "knowledge-menu-5".into()), "her change at Two can be removed");
    keys(cx, "escape");
    assert_eq!(s.view.read_with(cx, |v, _| v.menu), None, "Escape closes the menu");
    keys(cx, "5");
    let saved = s.save(cx);
    let change = &saved[0].states[0].changes[2];
    assert_eq!((change.state, change.anchor()), (Forgot, Some(Anchor::Scene(slug("two")))));
    assert_eq!((change.belief.as_deref(), change.source.as_deref()), (None, Some("ben")));

    // Removing it.
    keys(cx, "delete");
    let saved = s.save(cx);
    assert_eq!(saved[0].states[0].changes.len(), 4);
    assert_eq!(state(&s.view, RING, "ana", cx), Knows, "her change at One is in effect");
}

#[gpui::test]
fn setting_a_state_at_the_start_and_at_an_event(cx: &mut TestAppContext) {
    let (mut s, cx) = setup(cx);
    // Ana has no states for the curse: she gets her own, at the start.
    keys(cx, "home down 2");
    let saved = s.save(cx);
    let ana = saved[0].states.iter().find(|st| st.who == "ana").unwrap();
    assert_eq!(ana.changes, [Change::new(Suspects, Anchor::Start)]);
    assert_eq!(saved[0].states.last().unwrap().who, "ana", "the curse has no reader");

    // In story order, at Secret: anchored to the event.
    keys(cx, "o home ] ] up 3");
    assert_eq!(step(&s.view, cx), Step::Event(slug("secret")));
    let saved = s.save(cx);
    let ana = &saved[0].states[0];
    assert_eq!(ana.changes[2], Change::new(Knows, Anchor::Event(slug("secret"))));
    // The reader's new states go last.
    keys(cx, "down right right 2");
    let saved = s.save(cx);
    assert_eq!(saved[0].id, slug(CURSE));
    assert_eq!(saved[0].states.iter().map(|st| st.who.as_str()).collect::<Vec<_>>(), ["ben", "ana", READER]);

    // The state already in effect changes nothing.
    keys(cx, "left 4");
    assert!(s.save(cx).is_empty());
}

#[gpui::test]
fn opening_the_fact_and_the_character(cx: &mut TestAppContext) {
    let (s, cx) = setup(cx);
    keys(cx, "ctrl-enter");
    keys(cx, "f12");
    keys(cx, "left enter");
    assert_eq!(s.view.read_with(cx, |v, _| v.menu), None, "Enter on a fact opens no menu");
    keys(cx, "right right right f12");
    assert_eq!(
        s.opened(),
        [BinderRef::Fact(slug(RING)), BinderRef::Entity(slug("ana")), BinderRef::Fact(slug(RING))],
        "the reader has no entity to open"
    );
}

#[gpui::test]
fn view_state_round_trip(cx: &mut TestAppContext) {
    let (s, cx) = setup(cx);
    keys(cx, "o home ] ] down right");
    let state = s.view.read_with(cx, |v, _| v.view_state());
    assert_eq!(state["order"].as_str(), Some("story"));
    assert_eq!(state["step"].as_str(), Some("event:secret"));
    assert_eq!(state["fact"].as_str(), Some(CURSE));
    assert_eq!(state["who"].as_str(), Some("ben"));

    // A new view (the next session) restores it.
    let project = &s.project;
    let restored = cx.update(|window, cx| {
        cx.new(|cx| {
            let mut v = KnowledgeView::new(project, window, cx);
            v.restore_view_state(&state, cx);
            v
        })
    });
    restored.read_with(cx, |v, _| {
        assert_eq!((v.order, v.current_step().cloned()), (Order::Story, Some(Step::Event(slug("secret")))));
        assert_eq!(v.selection, Selection { row: 1, col: Some(1) });
    });
    // Stale or unknown values are ignored.
    let mut stale = state.clone();
    stale.insert("step".into(), "scene:gone".into());
    stale.insert("who".into(), "nobody".into());
    stale.insert("order".into(), "sideways".into());
    let restored = cx.update(|window, cx| {
        cx.new(|cx| {
            let mut v = KnowledgeView::new(project, window, cx);
            v.restore_view_state(&stale, cx);
            v
        })
    });
    restored.read_with(cx, |v, _| {
        assert_eq!((v.order, v.step), (Order::Reading, 3));
        assert_eq!(v.selection, Selection { row: 1, col: Some(0) });
    });
}

#[gpui::test]
fn following_a_project_change(cx: &mut TestAppContext) {
    let (mut s, cx) = setup(cx);
    keys(cx, "down right");
    assert_eq!(s.view.read_with(cx, |v, _| v.selected_fact().unwrap().id.clone()), slug(CURSE));
    // A fact sorted first, and a new character, from outside.
    let mut fact = <Fact as longhand_core::story::StoryRecord>::new(slug("a-first-fact"), "First.");
    fact.states.push(longhand_core::story::records::CharacterStates {
        who: "cleo".into(),
        changes: vec![Change::new(Knows, Anchor::Start)],
        extra: toml::Table::new(),
    });
    s.project.overwrite_record(fact).unwrap();
    s.view.update(cx, |v, cx| v.project_changed(&s.project, cx));
    s.view.read_with(cx, |v, _| {
        assert_eq!(v.selected_fact().unwrap().id, slug(CURSE), "the same fact stays selected");
        assert_eq!(v.selection.row, 2);
        assert_eq!(v.selected_character().unwrap().who, "ben");
        let cleo = &v.matrix.characters[v.matrix.character_index("cleo").unwrap()];
        assert!(cleo.missing, "no entity: shown by id");
    });
    // The scene at the scrubber goes: it stays at its place.
    keys(cx, "home ] ]");
    let mut structure = s.project.structure.clone();
    structure.chapters[0].scenes.retain(|id| id.as_str() != "two");
    s.project.structure = structure;
    s.view.update(cx, |v, cx| v.project_changed(&s.project, cx));
    assert_eq!(step(&s.view, cx), Step::Scene(slug("three")));
}

#[gpui::test]
fn in_the_workspace(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = fixture(dir.path());
    let project = Project::open(&root).unwrap();
    let (workspace, cx) =
        cx.add_window_view(|window, cx| Workspace::with_ui_state(project, UiStateStore::none(), window, cx));
    cx.run_until_parked();
    keys(cx, "ctrl-alt-v k");
    // Ana knows at One, saved at once.
    keys(cx, "home ] 3");
    let file = fs::read_to_string(root.join(format!("knowledge/{RING}.toml"))).unwrap();
    assert!(file.contains(r#"{ state = "knows", at_scene = "one" }"#), "{file}");
    // The view follows: stepping on shows it.
    keys(cx, "enter");
    assert!(drawn(cx, "knowledge-menu-5".into()), "the change at One can be removed");
    keys(cx, "escape");
    assert!(!drawn(cx, "knowledge-menu".into()));
    let _ = workspace;
}

#[gpui::test]
fn a_large_grid_draws_what_is_in_sight(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::open(fixture(dir.path())).unwrap();
    for n in 0..300 {
        let mut fact = <Fact as longhand_core::story::StoryRecord>::new(slug(&format!("fact-{n:03}")), "A fact.");
        for who in (0..40).map(|c| format!("person-{c:02}")).chain([READER.to_owned()]) {
            fact.states.push(longhand_core::story::records::CharacterStates {
                who,
                changes: vec![Change::new(if n % 2 == 0 { Knows } else { Suspects }, Anchor::Start)],
                extra: toml::Table::new(),
            });
        }
        project.overwrite_record(fact).unwrap();
    }
    let mut state = toml::Table::new();
    state.insert("fact".into(), "fact-250".into());
    state.insert("who".into(), "person-30".into());
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut v = KnowledgeView::new(&project, window, cx);
        v.restore_view_state(&state, cx);
        v
    });
    cx.run_until_parked();
    // The view asked for the next frame (the test platform has no frame
    // source, so draw it): the restored selection is scrolled into sight,
    // and only what's around it is drawn.
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let (row, col) = view.read_with(cx, |v, _| (v.selection.row, v.selection.col.unwrap()));
    assert_eq!(view.read_with(cx, |v, _| v.selected_fact().unwrap().id.clone()), slug("fact-250"));
    assert!(drawn(cx, format!("knowledge-cell-{row}-{col}")));
    assert!(drawn(cx, format!("knowledge-fact-{row}")));
    assert!(!drawn(cx, "knowledge-cell-0-0".into()));
    assert!(!drawn(cx, "knowledge-fact-0".into()));
    // The reader's column stays in sight.
    let reader = view.read_with(cx, |v, _| v.matrix.characters.len() - 1);
    assert!(drawn(cx, format!("knowledge-cell-{row}-{reader}")));
    // Moving off the bottom of what's shown scrolls.
    cx.update(|window, cx| view.update(cx, |v, cx| v.focus(window, cx)));
    keys(cx, "ctrl-end");
    assert!(drawn(cx, format!("knowledge-fact-{}", 301)));
    assert!(!drawn(cx, format!("knowledge-fact-{row}")));
}
