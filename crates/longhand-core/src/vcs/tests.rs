//! Committing real project folders and checking the result with the git
//! command line.

use super::*;
use super::tree::tree_files;
use crate::scene::SCENES_DIR;
use crate::structure::STRUCTURE_FILE;

fn author() -> Author {
    Author { name: "Test Writer".into(), email: "writer@example.com".into() }
}

fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new("git").arg("-C").arg(root).args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn head_files(root: &Path) -> Vec<String> {
    let repo = gix::open(root).unwrap();
    let tree = repo.head_tree_id().unwrap().detach();
    tree_files(&repo, tree).unwrap().into_keys().collect()
}

fn setup() -> (tempfile::TempDir, PathBuf, Vcs) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    fs::create_dir_all(root.join(SCENES_DIR)).unwrap();
    fs::write(root.join(SCENES_DIR).join("dockside.html"), "The ship came in.").unwrap();
    let vcs = Vcs::open_or_init(&root).unwrap();
    (dir, root, vcs)
}

#[test]
fn reused_reference_paths_and_new_covers_enter_history() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = crate::Project::create(dir.path().join("Novel"), "Novel").unwrap();
    let root = project.root();
    let page = "notes/Source [1].txt";
    let cover = "research/cover.jpg";
    fs::write(root.join(page), [0, 1]).unwrap();
    fs::write(root.join(cover), [0, 1]).unwrap();
    project.enable_item_links().unwrap();
    let root = project.root();
    let index = crate::items::records::Index::read(root).unwrap();
    let item = crate::items::ItemPath::parse(page).unwrap();
    let id = index.find(&item).unwrap();
    let moved = root.join("notes/Moved.txt");
    fs::rename(root.join(page), &moved).unwrap();
    project.locate_item(id, &moved).unwrap();
    fs::write(root.join(page), "A new page").unwrap();
    let manifest = root.join(crate::manifest::MANIFEST_FILE);
    let mut doc = fs::read_to_string(&manifest).unwrap().parse::<toml_edit::DocumentMut>().unwrap();
    doc["export"]["cover"] = toml_edit::value(cover);
    fs::write(manifest, doc.to_string()).unwrap();
    let mut vcs = Vcs::open_or_init(root).unwrap();
    vcs.commit_all(None, &author(), &Versioning::default()).unwrap();
    let files = head_files(root);
    assert!(files.iter().any(|path| path == page));
    assert!(files.iter().any(|path| path == cover));
    assert!(!files.iter().any(|path| path == "notes/Moved.txt"));
    assert!(git(root, &["check-ignore", "notes/Moved.txt"]).is_some());
    assert!(git(root, &["check-ignore", page, cover]).is_none());
    assert_eq!(vcs.commit_all(None, &author(), &Versioning::default()).unwrap(), CommitOutcome::default());
}

#[test]
fn first_commit_then_nothing_to_do() {
    let (_dir, root, mut vcs) = setup();
    let limits = Versioning::default();
    let first = vcs.commit_all(None, &author(), &limits).unwrap();
    assert!(first.commit.is_some());
    assert_eq!(first.summary.as_deref(), Some("Created project"));
    assert_eq!(head_files(&root), vec![".gitignore", "manuscript/scenes/dockside.html"]);

    let again = vcs.commit_all(None, &author(), &limits).unwrap();
    assert_eq!(again, CommitOutcome::default());
}

#[test]
fn readable_summaries() {
    let (_dir, root, mut vcs) = setup();
    let limits = Versioning::default();
    vcs.commit_all(None, &author(), &limits).unwrap();

    let scenes = root.join(SCENES_DIR);
    for id in ["a", "b", "c", "d"] {
        fs::write(scenes.join(format!("{id}.html")), id).unwrap();
    }
    let out = vcs.commit_all(None, &author(), &limits).unwrap();
    assert_eq!(out.summary.as_deref(), Some("Added 4 scenes: a, b, c and 1 more"));

    fs::write(scenes.join("a.html"), "changed").unwrap();
    fs::remove_file(scenes.join("b.html")).unwrap();
    fs::write(root.join(STRUCTURE_FILE), "").unwrap();
    let out = vcs.commit_all(Some("  "), &author(), &limits).unwrap();
    assert_eq!(out.summary.as_deref(), Some("Edited scene a; deleted scene b; reorganized the manuscript"));

    fs::write(scenes.join("c.html"), "changed").unwrap();
    let out = vcs.commit_all(Some("Before the big rewrite"), &author(), &limits).unwrap();
    assert_eq!(out.summary.as_deref(), Some("Before the big rewrite"));

    fs::create_dir_all(root.join("stats")).unwrap();
    fs::write(root.join(crate::stats::SESSIONS_FILE), "{}\n").unwrap();
    let out = vcs.commit_all(None, &author(), &limits).unwrap();
    assert_eq!(out.summary.as_deref(), Some("Recorded writing sessions"));
    fs::write(scenes.join("c.html"), "changed again").unwrap();
    fs::write(root.join(crate::stats::SESSIONS_FILE), "{}\n{}\n").unwrap();
    let out = vcs.commit_all(None, &author(), &limits).unwrap();
    assert_eq!(out.summary.as_deref(), Some("Edited scene c; recorded writing sessions"));
}

#[test]
fn respects_gitignore_and_skips_temp_files() {
    let (_dir, root, mut vcs) = setup();
    fs::write(root.join(SCENES_DIR).join(".dockside.html.123.tmp"), "partial").unwrap();
    fs::create_dir_all(root.join("research/private")).unwrap();
    fs::write(root.join("research/private/x.txt"), "x").unwrap();
    fs::write(root.join(".gitignore"), format!("{DEFAULT_GITIGNORE}research/private/\n")).unwrap();
    vcs.commit_all(None, &author(), &Versioning::default()).unwrap();
    assert_eq!(head_files(&root), vec![".gitignore", "manuscript/scenes/dockside.html"]);
}

#[test]
fn ignore_file_leaves_out_only_that_file() {
    let (_dir, root, mut vcs) = setup();
    fs::create_dir_all(root.join("research")).unwrap();
    for name in ["photo [1].tif", "photo 1.tif", "scan*.tif", "scan2.tif", "!odd.tif"] {
        fs::write(root.join("research").join(name), name).unwrap();
    }
    for name in ["photo [1].tif", "scan*.tif", "!odd.tif"] {
        assert!(ignore_file(&root, &format!("research/{name}")).unwrap());
    }
    vcs.commit_all(None, &author(), &Versioning::default()).unwrap();
    let research: Vec<_> = head_files(&root).into_iter().filter(|f| f.starts_with("research/")).collect();
    assert_eq!(research, ["research/photo 1.tif", "research/scan2.tif"]);
}

#[test]
fn holds_back_large_files_until_allowed() {
    let (_dir, root, mut vcs) = setup();
    fs::create_dir_all(root.join("research")).unwrap();
    // 0.01 MB is ~10 KB.
    let mut limits = Versioning { max_file_mb: 0.01, max_binaries_mb: 0.015, ..Versioning::default() };
    fs::write(root.join("research/big.txt"), "x".repeat(20_000)).unwrap();
    let mut image = vec![0u8; 6_000];
    fs::write(root.join("research/a.png"), &image).unwrap();
    image.push(1);
    fs::write(root.join("research/b.png"), &image).unwrap();
    image.push(1);
    fs::write(root.join("research/c.png"), &image).unwrap();

    let out = vcs.commit_all(None, &author(), &limits).unwrap();
    let held: Vec<_> = out.held_back.iter().map(|h| (h.path.as_str(), h.reason)).collect();
    assert_eq!(
        held,
        vec![
            ("research/big.txt", HoldReason::FileTooLarge),
            ("research/c.png", HoldReason::BinariesTooLarge),
        ]
    );
    let files = head_files(&root);
    assert!(files.contains(&"research/a.png".to_string()));
    assert!(files.contains(&"research/b.png".to_string()));

    limits.allow_large.push("research/big.txt".into());
    let out = vcs.commit_all(None, &author(), &limits).unwrap();
    assert_eq!(out.held_back.len(), 1);
    assert!(head_files(&root).contains(&"research/big.txt".to_string()));

    // Once committed, a file is never held back again, even if it grows.
    limits.allow_large.clear();
    fs::write(root.join("research/big.txt"), "y".repeat(30_000)).unwrap();
    let out = vcs.commit_all(None, &author(), &limits).unwrap();
    assert_eq!(out.summary.as_deref(), Some("Updated 1 other file"));
}

#[test]
fn git_cli_sees_a_clean_tree() {
    let (_dir, root, mut vcs) = setup();
    vcs.commit_all(None, &author(), &Versioning::default()).unwrap();
    fs::write(root.join(SCENES_DIR).join("dockside.html"), "Edited.").unwrap();
    vcs.commit_all(None, &author(), &Versioning::default()).unwrap();
    // Skip quietly where git isn't installed; gix is all Longhand needs.
    let Some(status) = git(&root, &["status", "--porcelain"]) else { return };
    assert_eq!(status, "");
    let log = git(&root, &["log", "--format=%an <%ae>|%s"]).unwrap();
    assert_eq!(
        log,
        "Test Writer <writer@example.com>|Edited scene dockside\n\
         Test Writer <writer@example.com>|Created project\n"
    );
}

fn head_blob(root: &Path, path: &str) -> Option<String> {
    let repo = gix::open(root).unwrap();
    let tree = repo.head_tree_id().unwrap().detach();
    let (_, id) = *tree_files(&repo, tree).unwrap().get(path)?;
    Some(String::from_utf8(repo.find_object(id).unwrap().data.clone()).unwrap())
}

#[test]
fn commits_only_the_given_paths() {
    let (_dir, root, mut vcs) = setup();
    let limits = Versioning::default();
    fs::create_dir_all(root.join("codex/characters")).unwrap();
    fs::write(root.join("codex/characters/tobin.md"), "Tobin").unwrap();
    vcs.commit_all(None, &author(), &limits).unwrap();

    // The writer edits a scene while the agent writes two sheets and
    // deletes one.
    fs::write(root.join(SCENES_DIR).join("dockside.html"), "The writer's edit.").unwrap();
    fs::write(root.join("codex/characters/mara.md"), "Mara").unwrap();
    fs::create_dir_all(root.join("suggestions")).unwrap();
    fs::write(root.join("suggestions/p-1.toml"), "id = 'p-1'").unwrap();
    fs::remove_file(root.join("codex/characters/tobin.md")).unwrap();

    let agent = Author::agent("claude-code");
    let paths = ["codex/characters/mara.md", "./suggestions/p-1.toml", "codex/characters/tobin.md", "notes/never-written.md"];
    let out = vcs
        .commit_paths(&paths, "Codex pass\n\n- Created mara", &agent, Some(&author()), &limits)
        .unwrap();
    assert!(out.commit.is_some());
    assert_eq!(out.summary.as_deref(), Some("Codex pass"));
    assert_eq!(head_blob(&root, "manuscript/scenes/dockside.html").as_deref(), Some("The ship came in."));
    assert_eq!(head_blob(&root, "codex/characters/mara.md").as_deref(), Some("Mara"));
    assert!(head_blob(&root, "suggestions/p-1.toml").is_some());
    assert_eq!(head_blob(&root, "codex/characters/tobin.md"), None);

    // Nothing new among the paths: no commit, though the scene changed.
    let again = vcs.commit_paths(&paths, "Again", &agent, None, &limits).unwrap();
    assert_eq!(again, CommitOutcome::default());

    // The writer's edit is still there for the writer's own commit.
    let out = vcs.commit_all(None, &author(), &limits).unwrap();
    assert_eq!(out.summary.as_deref(), Some("Edited scene dockside"));

    let Some(log) = git(&root, &["log", "--format=%an <%ae>|%cn|%s"]) else { return };
    assert_eq!(
        log.lines().nth(1),
        Some("claude-code (agent) <claude-code@agents.longhand.invalid>|Test Writer|Codex pass")
    );
    let body = git(&root, &["log", "-1", "--skip=1", "--format=%B"]).unwrap();
    assert!(body.contains("- Created mara") && body.contains("codex/characters/mara.md"), "{body}");
    assert_eq!(git(&root, &["status", "--porcelain"]).as_deref(), Some(""));
}

#[test]
fn commit_paths_respects_limits_and_ignores() {
    let (_dir, root, mut vcs) = setup();
    let limits = Versioning { max_file_mb: 0.01, ..Versioning::default() };
    vcs.commit_all(None, &author(), &limits).unwrap();
    fs::create_dir_all(root.join("research")).unwrap();
    fs::write(root.join("research/big.txt"), "x".repeat(20_000)).unwrap();
    fs::write(root.join("notes.tmp"), "ignored").unwrap();
    fs::write(root.join("small.md"), "small").unwrap();
    let out = vcs
        .commit_paths(&["research/big.txt", "notes.tmp", "small.md"], "Agent", &Author::agent("a"), None, &limits)
        .unwrap();
    assert_eq!(out.held_back.iter().map(|h| h.path.as_str()).collect::<Vec<_>>(), ["research/big.txt"]);
    assert_eq!(head_files(&root), vec![".gitignore", "manuscript/scenes/dockside.html", "small.md"]);
}

mod history;
mod remote;

#[test]
fn a_repository_inside_the_project_is_versioned_without_its_git_folder() {
    let (_dir, root, mut vcs) = setup();
    let limits = Versioning::default();
    vcs.commit_all(None, &author(), &limits).unwrap();

    let clone = root.join("research/harbours");
    fs::create_dir_all(clone.join(".git/objects")).unwrap();
    fs::write(clone.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(clone.join("tides.md"), "High at noon.").unwrap();
    // A submodule's or a linked worktree's `.git` is a file.
    fs::create_dir_all(root.join("research/linked")).unwrap();
    fs::write(root.join("research/linked/.git"), "gitdir: ../harbours/.git\n").unwrap();

    assert!(vcs.commit_all(None, &author(), &limits).unwrap().commit.is_some());
    assert_eq!(
        head_files(&root),
        vec![".gitignore", "manuscript/scenes/dockside.html", "research/harbours/tides.md"]
    );

    // And what is written afterwards still gets a history.
    fs::write(root.join(SCENES_DIR).join("dockside.html"), "The ship sailed.").unwrap();
    assert!(vcs.commit_all(None, &author(), &limits).unwrap().commit.is_some());
}

#[test]
fn commit_paths_leaves_a_file_ignored_since_as_it_was() {
    let (_dir, root, mut vcs) = setup();
    let limits = Versioning::default();
    fs::create_dir_all(root.join("notes")).unwrap();
    for name in ["x.md", "gone.md"] {
        fs::write(root.join("notes").join(name), "A lighthouse.").unwrap();
    }
    vcs.commit_all(None, &author(), &limits).unwrap();

    fs::write(root.join(".gitignore"), format!("{DEFAULT_GITIGNORE}notes/\n")).unwrap();
    fs::write(root.join("notes/x.md"), "A lighthouse, and a storm.").unwrap();
    fs::remove_file(root.join("notes/gone.md")).unwrap();
    let paths = ["notes/x.md", "notes/gone.md"];
    let out = vcs.commit_paths(&paths, "Notes", &Author::agent("a"), None, &limits).unwrap();
    assert!(out.commit.is_some());
    assert_eq!(head_blob(&root, "notes/x.md").as_deref(), Some("A lighthouse."));
    assert_eq!(head_blob(&root, "notes/gone.md"), None, "a file that is gone is deleted");
}

#[test]
fn a_file_saved_while_it_is_read_is_not_cached() {
    let (_dir, root, _vcs) = setup();
    let path = root.join(SCENES_DIR).join("dockside.html");
    let (bytes, stamp) = read_with_stamp(&path, |p| fs::read(p)).unwrap();
    assert_eq!(bytes, b"The ship came in.");
    let meta = fs::metadata(&path).unwrap();
    assert_eq!(stamp, Some((meta.modified().unwrap(), meta.len())));

    let (bytes, stamp) = read_with_stamp(&path, |p| {
        let bytes = fs::read(p)?;
        fs::write(p, "The ship came in on the tide.")?;
        Ok(bytes)
    })
    .unwrap();
    assert_eq!(bytes, b"The ship came in.");
    assert_eq!(stamp, None, "what was read isn't what is there now");
}
