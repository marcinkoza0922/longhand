//! Notes on disk and in the project: names, folders, links, unlisted files,
//! and the way to the Codex and back.

use std::fs;
use std::path::Path;

use super::*;
use crate::annotation::{AUTHOR_HUMAN, Annotation, Kind};
use crate::entity::Provenance;
use crate::vcs::Vcs;

fn temp_project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path().join("Novel"), "My Novel").unwrap();
    (dir, project)
}

fn path(p: &str) -> NotePath {
    NotePath::new(p).unwrap()
}

#[test]
fn grouping_same_named_pages_keeps_both_identities_and_research_scope() {
    use crate::{items::ItemPath, related::Kind, vcs::history};
    let (_dir, mut project) = temp_project();
    let a = project.create_research_page(None, "Map", None).unwrap();
    let b = project.create_note(None, "Map", None).unwrap();
    let scene = project.documents().next().unwrap().0.clone();
    for page in [&a, &b] {
        project.relate(Kind::Scene, scene.clone(), &ItemPath::from_note(page).unwrap(), None).unwrap();
    }
    let root = project.root().to_owned();
    let index = crate::items::records::Index::read(&root).unwrap();
    let folder = project.group_notes(&a, &b).unwrap();
    assert_eq!(folder.to_project(), "research/Map");
    let mut project = Project::open(&root).unwrap();
    let moved = crate::items::records::Index::read(&root).unwrap();
    for (old, new) in [(a, "research/Map/Map.md"), (b, "research/Map/Map 2.md")] {
        let id = index.find(&ItemPath::from_note(&old).unwrap()).unwrap();
        assert_eq!(moved.find(&ItemPath::parse(new).unwrap()), Some(id));
    }
    let head = history::head_id(&root).unwrap();
    let info = history::commit_info(&root, &head).unwrap();
    assert_eq!(info.message.matches("Longhand-Move:").count(), 2);
    let pages = project.flat_notes(&folder).unwrap();
    let combined = project.combine_notes(&pages, Some(&folder), false).unwrap();
    assert_eq!(combined.to_project(), "research/Map.md");
}

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn write(project: &Project, file: &str, text: &str) {
    let file = project.root().join(NOTES_DIR).join(file);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn read(project: &Project, p: &str) -> String {
    fs::read_to_string(project.root().join(NOTES_DIR).join(p)).unwrap()
}

/// Every folder and note, as the binder lists them.
fn tree(project: &Project) -> Vec<String> {
    fn add(project: &Project, folder: Option<&NotePath>, out: &mut Vec<String>) {
        let (folders, notes) = project.notes_in(folder);
        for folder in folders {
            out.push(format!("{folder}/"));
            add(project, Some(folder), out);
        }
        out.extend(notes.into_iter().map(NotePath::to_string));
    }
    let mut out = Vec::new();
    add(project, None, &mut out);
    out
}

#[test]
fn folders_come_first_and_numbers_count() {
    let (_dir, project) = temp_project();
    assert!(tree(&project).is_empty(), "a new novel has none");
    for file in ["b.md", "Draft 10.md", "draft 2.txt", "Zed/x.md", "act/deep/er.md", "map.png", ".hid.md", ".git/a.md"] {
        write(&project, file, "Text.");
    }
    let project = Project::open(project.root()).unwrap();
    let shown = ["act/", "act/deep/", "act/deep/er.md", "Zed/", "Zed/x.md", "b.md", "draft 2.txt", "Draft 10.md"];
    assert_eq!(tree(&project), shown);
    let folders: Vec<_> = project.note_folders().into_iter().map(NotePath::as_str).collect();
    assert_eq!(folders, ["act", "act/deep", "Zed"]);
}

#[test]
fn names_are_checked_and_taken_ones_numbered() {
    let (_dir, mut project) = temp_project();
    for name in ["", " . ", "a/b", "../a", "Why?", "nul"] {
        assert!(project.create_note(None, name, None).is_err(), "{name:?}");
        assert!(project.create_note_folder(None, name).is_err(), "{name:?}");
    }
    let ideas = project.create_note(None, " Ideas ", None).unwrap();
    assert_eq!(project.create_note(None, "ideas", None).unwrap(), path("ideas 2.md"), "case doesn't tell them apart");
    assert_eq!(project.create_note(None, "IDEAS", None).unwrap(), path("IDEAS 3.md"));
    assert_eq!(project.create_note_folder(None, "Ideas").unwrap(), path("Ideas"), "a folder has no extension");
    assert_eq!(project.create_note_folder(None, "ideas").unwrap(), path("ideas 2"));
    assert!(project.create_note(Some(&path("Nowhere")), "a", None).is_err());

    // A change of case alone takes no number, nor does the same name.
    let ideas = project.rename_note(&ideas, "IDEAS").unwrap();
    assert_eq!(ideas, path("IDEAS.md"));
    assert_eq!(project.rename_note(&ideas, "IDEAS.md").unwrap(), ideas);
    assert_eq!(project.rename_note(&ideas, "ideas 2").unwrap(), path("ideas 2 2.md"));
    assert!(project.rename_note(&path("ideas 2.md"), "a:b").is_err());
    write(&project, "log.txt", "x");
    project.refresh();
    assert_eq!(project.rename_note(&path("log.txt"), "Diary.TXT").unwrap(), path("Diary.txt"));
    assert_eq!(tree(&project), tree(&Project::open(project.root()).unwrap()));
}

#[test]
fn folders_move_with_everything_in_them() {
    let (_dir, mut project) = temp_project();
    for file in ["a/b/one.md", "a/b/map.png", "a/two.md", "c/b/three.md", "two.md"] {
        write(&project, file, file);
    }
    project.refresh();
    let moved = project.move_note(&path("a/b"), Some(&path("c"))).unwrap();
    assert_eq!(moved, path("c/b 2"));
    assert_eq!((read(&project, "c/b 2/one.md"), read(&project, "c/b 2/map.png")), ("a/b/one.md".into(), "a/b/map.png".into()));
    assert_eq!(project.move_note(&path("a/two.md"), None).unwrap(), path("two 2.md"));
    assert_eq!(project.move_note(&path("two.md"), None).unwrap(), path("two.md"), "where it is already");
    assert!(project.move_note(&path("c"), Some(&path("c/b"))).is_err());
    assert!(project.move_note(&path("c"), Some(&path("c"))).is_err());
    assert_eq!(project.rename_note(&path("c"), "d").unwrap(), path("d"));
    assert_eq!(tree(&project), ["a/", "d/", "d/b/", "d/b/three.md", "d/b 2/", "d/b 2/one.md", "two.md", "two 2.md"]);
    assert_eq!(project.note(&path("d/b/three.md")).unwrap().prose(), "c/b/three.md");
    let changes = project.refresh();
    assert!(changes.is_empty(), "{changes:?}");
    assert_eq!(tree(&project), tree(&Project::open(project.root()).unwrap()));
}

#[cfg(unix)]
#[test]
fn links_out_of_the_project_and_round_in_circles_are_skipped() {
    use std::os::unix::fs::symlink;
    let (dir, project) = temp_project();
    let outside = dir.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("secret.md"), "x").unwrap();
    write(&project, "real/a.md", "A.");
    let notes = project.root().join(NOTES_DIR);
    symlink(&outside, notes.join("out")).unwrap();
    symlink(outside.join("secret.md"), notes.join("secret.md")).unwrap();
    symlink(&notes, notes.join("real/up")).unwrap();
    symlink(notes.join("gone.md"), notes.join("broken.md")).unwrap();
    symlink(notes.join("real/a.md"), notes.join("also.md")).unwrap();
    let mut project = Project::open(project.root()).unwrap();
    assert_eq!(tree(&project), ["real/", "real/a.md"]);
    assert!(project.problems.is_empty(), "{:?}", project.problems);

    assert!(project.save_note(&path("also.md"), None, "B.").is_err());
    assert_eq!(read(&project, "real/a.md"), "A.");
    assert_eq!(project.files_at_note(&path("real")).unwrap(), ["notes/real/a.md", "notes/real/up"]);
    project.refresh();
    fs::remove_file(notes.join("also.md")).unwrap();
    project.delete_note(&path("real")).unwrap();
    assert!(tree(&project).is_empty() && notes.is_dir() && outside.join("secret.md").exists());
}

#[test]
fn unlisted_files_count_and_what_git_leaves_out_is_named() {
    let (_dir, mut project) = temp_project();
    fs::write(project.root().join(".gitignore"), "*.log\n").unwrap();
    for file in ["a/one.md", "a/.hidden", "a/b/map.png", "a/b/x.log"] {
        write(&project, file, "x");
    }
    write(&project, "a/big.txt", &"x".repeat(2_000_000));
    project.refresh();
    project.manifest.versioning.max_file_mb = 1.0;
    let files = project.files_at_note(&path("a")).unwrap();
    assert_eq!(files, ["notes/a/.hidden", "notes/a/b/map.png", "notes/a/b/x.log", "notes/a/big.txt", "notes/a/one.md"]);
    let vcs = Vcs::open_or_init(project.root()).unwrap();
    let left_out = vcs.left_out(&files, &project.manifest.versioning).unwrap();
    assert_eq!(left_out, ["notes/a/b/x.log", "notes/a/big.txt"]);
    assert_eq!(project.files_at_note(&path("a/one.md")).unwrap(), ["notes/a/one.md"]);
}

#[test]
fn saving_never_overwrites_a_change_on_disk() {
    let (_dir, mut project) = temp_project();
    let own = "---\ntags: [a,  b]\n---\nMine.\r\n";
    write(&project, "a.md", own);
    let changes = project.refresh();
    assert_eq!((changes.notes.len(), changes.note_folders), (1, false));
    let a = path("a.md");
    project.save_note(&a, None, own).unwrap();
    assert_eq!(read(&project, "a.md"), own);
    project.save_note(&a, None, "New.").unwrap();
    assert!(project.refresh().is_empty(), "its own write");
    write(&project, "a.md", "Theirs.");
    assert!(matches!(project.save_note(&a, None, "Newer."), Err(Error::ChangedOnDisk(_))));
    assert!(matches!(project.set_note_template(&a, Some(&slug("character"))), Err(Error::ChangedOnDisk(_))));
    assert_eq!(read(&project, "a.md"), "Theirs.");
    project.reload_note(&a).unwrap();
    assert_eq!(project.note(&a).unwrap().prose(), "Theirs.");
    fs::remove_file(project.note_file(&a)).unwrap();
    assert!(project.refresh().notes.contains(&a) && project.note(&a).is_none());
}

/// Frontmatter typed into a note that is open as text stays text until the
/// note is opened again, or saving would write it twice.
#[test]
fn a_template_typed_by_hand_waits_for_the_next_opening() {
    let (_dir, mut project) = temp_project();
    let a = project.create_note(None, "a", None).unwrap();
    let typed = "---\ntemplate: character\n---\nText.";
    project.save_note(&a, None, typed).unwrap();
    project.save_note(&a, None, &format!("{typed} More.")).unwrap();
    assert_eq!(read(&project, "a.md"), format!("{typed} More."));
    project.reparse_note(&a);
    let note = project.note(&a).unwrap();
    assert_eq!((note.prose(), note.meta().unwrap().template.as_str()), ("Text. More.", "character"));
}

#[test]
fn an_unreadable_note_is_reported_and_left_alone() {
    let (_dir, mut project) = temp_project();
    let file = project.root().join("notes/latin.txt");
    fs::write(&file, b"caf\xe9").unwrap();
    assert!(project.refresh().note_folders);
    assert!(project.note_files().contains_key("notes/latin.txt"));
    assert!(project.problems.iter().any(|p| p.path == file));
    assert!(Project::open(project.root()).unwrap().problems.iter().any(|p| p.path == file));
    fs::remove_file(&file).unwrap();
    project.refresh();
    assert!(project.problems.is_empty());
}

/// A character with everything a sheet can have, and something that refers
/// to it in every way.
fn with_tobin(project: &mut Project) -> Slug {
    let id = project.create_entity(&slug("character-minor"), "Tobin").unwrap();
    let mut meta = project.entity(&id).unwrap().meta().clone();
    meta.aliases = vec!["the ferryman".into()];
    meta.provenance = Provenance::Agent;
    meta.set_field("age", Some(serde_json::json!(61)));
    meta.set_field("shoe_size", Some(serde_json::json!({ "left": 9 })));
    project.save_entity(meta, "A boatman.\n\nOf few words.\n").unwrap();
    let id = project.change_entity_id(&id, &slug("the-ferryman")).map(|_| slug("the-ferryman")).unwrap();
    let scene = project.structure.documents().next().unwrap().clone();
    project.save_document_prose(&scene, "He waited by the boat.").unwrap();
    let mut document_meta = project.document(&scene).unwrap().meta().clone();
    document_meta.pov = Some(id.clone());
    project.set_document_meta(document_meta).unwrap();
    let mut set = project.annotations(&scene);
    let mut link = Annotation::new(Kind::Link, AUTHOR_HUMAN);
    link.target = Some(id.clone());
    set.add(link, Some(0..2), "He waited by the boat.");
    project.set_annotations(&scene, set).unwrap();
    id
}

#[test]
fn to_notes_and_back_restores_the_entry() {
    let (_dir, mut project) = temp_project();
    let id = with_tobin(&mut project);
    let before = project.entity(&id).unwrap().clone();
    let uses = project.entity_uses(&id);
    assert_eq!(uses, EntityUses { references: 1, links: 1 });
    let folder = project.create_note_folder(None, "Maybe").unwrap();

    let note = project.entity_to_note(&id, Some(&folder)).unwrap();
    assert_eq!(note, path("Maybe/Tobin.md"));
    assert!(project.entity(&id).is_none() && !project.root().join("codex/characters/the-ferryman.md").exists());
    let project_again = Project::open(project.root()).unwrap();
    assert_eq!(project_again.note(&note).unwrap().meta().unwrap().codex_id.as_deref(), Some("the-ferryman"));

    assert_eq!(project.note_to_codex(&note, &slug("character-minor")).unwrap(), id);
    assert!(project.note(&note).is_none() && !project.note_file(&note).exists());
    let project = Project::open(project.root()).unwrap();
    let after = project.entity(&id).unwrap();
    let mut expected = before.meta().clone();
    expected.provenance = Provenance::Human;
    assert_eq!((after.meta(), after.prose()), (&expected, before.prose()));
    assert_eq!(project.entity_uses(&id), uses, "what referred to it does again");
}

#[test]
fn an_id_taken_meanwhile_isnt_reused() {
    let (_dir, mut project) = temp_project();
    let id = project.create_entity(&slug("character"), "Tobin").unwrap();
    let note = project.entity_to_note(&id, None).unwrap();
    project.create_entity(&slug("location"), "Tobin").unwrap();
    assert_eq!(project.note_to_codex(&note, &slug("character")).unwrap(), slug("tobin-2"));
}

#[test]
fn any_note_can_become_an_entry() {
    let (_dir, mut project) = temp_project();
    write(&project, "The Gull.txt", "---\nnot frontmatter\n---\nA ship.");
    write(&project, "Old/Calder.md", "---\nname: X\ncolour: red\n---\n\nA port.\n");
    write(&project, "Broken.md", "---\na: {b\n---\nText.\n");
    write(&project, "言葉.md", "Words.");
    project.refresh();
    let gull = project.note_to_codex(&path("The Gull.txt"), &slug("item")).unwrap();
    assert_eq!(project.entity(&gull).unwrap().prose(), "---\nnot frontmatter\n---\nA ship.");
    let calder = project.note_to_codex(&path("Old/Calder.md"), &slug("location")).unwrap();
    let meta = project.entity(&calder).unwrap().meta();
    assert_eq!((meta.name.as_str(), meta.extra["note_name"].as_str(), meta.extra["colour"].as_str()), ("Calder", Some("X"), Some("red")));
    assert!(project.note_to_codex(&path("Broken.md"), &slug("item")).is_err());
    assert!(project.note(&path("Broken.md")).is_some(), "left where it was");
    assert!(project.note_to_codex(&path("言葉.md"), &slug("no-such-type")).is_err());
    project.note_to_codex(&path("言葉.md"), &slug("concept")).unwrap();
    let reopened = Project::open(project.root()).unwrap();
    assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    assert_eq!(reopened.entities().count(), 3);
}

#[test]
fn an_entrys_name_is_made_safe_for_a_file() {
    let (_dir, mut project) = temp_project();
    let id = project.create_entity(&slug("concept"), "Who: the king?").unwrap();
    assert_eq!(project.entity_to_note(&id, None).unwrap(), path("Who- the king-.md"));
}

#[test]
fn templates_are_entity_types() {
    let (_dir, mut project) = temp_project();
    assert!(project.create_note(None, "a", Some(&slug("nothing"))).is_err());
    let a = project.create_note(None, "a", Some(&slug("character"))).unwrap();
    assert_eq!(read(&project, "a.md"), "---\ntemplate: character\n---\n\n");
    assert!(project.entities().next().is_none(), "it isn't an entity");
    project.set_note_template(&a, None).unwrap();
    assert_eq!(read(&project, "a.md"), "");
    write(&project, "b.txt", "x");
    project.refresh();
    assert!(project.set_note_template(&path("b.txt"), Some(&slug("character"))).is_err());
    assert!(Path::new(&project.note_file(&a)).exists());
}

#[test]
fn fields_follow_a_changed_id() {
    let (_dir, mut project) = temp_project();
    let faction = slug("faction");
    let mut fty = project.entity_type(&faction).unwrap().clone();
    let mut members = crate::entity::FieldDef::new("members", crate::entity::FieldKind::Ref);
    members.to = Some(slug("character"));
    members.multiple = true;
    fty.fields.push(members);
    project.save_entity_type(&faction, fty).unwrap();
    let mara = project.create_entity(&slug("character"), "Mara").unwrap();
    let guild = project.create_note(None, "Guild", Some(&faction)).unwrap();
    let mut meta = project.note(&guild).unwrap().meta().unwrap().clone();
    meta.extra.insert("members".into(), serde_json::json!(["mara", "tobin"]));
    project.save_note(&guild, Some(&meta), "Text.").unwrap();
    assert_eq!(project.entity_uses(&mara), EntityUses::default(), "a note isn't a reference");
    project.change_entity_id(&mara, &slug("mara-voss")).unwrap();
    project.change_entity_type_id(&faction, &slug("guild")).unwrap();
    let project = Project::open(project.root()).unwrap();
    let note = project.note(&guild).unwrap();
    assert_eq!((note.meta().unwrap().template.as_str(), note.prose()), ("guild", "Text."));
    assert_eq!(note.meta().unwrap().extra["members"], serde_json::json!(["mara-voss", "tobin"]));
}

/// Keep mine, after a template came or went on disk: what the writer sees is
/// what is written.
#[test]
fn overwriting_writes_the_note_as_it_was_open() {
    let (_dir, mut project) = temp_project();
    let a = project.create_note(None, "a", Some(&slug("character"))).unwrap();
    let mut meta = project.note(&a).unwrap().meta().unwrap().clone();
    meta.aliases = vec!["the ferryman".into()];
    write(&project, "a.md", "Plain now.");
    project.refresh();
    project.overwrite_note(&a, Some(&meta), "Mine.").unwrap();
    assert_eq!(read(&project, "a.md"), "---\ntemplate: character\naliases:\n- the ferryman\n---\n\nMine.");
    project.overwrite_note(&a, None, "Only text.").unwrap();
    assert_eq!(read(&project, "a.md"), "Only text.");
}

#[test]
fn invalid_text_is_excluded_on_open_and_refresh() {
    let (_dir, project) = temp_project();
    write(&project, "bad.md", "bad\0text");
    write(&project, "good.txt", "good");
    let mut project = Project::open(project.root()).unwrap();
    assert!(project.note(&path("bad.md")).is_none());
    write(&project, "good.txt", "now\0bad");
    project.refresh();
    assert!(project.note(&path("good.txt")).is_none());
}

#[cfg(unix)]
#[test]
fn substituted_parent_link_blocks_note_saves() {
    let (dir, project) = temp_project();
    write(&project, "folder/a.md", "old");
    let mut project = Project::open(project.root()).unwrap();
    let folder = project.root().join("notes/folder");
    let outside = dir.path().join("outside");
    fs::rename(&folder, &outside).unwrap();
    std::os::unix::fs::symlink(&outside, &folder).unwrap();
    assert!(project.save_note(&path("folder/a.md"), None, "new").is_err());
    assert!(project.create_note_folder(Some(&path("folder")), "Nested").is_err());
    assert!(!outside.join("Nested").exists());
    assert_eq!(fs::read_to_string(outside.join("a.md")).unwrap(), "old");
}

#[test]
fn moving_a_page_never_replaces_unrelated_proofreading_decisions() {
    let (_dir, mut project) = temp_project();
    let note = project.create_note(None, "Map", None).unwrap();
    let dir = project.root().join("annotations/research");
    fs::create_dir_all(&dir).unwrap();
    let occupied = dir.join("Map.md.jsonl");
    fs::write(&occupied, "other decisions").unwrap();
    assert!(project.move_item(&note, None, crate::items::Section::Research).is_err());
    assert!(project.note_file(&note).is_file());
    assert_eq!(fs::read_to_string(occupied).unwrap(), "other decisions");
}

#[cfg(unix)]
#[test]
fn substituted_decision_folder_blocks_moves_and_deletion() {
    let (dir, mut project) = temp_project();
    let note = project.create_research_page(None, "Map", None).unwrap();
    let outside = dir.path().join("Map.md.jsonl");
    fs::write(&outside, "keep").unwrap();
    let annotations = project.root().join("annotations");
    fs::create_dir_all(&annotations).unwrap();
    std::os::unix::fs::symlink(dir.path(), annotations.join("research")).unwrap();
    assert!(project.rename_note(&note, "Chart").is_err());
    assert!(project.delete_note(&note).is_err());
    assert!(project.note_file(&note).is_file());
    assert_eq!(fs::read_to_string(outside).unwrap(), "keep");
}

#[test]
fn shared_pages_and_attachments_follow_folder_moves() {
    use crate::items::{ItemPath, Section};
    let (_dir, mut project) = temp_project();
    let folder = project.create_research_folder(None, "Work").unwrap();
    let page = project.create_research_page(Some(&folder), "Interview", None).unwrap();
    project.save_note(&page, None, "research secret").unwrap();
    write(&project, "Interview.md", "notes");
    fs::write(project.root().join("research/Work/voice.ogg"), [0, 1, 2]).unwrap();
    project.refresh();
    assert_eq!(project.notes().count(), 1);
    assert_eq!(project.pages().count(), 2);
    let mut desktop = crate::search::Corpus::build_in(&project, crate::search::SearchIn::default());
    desktop.add_research_pages(&project);
    let target = crate::search::DocRef::Note(page.to_project());
    assert!(desktop.doc(&target).is_some());
    assert!(crate::search::Corpus::build(&project, crate::search::Scope::Everything).doc(&target).is_none());
    let file = ItemPath::parse("research/Work/voice.ogg").unwrap();
    project.attach_files(&page, &[file]).unwrap();
    let ids = project.attachments(&page).unwrap();
    let moved = project.move_item(&folder, None, Section::Notes).unwrap();
    let page = page.moved(&folder, &moved).unwrap();
    let project = Project::open(project.root()).unwrap();
    assert_eq!(project.attachments(&page).unwrap(), ids);
    assert_eq!(project.note(&page).unwrap().prose(), "research secret");
    assert_eq!(fs::read(project.root().join("notes/Work/voice.ogg")).unwrap(), [0, 1, 2]);
    assert_eq!(project.notes().count(), 2);
    let target = crate::search::DocRef::Note(page.to_project());
    assert!(crate::search::Corpus::build(&project, crate::search::Scope::Everything).doc(&target).is_some());
}
