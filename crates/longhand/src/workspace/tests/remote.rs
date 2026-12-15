//! The Version control settings and pushing, against a bare repository.
//! Skipped where `git` isn't installed.

use std::process::Command;

use gpui::TestAppContext;
use longhand_core::vcs::remote;

use super::setup;
use crate::vcs_dialog::VcsChoice;
use crate::workspace::remote::PushState;

#[gpui::test]
fn settings_set_the_remote_and_pushing_follows_commits(cx: &mut TestAppContext) {
    if !remote::git_available() {
        return;
    }
    let (dir, root, workspace, cx) = setup(cx);
    let bare = dir.path().join("remote.git");
    assert!(Command::new("git").args(["init", "--bare", "-q"]).arg(&bare).status().unwrap().success());
    let versioning = longhand_core::manifest::Versioning { auto_push: true, ..Default::default() };
    let choice = VcsChoice { remote: Some(Some(bare.to_string_lossy().into_owned())), versioning };
    workspace.update(cx, |ws, cx| ws.apply_vcs_choice(choice, cx));
    assert_eq!(remote::remote_url(&root).unwrap().as_deref(), bare.to_str());
    assert!(fs_text(&root.join("longhand.toml")).contains("auto_push = true"));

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
    let out = Command::new("git").arg("-C").arg(&bare).args(["rev-parse", "HEAD"]).output().unwrap();
    let pushed = Command::new("git").arg("-C").arg(&bare).args(["log", "--all", "--format=%H"]).output().unwrap();
    assert!(String::from_utf8_lossy(&pushed.stdout).contains(&head), "{}", String::from_utf8_lossy(&out.stdout));
}

fn fs_text(path: &std::path::Path) -> String {
    std::fs::read_to_string(path).unwrap()
}
