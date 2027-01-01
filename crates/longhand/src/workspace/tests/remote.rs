//! Project settings' Version control page and pushing, against a bare
//! repository. Skipped where `git` isn't installed.

use std::process::Command;

use gpui::TestAppContext;
use longhand_core::vcs::remote;

use super::setup_with_root as setup;
use crate::settings::registry::{self, GIT_REMOTE, Scope};
use crate::workspace::remote::PushState;

#[gpui::test]
fn settings_set_the_remote_and_pushing_follows_commits(cx: &mut TestAppContext) {
    if !remote::git_available() {
        return;
    }
    let (dir, root, workspace, cx) = setup(cx);
    let bare = dir.path().join("remote.git");
    assert!(Command::new("git").args(["init", "--bare", "-q"]).arg(&bare).status().unwrap().success());
    cx.dispatch_action(crate::workspace::remote::VersionControlSettings);
    cx.run_until_parked();
    let view = workspace.read_with(cx, |ws, _| ws.novel_settings_view()).expect("Project settings are open");
    let url = bare.to_string_lossy().into_owned();
    view.update(cx, |view, cx| {
        view.write(registry::find(Scope::Novel, GIT_REMOTE).unwrap(), Some(url.into()), cx);
        view.write(registry::find(Scope::Novel, "versioning.auto_push").unwrap(), Some(true.into()), cx);
    });
    assert_eq!(remote::remote_url(&root).unwrap().as_deref(), bare.to_str());
    assert!(fs_text(&root.join("longhand.toml")).contains("auto_push = true"));
    view.read_with(cx, |view, cx| {
        let shown = view.value(registry::find(Scope::Novel, GIT_REMOTE).unwrap(), cx);
        assert_eq!(shown.as_ref().and_then(toml::Value::as_str), bare.to_str());
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    workspace.update_in(cx, |ws, window, cx| ws.on_focus_editor(&crate::workspace::FocusEditor, window, cx));

    cx.simulate_input("The ship came in.");
    cx.run_until_parked();
    workspace.update(cx, |ws, cx| ws.commit(None, cx));
    // The commit and the push run on background threads.
    for _ in 0..200 {
        cx.run_until_parked();
        if workspace.read_with(cx, |ws, _| matches!(ws.push_state, PushState::Done | PushState::Failed(..))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    workspace.read_with(cx, |ws, _| assert!(matches!(ws.push_state, PushState::Done), "{:?}", ws.push_state));
    let head = gix::open(&root).unwrap().head_id().unwrap().to_string();
    let success = workspace.read_with(cx, |ws, _| ws.backups.records().push.success.unwrap());
    assert_eq!(success.destination, bare.display().to_string());
    assert!(success.detail.contains(&head[..10]));
    let out = Command::new("git").arg("-C").arg(&bare).args(["rev-parse", "HEAD"]).output().unwrap();
    let pushed = Command::new("git").arg("-C").arg(&bare).args(["log", "--all", "--format=%H"]).output().unwrap();
    assert!(String::from_utf8_lossy(&pushed.stdout).contains(&head), "{}", String::from_utf8_lossy(&out.stdout));
    // Saved work outside a commit and ignored files are still local.
    std::fs::write(root.join("research/map.png"), "not yet committed").unwrap();
    std::fs::write(root.join("ignored.tmp"), "ignored").unwrap();
    let backups = workspace.read_with(cx, |ws, _| ws.backups.clone());
    backups.push(&root).unwrap();
    let pushed = backups.records().push.success.unwrap();
    assert!(pushed.omitted.contains(&"research/map.png".into()));
    assert!(pushed.omitted.contains(&"ignored.tmp".into()));
    remote::set_remote_url(&root, None).unwrap();
    assert_eq!(backups.push(&root), Err(remote::PushError::NoRemote));
    let report = backups.records().push;
    assert!(report.failure.is_some());
    assert_eq!(report.success.unwrap().destination, success.destination);
}

fn fs_text(path: &std::path::Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

fn pair(root: &std::path::Path) -> std::path::PathBuf {
    let bare = root.with_file_name("remote.git");
    let other = root.with_file_name("second");
    assert!(Command::new("git").args(["init", "--bare", "-q"]).arg(&bare).status().unwrap().success());
    remote::set_remote_url(root, bare.to_str()).unwrap();
    remote::push(root).unwrap();
    let name = Command::new("git").arg("-C").arg(root).args(["branch", "--show-current"]).output().unwrap();
    let branch = String::from_utf8(name.stdout).unwrap();
    assert!(Command::new("git").args(["clone", "-q", "-b", branch.trim()]).arg(bare).arg(&other).status().unwrap().success());
    other
}

fn send(root: &std::path::Path) {
    let mut repo = longhand_core::vcs::Vcs::open_or_init(root).unwrap();
    let author = repo.author("Me");
    repo.commit_all(None, &author, &Default::default()).unwrap();
    remote::push(root).unwrap();
}

#[gpui::test]
fn preview_cancel_and_fast_forward_delete_the_open_scene_and_refresh_the_other(cx: &mut TestAppContext) {
    use crate::binder::BinderRef;
    use crate::workspace::remote::CheckForChanges;
    use longhand_core::{Project, Slug};

    if !remote::git_available() { return }
    let (_dir, root, ws, cx) = setup(cx);
    let first = Slug::new("untitled-scene").unwrap();
    let second = ws.update_in(cx, |ws, window, cx| {
        let chapter = ws.project.structure.sections.first().unwrap().id.clone();
        let second = ws.project.append_document(&chapter, "Two").unwrap();
        ws.commit_blocking(None, cx);
        ws.open_to_side(BinderRef::Document(second.clone()), window, cx);
        second
    });
    cx.run_until_parked();
    let other = pair(&root);
    let mut project = Project::open(&other).unwrap();
    project.delete_document(&first).unwrap();
    project.save_document_prose(&second, "Back on the quay.").unwrap();
    send(&other);
    cx.dispatch_action(CheckForChanges);
    cx.run_until_parked();
    assert!(cx.debug_bounds("update-preview").is_some());
    ws.update(cx, |ws, cx| {
        assert!(ws.update_preview.upgrade().is_some());
        ws.push(cx);
        assert!(matches!(ws.push_state, PushState::Idle));
        assert!(ws.project.document(&first).is_some());
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(root.join(super::SCENE).is_file());
    assert!(ws.read_with(cx, |ws, _| ws.update_preview.upgrade().is_none()));
    cx.dispatch_action(CheckForChanges);
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("update-preview").is_none());
    assert!(!root.join(super::SCENE).exists());
    assert_eq!(super::editor_text(&ws, cx), "Back on the quay.");
    ws.read_with(cx, |ws, _| {
        assert!(ws.beside.is_none());
        assert_eq!(ws.open_document_id(), Some(&second));
        assert!(ws.project.document(&first).is_none());
    });
}

#[gpui::test]
fn merge_from_the_palette_requires_a_choice_and_resumes_automatic_push(cx: &mut TestAppContext) {
    if !remote::git_available() { return }
    let (_dir, root, ws, cx) = setup(cx);
    let other = pair(&root);
    let mut project = longhand_core::Project::open(&other).unwrap();
    let scene = project.structure.documents().next().unwrap().clone();
    project.save_document_prose(&scene, "Incoming.").unwrap();
    send(&other);
    cx.simulate_input("Home.");
    cx.simulate_keystrokes("ctrl-s");
    cx.run_until_parked();
    ws.update(cx, |ws, cx| {
        ws.commit_blocking(None, cx);
        let mut settings = ws.project.manifest.versioning.clone();
        settings.auto_push = true;
        ws.project.set_versioning(settings).unwrap();
    });
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.simulate_input("check for changes");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("update-preview").is_some());
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    assert_eq!(super::editor_text(&ws, cx), "Home.");
    assert!(cx.debug_bounds("update-preview").is_some());
    cx.simulate_keystrokes("i ctrl-enter");
    cx.run_until_parked();
    assert_eq!(super::editor_text(&ws, cx), "Incoming.");
    ws.read_with(cx, |ws, _| assert!(matches!(ws.push_state, PushState::Done), "{:?}", ws.push_state));
}
