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
    let root = longhand_core::Project::create(dir.path().join("novel"), "Novel")
        .unwrap()
        .root()
        .to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    cx.simulate_input("Calder sailed at dawn.");
    cx.run_until_parked();
    let editor = workspace.read_with(cx, |ws, _| ws.document_editor().unwrap().clone());
    let before = editor.read_with(cx, |e, _| e.checking()).expect("the scene is checked");

    select(&workspace, 2..2, cx);
    run("scene_editor::AddWordToDictionary", cx);
    let manifest = fs::read_to_string(root.join("longhand.toml")).unwrap();
    assert!(
        manifest.contains("[language]") && manifest.contains("\"Calder\""),
        "{manifest}"
    );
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
    let root = longhand_core::Project::create(dir.path().join("novel"), "Novel")
        .unwrap()
        .root()
        .to_path_buf();
    fs::create_dir_all(root.join("codex/characters")).unwrap();
    fs::write(
        root.join("codex/characters/tobin.md"),
        "---\nid: tobin\ntype: character\nname: Tobin\n---\n\nA harbourmaster.\n",
    )
    .unwrap();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    workspace.update_in(cx, |ws, window, cx| {
        ws.open_entity(Slug::new("tobin").unwrap(), true, window, cx)
    });
    cx.run_until_parked();
    let body = workspace.read_with(cx, |ws, cx| match &ws.pane.open.as_ref().unwrap().doc {
        Doc::Entity(sheet) => sheet.read(cx).body().clone(),
        _ => panic!("a sheet is open"),
    });
    let before = body
        .read_with(cx, |e, _| e.checking())
        .expect("the sheet's prose is checked");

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
    let root = longhand_core::Project::create(dir.path().join("novel"), "Novel")
        .unwrap()
        .root()
        .to_path_buf();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    cx.simulate_input("I saw a elephant.");
    cx.executor().advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    let editor = workspace.read_with(cx, |ws, _| ws.document_editor().unwrap().clone());
    let before = editor.read_with(cx, |e, _| e.checking()).expect("the scene is checked");

    let start = editor.read_with(cx, |e, _| e.diagnostics()[0].range.start);
    select(&workspace, start..start, cx);
    run("scene_editor::IgnoreDiagnostic", cx);
    let manifest = fs::read_to_string(root.join("longhand.toml")).unwrap();
    assert!(
        manifest.contains("[language]") && manifest.contains("ignored"),
        "{manifest}"
    );
    let after = editor.read_with(cx, |e, _| e.checking()).unwrap();
    assert_ne!(before, after, "the editor got the rebuilt checker");

    let reopened = longhand_core::Project::open(&root).unwrap();
    assert_eq!(reopened.manifest.language.ignored.len(), 1);
}

#[gpui::test]
fn language_lexicon_updates_checker_and_clears_squiggles(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = longhand_core::Project::create(dir.path().join("novel"), "Novel")
        .unwrap()
        .root()
        .to_path_buf();
    fs::create_dir_all(root.join("codex/languages")).unwrap();
    fs::write(
        root.join("codex/languages/aelish.md"),
        "---\nid: aelish\ntype: language\nname: Aelish\n---\n\nSpoken in the north.\n",
    )
    .unwrap();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    assert_eq!(workspace.read_with(cx, |ws, _| ws.language_field()).as_deref(), Some("lexicon"));

    cx.simulate_input("He whispered zephryx at dusk.");
    cx.executor().advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    let editor = workspace.read_with(cx, |ws, _| ws.document_editor().unwrap().clone());
    assert!(
        editor.read_with(cx, |e, _| e
            .diagnostics()
            .iter()
            .any(|d| d.kind == longhand_core::language::DiagnosticKind::Spelling)),
        "invented word is initially flagged"
    );

    workspace.update(cx, |ws, cx| {
        let id = Slug::new("aelish").unwrap();
        let entry = longhand_core::entity::LexiconEntry::new("zephryx", vec![], "word", "cold wind");
        let mut meta = ws.project.entity(&id).unwrap().meta().clone();
        meta.extra.insert("lexicon".into(), longhand_core::entity::lexicon_to_json(&[entry]).unwrap());
        ws.project.save_entity(meta, "Spoken in the north.").unwrap();
        ws.codex_changed(cx);
    });
    cx.executor().advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    assert!(
        editor.read_with(cx, |e, _| !e
            .diagnostics()
            .iter()
            .any(|d| d.kind == longhand_core::language::DiagnosticKind::Spelling)),
        "lexicon word clears the spelling squiggle"
    );
}

#[gpui::test]
fn proofreading_unopened_sources_and_folding_suggestions(cx: &mut TestAppContext) {
    use crate::story::issues_view::Proofread;
    use longhand_core::review::{Document, ReviewKey, Target, TextSlot};
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = longhand_core::Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections.first().unwrap().id.clone();
    let scene = project.append_document(&chapter, "Later").unwrap();
    project
        .save_document_prose(&scene, "The waitng ended. They were waitng.")
        .unwrap();
    project.suggest_text(&Target::Scene(scene.clone(), 4..10), "harper", "waiting", "Spelling", None).unwrap();
    let root = project.root().to_path_buf();
    fs::create_dir_all(root.join("codex/characters")).unwrap();
    fs::write(
        root.join("codex/characters/mara.md"),
        "---\nid: mara\ntype: character\nname: Mara\nsummary: She was waitng.\n---\n\nShe was waitng.\n",
    )
    .unwrap();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    assert!(workspace.read_with(cx, |ws, _| ws.story_doc.feedback.checking.is_none()));
    run("workspace::OpenIssues", cx);
    let rows = workspace.read_with(cx, |ws, _| ws.story_doc.feedback.clone());
    let status = rows.checking.as_ref().unwrap();
    assert_eq!((status.done, status.total), (3, 3));
    let words: Vec<_> = rows
        .rows
        .iter()
        .filter(|r| r.diagnostic.is_some() && r.summary.locations.first().is_some_and(|l| l.excerpt == "waitng"))
        .collect();
    assert_eq!(words.len(), 4);
    assert_eq!(words.iter().filter(|r| r.linked.is_some()).count(), 1);
    assert!(
        words
            .iter()
            .any(|r| matches!(&r.summary.key,ReviewKey::Language{slot:TextSlot::Field(key),..} if key=="summary"))
    );
    let row=words.iter().find(|r|matches!(&r.summary.key,ReviewKey::Language{document:Document::Scene(id),range,..} if id==&scene && range.start==4)).unwrap();
    let other = words.iter().find(|r| matches!(&r.summary.key,ReviewKey::Language{document:Document::Scene(id),range,..} if id==&scene && range.start!=4)).unwrap();
    workspace.update_in(cx, |ws, window, cx| ws.proofread(other, &Proofread::Here, window, cx));
    cx.run_until_parked();
    let hidden = workspace.read_with(cx, |ws, _| {
        assert_eq!(ws.story_doc.feedback.ignored.len(), 1);
        assert!(ws.story_doc.feedback.rows.iter().all(|r| r.summary.key != other.summary.key));
        ws.story_doc.feedback.ignored.first().unwrap().clone()
    });
    workspace.update_in(cx, |ws, window, cx| ws.proofread(&hidden, &Proofread::Stop, window, cx));
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, _| ws.story_doc.feedback.ignored.is_empty()));
    let fix = row
        .diagnostic
        .as_ref()
        .unwrap()
        .fixes
        .iter()
        .find(|f| f.text == "waiting")
        .unwrap();
    let linked = workspace.read_with(cx, |ws, _| {
        ws.story_doc
            .feedback
            .rows
            .iter()
            .find(|r| r.summary.key == row.summary.key)
            .unwrap()
            .linked
            .clone()
            .unwrap()
    });
    assert_eq!(linked.note.as_ref().unwrap().author, "harper");
    workspace.update_in(cx, |ws, window, cx| ws.decide_feedback(&linked, false, window, cx));
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, _| {
        ws.story_doc
            .feedback
            .rows
            .iter()
            .any(|r| r.summary.key == row.summary.key && r.linked.is_none())
    }));

    let page = workspace.read_with(cx, |ws, _| ws.issues().unwrap());
    for (result, expected) in [(row, 4), (other, 28), (row, 4)] {
        page.update_in(cx, |page, window, cx| page.reveal_key(&result.summary.key, window, cx));
        cx.run_until_parked();
        page.read_with(cx, |page, _| {
            let preview = page.source_preview().unwrap();
            assert_eq!(preview.range, Some(expected..expected + 6));
            assert!(!preview.recorded);
        });
    }
    workspace.update_in(cx, |ws, window, cx| {
        ws.proofread(row, &Proofread::Apply(fix.clone()), window, cx)
    });
    cx.run_until_parked();
    assert_eq!(
        workspace.read_with(cx, |ws, cx| ws.scene_text(cx)),
        "The waiting ended. They were waitng."
    );
    workspace.update_in(cx, |ws, window, cx| {
        ws.proofread(row, &Proofread::Apply(fix.clone()), window, cx)
    });
    cx.run_until_parked();
    assert_eq!(
        workspace.read_with(cx, |ws, cx| ws.scene_text(cx)),
        "The waiting ended. They were waitng."
    );
    workspace.update(cx, |ws, cx| ws.save_both(cx).unwrap());
    run("workspace::OpenIssues", cx);
    let rows = workspace.read_with(cx, |ws, _| ws.story_doc.feedback.clone());
    let remaining = rows.rows.iter().find(|r| matches!(&r.summary.key,
        ReviewKey::Language { document: Document::Scene(id), .. } if id == &scene)).unwrap();
    let page = workspace.read_with(cx, |ws, _| ws.issues().unwrap());
    page.update_in(cx, |page, window, cx| page.reveal_key(&remaining.summary.key, window, cx));
    cx.run_until_parked();
    page.read_with(cx, |page, _| {
        let preview = page.source_preview().unwrap();
        assert_eq!(preview.text, "The waiting ended. They were waitng.");
        assert_eq!(preview.range, Some(29..35));
    });
    let field = rows.rows.iter().find(|r| matches!(&r.summary.key,
        ReviewKey::Language { slot: TextSlot::Field(key), .. } if key == "summary")).unwrap();
    let field_fix = field.diagnostic.as_ref().unwrap().fixes.iter().find(|f| f.text == "waiting").unwrap();
    workspace.update_in(cx, |ws, window, cx| {
        ws.proofread(field, &Proofread::Apply(field_fix.clone()), window, cx);
    });
    cx.run_until_parked();
    workspace.update(cx, |ws, cx| ws.save_now(cx));
    let mut reopened = longhand_core::Project::open(&root).unwrap();
    let target = Target::EntryText(Slug::new("mara").unwrap(), TextSlot::Field("summary".into()), 8..15);
    assert_eq!(reopened.review_source(&target).unwrap(), "She was waiting.");
    let notes = reopened.saved_annotations(&scene);
    assert_eq!(notes.iter().count(), 1);
    assert_eq!(notes.iter().next().unwrap().0.author, "harper");
    assert!(reopened.review(None).0.iter().all(|s| s.kind != longhand_core::review::Kind::Suggestion
        || s.outcome == longhand_core::review::Outcome::Rejected));
    let key = reopened.suggest_text(&Target::Scene(scene.clone(), 29..35), "harper", "waiting", "Spelling", None).unwrap();
    let (workspace, cx) = open(cx, &root, UiStateStore::none());
    run("workspace::OpenIssues", cx);
    let suggestion = workspace.read_with(cx, |ws, _| {
        ws.story_doc.feedback.rows.iter().find(|r| r.summary.key == key).unwrap().clone()
    });
    workspace.update_in(cx, |ws, window, cx| ws.decide_feedback(&suggestion, true, window, cx));
    cx.run_until_parked();
    assert_eq!(workspace.read_with(cx, |ws, cx| ws.scene_text(cx)), "The waiting ended. They were waiting.");
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(workspace.read_with(cx, |ws, cx| ws.scene_text(cx)), "The waiting ended. They were waitng.");
}

#[gpui::test]
fn stopping_and_reopening_a_large_scan_reuses_results(cx: &mut TestAppContext) {
    use crate::binder::{BinderRef, StoryView};
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = longhand_core::Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections.first().unwrap().id.clone();
    let manifest = fs::read_to_string(project.root().join("longhand.toml")).unwrap();
    let text = longhand_core::manifest::set_key(&manifest, "manuscript.stage", Some(&"proofreading".into())).unwrap();
    project.write_manifest_text(&text).unwrap();
    let prose = "She was waitng. ".repeat(22);
    for number in 1..100 {
        let id = project.append_document(&chapter, &format!("Scene {number}")).unwrap();
        project.save_document_prose(&id, &prose).unwrap();
    }
    let (workspace, cx) = open(cx, project.root(), UiStateStore::none());
    workspace.update_in(cx, |ws, window, cx| {
        ws.open_view(StoryView::Issues, true, window, cx);
        ws.control_checks(true, cx);
    });
    cx.run_until_parked();
    let status = workspace.read_with(cx, |ws, _| ws.story_doc.feedback.checking.clone().unwrap());
    assert!(status.stopped && status.done < status.total);
    workspace.update(cx, |ws, cx| ws.control_checks(false, cx));
    cx.run_until_parked();
    let before = workspace.read_with(cx, |ws, cx| {
        let page = ws.issues().unwrap();
        let model = &ws.story_doc.feedback;
        assert_eq!(model.checking.as_ref().unwrap().done, 100);
        assert!(model.rows.len() >= 2000);
        page.read(cx).row().unwrap().summary.key.clone()
    });
    assert!(cx.debug_bounds("review-row-0").is_some());
    assert!(cx.debug_bounds("review-row-1000").is_none());
    cx.simulate_keystrokes("end");
    cx.run_until_parked();
    assert!(cx.debug_bounds("review-row-0").is_none());
    assert!(cx.debug_bounds("review-row-1000").is_none());
    assert_ne!(
        workspace.read_with(cx, |ws, cx| ws
            .issues()
            .unwrap()
            .read(cx)
            .row()
            .unwrap()
            .summary
            .key
            .clone()),
        before
    );
    workspace.update_in(cx, |ws, window, cx| {
        ws.open_item(BinderRef::Document(Slug::new("untitled-scene").unwrap()), true, window, cx)
    });
    cx.run_until_parked();
    assert!(workspace.read_with(cx, |ws, _| ws.story_doc.feedback.checking.is_none()));
    cx.simulate_input("She was waitng. ");
    cx.executor().advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
    workspace.update_in(cx, |ws, window, cx| {
        let editor = ws.document_editor().unwrap().read(cx);
        assert!(editor.is_focused(window, cx));
        assert!(editor.text(cx).contains("waitng"));
        let checker = ws.scene_checker(&Slug::new("untitled-scene").unwrap()).unwrap();
        assert!(!editor.current_diagnostics(&checker).unwrap().is_empty());
    });
    run("workspace::OpenIssues", cx);
    assert_eq!(
        workspace.read_with(cx, |ws, _| ws.story_doc.feedback.checking.as_ref().unwrap().done),
        100
    );
}

#[gpui::test]
fn moving_a_chapter_changes_its_checker_and_rule_settings(cx: &mut TestAppContext) {
    use longhand_core::language::TENSE_RULE;
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = longhand_core::Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections.first().unwrap().id.clone();
    let scene = project.structure.documents().next().unwrap().clone();
    let first = project.convert_to_series("Harbour").unwrap();
    let second = project
        .create_section(&Slug::new("manuscript").unwrap(), "Open Water", Some(&first))
        .unwrap();
    let manifest = fs::read_to_string(project.root().join("longhand.toml")).unwrap()
        + "\n[manuscript.books.harbour.style]\ntense = \"past\"\n[manuscript.books.open-water.style]\ntense = \"present\"\n";
    project.write_manifest_text(&manifest).unwrap();
    project.save_document_prose(&scene, "She says nothing.").unwrap();
    let (workspace, cx) = open(cx, project.root(), UiStateStore::none());
    run("workspace::OpenIssues", cx);
    let flagged = |cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, _| {
            ws.story_doc
                .feedback
                .rows
                .iter()
                .any(|r| r.diagnostic.as_ref().is_some_and(|d| d.rule == TENSE_RULE))
        })
    };
    assert!(flagged(cx));
    workspace.update(cx, |ws, cx| {
        ws.project.move_section(&chapter, Some(&second)).unwrap();
        ws.structure_changed(cx);
    });
    cx.run_until_parked();
    assert!(!flagged(cx));
    workspace.update(cx, |ws, cx| {
        ws.project.move_section(&chapter, Some(&first)).unwrap();
        ws.structure_changed(cx);
    });
    cx.run_until_parked();
    assert!(flagged(cx));
    workspace.update(cx, |ws, cx| {
        ws.project
            .write_manifest_text(&(manifest + "\n[language]\ndisabled_rules = [\"TenseConsistency\"]\n"))
            .unwrap();
        ws.language_changed(cx);
    });
    cx.run_until_parked();
    assert!(!flagged(cx));
}
