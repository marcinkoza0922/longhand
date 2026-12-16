//! Setting the remote and pushing, against a bare repository in a temporary
//! folder. Skipped where `git` isn't installed.

use super::*;
use crate::vcs::remote::{self, PushError};

#[test]
fn set_change_and_remove_the_remote() {
    if !remote::git_available() {
        return;
    }
    let (_dir, root, _vcs) = setup();
    assert_eq!(remote::remote_url(&root).unwrap(), None);
    remote::set_remote_url(&root, Some("https://alice:secret@example.com/a.git?token=private")).unwrap();
    assert_eq!(remote::push_destination(&root).as_deref(), Some("https://example.com/a.git"));
    remote::set_remote_url(&root, Some("git@example.com:me/novel.git")).unwrap();
    assert_eq!(remote::remote_url(&root).unwrap().as_deref(), Some("git@example.com:me/novel.git"));
    remote::set_remote_url(&root, Some(" https://example.com/novel.git ")).unwrap();
    assert_eq!(remote::remote_url(&root).unwrap().as_deref(), Some("https://example.com/novel.git"));
    remote::set_remote_url(&root, Some("")).unwrap();
    assert_eq!(remote::remote_url(&root).unwrap(), None);
    remote::set_remote_url(&root, None).unwrap();
}

#[test]
fn push_to_a_bare_repository() {
    if !remote::git_available() {
        return;
    }
    let (dir, root, mut vcs) = setup();
    assert_eq!(remote::push(&root), Err(PushError::NoRemote));

    let bare = dir.path().join("remote.git");
    git(dir.path(), &["init", "--bare", "-q", bare.to_str().unwrap()]).unwrap();
    remote::set_remote_url(&root, bare.to_str()).unwrap();
    let first = vcs.commit_all(None, &author(), &Versioning::default()).unwrap().commit.unwrap();
    remote::push(&root).unwrap();
    let branch = git(&root, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap();
    assert_eq!(git(&bare, &["rev-parse", branch.trim()]).unwrap().trim(), first);

    // Someone else pushes to the remote; ours is then rejected.
    let other = dir.path().join("other");
    let clone = ["clone", "-q", "-b", branch.trim(), bare.to_str().unwrap(), other.to_str().unwrap()];
    git(dir.path(), &clone).unwrap();
    fs::write(other.join("theirs.md"), "theirs").unwrap();
    git(&other, &["add", "."]).unwrap();
    git(&other, &["-c", "user.name=O", "-c", "user.email=o@example.com", "commit", "-qm", "theirs"]).unwrap();
    git(&other, &["push", "-q"]).unwrap();
    fs::write(root.join("mine.md"), "mine").unwrap();
    vcs.commit_all(None, &author(), &Versioning::default()).unwrap();
    assert!(matches!(remote::push(&root), Err(PushError::Rejected(_))), "{:?}", remote::push(&root));
}
