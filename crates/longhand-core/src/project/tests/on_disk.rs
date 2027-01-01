//! Scene and entity files as other programs leave them: saving ones that
//! aren't written the way Longhand writes them, ids that don't match the
//! file name, and scenes whose file is gone.

use super::*;
use crate::manifest::{FORMAT_VERSION, SINGLE_FORMAT};

/// The same scene as files Longhand wouldn't write that way.
const ODD_SCENES: &[(&str, &str)] = &[
    ("no details", "<article><p>The ship came in.</p></article>"),
    ("a blank line first", "\n<body><p>The ship came in.</p></body>"),
    ("a BOM", "\u{feff}<body><p>The ship came in.</p></body>"),
    ("Windows line endings", "<body>\r\n<p>The ship came in.</p>\r\n</body>"),
];

#[test]
fn scenes_written_another_way_can_be_saved() {
    for (what, text) in ODD_SCENES {
        let (_dir, project) = temp_project();
        let id = slug("loose");
        let path = project.document_path(&id);
        fs::write(&path, text).unwrap();
        let open = || Project::open(project.root()).unwrap();

        let mut prose = open();
        prose.save_document_prose(&id, "It sailed.").unwrap_or_else(|e| panic!("{what}: {e}"));
        prose.save_document_prose(&id, "It sailed again.").unwrap_or_else(|e| panic!("{what}, again: {e}"));
        assert_eq!(open().document(&id).unwrap().prose(), "It sailed again.", "{what}");

        fs::write(&path, text).unwrap();
        let mut meta = open();
        meta.rename_document(&id, "Dockside").unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(open().document(&id).unwrap().meta().title, "Dockside", "{what}");

        // A change made by someone else is still noticed, also after a reload.
        fs::write(&path, text).unwrap();
        let mut project = open();
        fs::write(&path, text.replace("</p>", " More.</p>")).unwrap();
        assert!(matches!(project.save_document_prose(&id, "Mine."), Err(Error::ChangedOnDisk(_))), "{what}");
        project.reload_document(&id).unwrap();
        project.save_document_prose(&id, "Mine.").unwrap_or_else(|e| panic!("{what}, reloaded: {e}"));
    }
}

#[test]
fn sheets_written_another_way_can_be_saved() {
    let (_dir, project) = temp_project();
    let id = slug("mara");
    let path = project.root().join("codex/characters/mara.md");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    for text in ["A smuggler.\n", "---\r\nid: mara\r\ntype: character\r\nname: Mara\r\n---\r\n\r\nA smuggler.\r\n"] {
        fs::write(&path, text).unwrap();
        let mut project = Project::open(project.root()).unwrap();
        let mut meta = project.entity(&id).unwrap().meta().clone();
        meta.name = "Mara Voss".into();
        project.save_entity(meta.clone(), "A captain.\n").unwrap_or_else(|e| panic!("{text:?}: {e}"));
        project.save_entity(meta, "A captain now.\n").unwrap_or_else(|e| panic!("{text:?}, again: {e}"));
        assert_eq!(Project::open(project.root()).unwrap().entity(&id).unwrap().prose(), "A captain now.\n");
    }
}

/// A project with scenes `a` and `b`, where b's metadata says `id: a`,
/// as after copying the file.
fn copied_scene() -> (tempfile::TempDir, Project) {
    let (dir, project) = temp_project();
    let text = "<html><head><template id='longhand'>id: a\ntitle: A\nthreads:\n- storm\n</template></head><body><p>The ship came in.\n</p></body></html>";
    for id in ["a", "b"] {
        fs::write(project.document_path(&slug(id)), text).unwrap();
    }
    let project = Project::open(project.root()).unwrap();
    (dir, project)
}

#[test]
fn a_scene_with_anothers_id_keeps_its_own_file() {
    let (_dir, mut project) = copied_scene();
    let (a, b) = (slug("a"), slug("b"));
    let before = fs::read_to_string(project.document_path(&a)).unwrap();
    let reported = |p: &Project| p.problems.iter().filter(|p| p.message.contains("using b")).count();
    assert_eq!(reported(&project), 1, "{:?}", project.problems);

    let mut meta = project.document(&b).unwrap().meta().clone();
    assert_eq!(meta.id, b);
    meta.synopsis = "Arrival.".into();
    project.set_document_meta(meta).unwrap();
    assert_eq!(fs::read_to_string(project.document_path(&a)).unwrap(), before, "a is left alone");
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.document(&b).unwrap().meta().synopsis, "Arrival.");
    assert_eq!(reported(&reopened), 0, "writing b's details corrects its id");
}

#[test]
fn a_scene_given_anothers_id_outside_the_app_keeps_its_own_file() {
    let (_dir, mut project) = temp_project();
    let chapter = project.structure.sections[0].id.clone();
    let b = project.append_document(&chapter, "B").unwrap();
    project.refresh();
    let path = project.document_path(&b);
    let text = "<html><head><template id='longhand'>id: untitled-scene\ntitle: B, changed\n</template></head><body><p>The ship came in.\n</p></body></html>";

    fs::write(&path, text).unwrap();
    project.refresh();
    assert_eq!(project.document(&b).unwrap().meta().title, "B, changed");
    assert_eq!(project.document(&b).unwrap().meta().id, b, "read again by refresh");

    project.reload_document(&b).unwrap();
    assert_eq!(project.document(&b).unwrap().meta().id, b, "read again by reload");
    // Saving the prose isn't a conflict, and leaves the metadata as it was.
    project.save_document_prose(&b, "It sailed.\n").unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("id: untitled-scene") && saved.contains("<p>It sailed."), "{saved}");
}

#[test]
fn a_new_scene_doesnt_take_the_id_of_a_missing_one() {
    let (_dir, project) = temp_project();
    let chapter = project.chapters().next().unwrap().id.clone();
    let gone = first_scene(&project);
    fs::remove_file(project.document_path(&gone)).unwrap();

    let mut project = Project::open(project.root()).unwrap();
    let new = project.append_document(&chapter, "Untitled scene").unwrap();
    assert_eq!(new.as_str(), "untitled-scene-2");
    assert!(project.change_document_id(&new, &gone).is_err(), "its id can't be taken either");
    project.create_chapter("Chapter 2").unwrap();
    let reopened = Project::open(project.root()).unwrap();
    assert_eq!(reopened.structure.documents_in(&chapter).cloned().collect::<Vec<_>>(), [gone, new]);
}

#[test]
fn other_formats_are_refused() {
    let (_dir, project) = temp_project();
    let path = project.root().join(MANIFEST_FILE);
    let text = fs::read_to_string(&path).unwrap();
    let with_format = |n: u32| text.replace(&format!("format = {}", project.manifest.format), &format!("format = {n}"));
    fs::write(&path, with_format(SINGLE_FORMAT - 1)).unwrap();
    assert!(Project::open(project.root()).unwrap_err().to_string().contains("older version of Longhand"));
    fs::write(&path, with_format(FORMAT_VERSION + 1)).unwrap();
    assert!(Project::open(project.root()).unwrap_err().to_string().contains("please update Longhand"));
}

#[test]
fn external_stylesheet_is_preserved_until_the_writer_moves_it_aside() {
    let (_dir, mut project) = temp_project();
    let path = project.root().join("manuscript/longhand.css");
    let original = fs::read_to_string(&path).unwrap();
    let edited = format!("{original}\np {{ transition: all 1s; }}");
    fs::write(&path, &edited).unwrap();
    project.refresh();
    assert!(project.problems.iter().any(|p| p.path == path));
    let mut reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.iter().any(|p| p.path == path));
    assert_eq!(fs::read_to_string(&path).unwrap(), edited);
    fs::rename(&path, path.with_extension("css.backup")).unwrap();
    reopened.refresh();
    assert!(!reopened.problems.iter().any(|p| p.path == path));
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
}

#[test]
fn background_snapshot_does_not_create_browser_files() {
    let (_dir, project) = temp_project();
    let path = project.root().join("manuscript/longhand.css");
    fs::remove_file(&path).unwrap();
    Project::saved_snapshot(project.root()).unwrap();
    assert!(!path.exists());
}
