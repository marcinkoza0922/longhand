//! Packing tests for the `.longhand.zip` archive: round trips with and without
//! history, what is left out, and the file metadata that survives.
use std::io::{Cursor, Write as _};

use zip::write::SimpleFileOptions;

use super::*;

#[test]
fn ignored_files_travel_in_both_archive_modes() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(dir.path());
    fs::write(root.join(".gitignore"), "research/map.txt\nprivate.txt\n").unwrap();
    fs::write(root.join("private.txt"), "Draft notes").unwrap();
    fs::create_dir(root.join("Recovered-abc")).unwrap();
    fs::write(root.join("Recovered-abc/arrival.html"), "Recovered edits").unwrap();
    for include_history in [false, true] {
        let archive = dir.path().join("out/Harbour.longhand.zip");
        write(&root, &archive, ArchiveOptions { include_history, ..Default::default() }).unwrap();
        let files = names(&archive);
        assert!(files.contains(&"Harbour/research/map.txt".to_owned()));
        assert!(files.contains(&"Harbour/private.txt".to_owned()));
        assert!(files.contains(&"Harbour/Recovered-abc/arrival.html".to_owned()));
        assert!(!files.iter().any(|path| path.starts_with("Harbour/exports/")));
    }
}

#[test]
fn the_archive_and_project_can_share_a_directory() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Draft 1.2.longhand");
    let project = Project::create(&root, "Draft 1.2").unwrap();
    let archive = archive_path(root.clone());
    assert_eq!(archive, dir.path().join("Draft 1.2.longhand.zip"));
    assert_eq!(archive_path(archive.clone()), archive);
    assert_eq!(archive_path(dir.path().join("Draft 1.2.zip")), archive);
    assert_eq!(archive_path(dir.path().join("Draft 1.2")), archive);
    write(&root, &archive, ArchiveOptions::default()).unwrap();
    assert!(is_archive(&archive));
    assert!(names(&archive).contains(&"Draft 1.2.longhand/longhand.toml".to_owned()));
    let dest = default_destination(&archive);
    assert_eq!(dest, dir.path().join("Draft 1.2 (2).longhand"));
    let copy = Project::open(unpack(&archive, &dest).unwrap()).unwrap();
    assert_eq!(copy.title(), "Draft 1.2");
    assert_eq!(project.manifest.id, copy.manifest.id);
}

#[test]
fn a_full_disk_at_sync_leaves_the_previous_archive_intact() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(dir.path());
    let dest = dir.path().join("out/Novel.longhand.zip");
    write(&root, &dest, ArchiveOptions::default()).unwrap();
    let previous = fs::read(&dest).unwrap();
    fs::write(root.join("research/new"), "Another file").unwrap();
    let result = write_with_sync(&root, &dest, ArchiveOptions::default(), |_| {
        Err(io::ErrorKind::StorageFull.into())
    });
    assert!(matches!(result, Err(Error::Io { source, .. }) if source.kind() == io::ErrorKind::StorageFull));
    assert_eq!(fs::read(&dest).unwrap(), previous);
    assert_eq!(fs::read_dir(dest.parent().unwrap()).unwrap().count(), 1);
}

#[test]
fn round_trip_without_history() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(dir.path());
    let archive = dir.path().join("out/Harbour.longhand.zip");
    let summary = write(&root, &archive, ArchiveOptions::default()).unwrap();

    let names = names(&archive);
    assert!(names.iter().all(|n| n.starts_with("Harbour/")), "{names:?}");
    assert!(names.contains(&"Harbour/longhand.toml".to_owned()));
    assert!(names.contains(&"Harbour/research/map.txt".to_owned()));
    assert!(names.contains(&"Harbour/codex/events/".to_owned()), "empty folders are kept");
    assert!(!names.iter().any(|n| n.starts_with("Harbour/.git/") || n == "Harbour/.git/"), "{names:?}");
    assert!(!names.iter().any(|n| n.starts_with("Harbour/exports")), "{names:?}");
    assert_eq!(summary.files, names.iter().filter(|n| !n.ends_with('/')).count());
    assert_eq!(summary.bytes, fs::metadata(&archive).unwrap().len());
    assert!(summary.skipped.is_empty());
    let leftovers: Vec<_> = fs::read_dir(dir.path().join("out")).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(leftovers, ["Harbour.longhand.zip"], "no temporary file left behind");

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
    assert!(dest.join("codex/events").is_dir());
    assert!(!dest.join("exports").exists());
    assert!(fs::read_to_string(dest.join(".gitignore")).unwrap().lines().any(|l| l == "exports/"));

    // A new history, of one commit, holding every file.
    assert_eq!(history(&dest), ["Unpacked from Harbour.longhand.zip"]);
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

    let archive = dir.path().join("Harbour.longhand.zip");
    write(&root, &archive, ArchiveOptions { include_history: true, include_linked: false }).unwrap();
    let names = names(&archive);
    assert!(names.contains(&"Harbour/.git/HEAD".to_owned()), "{names:?}");
    assert!(!names.iter().any(|n| n.starts_with("Harbour/exports")));

    let dest = dir.path().join("Copy");
    unpack(&archive, &dest).unwrap();
    assert_eq!(history(&dest), before, "the history as it was, with no commit added");
    assert_eq!(fs::read_to_string(dest.join("research/map.txt")).unwrap(), "The harbour, drawn by hand.");
}

#[test]
fn round_trip_preserves_review_records_and_decisions() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Harbour");
    let mut original = crate::sample::create(&root).unwrap();
    let id = crate::Slug::new("the-red-ink").unwrap();
    original.set_issue_status(&id, crate::issue::IssueStatus::Dismissed, Some("Intentional")).unwrap();
    let entry = original.entities().next().unwrap().0.clone();
    original.comment(&crate::review::Target::Entry(entry.clone()), "human", "Check this").unwrap();
    let suggestion = original.open_record_suggestions().0.first().unwrap().id.clone();
    original.reject_record_suggestion(&suggestion).unwrap();
    let archive = dir.path().join("Harbour.longhand.zip");
    write(&root, &archive, ArchiveOptions { include_history: true, include_linked: false }).unwrap();
    let copy = unpack(&archive, &dir.path().join("copy")).unwrap();
    let reopened = Project::open(copy).unwrap();
    assert_eq!(reopened.open_record_suggestions(), original.open_record_suggestions());
    assert_eq!(reopened.record_suggestions(), original.record_suggestions());
    assert_eq!(reopened.entry_annotations(&entry), original.entry_annotations(&entry));
    for issue in original.issues() {
        assert_eq!(reopened.issue(&issue.issue().id).unwrap().issue(), issue.issue());
    }
    for document in original.structure.documents() {
        assert_eq!(original.annotations(document), reopened.annotations(document));
    }
}

#[test]
fn an_archive_inside_the_project_leaves_itself_out() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(dir.path());
    let archive = root.join("research/Harbour.longhand.zip");
    write(&root, &archive, ArchiveOptions::default()).unwrap();
    // Again, over the first: neither the old archive nor the new one's
    // temporary file goes in.
    write(&root, &archive, ArchiveOptions::default()).unwrap();
    let names = names(&archive);
    assert!(!names.iter().any(|n| n.ends_with(".longhand.zip") || n.ends_with(".tmp")), "{names:?}");
    assert!(names.contains(&"Harbour/research/map.txt".to_owned()));
    let research: Vec<_> = fs::read_dir(root.join("research")).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(research.len(), 2, "{research:?}");
}

#[test]
fn a_relative_project_path_still_names_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(dir.path());
    let archive = dir.path().join("a.longhand.zip");
    write(&root.join("research/.."), &archive, ArchiveOptions::default()).unwrap();
    assert!(names(&archive).iter().all(|n| n.starts_with("Harbour/")));
}

#[test]
fn only_projects_are_archived() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("loose")).unwrap();
    let err = write(&dir.path().join("loose"), &dir.path().join("x.longhand.zip"), ArchiveOptions::default()).unwrap_err();
    assert!(matches!(err, Error::NotAProject(_)), "{err}");
    assert!(!dir.path().join("x.longhand.zip").exists());
}

#[cfg(unix)]
#[test]
fn links_are_skipped_and_reported() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(dir.path());
    fs::write(dir.path().join("secret.txt"), "outside").unwrap();
    std::os::unix::fs::symlink(dir.path().join("secret.txt"), root.join("research/secret.txt")).unwrap();
    std::os::unix::fs::symlink(dir.path(), root.join("notes/everything")).unwrap();
    let archive = dir.path().join("Harbour.longhand.zip");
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

    let archive = dir.path().join("Harbour.longhand.zip");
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

#[test]
fn a_repository_inside_the_project_is_packed_without_its_git_folder() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(dir.path());
    let clone = root.join("research/harbours");
    fs::create_dir_all(clone.join(".git")).unwrap();
    fs::write(clone.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(clone.join("tides.md"), "High at noon.").unwrap();
    commit(&root, "Drew a map");

    for include_history in [false, true] {
        let archive = dir.path().join("Harbour.longhand.zip");
        let summary = write(&root, &archive, ArchiveOptions { include_history, include_linked: false }).unwrap();
        assert_eq!(summary.skipped, ["research/harbours/.git"]);
        let names = names(&archive);
        assert!(names.contains(&"Harbour/research/harbours/tides.md".to_owned()), "{names:?}");
        assert!(!names.iter().any(|n| n.starts_with("Harbour/research/harbours/.git")), "{names:?}");
        assert_eq!(names.contains(&"Harbour/.git/HEAD".to_owned()), include_history);
        let dest = dir.path().join(format!("Copy {include_history}"));
        unpack(&archive, &dest).unwrap();
        assert!(dest.join("research/harbours/tides.md").is_file());
    }
}

#[test]
fn folder_icons_stay_local_even_in_older_projects() {
    let dir = tempfile::tempdir().unwrap();
    let root = project(dir.path());
    fs::write(root.join(".gitignore"), "exports/\n").unwrap();
    fs::write(root.join("research/.directory"), crate::folder_icon::KDE).unwrap();
    commit(&root, "Before icons");
    let before = history(&root);

    fs::write(root.join(".directory"), crate::folder_icon::KDE).unwrap();
    fs::write(root.join("desktop.ini"), crate::folder_icon::windows_ini()).unwrap();
    fs::write(root.join(".longhand-folder.ico"), b"icon").unwrap();
    #[cfg(unix)]
    fs::write(root.join("Icon\r"), b"").unwrap();
    commit(&root, "After icons");
    assert_eq!(history(&root), before);

    let archive = dir.path().join("test.longhand.zip");
    write(&root, &archive, ArchiveOptions::default()).unwrap();
    let entries = names(&archive);
    for name in [".directory", "desktop.ini", ".longhand-folder.ico", "Icon\r"] {
        assert!(!entries.contains(&format!("Harbour/{name}")));
    }
    assert!(entries.contains(&"Harbour/research/.directory".to_owned()));

    fs::write(root.join(".directory"), "[Desktop Entry]\nIcon=custom\n").unwrap();
    write(&root, &archive, ArchiveOptions::default()).unwrap();
    assert!(names(&archive).contains(&"Harbour/.directory".to_owned()));
}
