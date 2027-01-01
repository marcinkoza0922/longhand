//! The sample novel as made: complete, with the problems it has on purpose,
//! and without them.

use std::collections::BTreeSet;
use std::path::Path;

use super::{BINARY_FILES, FILES, create, create_with_problems};
use crate::{Project, Slug};

/// Every file in the folder is built in, and nothing else.
#[test]
fn research_links_open_in_a_fresh_copy() {
    use crate::{items::records::Index, note::NotePath, related, research};

    let dir = tempfile::tempdir().unwrap();
    let project = create(dir.path()).unwrap();
    let root = project.root();
    let index = Index::read(root).unwrap();
    index.check().unwrap();
    let attachments = project.attachments(&NotePath::new("Ideas.md").unwrap()).unwrap();
    assert_eq!(attachments.len(), 4);
    let relations = related::Relations::read(root).unwrap();
    for row in relations.rows() {
        match row.kind {
            related::Kind::Scene => assert!(project.document(&row.owner).is_some()),
            related::Kind::Entry => assert!(project.entity(&row.owner).is_some()),
        }
        let path = index.record(row.item).unwrap().path.project_path();
        assert!(root.join(&path).is_file());
        if let Some(detail) = row.detail {
            let digest = blake3::hash(&std::fs::read(root.join(path)).unwrap()).to_string();
            let marks = research::media::Marks::read(&index, row.item).unwrap();
            let album = research::visual::Album::read(&index, row.item).unwrap();
            assert!(marks.observations.iter().any(|m| m.id == detail.to_string() && m.digest == digest)
                || album.details.iter().any(|d| d.id == detail && d.digest == digest));
        }
    }
    let book = research::epub::Book::open(root, "research/Pilot.epub", &Default::default()).unwrap();
    assert!(book.sections().len() >= 3);
}

#[test]
fn every_file_is_listed() {
    fn walk(dir: &Path, root: &Path, out: &mut BTreeSet<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, root, out);
            } else {
                out.insert(path.strip_prefix(root).unwrap().to_str().unwrap().replace('\\', "/"));
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("sample");
    let mut found = BTreeSet::new();
    walk(&root, &root, &mut found);
    let listed: BTreeSet<String> = FILES
        .iter()
        .map(|(path, _)| (*path).to_owned())
        .chain(BINARY_FILES.iter().map(|(path, _)| (*path).to_owned()))
        .collect();
    assert_eq!(listed, found);
}

fn check_manuscript(project: &Project) {
    let tree = &project.structure;
    let folders: Vec<_> = tree.sections.iter().filter(|s| !s.is_file(project.levels())).collect();
    assert_eq!(folders.len(), 6);
    assert!(folders.iter().all(|s| !s.synopsis.trim().is_empty()));
    let children = |parent: Option<&Slug>| {
        tree.direct_children(parent).into_iter().map(|ix| tree.sections[ix].id.as_str()).collect::<Vec<_>>()
    };
    assert_eq!(children(None), ["part-one", "part-two"]);
    assert_eq!(children(Some(&Slug::new("part-one").unwrap())), ["chapter-1", "the-night-boat"]);
    assert_eq!(children(Some(&Slug::new("part-two").unwrap())), ["the-admiralty", "the-return"]);
    assert_eq!(tree.documents().map(Slug::as_str).collect::<Vec<_>>(), [
        "untitled-scene", "the-lantern", "the-passenger-list", "the-crossing",
        "the-summer-house", "the-audience", "the-counterfoil", "the-letter",
    ]);
    assert_eq!(project.records::<crate::story::Event>().len(), 8);
    let timeline = project.timeline();
    assert!(timeline.unresolved.is_empty(), "{:?}", timeline.unresolved);
}

/// What a writer opens has nothing to clear up first.
#[test]
fn the_writers_copy_has_no_problems() {
    let dir = tempfile::tempdir().unwrap();
    let root = create(&dir.path().join("Harbour")).unwrap().root().to_path_buf();
    let project = Project::open(&root).unwrap();
    check_manuscript(&project);
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    assert!(project.stale_records().is_empty(), "{:?}", project.stale_records());
    for scene in project.structure.documents() {
        assert_eq!(project.annotations(scene).orphans().count(), 0, "{scene}");
    }
    let arrival = Slug::new("untitled-scene").unwrap();
    assert!(project.annotations(&arrival).iter().count() > 4, "its other comments are there");
}

#[test]
fn the_tools_copy_opens_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let root = create_with_problems(&dir.path().join("Harbour")).unwrap().root().to_path_buf();
    let project = Project::open(&root).unwrap();
    check_manuscript(&project);
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    let mara = Slug::new("mara-voss").unwrap();
    assert!(project.entity(&mara).is_some());
    let scene = Slug::new("untitled-scene").unwrap();
    assert!(!project.mentions().entities_in(&scene).is_empty(), "the scene mentions the Codex");
    assert_eq!(project.linker().ambiguous().len(), 1, "“Hale” is ambiguous");
    // Annotations: all placed but one orphan; the no-link is on the
    // second “Hale”, not Tobin's.
    let notes = project.annotations(&scene);
    let orphans: Vec<_> = notes.orphans().map(|a| a.id.as_str()).collect();
    assert_eq!(orphans, vec!["o5f312"]);
    let prose = project.document(&scene).unwrap().prose();
    let no_link = notes.range("n4e877").unwrap();
    assert!(prose[no_link.start..].starts_with("Hale said"), "{no_link:?}");
    assert!(project.structure.documents().all(|id| project.annotations(id).iter().all(|(a, _)| {
        !matches!(&a.kind, crate::annotation::Kind::Other(kind) if kind == "revision")
    })));
    // Proposals: an entity and a type, both still current.
    let (proposals, problems) = project.open_record_suggestions();
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(proposals.len(), 2);
    for proposal in &proposals {
        assert_eq!(project.record_suggestion_state(proposal), crate::record_suggestion::RecordSuggestionState::Current, "{}", proposal.id);
    }
    // Findings: every passage has its place, and one changed since.
    let findings = project.issues();
    assert_eq!((findings.len(), project.open_issues()), (4, 3));
    assert!(findings.iter().all(|f| f.passages().all(|(_, range)| range.is_some())), "{findings:?}");
    let changed: Vec<_> = findings.iter().filter(|f| f.changed()).map(|f| f.issue().id.as_str()).collect();
    assert_eq!(changed, ["the-red-ink"]);
    // Story records: all loaded, in the sample's calendar, and only the
    // two whose hashes are deliberately wrong are stale.
    use crate::story::{Fact, RecordRef, Thread};
    assert_eq!(project.records::<Fact>().len(), 2);
    assert_eq!(project.records::<Thread>().len(), 2);
    assert_eq!(project.calendars().default_id().as_str(), "calder");
    let stale: Vec<RecordRef> = project.stale_records().into_iter().map(|s| s.record).collect();
    let slug = |s: &str| Slug::new(s).unwrap();
    assert_eq!(stale, [RecordRef::Entity(slug("mara-arrives")), RecordRef::Fact(slug("tobin-owes-the-guild"))]);
    // Goals, and sessions up to today.
    assert_eq!(project.manifest.goals.words, Some(60_000));
    assert!(project.manifest.goals.deadline.is_some());
    let (sessions, problems) = crate::stats::read(&root).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    let tz = jiff::tz::TimeZone::system();
    let today = jiff::Timestamp::now().to_zoned_datetime(tz.clone()).date();
    let last = sessions.iter().map(|s| crate::stats::local_date(s.start, &tz)).max();
    assert_eq!(last, Some(today));
}

#[test]
fn sample_scenes_use_the_current_browser_stylesheet() {
    assert_eq!(
        include_str!("../../sample/manuscript/longhand.css"),
        crate::scene::stylesheet(&crate::draft::Styles::new())
    );
}
