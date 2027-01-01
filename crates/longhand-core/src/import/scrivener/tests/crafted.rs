//! Scrivener import tests on small binders crafted in a temporary folder:
//! how parts and folders flatten, statuses, the file layout, research,
//! finding the `.scrivx`, and what goes wrong.
use serde_json::json;

use super::*;

#[test]
fn folders_of_parts_are_flattened() {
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
        "1 folder of parts was flattened, since a new novel has only parts above its chapters; \
         its title is lost: “Book One”."
    );
    assert_eq!(plan.sections, [PlannedSection { title: "Part One".into(), up: 1, chapters: 0..2 }]);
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
    assert_eq!(plan.sections, [PlannedSection { title: "Part Two".into(), up: 1, chapters: 0..2 }]);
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
    assert_eq!(scene(&plan, "A").status, Some(DocumentStatus::Revised));
    assert_eq!(scene(&plan, "B").status, Some(DocumentStatus::Outline));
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

#[test]
fn media_and_the_top_folders_keep_their_text_and_notes() {
    let photo = |id: &str, title: &str, inner: &str| {
        item_with(&format!(r#"UUID="{id}""#), "Image", title, "<FileExtension>jpg</FileExtension>", inner)
    };
    let chapter = item(
        r#"UUID="C""#,
        "Folder",
        "One",
        &children(&[item(r#"UUID="S""#, "Text", "Dockside", ""), photo("M1", "Map", "")]),
    );
    // Media with documents under them: a chapter, and a folder in one.
    let album = photo("M2", "Album", &children(&[item(r#"UUID="S2""#, "Text", "Storm", ""), photo("M3", "Inset", &children(&[item(r#"UUID="S3""#, "Text", "Calm", "")]))]));
    let people = item(r#"UUID="F""#, "Folder", "People", &children(&[photo("M4", "Mara", "")]));
    let binder = [
        draft(&[chapter, album]),
        item(r#"UUID="R""#, "ResearchFolder", "Research", &children(&[people])),
    ]
    .concat();
    let mut files: Vec<(String, &[u8])> = Vec::new();
    for id in ["M1", "M2", "M3", "M4"] {
        files.push((format!("Files/Data/{id}/content.jpg"), b"JPEG"));
        files.push((format!("Files/Data/{id}/synopsis.txt"), b"A picture."));
        files.push((format!("Files/Data/{id}/notes.rtf"), br"{\rtf1 Grey eyes.}"));
    }
    for id in ["D", "R"] {
        files.push((format!("Files/Data/{id}/content.rtf"), br"{\rtf1 Text.}"));
        files.push((format!("Files/Data/{id}/synopsis.txt"), b"Synopsis."));
        files.push((format!("Files/Data/{id}/notes.rtf"), br"{\rtf1 Notes.}"));
    }
    let files: Vec<(&str, &[u8])> = files.iter().map(|(p, b)| (p.as_str(), *b)).collect();
    let (_tmp, scriv) = project(&binder, &files);
    let plan = plan(&scriv).unwrap();

    assert_eq!(layout(&plan), owned(&[("One", &["Dockside"]), ("Album", &["Storm", "Calm"])]));
    let picture = "A picture.\n\n## Notes\n\nGrey eyes.\n";
    let folder = "Synopsis.\n\nText.\n\n## Notes\n\nNotes.\n";
    let notes: Vec<(&str, &str)> = plan.notes.iter().map(|n| (n.path.to_str().unwrap(), n.text.as_str())).collect();
    assert_eq!(
        notes,
        [
            ("Draft.md", folder),
            ("Draft/Map.md", picture),
            ("Draft/Album.md", picture),
            ("Draft/Inset.md", picture),
            ("Research.md", folder),
            ("People/Mara.md", picture),
        ]
    );
    let copied: Vec<&str> = plan.research.iter().map(|f| f.dest.to_str().unwrap()).collect();
    let (imported, _) = crate::import::new_project(&_tmp.path().join("novel"), "Novel", &plan, "Test.scriv").unwrap();
    assert!(imported.research().contains_key("research/People/Mara.jpg"));
    assert!(imported.research().contains_key("research/Draft/Album.jpg"));
    assert_eq!(copied, ["Draft/Map.jpg", "Draft/Album.jpg", "Draft/Inset.jpg", "People/Mara.jpg"]);
    assert!(plan.warnings.contains(&"3 images or other files in the Draft were copied to research/.".to_owned()));
}

#[test]
fn long_titles_in_any_script_are_imported() {
    let title = "港".repeat(90);
    let binder = [
        draft(&[item(r#"UUID="S""#, "Text", "Scene", "")]),
        item(
            r#"UUID="R""#,
            "ResearchFolder",
            "Research",
            &children(&[
                item(r#"UUID="T""#, "Text", &title, &children(&[item(r#"UUID="U""#, "Text", &title, "")])),
                item_with(r#"UUID="P""#, "Image", &title, "<FileExtension>jpg</FileExtension>", ""),
            ]),
        ),
    ]
    .concat();
    let (tmp, scriv) = project(
        &binder,
        &[
            ("Files/Data/T/content.rtf", br"{\rtf1 One.}"),
            ("Files/Data/U/content.rtf", br"{\rtf1 Two.}"),
            ("Files/Data/P/content.jpg", b"JPEG"),
        ],
    );
    let plan = plan(&scriv).unwrap();
    let (_, summary) = crate::import::new_project(&tmp.path().join("novel"), "Novel", &plan, "Test.scriv").unwrap();
    assert_eq!((summary.scenes, summary.notes, summary.research), (1, 2, 1));
}
