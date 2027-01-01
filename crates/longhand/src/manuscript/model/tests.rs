//! Unit tests for the multi-level manuscript model.

use super::*;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

#[test]
fn lists_sections_scenes_and_the_unplaced() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    project.append_document(&chapter, "Harbour").unwrap();
    project.append_document(&chapter, "Storm").unwrap();
    project.save_document_prose(&slug("harbour"), "Two words").unwrap();
    project.place_document(&slug("storm"), None).unwrap();
    project.create_entity(&slug("character"), "Mara").unwrap();
    let mut meta = project.document(&slug("harbour")).unwrap().meta().clone();
    meta.pov = Some(slug("mara"));
    meta.goal_words = Some(4);
    let pending = Pending::from([(slug("harbour"), meta)]);

    let manuscript = Manuscript::of(&project, &pending);
    let lines: Vec<String> = (manuscript.lines.iter())
        .map(|line| match line {
            Line::Section(ix) => {
                let s = &manuscript.sections[*ix];
                format!("# {} ({})", s.title, s.draft_words)
            }
            Line::Unplaced(h) => format!("# {} ({})", h.title, h.words),
            Line::Gap(_) => panic!("unfiltered"),
            Line::Document(ix) => manuscript.scenes[*ix].meta.title.clone(),
        })
        .collect();
    assert_eq!(lines, ["# Chapter 1 (2)", "Untitled scene", "Harbour", "# Unplaced (0)", "Storm"]);
    let harbour = manuscript.document(&slug("harbour")).unwrap();
    assert_eq!(
        (harbour.pov.as_deref(), harbour.progress()),
        (Some("Mara"), Some(0.5)),
        "with what isn't saved yet"
    );
    assert_eq!(manuscript.document(&slug("storm")).unwrap().section, None);
}

#[test]
fn scoped_manuscript_sets_breadcrumbs_and_rebases_depth() {
    let dir = tempfile::tempdir().unwrap();
    let levels = longhand_core::levels::ProjectPreset::ActChapter.levels();
    let mut project = Project::create_with_levels(dir.path().join("novel"), "Novel", levels).unwrap();
    let ch = project.structure.sections[0].id.clone();
    let act = project.create_section(&slug("act"), "Act 1", None).unwrap();
    project.move_section(&ch, Some(&act)).unwrap();

    let in_act = Manuscript::in_section(&project, &Pending::new(), Some(&act));
    assert_eq!(in_act.breadcrumbs.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Project", "Act 1"]);
    assert_eq!(in_act.sections.len(), 1);
    assert_eq!(in_act.sections[0].depth, 0);
    assert_eq!(in_act.scenes[0].depth, 1);

    let in_ch = Manuscript::in_section(&project, &Pending::new(), Some(&ch));
    assert_eq!(
        in_ch.breadcrumbs.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(),
        ["Project", "Act 1", "Chapter 1"]
    );
    assert!(in_ch.sections.is_empty());
    assert_eq!(in_ch.scenes.len(), 1);
    assert_eq!(in_ch.scenes[0].depth, 0);
}

pub(crate) fn mixed_tree(path: &std::path::Path) -> Project {
    let mut project = Project::create(path, "Novel").unwrap();
    let initial = project.structure.sections[0].id.clone();
    let unplaced = Manuscript::of(&project, &Pending::new()).scenes[0].id().clone();
    project.place_document(&unplaced, None).unwrap();
    project.delete_section(&initial).unwrap();
    let a = project.new_folder("A", None, None, None).unwrap();
    let b = project.new_folder("B", Some(&a), None, Some(CollationHint::Scene)).unwrap();
    let c = project.new_folder("C", None, None, None).unwrap();
    let _e = project.new_folder("E", None, None, None).unwrap();
    for (title, parent, index) in [
        ("p", None, Some(0)),
        ("a", Some(&a), Some(0)),
        ("b", Some(&b), None),
        ("c", Some(&b), None),
        ("d", Some(&a), None),
        ("q", None, Some(2)),
        ("e", Some(&c), None),
        ("f", Some(&c), None),
        ("r", None, None),
    ] {
        let hint = match title {
            "p" => Some(CollationHint::Chapter),
            "q" => Some(CollationHint::Scene),
            _ => None,
        };
        project.new_document(title, parent, index, hint, "One word", |_| {}).unwrap();
    }
    project.set_section_excluded(&b, true).unwrap();
    let q = project.structure.section_of(&slug("q")).unwrap().id.clone();
    project.change_section_id(&q, &slug("document-q")).unwrap();
    project
}

#[test]
fn contents_follow_direct_binder_children_across_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("novel");
    let mut project = mixed_tree(&path);
    let a = slug("a");
    let b = slug("b");
    let e = slug("e");
    let unplaced = (*project.unplaced_documents().first().unwrap()).clone();
    for pass in 0..2 {
        let board = |scope| Manuscript::in_section(&project, &Pending::new(), scope);
        let root = board(None);
        let inside = board(Some(&a));
        let nested = board(Some(&b));
        let empty = board(Some(&e));
        for (model, expected) in [(&root, "pAqCEr"), (&inside, "aBd"), (&nested, "bc"), (&empty, "")] {
            let titles: String = model.contents.iter().map(|line| match line {
                Line::Section(i) => model.sections[*i].title.as_str(),
                Line::Document(i) => model.scenes[*i].meta.title.as_str(),
                Line::Gap(_) | Line::Unplaced(_) => panic!("unexpected heading"),
            }).collect();
            assert_eq!(titles, expected);
        }
        let folder = root.section(&a).unwrap();
        assert_eq!(folder.hint, None);
        assert_eq!(inside.section(&b).unwrap().hint, Some(CollationHint::Scene));
        assert_eq!(root.document(&slug("p")).unwrap().hint, Some(CollationHint::Chapter));
        assert_eq!(root.document(&slug("q")).unwrap().hint, Some(CollationHint::Scene));
        assert_eq!(root.outline_lines(&Default::default()), root.contents);
        for (expanded, expected) in [
            (["a"].into_iter().map(slug).collect(), "pAaBdqCEr"),
            (["a", "b"].into_iter().map(slug).collect(), "pAaBbcdqCEr"),
            (["b"].into_iter().map(slug).collect(), "pAqCEr"),
        ] {
            let titles: String = root.outline_lines(&expanded).iter().map(|line| match line {
                Line::Section(i) => root.sections[*i].title.as_str(),
                Line::Document(i) => root.scenes[*i].meta.title.as_str(),
                Line::Gap(_) | Line::Unplaced(_) => panic!("unexpected heading"),
            }).collect();
            assert_eq!(titles, expected);
        }
        assert_eq!(folder.synopsis, if pass == 0 { "" } else { "A synopsis" });
        assert_eq!((folder.child_count, folder.draft_words), (3, 4));
        assert!(inside.section(&b).unwrap().excluded);
        assert!(nested.scenes.iter().all(|row| row.excluded && row.parent.as_ref() == Some(&b)));
        let q = root.document(&slug("q")).unwrap();
        assert_eq!(q.document, Some(slug("document-q")));
        assert_eq!(q.parent, None);
        assert_eq!(root.document(&unplaced).unwrap().document, None);
        assert!(empty.parent_crumb().is_some());
        if pass == 0 {
            project.set_section_synopsis(&a, "A synopsis").unwrap();
            project = Project::open(&path).unwrap();
        }
    }
}

#[test]
fn contents_use_normalized_legacy_chapter_documents() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("novel");
    let mut project = Project::create(&path, "Novel").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    let second = project.append_document(&chapter, "Second").unwrap();
    let scenes: Vec<_> = project.structure.documents().cloned().collect();
    let mut legacy = project.structure.clone();
    legacy.sections.truncate(1);
    legacy.sections[0].role = None;
    legacy.sections[0].scenes = scenes.clone();
    std::fs::write(path.join(longhand_core::structure::STRUCTURE_FILE), toml::to_string(&legacy).unwrap()).unwrap();

    let reopened = Project::open(&path).unwrap();
    assert!(reopened.structure.section(&chapter).unwrap().scenes.is_empty());
    let root = Manuscript::of(&reopened, &Pending::new());
    assert_eq!(root.contents, [Line::Section(0)]);
    let inside = Manuscript::in_section(&reopened, &Pending::new(), Some(&chapter));
    assert_eq!(inside.contents, [Line::Document(0), Line::Document(1)]);
    assert_eq!(inside.document(&second).unwrap().parent.as_ref(), Some(&chapter));
    assert_eq!(inside.document(&second).unwrap().document.as_ref(), Some(&second));
}
