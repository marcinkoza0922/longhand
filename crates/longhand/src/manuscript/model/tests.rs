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
    project.create_scene(&chapter, "Harbour").unwrap();
    project.create_scene(&chapter, "Storm").unwrap();
    project.save_scene_prose(&slug("harbour"), "Two words").unwrap();
    project.place_scene(&slug("storm"), None).unwrap();
    project.create_entity(&slug("character"), "Mara").unwrap();
    let mut meta = project.scene(&slug("harbour")).unwrap().meta().clone();
    meta.pov = Some(slug("mara"));
    meta.goal_words = Some(4);
    let pending = Pending::from([(slug("harbour"), meta)]);

    let manuscript = Manuscript::of(&project, &pending);
    let lines: Vec<String> = (manuscript.lines.iter())
        .map(|line| match line {
            Line::Section(ix) => {
                let s = &manuscript.sections[*ix];
                format!("# {} ({})", s.title, s.words)
            }
            Line::Unplaced(h) => format!("# {} ({})", h.title, h.words),
            Line::Gap(_) => panic!("unfiltered"),
            Line::Scene(ix) => manuscript.scenes[*ix].meta.title.clone(),
        })
        .collect();
    assert_eq!(lines, ["# Chapter 1 (2)", "Untitled scene", "Harbour", "# Unplaced (0)", "Storm"]);
    let harbour = manuscript.scene(&slug("harbour")).unwrap();
    assert_eq!(
        (harbour.pov.as_deref(), harbour.progress()),
        (Some("Mara"), Some(0.5)),
        "with what isn't saved yet"
    );
    assert_eq!(manuscript.scene(&slug("storm")).unwrap().section, None);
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
