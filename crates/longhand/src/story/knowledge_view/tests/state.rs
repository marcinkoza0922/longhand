//! The view's state across sessions and project changes, and the view in
//! the workspace.

use std::fs;

use gpui::{AppContext as _, TestAppContext};
use longhand_core::story::Fact;
use longhand_core::story::knowledge::{Order, Step};
use longhand_core::story::records::{Anchor, Change, KnowledgeState};
use longhand_core::Project;

use super::super::{KnowledgeView, Selection};
use super::{CURSE, RING, drawn, fixture, init, keys, setup, slug, step};
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

use KnowledgeState::*;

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
    structure.unplace_with_levels(&slug("two"), s.project.levels());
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
    let file = fs::read_to_string(root.join(format!("codex/facts/{RING}.toml"))).unwrap();
    assert!(file.contains(r#"{ state = "knows", at_scene = "one" }"#), "{file}");
    // The view follows: stepping on shows it.
    keys(cx, "enter");
    assert!(drawn(cx, "knowledge-menu-5".into()), "the change at One can be removed");
    keys(cx, "escape");
    assert!(!drawn(cx, "knowledge-menu".into()));
    let _ = workspace;
}
