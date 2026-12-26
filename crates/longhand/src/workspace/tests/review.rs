//! Issues navigation, filtering, comparison and checked decisions.

use std::fs;
use std::path::{Path, PathBuf};

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::record_suggestion::{RecordSuggestion, Target};
use longhand_core::vcs::history;
use longhand_core::{Project, Slug};

use super::{init, open, open_with_root, select};
use crate::bottom_panel::Tab;
use crate::story::issues_view::Row;
use crate::ui_state::UiStateStore;
use crate::workspace::{AUTOSAVE_DELAY, Workspace};
use longhand_core::review::{Outcome, ReviewKey};
use std::rc::Rc;

const MARA: &str = "codex/characters/mara-voss.md";
const MARA_TEXT: &str =
    "---\nid: mara-voss\ntype: character\nname: Mara Voss\nrole: ally\n---\n\nA smuggler's daughter.\n";
const PROPOSED: &str = "---\nid: mara-voss\ntype: character\nname: Mara Voss\nrole: rival\nprovenance: agent\n---\n\nA smuggler's daughter. Grey eyes.\n";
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
        note(
            "d1",
            "comment",
            "agent:claude",
            "cold",
            40,
            r#","body":"Done.","status":"resolved""#,
        ),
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
    fs::create_dir_all(root.join("suggestions")).unwrap();
    let proposal = RecordSuggestion {
        status: Default::default(),
        decided_at: None,
        issue: None,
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
    fs::write(root.join(RecordSuggestion::file_path(id)), proposal.to_toml().unwrap()).unwrap();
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
        ws.refresh_feedback(cx);
        ws.story_doc
            .feedback
            .rows
            .iter()
            .filter(|r| r.summary.outcome == Outcome::Open)
            .filter_map(|r| match &r.summary.key {
                ReviewKey::Record(id) => Some(format!("proposal:{id}")),
                ReviewKey::Scene(id, note) => Some(format!("{id}:{note}")),
                _ => None,
            })
            .collect()
    })
}

fn selected(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Rc<Row> {
    workspace.read_with(cx, |ws, cx| ws.issues().unwrap().read(cx).row().unwrap().clone())
}

fn notice(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<String> {
    workspace.read_with(cx, |ws, _| ws.notice.as_ref().map(|n| n.to_string()))
}

fn panel_focused(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> bool {
    workspace.update_in(cx, |ws, window, cx| {
        ws.issues().unwrap().read(cx).focused_preview(window, cx)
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
    run(cx, "ctrl-shift-r end enter");
    let comparison = cx.debug_bounds("comparison").unwrap();
    assert!(comparison.size.width >= px(280.));
    for selector in ["proposal-accept", "proposal-reject", "diff-field-role"] {
        let item = cx.debug_bounds(selector).unwrap();
        assert!(
            item.left() >= comparison.left() && item.right() <= comparison.right(),
            "{selector} {item:?}"
        );
    }
    run(cx, "backspace");
    assert!(cx.debug_bounds("review-row-0").is_some());
    run(cx, "enter");
    assert!(cx.debug_bounds("back-to-list").is_some());
    cx.simulate_resize(size(px(1440.), px(780.)));
    redraw(cx);
    assert!(cx.debug_bounds("back-to-list").is_none());
    assert!(cx.debug_bounds("review-row-0").is_some());
    assert!(cx.debug_bounds("diff-field-role").is_some());
}

#[gpui::test]
fn issues_lists_all_open_roots_and_preserves_selection(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    assert_eq!(rows(&workspace, cx).len(), 5);
    run(cx, "ctrl-shift-r");
    assert!(panel_focused(&workspace, cx));
    assert_eq!(
        selected(&workspace, cx).summary.key,
        ReviewKey::Scene(slug("untitled-scene"), "h1".into())
    );
    run(cx, "end");
    assert_eq!(selected(&workspace, cx).proposal.as_ref().unwrap().record, "Mara Voss");
    redraw(cx);
    assert!(cx.debug_bounds("diff-field-role").is_some());
    propose(&root, "p-0000", PROPOSED);
    workspace.update(cx, |ws, cx| ws.review_changed(cx));
    assert_eq!(rows(&workspace, cx).len(), 6);
    assert_eq!(selected(&workspace, cx).summary.key, ReviewKey::Record("p-1a2b".into()));
    run(cx, "s");
    assert_eq!(selected(&workspace, cx).summary.outcome, Outcome::Resolved);
    run(cx, "s s");
    assert_eq!(selected(&workspace, cx).summary.outcome, Outcome::Open);
}

#[gpui::test]
fn accepting_and_rejecting_proposals(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let file = root.join(RecordSuggestion::file_path("p-1a2b"));
    run(cx, "ctrl-shift-r end ctrl-alt-a");
    assert!(
        fs::read_to_string(file).unwrap().contains("accepted"),
        "accepting records the decision"
    );
    let text = fs::read_to_string(root.join(MARA)).unwrap();
    assert!(text.contains("role: rival") && text.ends_with("Grey eyes.\n"), "{text}");
    assert!(
        !text.contains("provenance: agent"),
        "the record keeps its provenance: {text}"
    );
    workspace.read_with(cx, |ws, _| {
        let mara = ws.project.entity(&slug("mara-voss")).unwrap();
        assert!(mara.prose().contains("Grey eyes."));
        assert_eq!(ws.project.proposals().0.len(), 0);
        assert!(ws.notice.is_none(), "{:?}", ws.notice);
    });
    assert!(!rows(&workspace, cx).iter().any(|r| r.starts_with("proposal:")));

    propose(&root, "p-2b3c", MARA_TEXT);
    workspace.update(cx, |ws, cx| ws.review_changed(cx));
    run(cx, "end ctrl-alt-x");
    assert!(Project::open(&root).unwrap().proposal("p-2b3c").is_err());
    assert_eq!(fs::read_to_string(root.join(MARA)).unwrap(), text);

    run(cx, "home down ctrl-alt-a");
    assert_eq!(
        selected(&workspace, cx).summary.kind,
        longhand_core::review::Kind::Comment
    );
}

#[gpui::test]
fn a_replaced_proposal_requires_a_new_comparison(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    run(cx, "ctrl-shift-r end");
    propose(&root, "p-1a2b", &PROPOSED.replace("Grey eyes.", "Blue eyes."));
    run(cx, "ctrl-alt-a");
    assert_eq!(fs::read_to_string(root.join(MARA)).unwrap(), MARA_TEXT);
    assert!(Project::open(&root).unwrap().proposal("p-1a2b").is_ok());
    assert!(notice(&workspace, cx).unwrap().contains("Review it again"));
}

#[gpui::test]
fn accepting_over_a_changed_record_preserves_edits(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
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
    run(cx, "ctrl-s");
    cx.run_until_parked();

    run(cx, "ctrl-shift-r end");
    run(cx, "ctrl-alt-a");
    assert!(
        fs::read_to_string(root.join(MARA)).unwrap().contains("Edited."),
        "saved first"
    );
    assert!(
        root.join(RecordSuggestion::file_path("p-1a2b")).exists(),
        "blocks acceptance"
    );

    let row = selected(&workspace, cx);
    let p = row.proposal.as_ref().unwrap();
    assert_eq!(
        p.state,
        longhand_core::record_suggestion::RecordSuggestionState::TargetChanged
    );

    run(cx, "ctrl-alt-a");
    assert!(Project::open(&root).unwrap().proposal("p-1a2b").is_ok());
    let text = fs::read_to_string(root.join(MARA)).unwrap();
    assert!(text.contains("Edited.") && !text.contains("Grey eyes."), "{text}");
    assert!(workspace.read_with(cx,|ws,_|ws.project.entity(&slug("mara-voss")).unwrap().prose().contains("Edited.")));
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(root.join(MARA)).unwrap(), text);
}

#[gpui::test]
fn accepting_commits_what_it_replaces_first(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    let edited = MARA_TEXT.replace("role: ally", "role: ally\nsummary: Edited.");
    fs::write(root.join(MARA), &edited).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    // Nothing is replaced while the edits can't be committed.
    let (git, away) = (root.join(".git"), root.join("../git-away"));
    fs::rename(&git, &away).unwrap();
    run(cx, "ctrl-shift-r end ctrl-alt-a");
    assert_eq!(fs::read_to_string(root.join(MARA)).unwrap(), edited);
    assert!(root.join(RecordSuggestion::file_path("p-1a2b")).exists());
    let message = notice(&workspace, cx).expect("says why");
    assert!(message.contains("couldn't be committed"), "{message}");

    fs::rename(&away, &git).unwrap();
    workspace.update_in(cx, |ws, window, cx| {
        ws.issues().unwrap().update(cx, |p, cx| p.focus(window, cx))
    });
    run(cx, "ctrl-alt-a");
    run(cx, "enter");
    assert!(
        fs::read_to_string(root.join(MARA)).unwrap().ends_with("Grey eyes.\n"),
        "accepted"
    );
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
    run(cx, "ctrl-shift-r end");
    let row = selected(&workspace, cx);
    let p = row.proposal.as_ref().unwrap();
    assert_eq!(
        p.state,
        longhand_core::record_suggestion::RecordSuggestionState::TargetMissing
    );
    assert_eq!(p.record, "mara-voss");
    run(cx, "ctrl-alt-a");
    assert!(root.join(RecordSuggestion::file_path("p-1a2b")).exists());
    assert!(notice(&workspace, cx).unwrap().contains("missing"));
    run(cx, "ctrl-alt-x");
    assert!(Project::open(&root).unwrap().proposal("p-1a2b").is_err());
}

#[gpui::test]
fn activating_a_note_opens_its_scene_at_it(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    assert_eq!(
        workspace.read_with(cx, |ws, _| ws.open_scene_id().cloned()),
        Some(slug("untitled-scene"))
    );
    run(cx, "ctrl-shift-r down down down");
    run(cx, "enter");
    assert_eq!(
        workspace.read_with(cx, |ws, _| ws.open_scene_id().cloned()),
        Some(slug("harbour"))
    );
    assert_eq!(
        cursor(&workspace, cx),
        (18, true),
        "at the note, with the keyboard in the editor"
    );

    // Applying a suggestion in the editor (with undo) takes it off the list.
    run(cx, "ctrl-shift-r up");
    run(cx, "enter");
    assert_eq!(cursor(&workspace, cx), (0, true));
    run(cx, "ctrl-alt-a");
    let text = workspace.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap().read(cx).text(cx));
    assert!(text.starts_with("The sea came in."), "{text}");
    assert!(!rows(&workspace, cx).contains(&"harbour:s2".to_owned()));
    run(cx, "ctrl-z");
    assert!(
        rows(&workspace, cx).contains(&"harbour:s2".to_owned()),
        "undo brings it back"
    );
}

#[gpui::test]
fn next_review_item_goes_through_proposals_and_notes(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    run(cx, "f7");
    assert_eq!(cursor(&workspace, cx), (5, true));
    run(cx, "f7");
    assert_eq!(cursor(&workspace, cx), (15, true));
    run(cx, "shift-f7");
    assert_eq!(cursor(&workspace, cx), (5, true));
}

#[gpui::test]
fn vim_keys_in_review(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = crate::config::Config {
            keymap: crate::config::KeymapConfig {
                preset: crate::config::Preset::Vim,
                ..Default::default()
            },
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
    assert_eq!(
        selected(&workspace, cx).summary.key,
        ReviewKey::Scene(slug("harbour"), "s2".into())
    );
    run(cx, "G x");
    assert!(Project::open(&root).unwrap().proposal("p-1a2b").is_err());
}

#[gpui::test]
fn review_tab_lists_spelling_issues_and_goes_to_them(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel")
        .unwrap()
        .root()
        .to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    let prose = "The ship came in at dawn.\nNobody was waitng.";
    cx.simulate_input(prose);
    cx.executor().advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    let at = prose.find("waitng").unwrap();
    let found = workspace.read_with(cx, |ws, cx| {
        ws.prose_editor(cx)
            .unwrap()
            .read(cx)
            .diagnostics()
            .iter()
            .map(|d| d.range.start)
            .collect::<Vec<_>>()
    });
    assert!(found.contains(&at), "{found:?}");

    select(&workspace, 0..0, cx);
    run(cx, "ctrl-shift-d");
    let index = found.iter().position(|start| *start == at).unwrap();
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
        run(cx, "ctrl-shift-f");
    }
    let restored = UiStateStore::at(state.clone()).load();
    assert!(restored.show_bottom_panel);
    assert_eq!(restored.bottom_tab.as_deref(), Some("search"));
    let (workspace, cx) = open(cx, &root, UiStateStore::at(state));
    workspace.read_with(cx, |ws, cx| {
        assert!(ws.show_bottom_panel);
        assert_eq!(ws.bottom_panel.read(cx).tab(), Tab::Search);
    });
}

#[gpui::test]
fn issues_keeps_a_filtered_selection_across_back_and_split(cx:&mut TestAppContext){
    let (_dir,_root,workspace,cx)=setup(cx);
    run(cx,"ctrl-shift-r");
    let key=ReviewKey::Scene(slug("harbour"),"c2".into());
    workspace.update_in(cx,|ws,window,cx|{
        ws.issues().unwrap().update(cx,|page,cx|page.reveal_key(&key,window,cx));
    });
    cx.run_until_parked();
    run(cx,"enter");
    assert_eq!(workspace.read_with(cx,|ws,_|ws.open_scene_id().cloned()),Some(slug("harbour")));
    run(cx,"alt-left");
    assert!(workspace.read_with(cx,|ws,_|ws.issues().is_some()),"Back should return to Issues");
    assert_eq!(selected(&workspace,cx).summary.key,key);
    workspace.update_in(cx,|ws,window,cx|{
        ws.open_to_side(crate::binder::BinderRef::Scene(slug("harbour")),window,cx);
    });
    cx.run_until_parked();
    run(cx,"ctrl-shift-r");
    assert!(workspace.read_with(cx,|ws,_|ws.issues().is_some()),"Open issues should focus the other pane");
    assert_eq!(selected(&workspace,cx).summary.key,key);
    workspace.read_with(cx,|ws,_|assert!(ws.is_beside(&crate::binder::BinderRef::Scene(slug("harbour")))));
}
