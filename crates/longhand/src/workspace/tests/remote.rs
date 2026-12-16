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
