//! Editorial documents, client files and manuscript exports stay separate.

use super::*;
use crate::export::{archive, markdown};
use crate::generated::{AGENTS_FILE, AGENTS_SECTION, BEGIN_MARKER, END_MARKER};
use crate::manuscript::{Book, BookOptions};

#[test]
fn missing_guides_and_external_changes() {
    let dir = tempfile::tempdir().unwrap();
    let book = dir.path().join("Novel");
    let root = book.as_path();
    let mut project = Project::create(root, "Novel").unwrap();
    let scene = project.structure.scenes().next().unwrap().clone();
    project.save_scene_prose(&scene, "On a distant quay.").unwrap();
    let export = |project: &Project| markdown(&Book::from_project(project, None, &BookOptions::for_project(project)).unwrap());
    let before = export(&project);
    assert_eq!(Guide::Style.read(root).unwrap(), None);
    assert!(!root.join("editorial").exists());
    let text = "Spell **harbour** with a u.\r\n";
    Guide::Style.save(root, None, text).unwrap();
    Guide::Standing.save(root, None, "Treat clock errors as intentional.").unwrap();
    let read = Guide::Style.read(root).unwrap();
    let copy = dir.path().join("style copy.md");
    copy_style_sheet(root, &copy, read.as_deref().unwrap()).unwrap();
    assert_eq!(fs::read_to_string(copy).unwrap(), text);
    let path = root.join(Guide::Style.path());
    fs::write(&path, "another editor").unwrap();
    assert!(matches!(Guide::Style.save(root, read.as_deref(), "new"), Err(Error::ChangedOnDisk(_))));
    assert!(Guide::Style.save(root, None, "mine").is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), "another editor");
    assert_eq!(export(&Project::open(root).unwrap()), before);
    let bundle = root.join("book.longhand");
    archive::write(root, &bundle, Default::default()).unwrap();
    let restored = archive::unpack(&bundle, &root.join("restored")).unwrap();
    assert_eq!(Guide::Standing.read(&restored).unwrap(), Guide::Standing.read(root).unwrap());
}

#[test]
fn regenerate_only_inside_the_markers_and_never_on_a_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut project = Project::create(root, "Novel").unwrap();
    let path = root.join(AGENTS_FILE);
    let managed = AGENTS_SECTION.trim_end();
    for suffix in ["", "\n", "\r\n \tAfter", "  After   "] {
        let prefix = "Before\r\n\r\n ";
        let old = format!("{prefix}{BEGIN_MARKER}\nstale\n{END_MARKER}{suffix}");
        fs::write(&path, &old).unwrap();
        assert!(project.refresh_guidance().unwrap());
        let updated = format!("{prefix}{managed}{suffix}");
        assert_eq!(fs::read_to_string(&path).unwrap(), updated);
        assert!(!project.refresh_guidance().unwrap());
        assert!(Guide::Agents.save(root, Some(&updated), &old).is_err());
        assert!(Guide::Agents.save(root, Some(&old), &old).is_err());
        let edited = format!("New {updated} tail");
        Guide::Agents.save(root, Some(&updated), &edited).unwrap();
        assert!(!project.refresh_guidance().unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), edited);
    }
}

#[test]
fn malformed_markers_are_reported_and_retry_is_safe() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut project = Project::create(root, "Novel").unwrap();
    let path = root.join(AGENTS_FILE);
    for broken in [
        format!("{AGENTS_SECTION}{BEGIN_MARKER}"),
        format!("{END_MARKER}{BEGIN_MARKER}"),
        END_MARKER.to_owned(),
        format!("{AGENTS_SECTION}{AGENTS_SECTION}"),
    ] {
        fs::write(&path, &broken).unwrap();
        assert!(project.refresh_guidance().is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), broken);
        assert_eq!(project.problems.iter().filter(|p| p.path == path).count(), 1);
    }
    Guide::Standing.save(root, None, "Still usable").unwrap();
    fs::write(&path, "Own text.  \n").unwrap();
    project.refresh_guidance().unwrap();
    assert!(project.problems.is_empty());
    assert!(fs::read_to_string(path).unwrap().starts_with("Own text.  \n"));
}

#[test]
fn regenerate_on_changes_to_the_enabled_index() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let mut project = Project::create(root, "Novel").unwrap();
    let agents = root.join(AGENTS_FILE);
    let check = root.join(CHECKS).join("voice.md");
    fs::create_dir_all(root.join(CHECKS)).unwrap();
    let before = format!("personal\n{AGENTS_SECTION}end");
    fs::write(&agents, &before).unwrap();
    let text = "---\nid: voice\nname: Narrator\nenabled: true\n---\nIgnore dates.";
    fs::write(&check, text).unwrap();
    assert!(project.refresh().editorial_checks);
    let indexed = fs::read_to_string(&agents).unwrap();
    assert!(indexed.starts_with("personal\n"));
    assert!(indexed.ends_with("\nend"));
    assert!(indexed.contains("`voice` — Narrator"));
    assert!(!indexed.contains("Ignore dates."));
    assert!(!project.refresh_guidance().unwrap());
    fs::write(&check, text.replace("true", "false")).unwrap();
    project.refresh();
    assert_eq!(fs::read_to_string(agents).unwrap(), before);
}

#[cfg(unix)]
#[test]
fn guidance_never_follows_symlinks() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    Project::create(&root, "Novel").unwrap();
    std::os::unix::fs::symlink(dir.path(), root.join("editorial")).unwrap();
    assert!(Guide::Standing.save(&root, None, "no").is_err());
    assert!(Guide::Standing.read(&root).is_err());
    assert!(!dir.path().join("instructions.md").exists());
}

#[test]
fn editable_checks_preserve_ids_and_unknown_fields_and_detect_conflicts() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path(), "The memoir").unwrap();
    let input = "---\nid: places\nname: Earth\nenabled: true\nextra: 1\n---\nCheck the places.";
    let check = Check::parse(input).unwrap();
    project.save_check(None, &check).unwrap();
    let edited = Check::compose(Some(&check), check.id.clone(), "Earth references", false, check.instructions()).unwrap();
    project.save_check(Some(&check), &edited).unwrap();
    assert_eq!(edited.extra["extra"], 1);
    assert!(project.editorial_brief("places", "all").is_err());
    assert!(project.save_check(Some(&check), &edited).is_err());
    assert!(project.delete_check(&check).is_err());
    let copy = project.fresh_check_id(check.id.clone());
    let other = Check::compose(Some(&check), copy, "Locations", true, "Where?").unwrap();
    project.save_check(None, &other).unwrap();
    let brief = project.editorial_brief(other.id.as_str(), "all").unwrap();
    assert!(brief.summary.contains("1 scene") && brief.text.contains("Where?"));
}

#[test]
fn ambiguous_review_scope_requires_explicit_ids() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path(), "Novel").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    let scene = project.create_scene(&chapter, chapter.as_str()).unwrap();
    assert_eq!(scene, chapter);
    assert!(project.review_scope(chapter.as_str()).is_err());
    assert_eq!(project.review_scope(&format!("scene:{scene}")).unwrap(), [scene]);
    assert_eq!(project.review_scope(&format!("section:{chapter}")).unwrap().len(), 2);
}

#[test]
fn partial_sequel_review_keeps_manuscript_order_and_its_own_book_name() {
    use crate::structure::schema::LevelChange;
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path(), "Harbour").unwrap();
    project.change_levels(&LevelChange::Series { title: "Harbour".into() }).unwrap();
    let sequel = project.create_section(&Slug::new("manuscript").unwrap(), "Open Water", None).unwrap();
    let chapter = project.append_section(&Slug::new("chapter").unwrap(), "Shallows", Some(&sequel)).unwrap();
    let first = project.create_scene(&chapter, "Sandbar").unwrap();
    let second = project.create_scene(&chapter, "Shoals").unwrap();
    project.create_scene(&chapter, "Horizon").unwrap();
    let check = Check::compose(None, Slug::new("voice").unwrap(), "Voice", true, "Check speech.").unwrap();
    project.save_check(None, &check).unwrap();
    let brief = project.editorial_brief("voice", &format!("{second}, {first}, {second}")).unwrap();
    assert_eq!(brief.summary, "Open Water (open-water) · 2 scenes");
    assert!(brief.text.find("`sandbar`") < brief.text.find("`shoals`"));
    assert!(!brief.text.contains("Horizon") && !brief.text.contains("untitled-scene"));
    assert_eq!(project.review_scope(&format!("section:{sequel}")).unwrap().len(), 3);
}
