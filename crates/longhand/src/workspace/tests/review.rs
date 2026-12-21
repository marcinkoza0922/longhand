//! The bottom panel: Review lists proposals and agents' notes, accepts and
//! rejects proposals (asking first when the record changed), and opens
//! notes in their scenes; Diagnostics lists the open scene's issues.

use std::fs;
use std::path::{Path, PathBuf};

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::proposal::{Proposal, Target};
use longhand_core::vcs::history;
use longhand_core::{Project, Slug};

use super::{init, open, open_with_root, select};
use crate::bottom_panel::{ReviewItem, Tab};
use crate::ui_state::UiStateStore;
use crate::workspace::{AUTOSAVE_DELAY, Workspace};

const MARA: &str = "codex/characters/mara-voss.md";
const MARA_TEXT: &str = "---\nid: mara-voss\ntype: character\nname: Mara Voss\neyes: brown\n---\n\nA smuggler's daughter.\n";
const PROPOSED: &str =
    "---\nid: mara-voss\ntype: character\nname: Mara Voss\neyes: grey\nprovenance: agent\n---\n\nA smuggler's daughter. Grey eyes.\n";
const FIRST: &str = "Mara walked to Dockside. Her hands were cold.";
const SECOND: &str = "The tide came in. Nobody waited.";

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn note(id: &str, kind: &str, author: &str, quote: &str, hint: usize, extra: &str) -> String {
    format!(
        r#"{{"id":"{id}","kind":"{kind}","author":"{author}","created":"2026-12-13T10:00:00Z","anchor":{{"quote":"{quote}","hint":{hint}}}{extra}}}"#
    )
}

/// A project with Mara, two scenes (`untitled-scene`, then `harbour`) with
/// notes by agents, Harper and the writer, and a proposal for Mara.
fn project(dir: &tempfile::TempDir) -> PathBuf {
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    project.create_scene(&chapter, "Harbour").unwrap();
    let root = project.root().to_path_buf();
    fs::create_dir_all(root.join("codex/characters")).unwrap();
    fs::write(root.join(MARA), MARA_TEXT).unwrap();
    let scene = |id: &str, title: &str, prose: &str| format!("<html><head><template id='longhand'>id: {id}\ntitle: {title}\n</template></head><body><p>{prose}\n</p></body></html>");
    fs::write(root.join("manuscript/scenes/untitled-scene.html"), scene("untitled-scene", "Arrival", FIRST)).unwrap();
    fs::write(root.join("manuscript/scenes/harbour.html"), scene("harbour", "Harbour", SECOND)).unwrap();
    let first = [
        note("h1", "suggestion", "harper", "walked", 5, r#","replacement":"strode""#),
        note("w1", "comment", "human", "Dockside", 15, r#","body":"Mine.""#),
        note("d1", "comment", "agent:claude", "cold", 40, r#","body":"Done.","status":"resolved""#),
    ];
    let second = [
        note("c2", "comment", "agent:claude", "Nobody waited", 18, r#","body":"Intentional?""#),
        r#"{"id":"r2","kind":"comment","author":"agent:claude","created":"2026-12-13T10:01:00Z","reply_to":"c2","body":"A reply."}"#.to_owned(),
        note("s2", "suggestion", "agent:claude", "The tide", 0, r#","replacement":"The sea""#),
    ];
    fs::create_dir_all(root.join("annotations")).unwrap();
    fs::write(root.join("annotations/untitled-scene.jsonl"), first.join("\n") + "\n").unwrap();
    fs::write(root.join("annotations/harbour.jsonl"), second.join("\n") + "\n").unwrap();
    propose(&root, "p-1a2b", PROPOSED);
    root
}

/// Write a proposal for Mara against her file as it is now.
fn propose(root: &Path, id: &str, proposed: &str) {
    fs::create_dir_all(root.join("proposals")).unwrap();
    let proposal = Proposal {
        id: id.into(),
        author: "agent:claude".into(),
        created: "2026-12-14T10:00:00Z".into(),
        task: None,
        note: "Grey eyes in scene 12.".into(),
        target: Target::Entity(slug("mara-voss")),
        path: MARA.into(),
        base: fs::read_to_string(root.join(MARA)).unwrap(),
        proposed: proposed.into(),
        extra: toml::Table::new(),
    };
    fs::write(root.join(Proposal::file_path(id)), proposal.to_toml().unwrap()).unwrap();
}

fn setup(cx: &mut TestAppContext) -> (tempfile::TempDir, PathBuf, Entity<Workspace>, &mut VisualTestContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let (workspace, cx) = open_with_root(cx, &root, UiStateStore::none());
    (dir, root, workspace, cx)
}

fn run(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

/// Review's rows as `proposal:<id>`, `<scene>:<note id>` or `stale:<binder id>`.
fn rows(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<String> {
    workspace.update(cx, |ws, cx| {
        ws.sync_bottom_panel(cx);
        ws.bottom_panel
            .read(cx)
            .review()
            .iter()
            .map(|item| match item {
                ReviewItem::Proposal(p) => format!("proposal:{}", p.id),
                ReviewItem::Finding(f) => format!("finding:{}", f.id),
                ReviewItem::Note(n) => format!("{}:{}", n.scene, n.id),
                ReviewItem::Diagnostic(d) => format!("diagnostic:{}", d.index),
                ReviewItem::Stale(s) => format!("stale:{}", s.key),
            })
            .collect()
    })
}

fn selected(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<ReviewItem> {
    workspace.read_with(cx, |ws, cx| ws.bottom_panel.read(cx).selected_review().cloned())
}

fn notice(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<String> {
    workspace.read_with(cx, |ws, _| ws.notice.as_ref().map(|n| n.to_string()))
}

fn panel_focused(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> bool {
    workspace.update_in(cx, |ws, window, cx| {
        let handle = gpui::Focusable::focus_handle(ws.bottom_panel.read(cx), cx);
        handle.contains_focused(window, cx)
    })
}

/// The open prose editor's cursor, and whether it has the keyboard.
fn cursor(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> (usize, bool) {
    workspace.update_in(cx, |ws, window, cx| {
        let editor = ws.prose_editor(cx).unwrap().read(cx);
        (editor.cursor(cx), editor.is_focused(window, cx))
    })
}

fn redraw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

#[gpui::test]
fn a_narrow_review_keeps_the_diff_and_both_decisions_visible(cx: &mut TestAppContext) {
    use gpui::{px, size};

    let (_dir, _root, _workspace, cx) = setup(cx);
    run(cx, "ctrl-alt-i");
    cx.simulate_resize(size(px(940.), px(640.)));
    run(cx, "ctrl-shift-r");
    let comparison = cx.debug_bounds("comparison").unwrap();
    assert!(comparison.size.width >= px(320.));
    for selector in ["proposal-accept", "proposal-reject", "diff-field-eyes"] {
        let item = cx.debug_bounds(selector).unwrap();
        assert!(item.left() >= comparison.left() && item.right() <= comparison.right(), "{selector} {item:?}");
    }
    run(cx, "backspace");
    assert!(cx.debug_bounds("review-row-0").is_some());
    run(cx, "enter");
    assert!(cx.debug_bounds("back-to-list").is_some());
    cx.simulate_resize(size(px(1440.), px(780.)));
    redraw(cx);
    assert!(cx.debug_bounds("back-to-list").is_none());
    assert!(cx.debug_bounds("review-row-0").is_some());
    assert!(cx.debug_bounds("diff-field-eyes").is_some());
}

#[gpui::test]
fn review_lists_proposals_then_agents_notes_in_reading_order(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    assert_eq!(
        rows(&workspace, cx),
        ["proposal:p-1a2b", "untitled-scene:h1", "harbour:s2", "harbour:c2"],
        "the writer's notes, closed ones and replies are left out; scenes in reading order, notes in text order"
    );
    workspace.read_with(cx, |ws, cx| {
        assert!(!ws.show_bottom_panel, "hidden at first");
        assert_eq!(ws.bottom_panel.read(cx).proposal_count(), 1);
    });
    redraw(cx);
    assert!(cx.debug_bounds("proposal-count").is_some(), "the status bar counts proposals");

    // Ctrl+Shift+R shows Review with the keyboard in it, the first
    // proposal selected and its diff beside it.
    run(cx, "ctrl-shift-r");
    assert!(workspace.read_with(cx, |ws, _| ws.show_bottom_panel));
    assert!(panel_focused(&workspace, cx));
    let Some(ReviewItem::Proposal(proposal)) = selected(&workspace, cx) else { panic!("a proposal is selected") };
    assert_eq!((proposal.record.as_str(), proposal.kind.as_str()), ("Mara Voss", "Character"));
    assert_eq!(proposal.diff.fields.len(), 1, "eyes; not provenance: {:?}", proposal.diff.fields);
    redraw(cx);
    assert!(cx.debug_bounds("diff-field-eyes").is_some(), "the diff is drawn");
    assert!(cx.debug_bounds("proposal-accept").is_some());

    // Agents add notes and proposals; the folder watcher says so.
    propose(&workspace.read_with(cx, |ws, _| ws.project.root().to_path_buf()), "p-0000", PROPOSED);
    workspace.update(cx, |ws, cx| ws.review_changed(cx));
    assert_eq!(rows(&workspace, cx)[..2], ["proposal:p-0000", "proposal:p-1a2b"], "oldest first, then by id");
    let Some(ReviewItem::Proposal(still)) = selected(&workspace, cx) else { panic!() };
    assert_eq!(still.id, "p-1a2b", "the selection stays on its proposal");

    // Ctrl+Alt+J hides the panel and gives the keyboard back to the editor.
    run(cx, "ctrl-alt-j");
    assert!(!workspace.read_with(cx, |ws, _| ws.show_bottom_panel));
    assert!(cursor(&workspace, cx).1, "the editor has the keyboard");
}

#[gpui::test]
fn accepting_and_rejecting_proposals(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let file = root.join(Proposal::file_path("p-1a2b"));
    run(cx, "ctrl-shift-r ctrl-alt-a");
    assert!(!file.exists(), "accepting deletes the proposal");
    let text = fs::read_to_string(root.join(MARA)).unwrap();
    assert!(text.contains("eyes: grey") && text.ends_with("Grey eyes.\n"), "{text}");
    assert!(!text.contains("provenance: agent"), "the record keeps its provenance: {text}");
    workspace.read_with(cx, |ws, cx| {
        let mara = ws.project.entity(&slug("mara-voss")).unwrap();
        assert!(mara.prose().contains("Grey eyes."));
        assert_eq!(ws.bottom_panel.read(cx).proposal_count(), 0);
        assert!(ws.notice.is_none(), "{:?}", ws.notice);
    });
    assert!(!rows(&workspace, cx).iter().any(|r| r.starts_with("proposal:")));

    // Rejecting deletes the proposal and leaves the record alone.
    propose(&root, "p-2b3c", MARA_TEXT);
    workspace.update(cx, |ws, cx| ws.review_changed(cx));
    run(cx, "home ctrl-alt-x");
    assert!(!root.join(Proposal::file_path("p-2b3c")).exists());
    assert_eq!(fs::read_to_string(root.join(MARA)).unwrap(), text);

    // Accept with a note selected: nothing to accept.
    run(cx, "home ctrl-alt-a");
    assert_eq!(notice(&workspace, cx).as_deref(), Some("Select a proposal in Project review first."));
}

#[gpui::test]
fn accepting_over_a_changed_record_asks_first(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    // The writer is editing Mara's sheet: unsaved edits are saved first,
    // which makes the record differ from what the proposal was made from.
    workspace.update_in(cx, |ws, window, cx| ws.open_entity(slug("mara-voss"), true, window, cx));
    cx.simulate_keystrokes("ctrl-alt-p");
    cx.run_until_parked();
    workspace.update_in(cx, |ws, window, cx| {
        let editor = ws.prose_editor(cx).unwrap();
        editor.update(cx, |editor, cx| {
            editor.focus(window, cx);
            editor.set_cursor(usize::MAX, window, cx);
        });
    });
    cx.simulate_input(" Edited.");
    cx.run_until_parked();

    run(cx, "ctrl-shift-r");
    let Some(ReviewItem::Proposal(p)) = selected(&workspace, cx) else { panic!() };
    assert_eq!(p.state, longhand_core::proposal::ProposalState::Current, "not saved yet");
    run(cx, "ctrl-alt-a");
    assert!(fs::read_to_string(root.join(MARA)).unwrap().contains("Edited."), "saved first");
    assert!(root.join(Proposal::file_path("p-1a2b")).exists(), "asks before accepting");
    run(cx, "escape");
    assert!(root.join(Proposal::file_path("p-1a2b")).exists(), "cancelled");
    let Some(ReviewItem::Proposal(p)) = selected(&workspace, cx) else { panic!() };
    assert_eq!(p.state, longhand_core::proposal::ProposalState::TargetChanged);

    workspace.update_in(cx, |ws, window, cx| ws.bottom_panel.update(cx, |p, cx| p.focus(window, cx)));
    run(cx, "ctrl-alt-a");
    run(cx, "enter");
    assert!(!root.join(Proposal::file_path("p-1a2b")).exists(), "accepted");
    let text = fs::read_to_string(root.join(MARA)).unwrap();
    assert!(text.ends_with("Grey eyes.\n") && !text.contains("Edited."), "{text}");
    // The open sheet shows the accepted version, and nothing overwrites it.
    let shown = workspace.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap().read(cx).text(cx));
    assert_eq!(shown, "A smuggler's daughter. Grey eyes.\n");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(root.join(MARA)).unwrap(), text);
}

#[gpui::test]
fn accepting_commits_what_it_replaces_first(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let edited = MARA_TEXT.replace("daughter.", "daughter. Edited.");
    fs::write(root.join(MARA), &edited).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    run(cx, "ctrl-shift-r ctrl-alt-a");

    // Nothing is replaced while the edits can't be committed.
    let (git, away) = (root.join(".git"), root.join("../git-away"));
    fs::rename(&git, &away).unwrap();
    run(cx, "enter");
    assert_eq!(fs::read_to_string(root.join(MARA)).unwrap(), edited);
    assert!(root.join(Proposal::file_path("p-1a2b")).exists());
    let message = notice(&workspace, cx).expect("says why");
    assert!(message.contains("couldn't be committed"), "{message}");

    fs::rename(&away, &git).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.bottom_panel.update(cx, |p, cx| p.focus(window, cx)));
    run(cx, "ctrl-alt-a");
    run(cx, "enter");
    assert!(fs::read_to_string(root.join(MARA)).unwrap().ends_with("Grey eyes.\n"), "accepted");
    let log = history::log(&root, Some(MARA), 10).unwrap();
    let last = log.commits.first().expect("the edited sheet was committed");
    let text = history::file_at(&root, &last.id, MARA).unwrap();
    assert_eq!(text.as_deref(), Some(edited.as_bytes()));
}

#[gpui::test]
fn a_proposal_for_a_deleted_record_can_only_be_rejected(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    workspace.update(cx, |ws, cx| {
        ws.project.delete_entity(&slug("mara-voss")).unwrap();
        ws.codex_changed(cx);
    });
    run(cx, "ctrl-shift-r");
    let Some(ReviewItem::Proposal(p)) = selected(&workspace, cx) else { panic!() };
    assert_eq!(p.state, longhand_core::proposal::ProposalState::TargetMissing);
    assert_eq!(p.record, "mara-voss");
    run(cx, "ctrl-alt-a");
    assert!(root.join(Proposal::file_path("p-1a2b")).exists());
    assert!(notice(&workspace, cx).unwrap().contains("only reject"));
    run(cx, "ctrl-alt-x");
    assert!(!root.join(Proposal::file_path("p-1a2b")).exists());
}

#[gpui::test]
fn activating_a_note_opens_its_scene_at_it(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    assert_eq!(workspace.read_with(cx, |ws, _| ws.open_scene_id().cloned()), Some(slug("untitled-scene")));
    run(cx, "ctrl-shift-r down down down");
    let Some(ReviewItem::Note(n)) = selected(&workspace, cx) else { panic!() };
    assert_eq!((n.scene.as_str(), n.id.as_str(), n.quote.as_str()), ("harbour", "c2", "Nobody waited"));
    assert!(n.hint().contains("comment") && !n.hint().contains("Reject"));
    run(cx, "enter");
    assert_eq!(workspace.read_with(cx, |ws, _| ws.open_scene_id().cloned()), Some(slug("harbour")));
    assert_eq!(cursor(&workspace, cx), (18, true), "at the note, with the keyboard in the editor");

    // Applying a suggestion in the editor (with undo) takes it off the list.
    run(cx, "ctrl-4 up");
    let Some(ReviewItem::Note(n)) = selected(&workspace, cx) else { panic!() };
    assert!(n.hint().contains("suggestion") && n.hint().contains("Apply or Reject"));
    run(cx, "enter");
    assert_eq!(cursor(&workspace, cx), (0, true));
    run(cx, "ctrl-alt-a");
    let text = workspace.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap().read(cx).text(cx));
    assert!(text.starts_with("The sea came in."), "{text}");
    assert!(!rows(&workspace, cx).contains(&"harbour:s2".to_owned()));
    run(cx, "ctrl-z");
    assert!(rows(&workspace, cx).contains(&"harbour:s2".to_owned()), "undo brings it back");
}

#[gpui::test]
fn next_review_item_goes_through_proposals_and_notes(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    run(cx, "f7");
    assert!(workspace.read_with(cx, |ws, _| ws.show_bottom_panel));
    assert!(panel_focused(&workspace, cx), "a proposal is reviewed in the panel");
    assert!(matches!(selected(&workspace, cx), Some(ReviewItem::Proposal(_))));
    run(cx, "f7");
    assert_eq!(cursor(&workspace, cx), (5, true), "Harper's suggestion on “walked”");
    run(cx, "f7");
    assert_eq!(workspace.read_with(cx, |ws, _| ws.open_scene_id().cloned()), Some(slug("harbour")));
    run(cx, "shift-f7 shift-f7");
    assert!(panel_focused(&workspace, cx));
}

#[gpui::test]
fn vim_keys_in_review(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = crate::config::Config {
            keymap: crate::config::KeymapConfig { preset: crate::config::Preset::Vim, ..Default::default() },
            ..Default::default()
        };
        crate::app::init_with(config, None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    run(cx, "escape space r");
    assert!(panel_focused(&workspace, cx));
    run(cx, "j j");
    assert!(matches!(selected(&workspace, cx), Some(ReviewItem::Note(n)) if n.id == "s2"));
    run(cx, "g g x");
    assert!(!root.join(Proposal::file_path("p-1a2b")).exists(), "x rejects");
    run(cx, "l");
    workspace.read_with(cx, |ws, cx| assert_eq!(ws.bottom_panel.read(cx).tab(), Tab::History));
}

#[gpui::test]
fn review_tab_lists_spelling_issues_and_goes_to_them(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    let prose = "The ship came in at dawn.\nNobody was waitng.";
    cx.simulate_input(prose);
    cx.executor().advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    let at = prose.find("waitng").unwrap();
    let found = workspace.read_with(cx, |ws, cx| {
        ws.prose_editor(cx).unwrap().read(cx).diagnostics().iter().map(|d| d.range.start).collect::<Vec<_>>()
    });
    assert!(found.contains(&at), "{found:?}");

    select(&workspace, 0..0, cx);
    run(cx, "ctrl-shift-d");
    workspace.read_with(cx, |ws, cx| assert_eq!(ws.bottom_panel.read(cx).tab(), Tab::Review));
    redraw(cx);
    let index = found.iter().position(|start| *start == at).unwrap();
    assert!(cx.debug_bounds(Box::leak(format!("diagnostic-row-{index}").into_boxed_str())).is_some());
    for _ in 0..index {
        run(cx, "down");
    }
    run(cx, "enter");
    assert_eq!(cursor(&workspace, cx), (at, true));
}

#[gpui::test]
fn the_panel_and_its_tab_are_remembered(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let state = dir.path().join("ui.toml");
    {
        let (_, cx) = open(cx, &root, UiStateStore::at(state.clone()));
        run(cx, "ctrl-shift-h");
    }
    let restored = UiStateStore::at(state.clone()).load();
    assert!(restored.show_bottom_panel);
    assert_eq!(restored.bottom_tab.as_deref(), Some("history"));
    let (workspace, cx) = open(cx, &root, UiStateStore::at(state));
    workspace.read_with(cx, |ws, cx| {
        assert!(ws.show_bottom_panel);
        assert_eq!(ws.bottom_panel.read(cx).tab(), Tab::History);
    });
}

#[gpui::test]
fn live_prose_blocks_an_assessment_without_overwriting_the_scene(cx: &mut TestAppContext) {
    use longhand_core::agent::{Agent, Assessment, Evidence, Reading};
    use longhand_core::fields::{Field, FieldKind};

    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut p = Project::create(dir.path().join("book"), "Book").unwrap();
    let id = p.structure.scenes().next().unwrap().clone();
    p.save_scene_prose(&id, FIRST).unwrap();
    p.set_fields(vec![Field::new("scene", "agency", "Agency", FieldKind::Bool)]).unwrap();
    let agent = Agent::from_client_name("Reader");
    let row = Assessment {
        target: "scene".into(), item: id.clone(), key: "agency".into(), value: true.into(),
        reason: "Mara chooses where to go.".into(), reading: Reading::Subjective,
        passages: vec![Evidence { scene: id.clone(), quote: "Mara walked".into(), paragraph: None, occurrence: None }],
    };
    let draft = p.propose_values(&agent, &[row], &[]).unwrap().remove(0);
    p.submit_plan(&draft).unwrap();
    let (workspace, cx) = open_with_root(cx, p.root(), UiStateStore::none());
    workspace.update_in(cx, |ws, window, cx| {
        ws.open_scene(id.clone(), true, window, cx);
        ws.prose_editor(cx).unwrap().update(cx, |editor, cx| {
            editor.focus(window, cx);
            editor.set_cursor(0, window, cx);
        });
    });
    cx.simulate_input("Yesterday ");
    cx.run_until_parked();
    run(cx, "ctrl-shift-r ctrl-alt-a");
    let reopened = Project::open(p.root()).unwrap();
    let file = reopened.scene(&id).unwrap();
    assert!(file.prose().contains("Yesterday"));
    assert!(file.meta().custom.is_empty());
    assert!(reopened.proposal(&draft.id).is_ok());
    let Some(ReviewItem::Proposal(item)) = selected(&workspace, cx) else { panic!() };
    assert_eq!(item.state, longhand_core::proposal::ProposalState::TargetChanged);
    assert!(item.note.contains("Mara walked"));
}
