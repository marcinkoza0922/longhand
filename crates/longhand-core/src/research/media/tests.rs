//! Recording identity, timing, transcript limits and recovery.
use super::*;
use crate::{
    Project,
    export::archive,
    items::{ItemPath, Section},
    note::NotePath,
};
use std::fs;
use transcript::Transcript;

#[test]
fn milliseconds_are_exact_and_bounded() {
    for (value, ms) in [
        ("1.2", 1200),
        ("1:01.02", 61020),
        ("10:00:00.333", 36000333),
        ("0", 0),
    ] {
        assert_eq!(parse_time(value, ms), Some(ms));
        assert_eq!(parse_time(&time(ms), ms), Some(ms));
        if ms > 0 {
            assert_eq!(parse_time(value, ms - 1), None)
        }
    }
    for bad in [
        "",
        "-1",
        "+2",
        "0.1234",
        "123.",
        "0:60",
        "1:2:60",
        "3:60:01",
        "1::2",
        "1:2:3:4",
        "18446744073709551615:00",
    ] {
        assert_eq!(parse_time(bad, u64::MAX), None, "{bad}");
    }
}
const SRT: &str = "1\r\n00:00:01,000 --> 00:00:03,000\r\nThe boat\r\nLinnet\r\n\r\n2\r\n00:00:00,000 --> 00:00:02,000\r\nHello";
#[test]
fn literal_cues_overlap_without_expanding_the_subtitle_area() {
    let hash = "a".repeat(64);
    let t = Transcript::parse(SRT, false, "Interview", &hash, 3000).unwrap();
    assert_eq!(t.subtitle(1000), "Hello\nThe boat\nLinnet");
    assert_eq!(t.subtitle(2000), "The boat\nLinnet");
    assert_eq!(t.subtitle(3000), "");
    let cue = "speaker\n00:00.001 --> 00:02.000\nHello\n\n";
    let vtt = format!("\u{feff}WEBVTT\n\n{}", cue.repeat(4));
    assert_eq!(
        Transcript::parse(&vtt, true, "Interview", &hash, 2000)
            .unwrap()
            .subtitle(1),
        "Hello\nHello\nHello…"
    );
    for bad in [
        vtt.replace("Hello", "<b>Hello</b>"),
        vtt.replace("00:02.000", "00:02.000 align:start"),
        vtt.replace("00:02.000", "00:00.001"),
        vtt.replace("00:02.000", "00:02.001"),
        vtt.replace("Hello", &"x".repeat(16385)),
        format!("WEBVTT\n\n{}", cue.repeat(10001)),
    ] {
        assert!(Transcript::parse(&bad, true, "Interview", &hash, 2000).is_err());
    }
    assert!(
        Transcript::parse(SRT, false, "Interview", &hash, 2999)
            .unwrap_err()
            .to_string()
            .contains("line 2")
    );
}

fn mark(hash: &str) -> Observation {
    Observation {
        id: Uuid::new_v4().to_string(),
        digest: hash.into(),
        start_ms: 125,
        end_ms: Some(900),
        text: "Linnet".into(),
    }
}
#[test]
fn recording_metadata_survives_move_archive_and_missing_source() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Novel");
    let mut project = Project::create(&root, "Novel").unwrap();
    fs::write(root.join("research/test.wav"), "source").unwrap();
    project.enable_transcripts().unwrap();
    assert_eq!(project.manifest.format, 15);
    project.refresh();
    let path = ItemPath::parse("research/test.wav").unwrap();
    let id = Index::read(&root).unwrap().find(&path).unwrap();
    let hash = "c".repeat(64);
    let marks = Marks {
        observations: vec![mark(&hash)],
    };
    marks.save(&root, id, &Marks::default()).unwrap();
    assert!(marks.save(&root, id, &Marks::default()).is_err());
    let t = Transcript::parse(SRT, false, "Interview", &hash, 3000).unwrap();
    transcript::change(&root, id, &hash, None, Some(&t)).unwrap();
    assert!(transcript::change(&root, id, &hash, None, Some(&t)).is_err());
    let moved = project
        .move_item(
            &NotePath::page_path("research/test.wav").unwrap(),
            None,
            Section::Notes,
        )
        .unwrap();
    // As in the workspace, finish the move in History before unplugging the drive.
    project = Project::open(&root).unwrap();
    let file = root.join(moved.to_project());
    fs::remove_file(&file).unwrap();
    for history in [false, true] {
        let zip = dir.path().join(format!("copy-{history}.zip"));
        let copy = dir.path().join(format!("copy-{history}"));
        archive::write(
            &root,
            &zip,
            archive::ArchiveOptions {
                include_history: history,
                include_linked: false,
            },
        )
        .unwrap();
        archive::unpack(&zip, &copy).unwrap();
        let index = Index::read(&copy).unwrap();
        assert_eq!(
            index.record(id).unwrap().path.project_path(),
            moved.to_project()
        );
        assert_eq!(Marks::read(&index, id).unwrap(), marks);
        assert_eq!(
            transcript::read(&copy, id, &hash)
                .unwrap()
                .unwrap()
                .transcript,
            t
        );
    }
    fs::write(&file, "source").unwrap();
    project.delete_note(&moved).unwrap();
    assert!(transcript::editions(&root, id).unwrap().is_empty());
    assert!(Index::read(&root).unwrap().record(id).is_none());
}
#[test]
fn unsupported_metadata_is_never_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("item-links")).unwrap();
    let id = Uuid::new_v4();
    let file = root.join(format!("item-links/{id}.toml"));
    let original = "path = 'notes/sample.wav'\nstorage = 'local'\n[media]\nfuture = true\n";
    fs::write(&file, original).unwrap();
    assert!(Marks::default().save(root, id, &Marks::default()).is_err());
    assert_eq!(fs::read_to_string(file).unwrap(), original);
    let hash = "a".repeat(64);
    let folder = root.join(format!("transcripts/{id}"));
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join(format!("{hash}.json"));
    let valid = Transcript::parse(SRT, false, "Interview", &hash, 3000).unwrap();
    for malformed in [
        serde_json::json!({"version":2}),
        serde_json::json!([1, hash, "Interview", valid.cues]),
        serde_json::json!({"version":1, "digest":hash, "title":"Interview", "cues":[[0,1,"boat"]]}),
    ] {
        let original = malformed.to_string();
        fs::write(&path, &original).unwrap();
        assert!(transcript::read(root, id, &hash).is_err());
        assert!(transcript::change(root, id, &hash, None, Some(&valid)).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
    }
    assert!(transcript::read(root, id, "../path").is_err());
}
