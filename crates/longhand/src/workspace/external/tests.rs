//! The real folder watcher: events from `notify` reach the signal, and the
//! noise (reads, `.git`, temp and swap files) doesn't.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use longhand_core::{Project, Slug};

use super::{Signal, watch};

/// Whether the signal is raised within `timeout`; lowers it.
fn raised_within(signal: &Signal, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if signal.take() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// Wait for the folder to be quiet, then lower the signal.
fn settle(signal: &Signal) {
    while raised_within(signal, Duration::from_millis(300)) {}
}

#[test]
fn the_watcher_signals_changes_and_ignores_noise() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let root = project.root().to_path_buf();
    let signal = Arc::new(Signal::default());
    let _watcher = watch(&root, signal.clone()).unwrap();
    settle(&signal);

    // Noise: reading every file (what `refresh` does), git's folder, temp
    // and swap files, exports.
    assert!(project.refresh().is_empty());
    fs::create_dir_all(root.join(".git/objects")).unwrap();
    fs::write(root.join(".git/objects/x"), "blob").unwrap();
    fs::write(root.join("manuscript/scenes/.untitled-scene.html.123.tmp"), "half").unwrap();
    fs::write(root.join("manuscript/scenes/.untitled-scene.html.swp"), "vim").unwrap();
    fs::write(root.join("manuscript/scenes/untitled-scene.html~"), "backup").unwrap();
    fs::create_dir_all(root.join("exports")).unwrap();
    fs::write(root.join("exports/Novel.md"), "# Novel").unwrap();
    assert!(!raised_within(&signal, Duration::from_millis(500)), "noise raised the signal");

    // An agent's write (atomic, like Longhand's own), in a nested folder.
    let sheet = root.join("codex/characters/reyes.md");
    write_atomic(&sheet, "---\nid: reyes\ntype: character\nname: Reyes\n---\n");
    assert!(raised_within(&signal, Duration::from_secs(5)), "no event for {}", sheet.display());
    settle(&signal);
    let changes = project.refresh();
    assert_eq!(changes.entities, [Slug::new("reyes").unwrap()].into());

    // A folder created after the watch started is watched too.
    fs::create_dir_all(root.join("codex/ships")).unwrap();
    settle(&signal);
    fs::write(root.join("codex/ships/gull.md"), "x").unwrap();
    assert!(raised_within(&signal, Duration::from_secs(5)));
}

fn write_atomic(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let tmp = path.with_file_name(format!(".{}.tmp", path.file_name().unwrap().to_string_lossy()));
    fs::write(&tmp, text).unwrap();
    fs::rename(&tmp, path).unwrap();
}
