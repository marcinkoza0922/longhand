//! Tests for Scrivener import, on the fixture projects.
use std::path::{Path, PathBuf};

use serde_json::json;

use super::*;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/scrivener").join(name)
}

fn layout(plan: &ImportPlan) -> Vec<(String, Vec<String>)> {
    plan.chapters.iter().map(|c| (c.title.clone(), c.scenes.iter().map(|s| s.title.clone()).collect())).collect()
}

fn scene<'a>(plan: &'a ImportPlan, title: &str) -> &'a PlannedScene {
    plan.chapters
        .iter()
        .flat_map(|c| &c.scenes)
        .find(|s| s.title == title)
        .unwrap_or_else(|| panic!("no scene {title}"))
}

fn note<'a>(plan: &'a ImportPlan, path: &str) -> &'a str {
    &plan.notes.iter().find(|n| n.path == Path::new(path)).unwrap_or_else(|| panic!("no note {path}")).text
}

fn extra(pairs: &[(&str, serde_json::Value)]) -> BTreeMap<String, serde_json::Value> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
}

fn owned(items: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    items.iter().map(|(c, s)| (c.to_string(), s.iter().map(|s| s.to_string()).collect())).collect()
}

#[test]
fn scrivener_3_chapters_and_scenes() {
    let plan = plan(&fixture("Harbour.scriv")).unwrap();
    assert_eq!(
        layout(&plan),
        owned(&[
            // "Part One" holds only folders: flattened into its chapters.
            ("Arrival", &["Arrival", "Dockside", "The Lamp", "Untitled", "Customs House"]),
            ("The Admiralty", &["The Admiralty", "Summons"]),
            ("Interlude", &["Interlude"]),
            ("Chapter Three", &["Storm"]),
        ])
    );
    assert_eq!(plan.scene_count(), 9);
}

#[test]
fn scrivener_3_metadata() {
    let plan = plan(&fixture("Harbour.scriv")).unwrap();
    let dockside = scene(&plan, "Dockside");
    assert_eq!(dockside.synopsis, "Mara arrives in Port Calder and is met by no one.");
    assert_eq!(dockside.status, Some(SceneStatus::Draft));
    assert_eq!(dockside.extra, extra(&[("label", json!("Mara"))]));
    assert_eq!(dockside.notes.as_deref(), Some("Check the tide tables for *March*.\n"));

    // The chapter folder's own text is its first scene, with its synopsis.
    let arrival = scene(&plan, "Arrival");
    assert_eq!(arrival.synopsis, "Opening chapter.");
    assert_eq!((arrival.status, arrival.notes.as_deref()), (None, None));
    assert!(arrival.extra.is_empty());

    // The first scene from a sub-folder keeps its title.
    let lamp = scene(&plan, "The Lamp");
    assert_eq!(lamp.status, Some(SceneStatus::Final));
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
    assert_eq!(scene(&plan, "Summons").status, Some(SceneStatus::Revised));
    let interlude = scene(&plan, "Interlude");
    assert_eq!(interlude.status, Some(SceneStatus::Idea));
    assert_eq!(interlude.extra, extra(&[("compile", json!(false))]));
    assert_eq!(scene(&plan, "Storm").status, Some(SceneStatus::Final));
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
            "1 part was flattened, since Longhand has no parts yet; its title is lost: “Part One”.",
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
    assert_eq!(keeper.status, Some(SceneStatus::Draft));
    assert_eq!(keeper.extra, extra(&[("label", json!("Concept"))]));
    assert_eq!(keeper.notes.as_deref(), Some("Was it 112 or 121?\n"));

    let fog = scene(&plan, "Fog");
    assert_eq!(fog.prose, "Fog rolled in from the *west*. The horn sounded ***twice***.\n");
    assert_eq!(fog.status, Some(SceneStatus::Final));
    assert_eq!(fog.extra, extra(&[("compile", json!(false))]));

    assert_eq!(scene(&plan, "Chapter Two").extra, extra(&[("label", json!("Chapter"))]));
    assert_eq!(scene(&plan, "Wreck").prose, "");
    let epilogue = scene(&plan, "Épilogue");
    assert_eq!(epilogue.prose, "The light went out in Ôctober, naïve as ever.\n");
    assert_eq!(epilogue.status, Some(SceneStatus::Final));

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

/// A `.scriv` folder in a temporary directory: `binder` is the inside of
/// `<Binder>`, `files` are written relative to the folder.
fn project(binder: &str, files: &[(&str, &[u8])]) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let scriv = tmp.path().join("Test.scriv");
    std::fs::create_dir_all(&scriv).unwrap();
    let scrivx = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<ScrivenerProject Version="2.0"><Binder>{binder}</Binder>
<LabelSettings><Labels><Label ID="-1">No Label</Label></Labels></LabelSettings>
<StatusSettings><StatusItems><Status ID="-1">No Status</Status><Status ID="0">revised</Status><Status ID="1">Outline</Status></StatusItems></StatusSettings>
</ScrivenerProject>"#
    );
    std::fs::write(scriv.join("Test.scrivx"), scrivx).unwrap();
    for (path, bytes) in files {
        let path = scriv.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    (tmp, scriv)
}

/// A binder item; `attrs` like `UUID="…"`, `inner` its children.
fn item(attrs: &str, kind: &str, title: &str, inner: &str) -> String {
    item_with(attrs, kind, title, "", inner)
}

/// A binder item with more metadata.
fn item_with(attrs: &str, kind: &str, title: &str, meta: &str, inner: &str) -> String {
    format!(
        r#"<BinderItem {attrs} Type="{kind}"><Title>{title}</Title><MetaData><IncludeInCompile>Yes</IncludeInCompile>{meta}</MetaData>{inner}</BinderItem>"#
    )
}

fn children(items: &[String]) -> String {
    format!("<Children>{}</Children>", items.concat())
}

fn draft(items: &[String]) -> String {
    item(r#"UUID="D""#, "DraftFolder", "Draft", &children(items))
}

#[test]
fn parts_of_parts_are_flattened() {
    let book = item(
        r#"UUID="B""#,
        "Folder",
        "Book One",
        &children(&[
            item(
                r#"UUID="P""#,
                "Folder",
                "Part One",
                &children(&[
                    item(r#"UUID="C1""#, "Folder", "One", &children(&[item(r#"UUID="S1""#, "Text", "A", "")])),
                    item(r#"UUID="C2""#, "Folder", "Two", ""),
                ]),
            ),
            item(r#"UUID="C3""#, "Folder", "Three", ""),
        ]),
    );
    let (_tmp, scriv) = project(&draft(&[book]), &[("Files/Data/S1/content.rtf", br"{\rtf1 Text.}")]);
    let plan = plan(&scriv).unwrap();
    // Empty folders are empty chapters.
    assert_eq!(layout(&plan), owned(&[("One", &["A"]), ("Two", &[]), ("Three", &[])]));
    assert_eq!(
        plan.warnings[0],
        "2 parts were flattened, since Longhand has no parts yet; their titles are lost: “Book One”, “Part One”."
    );
}

#[test]
fn a_parts_own_text_is_a_chapter() {
    let part = item(
        r#"UUID="P""#,
        "Text",
        "Part Two",
        &children(&[item(r#"UUID="C""#, "Folder", "Seven", &children(&[item(r#"UUID="S""#, "Text", "", "")]))]),
    );
    let (_tmp, scriv) = project(
        &draft(&[part]),
        &[("Files/Data/P/content.rtf", br"{\rtf1 Epigraph.}"), ("Files/Data/S/content.rtf", br"{\rtf1 Scene.}")],
    );
    let plan = plan(&scriv).unwrap();
    assert_eq!(layout(&plan), owned(&[("Part Two", &["Part Two"]), ("Seven", &["Untitled"])]));
    assert_eq!(scene(&plan, "Part Two").prose, "Epigraph.\n");
}

#[test]
fn nested_folders_flatten_in_order() {
    let chapter = item(
        r#"UUID="C""#,
        "Folder",
        "Chapter",
        &children(&[
            item(r#"UUID="S1""#, "Text", "One", ""),
            item(
                r#"UUID="F1""#,
                "Folder",
                "Morning",
                &children(&[
                    item(r#"UUID="F2""#, "Folder", "Empty", ""),
                    item(r#"UUID="F3""#, "Folder", "Dawn", &children(&[item(r#"UUID="S2""#, "Text", "Two", "")])),
                    item(r#"UUID="S3""#, "Text", "Three", ""),
                ]),
            ),
            item(r#"UUID="F4""#, "Text", "Evening", &children(&[item(r#"UUID="S4""#, "Text", "Five", "")])),
        ]),
    );
    let (_tmp, scriv) = project(&draft(&[chapter]), &[("Files/Data/F4/content.rtf", br"{\rtf1 Four.}")]);
    let plan = plan(&scriv).unwrap();
    assert_eq!(layout(&plan), owned(&[("Chapter", &["One", "Two", "Three", "Evening", "Five"])]));
    let folder = |title| scene(&plan, title).extra.get("scrivener_folder").cloned();
    assert_eq!(folder("One"), None);
    // "Empty" had no scene to go on; "Morning" and "Dawn" go on the first
    // scene inside them.
    assert_eq!(folder("Two"), Some(json!("Morning / Dawn")));
    assert_eq!(folder("Three"), None);
    assert_eq!(folder("Evening"), Some(json!("Evening")));
    assert_eq!(folder("Five"), None);
    assert!(plan.warnings[0].starts_with("4 folders inside chapters were flattened"));
}

#[test]
fn statuses_match_ours_by_name_case_insensitively() {
    let items = [
        item_with(r#"UUID="A""#, "Text", "A", "<StatusID>0</StatusID>", ""),
        item_with(r#"UUID="B""#, "Text", "B", "<StatusID>1</StatusID>", ""),
    ];
    let (_tmp, scriv) = project(&draft(&items), &[]);
    let plan = plan(&scriv).unwrap();
    assert_eq!(scene(&plan, "A").status, Some(SceneStatus::Revised));
    assert_eq!(scene(&plan, "B").status, Some(SceneStatus::Outline));
}

#[test]
fn status_table() {
    for (name, status) in [
        ("To Do", SceneStatus::Idea),
        ("idea", SceneStatus::Idea),
        ("OUTLINE", SceneStatus::Outline),
        ("In Progress", SceneStatus::Draft),
        ("First Draft", SceneStatus::Draft),
        ("Revised Draft", SceneStatus::Revised),
        ("Final Draft", SceneStatus::Final),
        (" Done ", SceneStatus::Final),
    ] {
        assert_eq!(map_status(name), Some(status), "{name}");
    }
    assert_eq!(map_status("Needs Work"), None);
    assert_eq!(map_status("No Status"), None);
}

#[test]
fn the_layout_follows_the_files_that_exist() {
    // Scrivener 2.x projects (format 1.5) have both ids, and keep their
    // files under their numbers.
    let items = [item(r#"ID="12" UUID="0F0F0F0F-0000-4000-8000-000000000001""#, "Text", "Scene", "")];
    let (_tmp, scriv) = project(&draft(&items), &[("Files/Docs/12.rtf", br"{\rtf1 From Docs.}")]);
    assert_eq!(scene(&plan(&scriv).unwrap(), "Scene").prose, "From Docs.\n");

    let (_tmp, scriv) = project(
        &draft(&items),
        &[("Files/Data/0F0F0F0F-0000-4000-8000-000000000001/content.rtf", br"{\rtf1 From Data.}")],
    );
    assert_eq!(scene(&plan(&scriv).unwrap(), "Scene").prose, "From Data.\n");

    // Scrivener 2 for Mac kept a document with pictures as an RTFD bundle.
    let items = [item(r#"ID="3""#, "Text", "Scene", "")];
    let (_tmp, scriv) = project(&draft(&items), &[("Files/Docs/3.rtfd/TXT.rtf", br"{\rtf1 From RTFD.}")]);
    assert_eq!(scene(&plan(&scriv).unwrap(), "Scene").prose, "From RTFD.\n");
}

#[test]
fn ids_are_never_paths() {
    let picture = item_with(r#"UUID="ok""#, "Image", "Pic", "<FileExtension>../x</FileExtension>", "");
    let binder = [
        draft(&[item(r#"UUID="../../secret""#, "Text", "Sneaky", "")]),
        item(r#"UUID="R""#, "ResearchFolder", "Research", &children(&[picture])),
    ]
    .concat();
    let (tmp, scriv) = project(&binder, &[("Files/Data/ok/content.gif", b"GIF89a")]);
    std::fs::write(tmp.path().join("secret"), "{\\rtf1 Secret.}").unwrap();
    let plan = plan(&scriv).unwrap();
    assert_eq!(scene(&plan, "Sneaky").prose, "");
    // The bad extension is ignored; the file there is found.
    assert_eq!(plan.research[0].dest, Path::new("Pic.gif"));
}

#[test]
fn other_top_level_items_are_research() {
    let binder = [
        draft(&[]),
        item(r#"UUID="T""#, "Text", "Outline", ""),
        item(r#"UUID="F""#, "Folder", "Places", &children(&[item(r#"UUID="P""#, "Text", "Port Calder", "")])),
    ]
    .concat();
    let (_tmp, scriv) = project(
        &binder,
        &[
            ("Files/Data/T/content.rtf", br"{\rtf1 The plan.}"),
            ("Files/Data/F/content.rtf", br"{\rtf1 About places.}"),
            ("Files/Data/P/content.rtf", br"{\rtf1 A harbour town.}"),
            ("Files/Data/P/notes.rtf", br"{\rtf1 Check the map.}"),
        ],
    );
    let plan = plan(&scriv).unwrap();
    let notes: Vec<(String, &str)> =
        plan.notes.iter().map(|n| (n.path.to_string_lossy().into_owned(), n.text.as_str())).collect();
    assert_eq!(
        notes,
        [
            ("Outline.md".to_owned(), "The plan.\n"),
            ("Places.md".to_owned(), "About places.\n"),
            ("Places/Port Calder.md".to_owned(), "A harbour town.\n\n## Notes\n\nCheck the map.\n"),
        ]
    );
}

#[test]
fn a_project_without_a_draft_is_empty_with_a_warning() {
    let (_tmp, scriv) = project(&item(r#"UUID="R""#, "ResearchFolder", "Research", ""), &[]);
    let plan = plan(&scriv).unwrap();
    assert!(plan.chapters.is_empty());
    assert_eq!(plan.warnings, ["The project has no Draft folder, so there is no manuscript to import."]);
}

#[test]
fn too_deep_binders_are_cut() {
    let mut inner = item(r#"UUID="X""#, "Text", "Deep", "");
    for _ in 0..binder::MAX_DEPTH + 5 {
        inner = item(r#"UUID="F""#, "Folder", "F", &children(&[inner]));
    }
    let (_tmp, scriv) = project(&draft(&[inner]), &[]);
    let plan = plan(&scriv).unwrap();
    assert!(plan.warnings.iter().any(|w| w.contains("nested more than")));
}

#[test]
fn finding_the_scrivx() {
    let (tmp, scriv) = project(&draft(&[item(r#"UUID="A""#, "Text", "A", "")]), &[]);
    // The .scrivx itself.
    assert_eq!(layout(&plan(&scriv.join("Test.scrivx")).unwrap()), owned(&[("A", &["A"])]));
    // The only one, named otherwise (a renamed folder).
    let renamed = tmp.path().join("Renamed.scriv");
    std::fs::rename(&scriv, &renamed).unwrap();
    assert!(plan(&renamed).is_ok());
    // Several, none named like the folder.
    std::fs::write(renamed.join("Other.scrivx"), "<ScrivenerProject/>").unwrap();
    assert!(matches!(plan(&renamed), Err(Error::Invalid(m)) if m.contains("several")));
    // Several, one named like the folder.
    std::fs::write(renamed.join("Renamed.scrivx"), "<ScrivenerProject/>").unwrap();
    assert!(plan(&renamed).unwrap().chapters.is_empty());
    // None.
    let empty = tmp.path().join("Empty.scriv");
    std::fs::create_dir(&empty).unwrap();
    assert!(matches!(plan(&empty), Err(Error::Invalid(m)) if m.contains("no .scrivx")));
    // No folder.
    assert!(matches!(plan(&tmp.path().join("Missing.scriv")), Err(Error::Io { .. })));
}

#[test]
fn unparsable_scrivx_is_an_error() {
    let (_tmp, scriv) = project("", &[]);
    std::fs::write(scriv.join("Test.scrivx"), "<ScrivenerProject><Binder>").unwrap();
    assert!(matches!(plan(&scriv), Err(Error::Parse { .. })));
    std::fs::write(scriv.join("Test.scrivx"), "<plist/>").unwrap();
    assert!(matches!(plan(&scriv), Err(Error::Parse { message, .. }) if message.contains("not a Scrivener project")));
}

#[test]
fn safe_file_names() {
    assert_eq!(safe_name("Ships/Boats: a list"), "Ships-Boats- a list");
    assert_eq!(safe_name("  .hidden.  "), "hidden");
    assert_eq!(safe_name("a\tb\nc"), "a-b-c");
    assert_eq!(safe_name("CON"), "CON_");
    assert_eq!(safe_name("com1"), "com1_");
    assert_eq!(safe_name("Comet"), "Comet");
    assert_eq!(safe_name("..."), "Untitled");
    assert_eq!(safe_name(&"x".repeat(300)).len(), 100);
    assert_eq!(safe_name("Café “Noir”"), "Café “Noir”");
}

#[test]
fn names_are_unique_case_insensitively() {
    let mut names = Names::default();
    assert_eq!(names.file(NOTES, Path::new(""), "A", ".md"), Path::new("A.md"));
    assert_eq!(names.file(NOTES, Path::new(""), "a", ".md"), Path::new("a 2.md"));
    // Another space: no clash.
    assert_eq!(names.file(RESEARCH, Path::new(""), "A", ".md"), Path::new("A.md"));
    assert_eq!(names.dir(Path::new(""), "A"), Path::new("A"));
    assert_eq!(names.dir(Path::new(""), "A"), Path::new("A 2"));
    assert_eq!(names.file(RESEARCH, Path::new("A"), "x", ""), Path::new("A/x"));
}

#[test]
fn counting_comments_beside_a_document() {
    let scrivener_3 =
        br#"<Comments><Comment ID="1"/><Comment ID="2" Footnote="Yes"/><Comment ID="3" Footnote="No"/></Comments>"#;
    assert_eq!(count_comments(scrivener_3), Some((2, 1)));
    let scrivener_2 = br#"<Links><CommentsAndFootnotes><Comment IsFootnote="Yes"/></CommentsAndFootnotes></Links>"#;
    assert_eq!(count_comments(scrivener_2), Some((0, 1)));
    assert_eq!(count_comments(b"not xml <"), None);
}

#[cfg(unix)]
#[test]
fn unreadable_files_are_imported_empty_with_a_warning() {
    use std::os::unix::fs::PermissionsExt;
    let (_tmp, scriv) = project(&draft(&[item(r#"UUID="A""#, "Text", "A", "")]), &[("Files/Data/A/content.rtf", b"x")]);
    let file = scriv.join("Files/Data/A/content.rtf");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&file).is_ok() {
        return; // Running as root: permissions don't apply.
    }
    let plan = plan(&scriv).unwrap();
    assert_eq!(scene(&plan, "A").prose, "");
    assert_eq!(plan.warnings, ["1 file couldn't be read, and its document was imported empty."]);
}
