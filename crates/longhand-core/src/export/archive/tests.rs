//! Tests for the `.longhand` project archive: packing, and unpacking safely.
use std::fs;
use std::io::{Cursor, Write as _};
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;

use super::*;
use crate::Project;
use crate::vcs::Author;

/// A versioned project named Harbour in `dir`, with a research file, an
/// empty folder, and an export that must never be archived.
fn project(dir: &Path) -> PathBuf {
    let root = dir.join("Harbour");
    Project::create(&root, "Harbour").unwrap();
    fs::write(root.join("research/map.txt"), "The harbour, drawn by hand.").unwrap();
    fs::create_dir_all(root.join("exports")).unwrap();
    fs::write(root.join("exports/Harbour.docx"), "not really a docx").unwrap();
    root
}

/// The entry names of a zip, in order.
fn names(archive: &Path) -> Vec<String> {
    let zip = ZipArchive::new(fs::File::open(archive).unwrap()).unwrap();
    zip.file_names().map(str::to_owned).collect()
}

/// The commit summaries of a repository, newest first.
fn history(root: &Path) -> Vec<String> {
    let repo = gix::open(root).unwrap();
    let mut out = Vec::new();
    let mut commit = Some(repo.head_commit().unwrap());
    while let Some(c) = commit {
        out.push(c.message_raw().unwrap().to_string().lines().next().unwrap_or_default().to_owned());
        commit = c.parent_ids().next().map(|id| id.object().unwrap().into_commit());
    }
    out
}

fn commit(root: &Path, message: &str) {
    let mut vcs = Vcs::open_or_init(root).unwrap();
    let author = Author { name: "Test Writer".into(), email: "writer@example.com".into() };
    vcs.commit_all(Some(message), &author, &Default::default()).unwrap();
}

/// A file under `root`, relative and `/`-separated, for every file there.
fn tree(root: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                out.push(path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

#[test]
fn round_trip_without_history() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(dir.path());
    let archive = dir.path().join("out/Harbour.longhand");
    let summary = write(&root, &archive, ArchiveOptions::default()).unwrap();

    let names = names(&archive);
    assert!(names.iter().all(|n| n.starts_with("Harbour/")), "{names:?}");
    assert!(names.contains(&"Harbour/longhand.toml".to_owned()));
    assert!(names.contains(&"Harbour/research/map.txt".to_owned()));
    assert!(names.contains(&"Harbour/timeline/events/".to_owned()), "empty folders are kept");
    assert!(!names.iter().any(|n| n.starts_with("Harbour/.git/") || n == "Harbour/.git/"), "{names:?}");
    assert!(!names.iter().any(|n| n.starts_with("Harbour/exports")), "{names:?}");
    assert_eq!(summary.files, names.iter().filter(|n| !n.ends_with('/')).count());
    assert_eq!(summary.bytes, fs::metadata(&archive).unwrap().len());
    assert!(summary.skipped.is_empty());
    let leftovers: Vec<_> = fs::read_dir(dir.path().join("out")).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(leftovers, ["Harbour.longhand"], "no temporary file left behind");

    // Every entry is deflated, with a Unix-style relative path.
    let mut zip = ZipArchive::new(fs::File::open(&archive).unwrap()).unwrap();
    let manifest = zip.by_name("Harbour/longhand.toml").unwrap();
    assert_eq!(manifest.compression(), CompressionMethod::Deflated);
    drop(manifest);

    let dest = dir.path().join("Unpacked Harbour");
    let unpacked = unpack(&archive, &dest).unwrap();
    assert_eq!(unpacked, dest);
    let original = Project::open(&root).unwrap();
    let copy = Project::open(&dest).unwrap();
    assert_eq!(copy.manifest.id, original.manifest.id, "the same book");
    assert_eq!(fs::read_to_string(dest.join("research/map.txt")).unwrap(), "The harbour, drawn by hand.");
    assert!(dest.join("timeline/events").is_dir());
    assert!(!dest.join("exports").exists());
    assert!(fs::read_to_string(dest.join(".gitignore")).unwrap().lines().any(|l| l == "exports/"));

    // A new history, of one commit, holding every file.
    assert_eq!(history(&dest), ["Unpacked from Harbour.longhand"]);
    let mut files: Vec<String> = tree(&dest).into_iter().filter(|p| !p.starts_with(".git/")).collect();
    files.sort();
    let mut expected: Vec<String> =
        tree(&root).into_iter().filter(|p| !p.starts_with(".git/") && !p.starts_with("exports/")).collect();
    expected.sort();
    assert_eq!(files, expected);
}

#[test]
fn round_trip_with_history() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(dir.path());
    commit(&root, "Drew a map");
    let before = history(&root);
    assert_eq!(before.len(), 2);

    let archive = dir.path().join("Harbour.longhand");
    write(&root, &archive, ArchiveOptions { include_history: true }).unwrap();
    let names = names(&archive);
    assert!(names.contains(&"Harbour/.git/HEAD".to_owned()), "{names:?}");
    assert!(!names.iter().any(|n| n.starts_with("Harbour/exports")));

    let dest = dir.path().join("Copy");
    unpack(&archive, &dest).unwrap();
    assert_eq!(history(&dest), before, "the history as it was, with no commit added");
    assert_eq!(fs::read_to_string(dest.join("research/map.txt")).unwrap(), "The harbour, drawn by hand.");
}

#[test]
fn an_archive_inside_the_project_leaves_itself_out() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(dir.path());
    let archive = root.join("research/Harbour.longhand");
    write(&root, &archive, ArchiveOptions::default()).unwrap();
    // Again, over the first: neither the old archive nor the new one's
    // temporary file goes in.
    write(&root, &archive, ArchiveOptions::default()).unwrap();
    let names = names(&archive);
    assert!(!names.iter().any(|n| n.ends_with(".longhand") || n.ends_with(".tmp")), "{names:?}");
    assert!(names.contains(&"Harbour/research/map.txt".to_owned()));
    let research: Vec<_> = fs::read_dir(root.join("research")).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(research.len(), 2, "{research:?}");
}

#[test]
fn a_relative_project_path_still_names_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(dir.path());
    let archive = dir.path().join("a.longhand");
    write(&root.join("research/.."), &archive, ArchiveOptions::default()).unwrap();
    assert!(names(&archive).iter().all(|n| n.starts_with("Harbour/")));
}

#[test]
fn only_projects_are_archived() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("loose")).unwrap();
    let err = write(&dir.path().join("loose"), &dir.path().join("x.longhand"), ArchiveOptions::default()).unwrap_err();
    assert!(matches!(err, Error::NotAProject(_)), "{err}");
    assert!(!dir.path().join("x.longhand").exists());
}

#[cfg(unix)]
#[test]
fn links_are_skipped_and_reported() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(dir.path());
    fs::write(dir.path().join("secret.txt"), "outside").unwrap();
    std::os::unix::fs::symlink(dir.path().join("secret.txt"), root.join("research/secret.txt")).unwrap();
    std::os::unix::fs::symlink(dir.path(), root.join("notes/everything")).unwrap();
    let archive = dir.path().join("Harbour.longhand");
    let summary = write(&root, &archive, ArchiveOptions::default()).unwrap();
    assert_eq!(summary.skipped, ["notes/everything", "research/secret.txt"]);
    let names = names(&archive);
    assert!(!names.iter().any(|n| n.contains("secret") || n.contains("everything")), "{names:?}");
}

#[test]
fn modification_times_and_permissions_survive() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(dir.path());
    let at: jiff::Timestamp = "2020-05-06T07:08:09Z".parse().unwrap();
    let map = fs::File::options().write(true).open(root.join("research/map.txt")).unwrap();
    map.set_modified(SystemTime::try_from(at).unwrap()).unwrap();
    drop(map);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::write(root.join("research/tool.sh"), "#!/bin/sh\n").unwrap();
        fs::set_permissions(root.join("research/tool.sh"), fs::Permissions::from_mode(0o755)).unwrap();
    }

    let archive = dir.path().join("Harbour.longhand");
    write(&root, &archive, ArchiveOptions::default()).unwrap();
    let mut zip = ZipArchive::new(fs::File::open(&archive).unwrap()).unwrap();
    let entry = zip.by_name("Harbour/research/map.txt").unwrap();
    let dos = entry.last_modified().unwrap();
    let local = jiff::tz::TimeZone::system().to_datetime(at);
    assert_eq!((dos.year(), dos.month(), dos.day()), (2020, 5, local.day().unsigned_abs()));
    drop(entry);

    let dest = dir.path().join("Copy");
    unpack(&archive, &dest).unwrap();
    let modified = fs::metadata(dest.join("research/map.txt")).unwrap().modified().unwrap();
    assert_eq!(jiff::Timestamp::try_from(modified).unwrap(), at);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = fs::metadata(dest.join("research/tool.sh")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
    }
}

#[test]
fn dos_times_are_read_as_local_time_without_the_extended_field() {
    let at = DateTime::from_date_and_time(2021, 3, 4, 5, 6, 8).unwrap();
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("Harbour/longhand.toml", SimpleFileOptions::default().last_modified_time(at)).unwrap();
    zip.write_all(b"x").unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    let mut zip = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let entry = zip.by_index(0).unwrap();
    let modified = jiff::Timestamp::try_from(modified_time(&entry).unwrap()).unwrap();
    let local = jiff::tz::TimeZone::system().to_datetime(modified);
    assert_eq!(local.to_string(), "2021-03-04T05:06:08");
}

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
                zip.write_all(b"format = 1\nid = \"6f1c1a8e-2b7d-4a3c-9e5f-0123456789ab\"\ntitle = \"Harbour\"\n")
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
    let archive = inner.join("bad.longhand");
    craft(&archive, entries);
    let dest = inner.join("Harbour");
    let err = unpack(&archive, &dest).expect_err("refused");
    assert!(!dest.exists(), "nothing unpacked");
    assert_eq!(tree(dir.path()), ["in/deeper/bad.longhand"], "nothing written anywhere");
    err.to_string()
}

const MANIFEST: (&str, Kind) = ("Harbour/longhand.toml", Kind::File);

#[test]
fn a_well_formed_crafted_archive_unpacks() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("Harbour.longhand");
    craft(&archive, &[("Harbour/", Kind::Dir), MANIFEST, ("Harbour/notes/a.md", Kind::File)]);
    let dest = dir.path().join("Harbour");
    unpack(&archive, &dest).unwrap();
    assert!(dest.join("notes/a.md").is_file());
    assert_eq!(history(&dest), ["Unpacked from Harbour.longhand"]);
}

#[test]
fn git_hooks_are_never_unpacked() {
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("Harbour.longhand");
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

    let archive = dir.path().join("Harbour.longhand");
    write(&root, &archive, ArchiveOptions { include_history: true }).unwrap();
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
    let archive = dir.path().join("Harbour.longhand");
    craft(&archive, &[MANIFEST, ("Harbour/.git", Kind::File), ("Harbour/.GIT/hooks/pre-commit", Kind::File)]);
    let dest = dir.path().join("Harbour");
    unpack(&archive, &dest).unwrap();
    assert!(dest.join(".git").is_dir(), "a repository of its own");
    assert_eq!(history(&dest), ["Unpacked from Harbour.longhand"]);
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
    let archive = dir.path().join("bad.longhand");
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
    let archive = dir.path().join("Harbour.longhand");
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
    let archive = dir.path().join("Harbour.longhand");
    assert_eq!(default_destination(&archive), dir.path().join("Harbour"));
    fs::create_dir_all(dir.path().join("Harbour")).unwrap();
    assert_eq!(default_destination(&archive), dir.path().join("Harbour (2)"));
    fs::write(dir.path().join("Harbour (2)"), "a file counts too").unwrap();
    fs::create_dir_all(dir.path().join("Harbour (3)")).unwrap();
    assert_eq!(default_destination(&archive), dir.path().join("Harbour (4)"));
    assert_eq!(default_destination(Path::new("Book.longhand")), PathBuf::from("Book"));
}
