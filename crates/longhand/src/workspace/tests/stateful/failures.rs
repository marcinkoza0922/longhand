//! Fail each independent file in a workspace save and retry the same edit.

use super::*;
use crate::inspector::InspectorEvent;
use longhand_core::annotation::{AUTHOR_HUMAN, Annotation, Kind};
use longhand_core::issue::IssueKind;

const NOTES: &str = "annotations/untitled-scene.jsonl";

fn annotate(ws: &Entity<Workspace>, cx: &mut VisualTestContext) {
    ws.update(cx, |ws, cx| {
        let mut annotation = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
        annotation.body = "Keep this comment".into();
        ws.document_editor().unwrap().update(cx, |editor, cx| {
            editor.add_annotation(annotation, Some(0..3), cx)
        });
    });
    cx.run_until_parked();
}

#[gpui::test]
fn recovery_retries_after_second_file_fails(cx: &mut TestAppContext) {
    // docs/spec/persistence.md#save-019
    init(cx);
    for (target, op) in [
        ("", Op::Directory),
        ("untitled-scene.html", Op::Create),
        ("untitled-scene.html", Op::Write),
        ("untitled-scene.html", Op::Sync),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let project = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let root = project.root();
        let (ws, view) = open_with_root(cx, root, UiStateStore::none());
        drive(Action::Type('a'), root, &ws, view);
        drive(Action::Type('b'), root, &ws, view);
        drive(Action::Type('c'), root, &ws, view);
        annotate(&ws, view);
        drive(Action::Delete, root, &ws, view);
        drive(Action::Refresh, root, &ws, view);
        ws.update_in(view, |ws, window, cx| {
            ws.open_item(BinderRef::Manual, true, window, cx)
        });
        let plan = Plan::new(root, target, vec![(op, 1, Effect::Fail)]);
        click("leave-save", view);
        assert!(plan.calls().last().unwrap().1.is_some());
        drop(plan);
        let mut model = Model {
            editor: Some("abc".into()),
            state: State::Conflict,
            missing: true,
            ..Model::default()
        };
        observe(&model, root, &ws, view);
        drive(Action::Save, root, &ws, view);
        drive(Action::Copy, root, &ws, view);
        model.apply(Action::Copy);
        observe(&model, root, &ws, view);
        let folder = fs::read_dir(root)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| {
                path.file_name()
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .starts_with("Recovered-")
            })
            .unwrap();
        assert!(
            fs::read_to_string(folder.join("untitled-scene.jsonl"))
                .unwrap()
                .contains("Keep this comment")
        );
    }
}

fn tide_issue(project: &mut Project, id: &Slug) -> Slug {
    project.save_document_prose(id, "The tide was out. She left.").unwrap();
    project.create_issue(
        IssueKind::Contradiction,
        "The tide",
        "agent:claude",
        &[(id.clone(), 0..16, "Low water".into())],
        vec![],
    ).unwrap()
}

/// Add a comment outside the workspace, with no intervening watcher refresh.
fn outside_comment(project: &mut Project, id: &Slug, range: std::ops::Range<usize>) -> String {
    let mut notes = project.annotations(id);
    let mut comment = Annotation::new(Kind::Comment, "agent:claude");
    comment.body = "From outside".into();
    let remote = notes.add(comment, Some(range), project.document(id).unwrap().prose());
    project.set_annotations(id, notes).unwrap();
    remote
}

#[gpui::test]
fn keep_mine_writes_feedback_against_the_overwritten_prose(cx: &mut TestAppContext) {
    // docs/spec/persistence.md#save-013
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let id = Slug::new("untitled-scene").unwrap();
    let issue = tide_issue(&mut project, &id);
    let root = project.root().to_path_buf();
    let root = root.as_path();
    let (ws, view) = open_with_root(cx, root, UiStateStore::none());
    super::super::select(&ws, 9..12, view);
    view.simulate_input("had gone right");
    view.run_until_parked();
    annotate(&ws, view);
    drive(Action::Replace, root, &ws, view);
    drive(Action::Save, root, &ws, view);
    ws.read_with(view, |ws, _| assert!(matches!(ws.pane.save_state, SaveState::Conflict)));
    assert_eq!(scene(&root.join(SCENE)), "Theirs.");
    assert!(!root.join(NOTES).exists());

    let remote = outside_comment(&mut project, &id, 4..8);
    drive(Action::Keep, root, &ws, view);
    ws.read_with(view, |ws, cx| {
        assert!(ws.pane.is_saved());
        assert_eq!(ws.document_editor().unwrap().read(cx).annotations().range(&remote), Some(4..8));
    });
    let reopened = Project::open(root).unwrap();
    assert_eq!(reopened.document(&id).unwrap().prose(), "The tide had gone right out. She left.");
    assert!(reopened.saved_annotations(&id).iter().any(|(a, range)|
        a.body == "Keep this comment" && range == Some(&(0..3))));
    let (passage, _) = reopened.issue(&issue).unwrap().passages().next().unwrap();
    assert_eq!(passage.quote, "The tide had gone right out");

    drive(Action::Type('!'), root, &ws, view);
    drive(Action::Save, root, &ws, view);
    assert_eq!(Project::open(root).unwrap().saved_annotations(&id).range(&remote), Some(4..8));
}

#[gpui::test]
fn combined_draft_retries_only_the_unfinished_child(cx: &mut TestAppContext) {
    // docs/spec/persistence.md#save-004 and docs/spec/persistence.md#save-015
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.chapters().next().unwrap().id.clone();
    let first = project.structure.documents().next().unwrap().clone();
    project.save_document_prose(&first, "First draft.").unwrap();
    let second = project.insert_document_with(&chapter, 1, "Second", "", |_| {}).unwrap();
    let issue = tide_issue(&mut project, &second);
    let issue_path = format!("issues/{issue}.toml");
    let old_issue = fs::read(project.root().join(&issue_path)).unwrap();
    let root = project.root().to_path_buf();
    let (ws, cx) = open_with_root(cx, &root, UiStateStore::none());
    ws.update_in(cx, |ws, window, cx| ws.open_item(BinderRef::Section(chapter), true, window, cx));
    cx.run_until_parked();
    let draft = ws.read_with(cx, |ws, _| {
        let Some(crate::manuscript::ManuscriptDoc::Reading(view)) = ws.manuscript() else {
            panic!("expected combined Draft");
        };
        view.clone()
    });
    // Switching focus saves the previous child. Edit both in place so
    // they have to be saved in one pass.
    for (id, edit) in [
        (&first, (0..0, String::new(), "New ".into())),
        (&second, (9..12, "was".into(), "had gone right".into())),
    ] {
        let editor = draft.read_with(cx, |draft, _| draft.mounted_editor(id).unwrap());
        editor.update_in(cx, |editor, window, cx| {
            assert!(editor.replace_matches(&[edit], window, cx));
        });
        cx.run_until_parked();
        editor.update(cx, |editor, cx| {
            let mut comment = Annotation::new(Kind::Comment, AUTHOR_HUMAN);
            comment.body = "Check this".into();
            editor.add_annotation(comment, Some(0..3), cx).unwrap();
        });
    }
    cx.run_until_parked();
    draft.read_with(cx, |draft, _| assert_eq!(draft.dirty_editors().len(), 2));
    let first_comment = outside_comment(&mut project, &first, 0..5);
    let second_comment = outside_comment(&mut project, &second, 4..8);
    let plan = Plan::new(&root, &issue_path, vec![(Op::Rename, 1, Effect::Fail)]);
    drive(Action::Save, &root, &ws, cx);
    drop(plan);

    ws.read_with(cx, |ws, _| assert!(matches!(&ws.pane.save_state, SaveState::Failed(reason)
        if reason.contains("injected write failure"))));
    draft.read_with(cx, |draft, cx| {
        let dirty = draft.dirty_editors();
        assert!(matches!(dirty.as_slice(), [(id, _)] if id == &second));
        let editor = draft.mounted_editor(&first).unwrap();
        assert_eq!(editor.read(cx).annotations().range(&first_comment), Some(4..9));
        let editor = draft.mounted_editor(&second).unwrap();
        assert_eq!(editor.read(cx).annotations().range(&second_comment), Some(4..8));
    });
    let partial = Project::open(&root).unwrap();
    assert_eq!(partial.document(&first).unwrap().prose(), "New First draft.");
    assert_eq!(partial.saved_annotations(&first).iter().count(), 2);
    assert_eq!(partial.document(&second).unwrap().prose(), "The tide had gone right out. She left.");
    assert_eq!(partial.saved_annotations(&second).iter().count(), 2);
    assert_eq!(fs::read(root.join(&issue_path)).unwrap(), old_issue);

    drive(Action::Save, &root, &ws, cx);
    ws.read_with(cx, |ws, _| assert!(ws.pane.is_saved()));
    draft.read_with(cx, |draft, _| assert!(!draft.has_dirty()));
    let reopened = Project::open(&root).unwrap();
    assert_eq!(reopened.saved_annotations(&first).range(&first_comment), Some(4..9));
    assert_eq!(reopened.saved_annotations(&second).range(&second_comment), Some(4..8));
    assert!(reopened.saved_annotations(&second).iter().any(|(a, range)|
        a.body == "Check this" && range == Some(&(0..3))));
    let (passage, _) = reopened.issue(&issue).unwrap().passages().next().unwrap();
    assert_eq!(passage.quote, "The tide had gone right out");
}

#[gpui::test]
fn retry_partial_save(cx: &mut TestAppContext) {
    // docs/spec/persistence.md#save-004
    init(cx);
    for failure in 0..3 {
        let dir = tempfile::tempdir().unwrap();
        let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let id = Slug::new("untitled-scene").unwrap();
        let issue = tide_issue(&mut project, &id);
        let root = project.root();
        let issue_path = format!("issues/{issue}.toml");
        let old_issue = fs::read(root.join(&issue_path)).unwrap();
        let (ws, view) = open_with_root(cx, root, UiStateStore::none());
        super::super::select(&ws, 9..12, view);
        view.simulate_input("had gone right");
        view.run_until_parked();
        annotate(&ws, view);
        ws.update(&mut *view, |ws, cx| {
            let mut meta = ws.project.document(&id).unwrap().meta().clone();
            meta.synopsis = "The sea".into();
            ws.inspector
                .update(cx, |_, cx| cx.emit(InspectorEvent::DocumentMetaChanged(meta)));
        });
        view.run_until_parked();
        let (path, occurrence) = [(NOTES, 1), (&issue_path, 1), (SCENE, 2)][failure];
        // A successful annotation merge must survive a later failure writing the issue.
        // Otherwise retry would replace the merged file with the editor's old copy
        // (docs/spec/persistence.md#save-015).
        let remote = (failure == 1).then(|| outside_comment(&mut Project::open(root).unwrap(), &id, 4..8));
        let plan = Plan::new(root, path, vec![(Op::Rename, occurrence, Effect::Fail)]);
        drive(Action::Save, root, &ws, view);
        assert_eq!(plan.calls().last(), Some(&(Op::Cleanup, None)));
        drop(plan);
        ws.read_with(view, |ws, cx| {
            assert!(matches!(&ws.pane.save_state, SaveState::Failed(reason) if reason.contains("injected write failure")));
            assert!(ws.pane.pending_meta.contains_key(&id));
            if let Some(remote) = &remote {
                assert_eq!(ws.document_editor().unwrap().read(cx).annotations().range(remote), Some(4..8));
            }
        });
        let prose = "The tide had gone right out. She left.";
        assert_eq!(scene(&root.join(SCENE)), prose);
        assert_eq!(root.join(NOTES).exists(), failure > 0);
        assert_eq!(
            fs::read(root.join(&issue_path)).unwrap() != old_issue,
            failure > 1
        );
        assert!(
            !fs::read_to_string(root.join(SCENE))
                .unwrap()
                .contains("The sea")
        );
        drive(Action::Save, root, &ws, view);
        ws.read_with(view, |ws, _| {
            assert!(matches!(ws.pane.save_state, SaveState::Saved));
            assert!(ws.pane.pending_meta.is_empty());
        });
        let reopened = Project::open(root).unwrap();
        if let Some(remote) = &remote {
            assert_eq!(reopened.saved_annotations(&id).range(remote), Some(4..8));
        }
        assert_eq!(reopened.document(&id).unwrap().prose(), prose);
        assert_eq!(reopened.document(&id).unwrap().meta().synopsis, "The sea");
        assert!(
            fs::read_to_string(root.join(NOTES))
                .unwrap()
                .contains("Keep this comment")
        );
        assert_ne!(fs::read(root.join(issue_path)).unwrap(), old_issue);
    }
}
