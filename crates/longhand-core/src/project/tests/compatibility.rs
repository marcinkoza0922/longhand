//! Frozen, reconstructed project files. See tests/fixtures/compatibility/expectations.md.

use super::*;
use crate::items::records::Index;
use crate::related::Relations;
use crate::structure::{CollationHint, SectionRole};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn inventory(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                files.insert(
                    path.strip_prefix(root).unwrap().to_owned(),
                    fs::read(path).unwrap(),
                );
            }
        }
    }
    files
}

fn copy(version: u32) -> tempfile::TempDir {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/compatibility")
        .join(version.to_string());
    let dir = tempfile::tempdir().unwrap();
    let mut files = match version {
        4 | 5 | 13 | 16 => BTreeMap::new(),
        14 => inventory(&source.with_file_name("16")),
        _ => inventory(&source.with_file_name("4")),
    };
    if version == 14 {
        files.remove(Path::new("related.toml")).unwrap();
    }
    files.extend(inventory(&source));
    for (relative, bytes) in files {
        let path = dir.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    dir
}

fn check(p: &Project, version: u32, prose: &str) {
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    assert_eq!(p.manifest.format, version);
    assert_eq!(
        p.manifest.id.to_string(),
        format!("00000000-0000-4000-8000-{version:012}")
    );
    assert_eq!(p.title(), "The Crossing");
    if version == 11 {
        assert!(p.reading_order().is_empty());
    } else {
        assert_eq!(p.reading_order(), [slug("tide"), slug("return")]);
    }
    assert_eq!(p.document(&slug("tide")).unwrap().prose(), prose);
    assert_eq!(p.document(&slug("return")).unwrap().prose(), "Home.");
    assert_eq!(
        p.structure.section(&slug("pier")).unwrap().title,
        "The Pier"
    );
    assert_eq!(
        p.document_manuscript(&slug("tide")).map(|book| &book.id),
        (version == 5).then(|| slug("north")).as_ref()
    );
}

// docs/spec/project.md#project-020
#[test]
fn open_refresh_and_reopen_preserve_writer_files() {
    let (_dir, fresh) = temp_project();
    assert_eq!(fresh.manifest.format, 13);
    for version in 4..=16 {
        let dir = copy(version);
        let root = dir.path().join("Moved");
        fs::create_dir(&root).unwrap();
        let original = inventory(dir.path());
        for entry in fs::read_dir(dir.path()).unwrap() {
            let entry = entry.unwrap();
            if entry.path() != root {
                fs::rename(entry.path(), root.join(entry.file_name())).unwrap();
            }
        }
        for _ in 0..2 {
            let mut p = Project::open(&root).unwrap();
            check(&p, version, "Blue water.");
            p.refresh();
            check(&p, version, "Blue water.");
            if version == 13 {
                let notes = p.annotations(&slug("tide"));
                assert_eq!(notes.iter().count(), 1);
                assert_eq!(
                    notes.get("a1").unwrap().expected.as_ref().unwrap().quote,
                    "Blue"
                );
                assert_eq!(
                    notes.suggestion_edit("a1", "Blue water.").unwrap(),
                    (0..4, "Grey".into())
                );
            }
            if matches!(version, 14 | 16) {
                let index = Index::read(&root).unwrap();
                let id = uuid::Uuid::parse_str("00000000-0000-4000-8000-000000000101").unwrap();
                if version == 16 {
                    let relations = Relations::read(&root).unwrap();
                    let link = relations.rows().first().unwrap();
                    assert_eq!(link.owner, slug("tide"));
                    assert_eq!(link.item, id);
                }
                let page = index.record(id).unwrap();
                assert_eq!(page.path.project_path(), "notes/map.md");
                assert_eq!(
                    page.path.read_page(&root).unwrap().trim(),
                    "A map of the pier."
                );
                let missing = index.record(*page.attachments.first().unwrap()).unwrap();
                assert!(missing.missing);
                assert_eq!(missing.path.project_path(), "research/missing.pdf");
            }
            check_feature(&p, version);
            for (path, bytes) in &original {
                assert_eq!(
                    &fs::read(root.join(path)).unwrap(),
                    bytes,
                    "{}",
                    path.display()
                );
            }
        }
    }
}

fn check_feature(p: &Project, version: u32) {
    let pier = p.structure.section(&slug("pier")).unwrap();
    match version {
        6 => assert!(
            p.manifest
                .styles
                .get("memory")
                .is_some_and(|style| style.properties.on("italic"))
        ),
        7 => assert_eq!(
            p.manifest.templates.scenes.first().unwrap().id,
            slug("flashback")
        ),
        8 => {
            let fields: Vec<crate::fields::Field> = p
                .manifest
                .extra
                .get("fields")
                .expect("format 8 stores a legacy planning field")
                .clone()
                .try_into()
                .unwrap();
            assert_eq!(fields.first().unwrap().key, "weather");
            assert_eq!(
                p.document(&slug("tide"))
                    .unwrap()
                    .meta()
                    .extra
                    .get("weather")
                    .and_then(serde_json::Value::as_str),
                Some("Fog")
            );
        }
        9 => {
            let fact = p.record::<crate::story::Fact>(&slug("signal")).unwrap();
            assert_eq!(
                fact.states
                    .first()
                    .unwrap()
                    .changes
                    .first()
                    .unwrap()
                    .at_scene,
                Some(slug("tide"))
            );
        }
        10 => assert_eq!(pier.role, Some(SectionRole::Chapter)),
        11 => assert!(pier.excluded && pier.hint == Some(CollationHint::Chapter)),
        12 => assert_eq!(pier.hint, Some(CollationHint::Plate)),
        15 => {
            let id = uuid::Uuid::parse_str("00000000-0000-4000-8000-000000000103").unwrap();
            let saved = crate::research::media::transcript::read(p.root(), id, &"a".repeat(64))
                .unwrap()
                .unwrap();
            assert_eq!(saved.transcript.subtitle(200), "A bell rings.");
        }
        _ => {}
    }
}

// docs/spec/project.md#project-009
#[test]
fn prose_edits_keep_metadata_and_version() {
    for version in 4..=16 {
        let dir = copy(version);
        let root = dir.path();
        let mut p = Project::open(root).unwrap();
        let scene = slug("tide");
        let path = p.document_path(&scene);
        let before = fs::read_to_string(&path).unwrap();
        p.save_document_prose(&scene, "Blue water. Wind rises.")
            .unwrap();
        let after = fs::read_to_string(path).unwrap();
        assert_eq!(
            before
                .split_once("<template id=\"longhand\">")
                .unwrap()
                .1
                .split_once("</template>")
                .unwrap()
                .0,
            after
                .split_once("<template id=\"longhand\">")
                .unwrap()
                .1
                .split_once("</template>")
                .unwrap()
                .0
        );
        for _ in 0..2 {
            check(
                &Project::open(root).unwrap(),
                version,
                "Blue water. Wind rises.",
            );
        }
    }
}

// docs/spec/project.md#project-021
#[test]
fn exclusion_raises_only_older_manifests() {
    for version in 4..=16 {
        let dir = copy(version);
        let root = dir.path();
        let mut p = Project::open(root).unwrap();
        p.set_section_excluded(&slug("pier"), true).unwrap();
        for _ in 0..2 {
            let p = Project::open(root).unwrap();
            assert_eq!(p.manifest.format, version.max(11));
            assert!(p.reading_order().is_empty());
            assert_eq!(p.document(&slug("tide")).unwrap().prose(), "Blue water.");
        }
    }
}

fn refused(root: &Path, diagnostic: &str) {
    let original = inventory(root);
    let message = Project::open(root).err().unwrap().to_string();
    assert!(message.contains(diagnostic), "{message}");
    assert_eq!(inventory(root), original);
}

#[test]
fn reject_version_and_manuscript_mismatches_before_initialization() {
    for (source, version, diagnostic) in [
        (4, 3, "format 3"),
        (4, crate::manifest::FORMAT_VERSION + 1, "this project uses format"),
        (4, 5, "needs at least one manuscript level"),
        (5, 4, "a manuscript role requires project format 5"),
    ] {
        let dir = copy(source);
        let path = dir.path().join(MANIFEST_FILE);
        let manifest = fs::read_to_string(&path).unwrap();
        fs::write(
            path,
            manifest.replace(
                &format!("format = {source}"),
                &format!("format = {version}"),
            ),
        )
        .unwrap();
        refused(dir.path(), diagnostic);
    }
}

// docs/spec/project.md#project-022
#[test]
fn reject_populated_review_folders_before_client_file_generation() {
    let dir = copy(4);
    let root = dir.path();
    fs::create_dir(root.join("issues")).unwrap();
    fs::write(root.join("issues/old.toml"), "broken").unwrap();
    refused(root, "requires project format 13");
    fs::create_dir(root.join("findings")).unwrap();
    fs::write(root.join("findings/old.toml"), "broken").unwrap();
    refused(root, "Mixed review folders");
    fs::remove_file(root.join("issues/old.toml")).unwrap();
    refused(root, "Convert findings/");
}
