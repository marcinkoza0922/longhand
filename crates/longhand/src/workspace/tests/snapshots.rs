//! Snapshot and backup commands through the same prompts and files writers use.

use std::fs;

use gpui::TestAppContext;
use longhand_core::Project;
use longhand_core::export::Format;
use longhand_core::vcs::{history, snapshot};

use super::{SCENE, init, open_with_root, setup_with_root};
use crate::ui_state::UiStateStore;
use crate::workspace::snapshots::Backups;
use crate::workspace::{SaveSnapshot, ShowSnapshots};

#[gpui::test]
fn save_snapshot_checks_both_edits_and_commits_before_naming(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup_with_root(cx);
    cx.simulate_input("The harbour.");
    cx.dispatch_action(SaveSnapshot);
    cx.run_until_parked();
    cx.simulate_input("Before Jo");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let drafts = snapshot::list(&root).unwrap();
    let (draft, available) = &drafts[0];
    assert!(available);
    assert_eq!(draft.name, "Before Jo");
    assert_ne!(history::head_id(&root).as_ref(), Some(&draft.commit));
    let scene = history::file_at(&root, &draft.commit, SCENE).unwrap().unwrap();
    assert!(String::from_utf8(scene).unwrap().contains("The harbour."));
    cx.simulate_input("My change.");
    fs::write(root.join(SCENE), "<body><p>Theirs.</p></body>").unwrap();
    cx.dispatch_action(SaveSnapshot);
    cx.run_until_parked();
    cx.simulate_input("Conflicted");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(snapshot::list(&root).unwrap(), drafts);
    ws.read_with(cx, |ws, _| {
        assert!(ws.notice.as_ref().unwrap().contains("unsaved"));
        let local = ws.backups.records().local;
        assert!(local.success.unwrap().detail.contains(SCENE));
        assert!(local.failure.is_some());
    });
}

#[gpui::test]
fn export_names_only_successful_drafts_and_forgets_the_name(cx: &mut TestAppContext) {
    let (dir, root, ws, cx) = setup_with_root(cx);
    let blocker = dir.path().join("blocked");
    fs::write(&blocker, "file").unwrap();
    cx.simulate_input("To Jo.");
    for (path, name) in [(blocker.join("bad.md"), "Failed"), (dir.path().join("good.md"), "For Jo")] {
        cx.dispatch_action(crate::export::Export);
        cx.run_until_parked();
        let dialog = ws.read_with(cx, |ws, _| ws.export_dialog.as_ref().unwrap().upgrade().unwrap());
        dialog.update_in(cx, |d, window, cx| {
            assert!(d.request(cx).snapshot.is_none());
            d.set_format(Format::Markdown, cx);
            d.snapshot.update(cx, |input, cx| input.set_value(name, window, cx));
        });
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        cx.simulate_new_path_selection(|_| Some(path));
        cx.run_until_parked();
        if name == "Failed" {
            assert!(snapshot::list(&root).unwrap().is_empty());
        }
    }
    let drafts = snapshot::list(&root).unwrap();
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].0.name, "For Jo");
    assert!(fs::read_to_string(dir.path().join("good.md")).unwrap().contains("To Jo."));
    assert!(ws.read_with(cx, |ws, _| ws.backups.records().archive.success.is_none()));
}

#[gpui::test]
fn last_success_and_later_failure_survive_reopening_and_stay_local(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let store = UiStateStore::at(dir.path().join("device/ui.toml"));
    let (ws, cx) = open_with_root(cx, project.root(), store.clone());
    cx.simulate_input("Locally saved.");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    let archive = dir.path().join("first.longhand.zip");
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path(), project.root().join("research/link")).unwrap();
    ws.update(cx, |ws, cx| ws.archive_to(archive.clone(), true, false, cx));
    cx.run_until_parked();
    assert!(archive.exists());
    let dest = archive.join("blocked.longhand.zip");
    ws.update(cx, |ws, cx| ws.archive_to(dest.clone(), false, false, cx));
    cx.run_until_parked();
    let records = Backups::load(store.backup_path()).records();
    assert!(records.local.success.unwrap().detail.contains(SCENE));
    let success = records.archive.success.unwrap();
    assert!(success.detail.contains("with history"));
    assert_eq!(success.destination, archive.display().to_string());
    assert_eq!(records.archive.failure.unwrap().destination, dest.display().to_string());
    #[cfg(unix)]
    assert!(success.omitted.contains(&"research/link".to_owned()));
    assert!(records.push.success.is_none());
    assert!(!project.root().join("backups.toml").exists());
    cx.dispatch_action(ShowSnapshots);
    cx.run_until_parked();
    assert!(cx.debug_bounds("snapshots").is_some());
}

#[gpui::test]
fn unavailable_history_is_reported_when_opening(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let line = serde_json::json!({
        "name": "A lost draft", "id": uuid::Uuid::new_v4(), "commit": "a".repeat(40), "time": 15
    });
    fs::write(project.root().join(snapshot::CATALOGUE), line.to_string()).unwrap();
    let (ws, cx) = open_with_root(cx, project.root(), UiStateStore::none());
    ws.read_with(cx, |ws, _| assert!(ws.notice.as_ref().unwrap().contains("missing history")));
}
