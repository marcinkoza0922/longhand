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
