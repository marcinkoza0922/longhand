//! Spelling and grammar in the workspace: the dictionary round trip, and
//! checking in entity sheets.

use std::fs;

use gpui::{Entity, TestAppContext, VisualTestContext};
use longhand_core::Slug;

use super::{init, open, select};
use crate::ui_state::UiStateStore;
use crate::workspace::{Doc, Workspace};

fn run(name: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let action = cx.build_action(name, None).unwrap();
        window.dispatch_action(action, cx);
    });
    cx.run_until_parked();
}

fn dictionary(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<String> {
    workspace.read_with(cx, |ws, _| ws.project.manifest.language.dictionary.clone())
}

#[gpui::test]
fn adding_a_word_writes_the_dictionary(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = longhand_core::Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    cx.simulate_input("Calder sailed at dawn.");
    cx.run_until_parked();
    let editor = workspace.read_with(cx, |ws, _| ws.scene_editor().unwrap().clone());
    let before = editor.read_with(cx, |e, _| e.checking()).expect("the scene is checked");

    select(&workspace, 2..2, cx);
    run("scene_editor::AddWordToDictionary", cx);
    let manifest = fs::read_to_string(root.join("longhand.toml")).unwrap();
    assert!(manifest.contains("[language]") && manifest.contains("\"Calder\""), "{manifest}");
    assert_eq!(dictionary(&workspace, cx), ["Calder"]);
    let after = editor.read_with(cx, |e, _| e.checking()).unwrap();
    assert_ne!(before, after, "the editor got the rebuilt checker");

    // Once only; and the file still opens.
    run("scene_editor::AddWordToDictionary", cx);
    assert_eq!(dictionary(&workspace, cx), ["Calder"]);
    let reopened = longhand_core::Project::open(&root).unwrap();
    assert_eq!(reopened.manifest.language.dictionary, ["Calder"]);
}

#[gpui::test]
fn entity_sheets_are_checked_too(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = longhand_core::Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    fs::create_dir_all(root.join("codex/characters")).unwrap();
    fs::write(
        root.join("codex/characters/tobin.md"),
        "---\nid: tobin\ntype: character\nname: Tobin\n---\n\nA harbourmaster.\n",
    )
    .unwrap();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    workspace.update_in(cx, |ws, window, cx| ws.open_entity(Slug::new("tobin").unwrap(), true, window, cx));
    cx.run_until_parked();
    let body = workspace.read_with(cx, |ws, cx| match &ws.pane.open.as_ref().unwrap().doc {
        Doc::Entity(sheet) => sheet.read(cx).body().clone(),
        _ => panic!("a sheet is open"),
    });
    let before = body.read_with(cx, |e, _| e.checking()).expect("the sheet's prose is checked");

    body.update_in(cx, |e, window, cx| e.set_cursor(4, window, cx));
    cx.run_until_parked();
    run("scene_editor::AddWordToDictionary", cx);
    assert_eq!(dictionary(&workspace, cx), ["harbourmaster"]);
    let after = body.read_with(cx, |e, _| e.checking()).unwrap();
    assert_ne!(before, after, "the sheet got the rebuilt checker");
}

#[gpui::test]
fn ignoring_a_grammar_issue_writes_the_manifest(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = longhand_core::Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    cx.simulate_input("I saw a elephant.");
    cx.executor().advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    let editor = workspace.read_with(cx, |ws, _| ws.scene_editor().unwrap().clone());
    let before = editor.read_with(cx, |e, _| e.checking()).expect("the scene is checked");

    let start = editor.read_with(cx, |e, _| e.diagnostics()[0].range.start);
    select(&workspace, start..start, cx);
    run("scene_editor::IgnoreDiagnostic", cx);
    let manifest = fs::read_to_string(root.join("longhand.toml")).unwrap();
    assert!(manifest.contains("[language]") && manifest.contains("ignored"), "{manifest}");
    let after = editor.read_with(cx, |e, _| e.checking()).unwrap();
    assert_ne!(before, after, "the editor got the rebuilt checker");

    let reopened = longhand_core::Project::open(&root).unwrap();
    assert_eq!(reopened.manifest.language.ignored.len(), 1);
}

#[gpui::test]
fn language_lexicon_updates_checker_and_clears_squiggles(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = longhand_core::Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    fs::create_dir_all(root.join("codex/languages")).unwrap();
    fs::write(
        root.join("codex/languages/aelish.md"),
        "---\nid: aelish\ntype: language\nname: Aelish\n---\n\nSpoken in the north.\n",
    )
    .unwrap();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    let languages = workspace.read_with(cx, |ws, _| ws.language_entries());
    assert_eq!(languages, vec![(Slug::new("aelish").unwrap(), "Aelish".into(), "lexicon".into())]);

    cx.simulate_input("He whispered zephryx at dusk.");
    cx.executor().advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    let editor = workspace.read_with(cx, |ws, _| ws.scene_editor().unwrap().clone());
    assert!(
        editor.read_with(cx, |e, _| e.diagnostics().iter().any(|d| d.kind == longhand_core::language::DiagnosticKind::Spelling)),
        "invented word is initially flagged"
    );

    workspace.update(cx, |ws, cx| {
        let id = Slug::new("aelish").unwrap();
        let entry = longhand_core::entity::LexiconEntry::new("zephryx", vec![], "word", "cold wind");
        ws.append_lexicon_entry(&id, "lexicon", entry, cx);
    });
    cx.executor().advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    assert!(
        editor.read_with(cx, |e, _| !e.diagnostics().iter().any(|d| d.kind == longhand_core::language::DiagnosticKind::Spelling)),
        "lexicon word clears the spelling squiggle"
    );
}
