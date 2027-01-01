//! Scrivener import tests on the fixture projects in
//! `tests/fixtures/scrivener`: a Scrivener 3 project's chapters, metadata,
//! prose, notes, research and warnings, and a Scrivener 2 project.
use serde_json::json;

use super::*;
use crate::import::{PlannedFile, PlannedNote};

#[test]
fn scrivener_3_chapters_and_scenes() {
    let plan = plan(&fixture("Harbour.scriv")).unwrap();
    assert_eq!(
        layout(&plan),
        owned(&[
            // "Part One" holds only folders: a part.
            ("Arrival", &["Arrival", "Dockside", "The Lamp", "Untitled", "Customs House"]),
            ("The Admiralty", &["The Admiralty", "Summons"]),
            ("Interlude", &["Interlude"]),
            ("Chapter Three", &["Storm"]),
        ])
    );
    assert_eq!(plan.scene_count(), 9);
    assert_eq!(plan.sections, [PlannedSection { title: "Part One".into(), up: 1, chapters: 0..2 }]);
}

#[test]
fn scrivener_3_metadata() {
    let plan = plan(&fixture("Harbour.scriv")).unwrap();
    let dockside = scene(&plan, "Dockside");
    assert_eq!(dockside.synopsis, "Mara arrives in Port Calder and is met by no one.");
    assert_eq!(dockside.status, Some(DocumentStatus::Draft));
    assert_eq!(dockside.extra, extra(&[("label", json!("Mara"))]));
    assert_eq!(dockside.notes.as_deref(), Some("Check the tide tables for *March*.\n"));

    // The chapter folder's own text is its first scene, with its synopsis.
    let arrival = scene(&plan, "Arrival");
    assert_eq!(arrival.synopsis, "Opening chapter.");
    assert_eq!((arrival.status, arrival.notes.as_deref()), (None, None));
    assert!(arrival.extra.is_empty());

    // The first scene from a sub-folder keeps its title.
    let lamp = scene(&plan, "The Lamp");
    assert_eq!(lamp.status, Some(DocumentStatus::Final));
    assert_eq!(lamp.extra, extra(&[("scrivener_folder", json!("Night Watch"))]));
    assert!(scene(&plan, "Untitled").extra.is_empty());

    let customs = scene(&plan, "Customs House");
    assert_eq!(customs.status, None);
    assert_eq!(
        customs.extra,
        extra(&[("compile", json!(false)), ("label", json!("Red")), ("scrivener_status", json!("Needs Work"))])
    );

    // -1 is "no status".
    assert_eq!(scene(&plan, "The Admiralty").status, None);
    assert_eq!(scene(&plan, "Summons").status, Some(DocumentStatus::Revised));
    let interlude = scene(&plan, "Interlude");
    assert_eq!(interlude.status, Some(DocumentStatus::Idea));
    assert_eq!(interlude.extra, extra(&[("compile", json!(false))]));
    assert_eq!(scene(&plan, "Storm").status, Some(DocumentStatus::Final));
}

#[test]
fn scrivener_3_prose() {
    let plan = plan(&fixture("Harbour.scriv")).unwrap();
    let prose = |title| scene(&plan, title).prose.as_str();
    assert_eq!(prose("Arrival"), "The harbour at dawn, grey and still.\n");
    // Style markers dropped; a comment's and a linked footnote's words kept.
    assert_eq!(
        prose("Dockside"),
        "The ship came in on the evening tide, and *nobody* was waiting.\n\n\
         “Mara Voss?” the harbourmaster asked. She had the **letter** in her coat and the key.\n"
    );
    assert_eq!(prose("The Lamp"), "The lamp’s glass was cracked — but it burned.\n\nKōji kept it lit.\n");
    // An empty document has no file: an empty scene.
    assert_eq!(prose("Untitled"), "");
    assert_eq!(prose("Customs House"), "The customs officer counted the crates twice.\n\nNobody signed.\n");
    assert_eq!(prose("Summons"), "The letter came at noon.\n");
    // Written by Scrivener for Windows.
    assert_eq!(prose("Interlude"), "Between the chapters, the sea — always the sea.\n\n*Wait*, she thought.\n");
    assert_eq!(prose("Storm"), "Rain on the café windows… the 1890–1891 winter.\n\n\\# Not a heading, and 2 \\* 3.\n");
}

#[test]
fn scrivener_3_notes_and_research() {
    let root = fixture("Harbour.scriv");
    let plan = plan(&root).unwrap();
    let paths: Vec<&Path> = plan.notes.iter().map(|n| n.path.as_path()).collect();
    assert_eq!(
        paths,
        [
            // A chapter folder's synopsis and notes, with no text to make a scene.
            Path::new("Manuscript/Chapter Three.md"),
            Path::new("Characters/Mara Voss.md"),
            Path::new("Characters/Mara Voss 2.md"),
            Path::new("Ships-Boats- a list.md"),
            Path::new("Ideas/Loose idea.md"),
        ]
    );
    assert_eq!(
        note(&plan, "Manuscript/Chapter Three.md"),
        "The storm chapter.\n\n## Notes\n\nNeeds a better ending.\n"
    );
    assert_eq!(note(&plan, "Characters/Mara Voss.md"), "Protagonist.\n\nHarbourmaster’s daughter. Born 1158.\n");
    assert_eq!(note(&plan, "Characters/Mara Voss 2.md"), "A second sheet.\n");
    assert_eq!(note(&plan, "Ships-Boats- a list.md"), "Brig, schooner, cutter.\n");
    assert_eq!(note(&plan, "Ideas/Loose idea.md"), "What if the lighthouse is empty?\n");

    let data = root.join("Files/Data");
    assert_eq!(
        plan.research,
        [
            PlannedFile {
                source: data.join("A0000000-0000-4000-8000-000000000014/content.png"),
                dest: "Manuscript/Map.png".into(),
            },
            PlannedFile {
                source: data.join("A0000000-0000-4000-8000-000000000018/content.png"),
                dest: "Characters/Portrait.png".into(),
            },
            // No FileExtension in the binder: the file there is found.
            PlannedFile {
                source: data.join("A0000000-0000-4000-8000-000000000019/content.pdf"),
                dest: "Harbour chart.pdf".into(),
            },
        ]
    );
    // Nothing from the Trash.
    assert!(!plan.notes.iter().any(|n| n.text.contains("Gone")));
}

#[test]
fn scrivener_3_warnings() {
    let plan = plan(&fixture("Harbour.scriv")).unwrap();
    assert_eq!(
        plan.warnings,
        [
            "1 folder inside chapters was flattened into them; each title is kept as scrivener_folder on its first scene.",
            "2 documents aren't included in Scrivener's compile; they're marked compile: false.",
            "2 footnotes dropped (not imported yet).",
            "1 inline annotation dropped (not imported yet).",
            "1 comment dropped (not imported yet).",
            "1 picture dropped (not imported yet).",
            "1 image or other file in the Draft was copied to research/.",
            "1 image or other file is missing, and was skipped.",
            "The Trash (1 item) was skipped.",
        ]
    );
}

#[test]
fn scrivener_2_project() {
    let root = fixture("Lighthouse.scriv");
    let plan = plan(&root).unwrap();
    assert_eq!(
        layout(&plan),
        owned(&[
            ("Chapter One", &["Keeper", "Fog"]),
            // A text with children: a chapter, its own text the first scene.
            ("Chapter Two", &["Chapter Two", "Wreck"]),
            ("Épilogue", &["Épilogue"]),
        ])
    );

    let keeper = scene(&plan, "Keeper");
    assert_eq!(
        keeper.prose,
        "The keeper climbed “one hundred and twelve” steps every night.\n\nHe never once looked down.\n"
    );
    assert_eq!(keeper.synopsis, "The keeper’s routine.");
    assert_eq!(keeper.status, Some(DocumentStatus::Draft));
    assert_eq!(keeper.extra, extra(&[("label", json!("Concept"))]));
    assert_eq!(keeper.notes.as_deref(), Some("Was it 112 or 121?\n"));

    let fog = scene(&plan, "Fog");
    assert_eq!(fog.prose, "Fog rolled in from the *west*. The horn sounded ***twice***.\n");
    assert_eq!(fog.status, Some(DocumentStatus::Final));
    assert_eq!(fog.extra, extra(&[("compile", json!(false))]));

    assert_eq!(scene(&plan, "Chapter Two").extra, extra(&[("label", json!("Chapter"))]));
    assert_eq!(scene(&plan, "Wreck").prose, "");
    let epilogue = scene(&plan, "Épilogue");
    assert_eq!(epilogue.prose, "The light went out in Ôctober, naïve as ever.\n");
    assert_eq!(epilogue.status, Some(DocumentStatus::Final));

    assert_eq!(
        plan.notes,
        [PlannedNote { path: "Notes on fog.md".into(), text: "Fog signals: horn, bell, gun.\n".into() }]
    );
    assert_eq!(plan.research, [PlannedFile { source: root.join("Files/Docs/9.jpg"), dest: "Lens.jpg".into() }]);
    assert_eq!(
        plan.warnings,
        [
            "1 document isn't included in Scrivener's compile; it's marked compile: false.",
            // One inline, one linked (from 4.links), which also holds a comment.
            "2 footnotes dropped (not imported yet).",
            "1 comment dropped (not imported yet).",
        ]
    );
}
