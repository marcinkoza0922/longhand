//! Tests for the `.longhand.zip` project archive: packing, and unpacking safely.
//! This file holds the shared helpers; the tests are in `packing` and `unpacking`.
use std::fs;
use std::path::{Path, PathBuf};

use super::*;
use crate::Project;
use crate::vcs::Author;

mod packing;
mod unpacking;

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
    zip.file_names().map(|n| n.unwrap().into_owned()).collect()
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
fn portable_links_preserve_ids_and_exclude_media_from_history() {
    use crate::items::records::{Index, Storage};
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Novel");
    let mut project = Project::create(&root, "Novel").unwrap();
    project.enable_item_links().unwrap();
    let file = dir.path().join("source.ogg");
    fs::write(&file, [0, 1, 2]).unwrap();
    let path = crate::items::ItemPath::parse("research/audio.ogg").unwrap();
    let mut index = Index::read(&root).unwrap();
    let id = index.identify(&root, &path, Some(Storage::Linked)).unwrap();
    let page = project.create_research_page(None, "Page", None).unwrap();
    let bookmark = concat!(
        "```longhand-web-v1\r\n",
        r#"{"url":"HTTPS://example.test/port","extra":12345678901234567890}"#, "\r\n",
        r#"{"id":"3dc30c85-d183-4a70-b778-4d8a877c99c6","text":"Tide","url":"https://example.test/old"}"#,
        "\r\n```\r\nObservation\r\n"
    );
    fs::write(project.note_file(&page), bookmark).unwrap();
    project.refresh();
    project.attach_files(&page, &[path]).unwrap();
    commit(&root, "Attached recording");
    let record = format!("item-links/{id}.toml");
    let linked = fs::read_to_string(root.join(&record)).unwrap();
    for include_history in [false, true] {
        for include_linked in [false, true] {
            let dest = dir.path().join(format!("copy-{include_history}-{include_linked}"));
            let archive = dest.with_extension("zip");
            let mut packaged = std::collections::BTreeMap::new();
            if include_linked {
                packaged.insert(record.clone(), (linked.replace("linked", "local"), file.clone()));
            }
            let options = ArchiveOptions { include_history, include_linked };
            write_prepared(&root, &archive, &dest.with_extension("tmp"), "Novel", options, packaged, fs::File::sync_all).unwrap();
            unpack(&archive, &dest).unwrap();
            let reopened = Project::open(&dest).unwrap();
            let restored = reopened.note(&page).unwrap();
            assert_eq!(restored.to_text(), bookmark);
            assert_eq!(restored.prose(), "Observation\r\n");
            assert_eq!(restored.bookmark().unwrap().excerpts().first().unwrap().id, "3dc30c85-d183-4a70-b778-4d8a877c99c6");
            assert_eq!(reopened.attachments(&page).unwrap(), [id]);
            let index = Index::read(&dest).unwrap();
            let storage = if include_linked { Storage::Local } else { Storage::Linked };
            assert_eq!(index.record(id).unwrap().storage, Some(storage));
            assert_eq!(dest.join("research/audio.ogg").is_file(), include_linked);
            let head = crate::vcs::history::head_id(&dest).unwrap();
            assert_eq!(crate::vcs::history::file_at(&dest, &head, &page.to_project()).unwrap().unwrap(), bookmark.as_bytes());
            assert!(crate::vcs::history::file_at(&dest, &head, "research/audio.ogg").unwrap().is_none());
        }
    }
    assert_eq!(fs::read_to_string(root.join(record)).unwrap(), linked);
}
