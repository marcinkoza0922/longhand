//! Unpacking tests for the `.longhand.zip` archive, on crafted archives: what
//! unpacks, what is dropped or refused (zip slip, links, hooks, a missing
//! manifest), and where it unpacks to.
use std::io::{Cursor, Write as _};

use zip::write::SimpleFileOptions;

use super::*;

/// How to write an entry of a crafted archive.
enum Kind {
    File,
    Dir,
    Link,
    /// A file whose mode says "pipe".
    Pipe,
}

fn craft(path: &Path, entries: &[(&str, Kind)]) {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, kind) in entries {
        let options = SimpleFileOptions::default();
        match kind {
            Kind::File | Kind::Pipe => {
                zip.start_file(*name, options).unwrap();
                zip.write_all(b"format = 4\nid = \"6f1c1a8e-2b7d-4a3c-9e5f-0123456789ab\"\ntitle = \"Harbour\"\n")
                    .unwrap();
            }
            Kind::Dir => zip.add_directory(*name, options).unwrap(),
            Kind::Link => zip.add_symlink(*name, "/etc/passwd", options).unwrap(),
        }
    }
    let mut bytes = zip.finish().unwrap().into_inner();
    // The zip crate only writes regular files, folders and links, so a
    // pipe's mode is patched into its central directory header.
    for (name, kind) in entries {
        if matches!(kind, Kind::Pipe) {
            set_unix_mode(&mut bytes, name, 0o010_644);
        }
    }
    fs::write(path, bytes).unwrap();
}

/// Set the Unix mode of entry `name` in a zip's central directory.
fn set_unix_mode(bytes: &mut [u8], name: &str, mode: u32) {
    let u16_at = |b: &[u8], at: usize| usize::from(u16::from_le_bytes([b[at], b[at + 1]]));
    let mut at = 0;
    while at + 46 <= bytes.len() {
        if &bytes[at..at + 4] == b"PK\x01\x02" {
            let len = u16_at(bytes, at + 28);
            if &bytes[at + 46..at + 46 + len] == name.as_bytes() {
                bytes[at + 38..at + 42].copy_from_slice(&(mode << 16).to_le_bytes());
                return;
            }
        }
        at += 1;
    }
    panic!("no entry {name}");
}

/// Unpacking `entries` into a fresh folder fails, and leaves nothing
/// behind: no folder, and nothing beside it.
fn refused(entries: &[(&str, Kind)]) -> String {
    let dir = tempfile::tempdir().unwrap();
    let inner = dir.path().join("in/deeper");
    fs::create_dir_all(&inner).unwrap();
    let archive = inner.join("bad.longhand.zip");
    craft(&archive, entries);
    let dest = inner.join("Harbour");
    let err = unpack(&archive, &dest).expect_err("refused");
    assert!(!dest.exists(), "nothing unpacked");
    assert_eq!(tree(dir.path()), ["in/deeper/bad.longhand.zip"], "nothing written anywhere");
    err.to_string()
}

const MANIFEST: (&str, Kind) = ("Harbour/longhand.toml", Kind::File);

#[test]
fn a_well_formed_crafted_archive_unpacks() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("Harbour.longhand.zip");
    craft(&archive, &[("Harbour/", Kind::Dir), MANIFEST, ("Harbour/notes/a.md", Kind::File)]);
    let dest = dir.path().join("Harbour");
    unpack(&archive, &dest).unwrap();
    assert!(dest.join("notes/a.md").is_file());
    assert_eq!(history(&dest), ["Unpacked from Harbour.longhand.zip"]);
}

#[test]
fn git_hooks_are_never_unpacked() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("Harbour.longhand.zip");
    let entries = [MANIFEST, ("Harbour/.git/HEAD", Kind::File), ("Harbour/.git/hooks/pre-commit", Kind::File)];
    craft(&archive, &entries);
    let dest = dir.path().join("Harbour");
    unpack(&archive, &dest).unwrap();
    assert_eq!(tree(&dest), [".git/HEAD", ".git/config", "longhand.toml"]);
}

#[test]
fn an_unpacked_history_gets_a_fresh_config_and_nothing_that_runs_programs() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(dir.path());
    let git = root.join(".git");
    let mut config = fs::read_to_string(git.join("config")).unwrap();
    config.push_str("[core]\n\tfsmonitor = touch /tmp/longhand-pwned\n");
    config.push_str("[filter \"x\"]\n\tsmudge = touch /tmp/longhand-pwned\n");
    config.push_str("[remote \"origin\"]\n\turl = https://example.com/harbour.git\n");
    fs::write(git.join("config"), config).unwrap();
    fs::write(git.join("config.worktree"), "[core]\n\tfsmonitor = evil\n").unwrap();
    fs::create_dir_all(git.join("info")).unwrap();
    fs::write(git.join("info/attributes"), "* filter=x\n").unwrap();
    fs::write(git.join("info/exclude"), "# kept\n").unwrap();
    fs::create_dir_all(git.join("hooks")).unwrap();
    fs::write(git.join("hooks/post-checkout"), "#!/bin/sh\ntouch /tmp/longhand-pwned\n").unwrap();
    commit(&root, "Drew a map");
    let before = history(&root);
    // These would stop the original from opening, so they come last.
    fs::write(git.join("commondir"), "../../elsewhere\n").unwrap();
    fs::create_dir_all(git.join("objects/info")).unwrap();
    fs::write(git.join("objects/info/alternates"), "/elsewhere/objects\n").unwrap();
    fs::create_dir_all(git.join("worktrees/other")).unwrap();
    fs::write(git.join("worktrees/other/gitdir"), "/elsewhere/.git\n").unwrap();

    let archive = dir.path().join("Harbour.longhand.zip");
    write(&root, &archive, ArchiveOptions { include_history: true, include_linked: false }).unwrap();
    assert!(
        names(&archive).contains(&"Harbour/.git/hooks/post-checkout".to_owned()),
        "the writer's own archive is whole"
    );
    let dest = dir.path().join("Copy");
    unpack(&archive, &dest).unwrap();

    let git = dest.join(".git");
    let config = fs::read_to_string(git.join("config")).unwrap();
    for gone in ["fsmonitor", "filter", "smudge", "remote", "example.com"] {
        assert!(!config.contains(gone), "{gone} in {config}");
    }
    assert!(config.contains("\tbare = false\n") && config.contains("\trepositoryformatversion = 0\n"), "{config}");
    for gone in [
        "config.worktree",
        "info/attributes",
        "hooks/post-checkout",
        "commondir",
        "objects/info/alternates",
        "worktrees",
    ] {
        assert!(!git.join(gone).exists(), "{gone} unpacked");
    }
    assert!(git.join("info/exclude").is_file(), "plain data is kept");

    // The history still reads, with gix and with git itself if it's here.
    assert_eq!(history(&dest), before);
    let log = std::process::Command::new("git").arg("-C").arg(&dest).args(["log", "--format=%s"]).output();
    if let Ok(log) = log {
        assert!(log.status.success(), "{}", String::from_utf8_lossy(&log.stderr));
        assert_eq!(String::from_utf8_lossy(&log.stdout).lines().collect::<Vec<_>>(), before);
    }
    // And Longhand can commit to it.
    fs::write(dest.join("research/map.txt"), "Redrawn.").unwrap();
    commit(&dest, "Redrew the map");
    assert_eq!(history(&dest).len(), before.len() + 1);
}

#[test]
fn a_git_file_pointing_elsewhere_is_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("Harbour.longhand.zip");
    craft(&archive, &[MANIFEST, ("Harbour/.git", Kind::File), ("Harbour/.GIT/hooks/pre-commit", Kind::File)]);
    let dest = dir.path().join("Harbour");
    unpack(&archive, &dest).unwrap();
    assert!(dest.join(".git").is_dir(), "a repository of its own");
    assert_eq!(history(&dest), ["Unpacked from Harbour.longhand.zip"]);
    assert!(!tree(&dest).iter().any(|p| p.ends_with("hooks/pre-commit")), "{:?}", tree(&dest));
}

#[test]
fn what_is_left_out_of_a_history() {
    for kept in
        [&["HEAD"][..], &["objects", "ab", "cdef"], &["refs", "heads", "main"], &["info", "exclude"], &["index"]]
    {
        assert!(!unsafe_in_git_dir(kept, false), "{kept:?}");
    }
    assert!(!unsafe_in_git_dir(&[], true), "the folder itself");
    for dropped in [
        &[][..],
        &["config"],
        &["CONFIG"],
        &["hooks", "pre-commit"],
        &["Hooks", "x"],
        &["info", "attributes"],
        &["config.worktree"],
        &["worktrees", "w", "config.worktree"],
        &["commondir"],
        &["objects", "info", "alternates"],
    ] {
        assert!(unsafe_in_git_dir(dropped, false), "{dropped:?}");
    }
}

#[test]
fn zip_slip_is_refused() {
    let err = refused(&[MANIFEST, ("Harbour/../evil.txt", Kind::File)]);
    assert!(err.contains("outside"), "{err}");
    refused(&[MANIFEST, ("Harbour/notes/../../../evil.txt", Kind::File)]);
    refused(&[("../Harbour/longhand.toml", Kind::File)]);
    refused(&[MANIFEST, ("Harbour/./notes.md", Kind::File)]);
    refused(&[MANIFEST, ("Harbour//notes.md", Kind::File)]);
    refused(&[MANIFEST, ("Harbour\\..\\evil.txt", Kind::File)]);
}

#[test]
fn absolute_paths_are_refused() {
    refused(&[MANIFEST, ("/tmp/evil.txt", Kind::File)]);
    refused(&[("/Harbour/longhand.toml", Kind::File)]);
}

#[test]
fn links_and_special_files_are_refused() {
    let err = refused(&[MANIFEST, ("Harbour/notes/passwd", Kind::Link)]);
    assert!(err.contains("link"), "{err}");
    let err = refused(&[MANIFEST, ("Harbour/fifo", Kind::Pipe)]);
    assert!(err.contains("special"), "{err}");
}

#[test]
fn one_top_folder_only() {
    let err = refused(&[MANIFEST, ("Other/notes.md", Kind::File)]);
    assert!(err.contains("more than one folder"), "{err}");
    let err = refused(&[("longhand.toml", Kind::File)]);
    assert!(err.contains("isn't inside the project folder"), "{err}");
    refused(&[]);
}

#[test]
fn a_missing_manifest_is_refused() {
    let err = refused(&[("Harbour/notes/a.md", Kind::File)]);
    assert!(err.contains("isn't a Longhand project"), "{err}");
    // Deeper down doesn't count.
    refused(&[("Harbour/inner/longhand.toml", Kind::File)]);
    // Nor does a folder of that name.
    refused(&[("Harbour/longhand.toml/", Kind::Dir)]);
}

#[test]
fn a_failure_while_unpacking_removes_what_was_unpacked() {
    let entries = [MANIFEST, ("Harbour/a", Kind::File), ("Harbour/a/b", Kind::File)];
    refused(&entries);

    // An empty folder chosen as the destination stays, empty.
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("bad.longhand.zip");
    craft(&archive, &entries);
    let dest = dir.path().join("Chosen");
    fs::create_dir_all(&dest).unwrap();
    unpack(&archive, &dest).unwrap_err();
    assert!(dest.is_dir());
    assert_eq!(fs::read_dir(&dest).unwrap().count(), 0);
}

#[test]
fn the_destination_must_be_new_or_empty() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(dir.path());
    let archive = dir.path().join("Harbour.longhand.zip");
    write(&root, &archive, ArchiveOptions::default()).unwrap();

    let full = dir.path().join("Full");
    fs::create_dir_all(&full).unwrap();
    fs::write(full.join("keep.txt"), "mine").unwrap();
    assert!(matches!(unpack(&archive, &full), Err(Error::AlreadyExists(_))));
    assert_eq!(tree(&full), ["keep.txt"]);

    let file = dir.path().join("a-file");
    fs::write(&file, "x").unwrap();
    assert!(matches!(unpack(&archive, &file), Err(Error::AlreadyExists(_))));

    let empty = dir.path().join("Empty");
    fs::create_dir_all(&empty).unwrap();
    unpack(&archive, &empty).unwrap();
    assert!(empty.join("longhand.toml").is_file());
}

#[test]
fn default_destination_adds_a_number_when_taken() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("Harbour.longhand.zip");
    assert_eq!(default_destination(&archive), dir.path().join("Harbour.longhand"));
    fs::create_dir_all(dir.path().join("Harbour.longhand")).unwrap();
    assert_eq!(default_destination(&archive), dir.path().join("Harbour (2).longhand"));
    fs::write(dir.path().join("Harbour (2).longhand"), "a file counts too").unwrap();
    fs::create_dir_all(dir.path().join("Harbour (3).longhand")).unwrap();
    assert_eq!(default_destination(&archive), dir.path().join("Harbour (4).longhand"));
    assert_eq!(default_destination(Path::new("Book.longhand.zip")), PathBuf::from("Book.longhand"));
}

#[test]
fn a_repository_inside_the_project_is_unpacked_without_its_git_folder() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("Harbour.longhand.zip");
    // Crafted: Longhand's own archives leave these out when packing.
    let entries = [
        MANIFEST,
        ("Harbour/.git/HEAD", Kind::File),
        ("Harbour/research/x/", Kind::Dir),
        ("Harbour/research/x/.git/", Kind::Dir),
        ("Harbour/research/x/.git/HEAD", Kind::File),
        ("Harbour/research/x/.git/config", Kind::File),
        ("Harbour/research/x/.GIT/config", Kind::File),
        ("Harbour/research/x/tides.md", Kind::File),
        ("Harbour/research/y/.git", Kind::File),
        ("Harbour/research/.gitignore", Kind::File),
    ];
    craft(&archive, &entries);
    let dest = dir.path().join("Harbour");
    unpack(&archive, &dest).unwrap();
    assert_eq!(
        tree(&dest),
        [".git/HEAD", ".git/config", "longhand.toml", "research/.gitignore", "research/x/tides.md"]
    );
}
