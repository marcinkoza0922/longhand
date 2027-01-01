//! Draft recovery across a long history, moves, omissions and archives.

use super::*;
use crate::Project;
use crate::annotation::{AUTHOR_HUMAN, Annotation, Kind};
use crate::export::archive::{self, ArchiveOptions};
use crate::vcs::remote;

fn setup() -> (tempfile::TempDir, Project, Vcs) {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let vcs = Vcs::open_or_init(project.root()).unwrap();
    (dir, project, vcs)
}

fn save(vcs: &mut Vcs, name: &str, limits: &Versioning) -> Snapshot {
    let author = vcs.author("A");
    let (draft, _) = vcs.prepare_snapshot(name, &author, limits).unwrap();
    vcs.record_snapshot(&draft, &author, limits).unwrap();
    draft
}

#[test]
fn names_outlive_the_log_and_the_copy_has_its_own_identity_and_history() {
    let (dir, mut project, mut vcs) = setup();
    let scene = project.structure.documents().next().unwrap().clone();
    let prose = "The harbour was quiet.";
    project.save_document_prose(&scene, prose).unwrap();
    let mut annotations = project.annotations(&scene);
    let comment = Annotation { body: "Why?".into(), ..Annotation::new(Kind::Comment, AUTHOR_HUMAN) };
    let id = annotations.add(comment, Some(4..11), prose);
    project.set_annotations(&scene, annotations).unwrap();
    let limits = Versioning::default();
    let first = save(&mut vcs, "April", &limits);
    let second = save(&mut vcs, "For Jo", &limits);
    assert_ne!(first.id, second.id);
    assert_eq!(first.commit, second.commit);
    assert!(history::file_at(project.root(), &first.commit, CATALOGUE).unwrap().is_none());
    assert!(compare(project.root(), &first).unwrap().other.is_empty());
    project.save_document_prose(&scene, "New draft").unwrap();
    project.set_annotations(&scene, Default::default()).unwrap();
    let author = vcs.author("A");
    vcs.commit_all(None, &author, &limits).unwrap();
    // Make 1,001 real commits without 1,001 walks through the work tree.
    let repo = gix::open(project.root()).unwrap();
    let mut head = repo.head_id().unwrap().detach();
    let files = history::files_of(&repo, head).unwrap();
    for n in 0..1001 {
        head = crate::vcs::tree::write_commit(&repo, &files, &n.to_string(), &author, &author, Some(head)).unwrap();
    }
    let log = history::log(project.root(), None, 1000).unwrap();
    assert!(log.truncated && log.commits.iter().all(|c| c.id != first.commit));
    assert_eq!(list(project.root()).unwrap(), [(second.clone(), true), (first, true)]);
    if remote::git_available() {
        remote::set_remote_url(project.root(), Some("example.invalid:novel")).unwrap();
    }
    let copy = open_copy(project.root(), &second, &dir.path().join("earlier")).unwrap();
    assert_ne!(copy.manifest.id, project.manifest.id);
    assert_eq!(copy.document(&scene).unwrap().prose(), prose);
    assert_eq!(copy.annotations(&scene).range(&id), Some(4..11));
    assert_eq!(copy.annotations(&scene).get(&id).unwrap().body, "Why?");
    assert_eq!(remote::remote_url(copy.root()).unwrap(), None);
    assert_eq!(history::log(copy.root(), None, 10).unwrap().commits.len(), 1);
    assert!(list(copy.root()).unwrap().is_empty());
    assert_eq!(history::head_id(project.root()).unwrap(), head.to_string());
    assert_eq!(Project::open(project.root()).unwrap().document(&scene).unwrap().prose(), "New draft");
}

#[test]
fn groups_in_reading_order_without_marking_every_scene_after_an_insertion_as_moved() {
    let (_dir, mut project, mut vcs) = setup();
    let one = project.structure.sections[0].id.clone();
    let two = project.create_chapter("South").unwrap();
    let moved = project.append_document(&one, "Arrival").unwrap();
    let changed = project.append_document(&one, "Market").unwrap();
    let removed = project.append_document(&one, "Rain").unwrap();
    let still = project.append_document(&two, "River").unwrap();
    project.save_document_prose(&moved, "Early").unwrap();
    let draft = save(&mut vcs, "First", &Versioning::default());
    project.place_document(&moved, Some((&two, 0))).unwrap();
    project.save_document_prose(&moved, "Late").unwrap();
    project.delete_document(&removed).unwrap();
    project.save_document_prose(&changed, "Empty stalls").unwrap();
    let z = project.insert_document_at(&one, 0, "Zed").unwrap();
    let a = project.append_document(&two, "After").unwrap();
    fs::write(project.root().join("notes/other.md"), "a note").unwrap();
    let head = history::head_id(project.root());
    let result = compare(project.root(), &draft).unwrap();
    assert_eq!(history::head_id(project.root()), head);
    assert_eq!(result.added.iter().map(|s| &s.id).collect::<Vec<_>>(), [&z, &a]);
    assert_eq!(result.moved.len(), 1, "not {still}");
    assert_eq!(result.moved[0].id, moved);
    assert!(!result.moved[0].diff.is_empty());
    assert_eq!(result.changed[0].id, changed);
    assert_eq!(result.removed[0].id, removed);
    assert!(result.other.iter().any(|f| f.path == "notes/other.md"));
    assert!(uncommitted(project.root(), &head.unwrap()).unwrap().contains(&"notes/other.md".to_owned()));
}

#[test]
fn archives_keep_names_but_need_history_to_recover_them() {
    let (dir, project, mut vcs) = setup();
    let root = project.root();
    fs::create_dir_all(root.join("research/private")).unwrap();
    fs::write(root.join("research/private/page"), "secret").unwrap();
    fs::write(root.join("research/map.png"), vec![0; 5000]).unwrap();
    fs::write(root.join(".gitignore"), "research/private/\n").unwrap();
    let draft = save(&mut vcs, "For Jo", &Versioning { max_file_mb: 0.003, ..Default::default() });
    assert_eq!(draft.held_back, ["research/map.png"]);
    assert_eq!(draft.ignored, ["research/private/page"]);
    for include_history in [true, false] {
        let archive = dir.path().join("novel.longhand.zip");
        archive::write(root, &archive, ArchiveOptions { include_history, include_linked: false }).unwrap();
        let folder = archive::unpack(&archive, &dir.path().join(include_history.to_string())).unwrap();
        assert!(folder.join("research/map.png").exists());
        assert_eq!(list(&folder).unwrap(), [(draft.clone(), include_history)]);
        let dest = dir.path().join(format!("copy-{include_history}"));
        assert_eq!(open_copy(&folder, &draft, &dest).is_ok(), include_history);
        assert_eq!(dest.exists(), include_history);
        assert!(!dest.join("research/map.png").exists());
    }
}

#[test]
fn refuses_existing_nested_or_invalid_copies_and_keeps_the_source() {
    let (dir, project, mut vcs) = setup();
    let root = project.root();
    let draft = save(&mut vcs, "First", &Versioning::default());
    let existing = dir.path().join("existing");
    fs::create_dir(&existing).unwrap();
    fs::write(existing.join("file"), "keep").unwrap();
    assert!(open_copy(root, &draft, &existing).is_err());
    assert_eq!(fs::read_to_string(existing.join("file")).unwrap(), "keep");
    assert!(open_copy(root, &draft, &root.join("inside")).is_err());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(root, dir.path().join("link")).unwrap();
        assert!(open_copy(root, &draft, &dir.path().join("link/inside")).is_err());
    }
    let id = project.structure.documents().next().unwrap();
    fs::remove_file(project.document_path(id)).unwrap();
    let broken = save(&mut vcs, "Missing scene", &Versioning::default());
    let dest = dir.path().join("invalid");
    assert!(open_copy(root, &broken, &dest).is_err());
    assert!(!dest.exists());
}

#[test]
fn a_bad_catalogue_or_failed_commit_never_silently_publishes_a_name() {
    let (_dir, project, mut vcs) = setup();
    let author = vcs.author("A");
    let path = project.root().join(CATALOGUE);
    let limits = Versioning::default();
    let (draft, _) = vcs.prepare_snapshot("Later", &author, &limits).unwrap();
    fs::write(project.root().join(".gitignore"), CATALOGUE).unwrap();
    assert!(vcs.record_snapshot(&draft, &author, &limits).is_err());
    assert!(!path.exists());
    fs::write(&path, "broken").unwrap();
    assert!(vcs.prepare_snapshot("Next", &author, &limits).is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), "broken");
}

#[test]
fn publishing_after_an_export_keeps_the_original_revision_and_later_edits() {
    let (_dir, mut project, mut vcs) = setup();
    let author = vcs.author("A");
    let limits = Versioning::default();
    let scene = project.structure.documents().next().unwrap().clone();
    project.save_document_prose(&scene, "For Jo").unwrap();
    let (mut export, _) = vcs.prepare_snapshot("For Jo", &author, &limits).unwrap();
    project.save_document_prose(&scene, "Next draft").unwrap();
    let later = save(&mut vcs, "Second", &limits);
    // Make preparation order distinct even when both snapshots take less than a second.
    export.time = later.time - 1;
    project.save_document_prose(&scene, "Still writing").unwrap();
    vcs.record_snapshot(&export, &author, &limits).unwrap();
    let root = project.root();
    let head = history::head_id(root).unwrap();
    let path = "manuscript/scenes/untitled-scene.html";
    let contains = |id: &str, prose: &str| {
        let bytes = history::file_at(root, id, path).unwrap().unwrap();
        String::from_utf8(bytes).unwrap().contains(prose)
    };
    assert!(contains(&export.commit, "For Jo"));
    assert!(contains(&head, "Next draft"));
    assert_eq!(project.document(&scene).unwrap().prose(), "Still writing");
    assert_eq!(list(root).unwrap(), [(later, true), (export, true)]);
}

#[test]
fn a_locked_branch_does_not_leave_a_phantom_snapshot() {
    let (_dir, project, mut vcs) = setup();
    let root = project.root();
    let author = vcs.author("A");
    let limits = Versioning::default();
    let first = save(&mut vcs, "First", &limits);
    let (draft, _) = vcs.prepare_snapshot("Later", &author, &limits).unwrap();
    let head = fs::read_to_string(root.join(".git/HEAD")).unwrap();
    let branch = head.trim().strip_prefix("ref: ").unwrap();
    fs::write(root.join(format!(".git/{branch}.lock")), "").unwrap();
    assert!(vcs.record_snapshot(&draft, &author, &limits).is_err());
    assert_eq!(list(root).unwrap(), [(first, true)]);
}
