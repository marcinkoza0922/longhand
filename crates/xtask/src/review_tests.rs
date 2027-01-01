//! Review fixtures for the development format cutover.

use std::fs;
use std::path::Path;

use longhand_core::{Project, Slug, sample};
use longhand_core::issue::IssueStatus;
use longhand_core::manifest::REVIEW_FORMAT;
use longhand_core::vcs::history::head_id;

fn fixture(root: &Path) {
    let mut project = sample::create(root).unwrap();
    let document = Slug::new("untitled-scene").unwrap();
    let path = project.annotations_path(&document);
    let insertion = r#"{"id":"reader","kind":"suggestion","author":"reader:Jo","anchor":{"quote":"","hint":0},"replacement":"Once ","returned":{"submission":"6f0c8a52-6f0b-4c56-9b1c-0d9d1a3f7a11","item":"one","file_blake3":"abc","anchor":{"quote":"","hint":0}}}"#;
    fs::write(&path, format!("{}{insertion}\n", fs::read_to_string(&path).unwrap())).unwrap();
    project.set_issue_status(&Slug::new("the-red-ink").unwrap(), IssueStatus::Dismissed, Some("Intentional")).unwrap();
    project.set_issue_status(&Slug::new("maras-bag").unwrap(), IssueStatus::Resolved, None).unwrap();
    let manifest = root.join("longhand.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(manifest, format!("{text}\n[custom]\nkeep = true # keep this\n")).unwrap();
}

fn check(project: &Project) {
    let document = Slug::new("untitled-scene").unwrap();
    let notes = project.annotations(&document);
    assert_eq!(notes.get("reader").unwrap().replacement.as_deref(), Some("Once "));
    assert_eq!(notes.get("s2c9e1").unwrap().author, "agent:claude");
    assert!(!notes.get("d6a090").unwrap().status.is_open());
    let issue = project.issue(&Slug::new("whose-letter-it-is").unwrap()).unwrap().issue();
    assert_eq!(issue.records, ["event:mara-reads-the-letter", "entity:mara-voss"]);
    assert_eq!(issue.passages.len(), 2);
    assert_eq!(project.open_record_suggestions().0.len(), 2);
    let dismissed = project.issue(&Slug::new("the-red-ink").unwrap()).unwrap().issue();
    assert_eq!(dismissed.reason.as_deref(), Some("Intentional"));
    assert!(dismissed.passages[0].dismissed_as.is_some());
}

#[test]
fn baseline() {
    let dir = tempfile::tempdir().unwrap();
    fixture(dir.path());
    check(&Project::open(dir.path()).unwrap());
}

fn legacy(root: &Path) {
    fixture(root);
    let path = root.join("longhand.toml");
    let text = fs::read_to_string(&path).unwrap();
    // Format 12 predates item identities and relations.
    fs::remove_file(root.join("related.toml")).unwrap();
    fs::remove_dir_all(root.join("item-links")).unwrap();
    fs::write(&path, text.replace("format = 16", "format = 12")).unwrap();
    for entry in fs::read_dir(root.join("issues")).unwrap() {
        let path = entry.unwrap().path();
        let text = fs::read_to_string(&path).unwrap();
        let old = text.replace("id = \"loc-1\"\n", "").replace("id = \"loc-2\"\n", "");
        fs::write(path, old).unwrap();
    }
    fs::rename(root.join("issues"), root.join("findings")).unwrap();
    fs::rename(root.join("suggestions"), root.join("proposals")).unwrap();
    fs::create_dir_all(root.join("stats/reviews")).unwrap();
    fs::write(root.join("stats/reviews/untitled-scene.jsonl"),
        r#"{"pass":"trim","decision":"finished","at":"2026-12-26T15:30:00Z","hash":"b3:1234"}"#).unwrap();
}

fn upgrade(source: &Path, dest: &Path) -> crate::Result<()> {
    crate::upgrade_review::run(&[source.display().to_string(), dest.display().to_string()])
}

#[test]
fn upgrade_keeps_sources_history_and_feedback() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("old.longhand");
    let dest = dir.path().join("new.longhand");
    legacy(&source);
    let manifest = fs::read(source.join("longhand.toml")).unwrap();
    let head = head_id(&source).unwrap();
    let paths = ["manuscript/scenes/untitled-scene.html", "codex/main-characters/mara-voss.md",
        "annotations/untitled-scene.jsonl", "stats/reviews/untitled-scene.jsonl", "stats/sessions.jsonl"];
    let bytes = paths.map(|path| fs::read(source.join(path)).unwrap());
    assert!(Project::open(&source).is_err());
    upgrade(&source, &dest).unwrap();
    assert_eq!(fs::read(source.join("longhand.toml")).unwrap(), manifest);
    assert_eq!(head_id(&dest).unwrap(), head);
    assert_eq!(paths.map(|path| fs::read(dest.join(path)).unwrap()), bytes);
    assert_eq!(paths.map(|path| fs::read(source.join(path)).unwrap()), bytes);
    let text = fs::read_to_string(dest.join("longhand.toml")).unwrap();
    assert!(text.contains("keep = true # keep this") && !text.contains("revision.passes"));
    for _ in 0..2 {
        let project = Project::open(&dest).unwrap();
        check(&project);
        assert_eq!(project.manifest.format, REVIEW_FORMAT);
        let issue = project.issue(&Slug::new("whose-letter-it-is").unwrap()).unwrap().issue();
        assert_eq!(issue.passages.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["loc-1", "loc-2"]);
    }
    assert!(upgrade(&source, &dest).is_err());
    assert!(upgrade(&dest, &dir.path().join("again")).is_err());
}

#[test]
fn upgrade_rejects_unsafe_and_malformed_copies() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("old.longhand");
    let dest = dir.path().join("new.longhand");
    legacy(&source);
    assert!(upgrade(&source, &source.join("nested")).is_err());
    let mixed = source.join("issues");
    fs::create_dir(&mixed).unwrap();
    fs::write(mixed.join("new.toml"), "").unwrap();
    assert!(Project::open(&source).err().unwrap().to_string().contains("Mixed"));
    assert!(upgrade(&source, &dest).is_err());
    fs::remove_file(mixed.join("new.toml")).unwrap();
    let bad = source.join("findings/broken.toml");
    fs::write(&bad, "id = 'wrong'").unwrap();
    assert!(upgrade(&source, &dest).unwrap_err().to_string().contains("broken.toml"));
    assert!(!dest.exists());
    fs::remove_file(bad).unwrap();
    fs::write(source.join("annotations/untitled-scene.jsonl"), "bad").unwrap();
    assert!(upgrade(&source, &dest).is_err());
    assert!(!dest.exists());
}

// docs/spec/project.md#project-022 requires a separate, validated copy.
#[test]
fn interrupted_upgrade_never_publishes_the_staging_folder() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("legacy");
    let dest = dir.path().join("converted");
    legacy(&source);
    let snapshot = || {
        let mut files = std::collections::BTreeMap::new();
        let mut pending = vec![source.clone()];
        while let Some(folder) = pending.pop() {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    files.insert(path.clone(), fs::read(path).unwrap());
                }
            }
        }
        files
    };
    let original = snapshot();
    let args = [source.display().to_string(), dest.display().to_string()];
    for complete in [false, true] {
        let failure = crate::upgrade_review::run_with(&args, |copy| {
            if complete {
                crate::upgrade_review::convert(copy)?;
            } else {
                fs::rename(copy.join("findings"), copy.join("issues"))?;
            }
            Err("interrupted conversion".into())
        });
        assert_eq!(failure.unwrap_err().to_string(), "interrupted conversion");
        assert_eq!(snapshot(), original);
        assert!(!dest.exists());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
    upgrade(&source, &dest).unwrap();
    check(&Project::open(&dest).unwrap());
    assert_eq!(snapshot(), original);
}
