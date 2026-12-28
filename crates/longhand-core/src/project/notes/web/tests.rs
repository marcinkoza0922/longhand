//! Publication boundaries and races against the live project tree.

use super::*;
use crate::items::records::Storage;
use std::fs;

fn project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("Novel"), "Novel").unwrap();
    (dir, project)
}

fn source() -> Source {
    Source {
        url: "HTTPS://Example.TEST:443/Harbor?x=%2f#Map".into(),
        author: Some("Ada".into()),
        publication: None,
        accessed: Some("2024-02-29".into()),
    }
}

#[test]
fn local_pages_in_either_root_reopen_without_migration() {
    for section in [Section::Notes, Section::Research] {
        let (_dir, mut project) = project();
        let root = project.root().to_owned();
        for name in ["notes", "research"] {
            let path = root.join(name);
            if path.exists() {
                fs::remove_dir_all(path).unwrap();
            }
        }
        let manifest = root.join("longhand.toml");
        let original = fs::read(&manifest).unwrap();
        let first = project
            .create_bookmark(section, None, "Map.md", &source())
            .unwrap();
        assert_eq!(first.as_str(), "Map.md");
        assert_eq!(root.join("notes").exists(), section == Section::Notes);
        assert_eq!(root.join("research").exists(), section == Section::Research);
        let folder = match section {
            Section::Notes => project.create_note_folder(None, "Port"),
            Section::Research => project.create_research_folder(None, "Port"),
        }
        .unwrap();
        let nested = project.create_note_folder(Some(&folder), "Maps").unwrap();
        let second = project
            .create_bookmark(section, Some(&nested), "Chart", &source())
            .unwrap();
        assert_eq!(second.as_str(), "Port/Maps/Chart.md");
        assert_eq!(fs::read(&manifest).unwrap(), original);
        assert!(!root.join("item-links").exists());
        let reopened = Project::open(&root).unwrap();
        for path in [first, second] {
            let page = reopened.note(&path).unwrap();
            assert_eq!(page.prose(), "");
            assert!(page.meta().is_none());
            assert_eq!(page.bookmark().unwrap().source(), &source());
            assert_eq!(
                fs::read_to_string(reopened.note_file(&path)).unwrap(),
                page.bookmark().unwrap().header()
            );
        }
    }
}

#[test]
fn invalid_inputs_leave_no_page() {
    let (_dir, mut project) = project();
    fs::remove_dir(project.root().join("research")).unwrap();
    for name in ["", "../Map", "NUL", "A:B", ".hidden", "Map.md.md"] {
        assert!(
            project
                .create_bookmark(Section::Research, None, name, &source())
                .is_err()
        );
    }
    let mut invalid = source();
    invalid.url = "https://example.test/".to_owned() + &"é".repeat(1500);
    assert!(
        project
            .create_bookmark(Section::Research, None, "Map", &invalid)
            .is_err()
    );
    let folder = project.create_note_folder(None, "Port").unwrap();
    assert!(
        project
            .create_bookmark(Section::Research, Some(&folder), "Map", &source())
            .is_err()
    );
    assert!(!project.root().join("research").exists());
    assert_eq!(project.pages().count(), 0);
}

#[test]
fn failures_remove_staging_before_updating_caches() {
    for failure in [Step::Write, Step::Sync, Step::Validate, Step::Publish] {
        let (_dir, mut project) = project();
        let result = project.publish_bookmark(Section::Research, None, "Map", &source(), |step| {
            if step == failure {
                return Err(Error::Invalid("Injected failure".into()));
            }
            Ok(())
        });
        assert!(result.is_err());
        assert_eq!(project.pages().count(), 0);
        assert!(project.research().is_empty());
        assert_eq!(
            fs::read_dir(project.root().join("research"))
                .unwrap()
                .count(),
            0
        );
    }
}

#[test]
fn late_collision_never_overwrites() {
    for (step, name) in [(Step::Validate, "MAP.MD"), (Step::Publish, "Map.md")] {
        let (_dir, mut project) = project();
        let dir = project.root().join("notes");
        let result = project.publish_bookmark(Section::Notes, None, "Map", &source(), |at| {
            if at == step {
                fs::write(dir.join(name), "Occupied").unwrap();
            }
            Ok(())
        });
        assert!(result.is_err());
        assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), "Occupied");
        assert_eq!(fs::read_dir(dir).unwrap().count(), 1);
        assert_eq!(project.pages().count(), 0);
    }
}

#[test]
fn late_virtual_reservation_blocks_publication() {
    let (_dir, mut project) = project();
    let root = project.root().to_owned();
    let result = project.publish_bookmark(Section::Notes, None, "Map", &source(), |step| {
        if step == Step::Validate {
            let path = ItemPath::parse("notes/MAP.md").unwrap();
            Index::read(&root)
                .unwrap()
                .identify(&root, &path, Some(Storage::Linked))
                .unwrap();
        }
        Ok(())
    });
    assert!(result.is_err());
    assert_eq!(fs::read_dir(root.join("notes")).unwrap().count(), 0);
    assert_eq!(project.pages().count(), 0);
}

#[cfg(unix)]
#[test]
fn moved_or_linked_parent_cannot_redirect_publication_or_cleanup() {
    for link in [false, true] {
        let (dir, mut project) = project();
        let folder = project.create_note_folder(None, "Port").unwrap();
        let parent = project.note_file(&folder);
        let moved = dir.path().join("moved");
        let outside = dir.path().join("outside");
        fs::create_dir(&outside).unwrap();
        let result =
            project.publish_bookmark(Section::Notes, Some(&folder), "Map", &source(), |step| {
                if step == Step::Validate {
                    fs::rename(&parent, &moved).unwrap();
                    if link {
                        std::os::unix::fs::symlink(&outside, &parent).unwrap();
                    }
                }
                Ok(())
            });
        assert!(result.is_err());
        assert_eq!(fs::read_dir(moved).unwrap().count(), 0);
        assert_eq!(fs::read_dir(outside).unwrap().count(), 0);
        assert_eq!(project.pages().count(), 0);
    }
}

#[test]
fn reference_and_unreadable_bytes_stay_out_of_pages() {
    let (_dir, project) = project();
    let root = project.root();
    let dir = root.join("notes");
    fs::create_dir_all(&dir).unwrap();
    let reference = ItemPath::parse("notes/Map.md").unwrap();
    Index::read(root)
        .unwrap()
        .identify(root, &reference, Some(Storage::Local))
        .unwrap();
    let header = Bookmark::new(&source()).unwrap();
    fs::write(dir.join("Map.md"), header.header()).unwrap();
    fs::write(dir.join("Nul.md"), b"\0").unwrap();
    fs::write(dir.join("Bad.md"), [255]).unwrap();
    let reopened = Project::open(root).unwrap();
    assert_eq!(reopened.pages().count(), 0);
    assert!(reopened.note_files().contains_key("notes/Map.md"));
    assert_eq!(fs::read(dir.join("Nul.md")).unwrap(), b"\0");
    assert_eq!(fs::read(dir.join("Bad.md")).unwrap(), [255]);
}

#[test]
fn web_pages_refuse_flattening_but_allow_grouping_and_attachments() {
    use crate::items::ItemPath;
    use crate::manifest::ITEM_LINKS_FORMAT;
    use crate::note::web::COPY_OBSERVATIONS;
    use crate::Slug;

    for section in [Section::Notes, Section::Research] {
        for damaged in [false, true] {
            let (_dir, project) = project();
            let manifest = project.root().join("longhand.toml");
            let old = fs::read_to_string(&manifest).unwrap().replace("format = 14", "format = 13");
            fs::write(&manifest, &old).unwrap();
            let mut project = Project::open(project.root()).unwrap();
            assert_eq!(project.manifest.format, 13);
            let folder = match section {
                Section::Notes => project.create_note_folder(None, "Port"),
                Section::Research => project.create_research_folder(None, "Port"),
            }.unwrap();
            let page = project.create_bookmark(section, Some(&folder), "Map", &source()).unwrap();
            let kind = Slug::new("character").unwrap();
            let typed = project.create_note(Some(&folder), "Crew", Some(&kind)).unwrap();
            let file = project.note_file(&page);
            if damaged {
                fs::write(&file, "```longhand-web-v2\n{}\n```\nNotes").unwrap();
                project.reload_note(&page).unwrap();
            }
            let original = fs::read(&file).unwrap();
            let fields = fs::read(project.note_file(&typed)).unwrap();
            for template in [None, Some(&kind)] {
                assert!(project.set_note_template(&page, template).unwrap_err().to_string().contains(COPY_OBSERVATIONS));
            }
            assert!(project.note_to_codex(&page, &kind).unwrap_err().to_string().contains(COPY_OBSERVATIONS));
            for paths in [[page.clone(), typed.clone()], [typed.clone(), page.clone()]] {
                for prepend in [true, false] {
                    assert!(project.combine_notes(&paths, None, prepend).unwrap_err().to_string().contains(COPY_OBSERVATIONS));
                }
            }
            let members = project.flat_notes(&folder).unwrap();
            assert!(project.combine_notes(&members, Some(&folder), false).unwrap_err().to_string().contains(COPY_OBSERVATIONS));
            assert_eq!(fs::read(&file).unwrap(), original);
            assert_eq!(fs::read(project.note_file(&typed)).unwrap(), fields);
            assert!(!project.root().join(section.directory()).join("Port.md").exists());
            assert!(project.attach_files(&typed, &[ItemPath::from_note(&page).unwrap()]).is_err());
            assert_eq!(fs::read_to_string(&manifest).unwrap(), old);
            let attachment = file.with_file_name("map.png");
            fs::write(&attachment, b"map").unwrap();
            let target = ItemPath::new(section, "Port/map.png").unwrap();
            project.attach_files(&page, &[target]).unwrap();
            assert_eq!(project.manifest.format, ITEM_LINKS_FORMAT);
            let ids = project.attachments(&page).unwrap();
            let group = project.group_notes(&typed, &page).unwrap();
            let moved = page.moved(&folder, &group).unwrap();
            assert_eq!(project.attachments(&moved).unwrap(), ids);
            project.detach_file(&moved, *ids.first().unwrap()).unwrap();
            assert!(project.attachments(&moved).unwrap().is_empty());
            assert_eq!(fs::read(project.note_file(&moved)).unwrap(), original);
            assert_eq!(fs::read(attachment).unwrap(), b"map");
        }
    }
}
