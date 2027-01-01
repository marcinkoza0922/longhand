//! Tests for hint-guided collation, hierarchy auto-detection, exclusions,
//! arbitrary hint nesting and ephemeral overrides.

use super::*;
use crate::Project;
use crate::manuscript::BookOptions;
use crate::structure::CollationHint;

fn temp_project() -> (tempfile::TempDir, Project) {
    let dir = tempfile::tempdir().unwrap();
    let project = Project::create(dir.path(), "Collation Test").unwrap();
    (dir, project)
}

fn empty_project() -> (tempfile::TempDir, Project) {
    let (dir, mut p) = temp_project();
    let ids: Vec<Slug> = p.structure.sections.iter().map(|s| s.id.clone()).collect();
    for id in ids {
        if p.structure.section(&id).is_some() {
            p.delete_section(&id).unwrap();
        }
    }
    (dir, p)
}

#[test]
fn auto_detects_clean_act_chapter_scene_hierarchy() {
    let (_dir, mut p) = empty_project();
    let act1 = p.new_folder("Act One", None, None, None).unwrap();
    let ch1 = p.new_folder("Arrival", Some(&act1), None, None).unwrap();
    let s1 = p.new_document("Dockside", Some(&ch1), None, None, "Ship arrives.", |_| {}).unwrap();
    let s2 = p.new_document("Customs", Some(&ch1), None, None, "Papers checked.", |_| {}).unwrap();
    let ch2 = p.new_folder("Departure", Some(&act1), None, None).unwrap();
    let s3 = p.new_document("Sailing", Some(&ch2), None, None, "Out to sea.", |_| {}).unwrap();

    let plan = CollationPlan::default_for(&p, None);
    assert_eq!(plan.chapters.len(), 2);
    assert_eq!(plan.chapters[0].title, "Arrival");
    assert_eq!(plan.chapters[0].numbered, Some(1));
    assert_eq!(plan.chapters[0].divisions, vec![(act1.clone(), "Act One".into(), 1)]);
    assert_eq!(plan.chapters[0].scenes.iter().map(|s| &s.id).collect::<Vec<_>>(), vec![&s1, &s2]);
    assert_eq!(plan.chapters[1].title, "Departure");
    assert_eq!(plan.chapters[1].numbered, Some(2));
    assert_eq!(plan.chapters[1].scenes.iter().map(|s| &s.id).collect::<Vec<_>>(), vec![&s3]);
}

#[test]
fn special_hints_do_not_increment_chapter_numbers() {
    let (_dir, mut p) = empty_project();
    p.new_document("Prologue", None, None, Some(CollationHint::Prologue), "Before it began.", |_| {}).unwrap();
    let ch1 = p.new_folder("One", None, None, Some(CollationHint::Chapter)).unwrap();
    p.new_document("Opening", Some(&ch1), None, None, "First words.", |_| {}).unwrap();
    p.new_document("Interlude", None, None, Some(CollationHint::Interlude), "Meanwhile.", |_| {}).unwrap();
    let ch2 = p.new_folder("Two", None, None, Some(CollationHint::Chapter)).unwrap();
    p.new_document("Next", Some(&ch2), None, None, "Second words.", |_| {}).unwrap();
    p.new_document("Epilogue", None, None, Some(CollationHint::Epilogue), "Aftermath.", |_| {}).unwrap();

    let plan = CollationPlan::default_for(&p, None);
    let summary: Vec<(&str, Option<usize>, bool)> =
        plan.chapters.iter().map(|c| (c.title.as_str(), c.numbered, c.print_title)).collect();
    assert_eq!(
        summary,
        vec![
            ("Prologue", None, true),
            ("One", Some(1), true),
            ("Interlude", None, true),
            ("Two", Some(2), true),
            ("Epilogue", None, true),
        ]
    );
}

#[test]
fn act_inside_act_nests_without_errors() {
    let (_dir, mut p) = empty_project();
    let outer = p.new_folder("Act I", None, None, Some(CollationHint::Act)).unwrap();
    let inner = p.new_folder("Act I-B", Some(&outer), None, Some(CollationHint::Act)).unwrap();
    let ch = p.new_folder("Chapter", Some(&inner), None, None).unwrap();
    p.new_document("Scene", Some(&ch), None, None, "Nested prose.", |_| {}).unwrap();

    assert!(p.structure.mistakes(p.levels()).is_empty());
    let plan = CollationPlan::default_for(&p, None);
    assert_eq!(plan.chapters.len(), 1);
    assert_eq!(
        plan.chapters[0].divisions,
        vec![
            (outer, "Act I".into(), 1),
            (inner, "Act I-B".into(), 2),
        ]
    );
}

#[test]
fn volume_hint_creates_top_division() {
    let (_dir, mut p) = empty_project();
    let vol = p.new_folder("Volume I", None, None, Some(CollationHint::Volume)).unwrap();
    let ch = p.new_folder("Opening", Some(&vol), None, None).unwrap();
    p.new_document("First", Some(&ch), None, None, "Hello world.", |_| {}).unwrap();

    let plan = CollationPlan::default_for(&p, None);
    assert_eq!(plan.chapters[0].divisions, vec![(vol, "Volume I".into(), 1)]);
}

#[test]
fn excluded_folder_drops_subtree_from_counts_reading_order_and_collation_while_keeping_hints() {
    let (_dir, mut p) = empty_project();
    let keep = p.new_folder("Keep", None, None, Some(CollationHint::Chapter)).unwrap();
    let s1 = p.new_document("S1", Some(&keep), None, None, "one two three", |_| {}).unwrap();
    let aside = p.new_folder("Set Aside", None, None, None).unwrap();
    p.set_section_excluded(&aside, true).unwrap();
    let cut = p.new_folder("Cut Chapter", Some(&aside), None, Some(CollationHint::Chapter)).unwrap();
    let _s2 = p.new_document("S2", Some(&cut), None, None, "four five six seven", |_| {}).unwrap();

    assert_eq!(p.manuscript_word_count(), 3);
    assert_eq!(p.reading_order(), vec![s1.clone()]);
    let plan = CollationPlan::default_for(&p, None);
    assert_eq!(plan.total_words, 3);
    assert_eq!(plan.chapters.len(), 1);
    assert_eq!(p.structure.section(&cut).unwrap().hint, Some(CollationHint::Chapter));

    let mut scoped = CollationOverrides::for_root(Some(aside.clone()));
    let plan = CollationPlan::build(&p, &scoped);
    assert!(plan.items.iter().all(|item| item.excluded));
    assert_eq!((plan.total_words, plan.included_documents), (0, 0));
    scoped.include.insert(cut.clone(), true);
    assert_eq!(CollationPlan::build(&p, &scoped).total_words, 4);
    assert!(p.structure.is_excluded(&cut));

    // Move the chapter back out of Set Aside: it regains inclusion automatically.
    p.move_section(&cut, None).unwrap();
    assert_eq!(p.manuscript_word_count(), 7);
    assert_eq!(CollationPlan::default_for(&p, None).chapters.len(), 2);
}

#[test]
fn inclusion_follows_this_runs_parent_choices_until_the_child_is_overridden() {
    let (_dir, mut p) = empty_project();
    let part = p.new_folder("Harbour", None, None, None).unwrap();
    let chapter = p.new_folder("Port Calder", Some(&part), None, None).unwrap();
    let first = p.new_document("Arrival", Some(&chapter), None, None, "One.", |_| {}).unwrap();
    p.new_document("Departure", Some(&chapter), None, None, "Two words.", |_| {}).unwrap();
    let before = p.structure.clone();
    let mut choices = CollationOverrides::default();
    choices.set_included(&p, &part, false);
    assert_eq!(CollationPlan::build(&p, &choices).included_documents, 0);
    choices.set_included(&p, &chapter, true);
    assert_eq!(CollationPlan::build(&p, &choices).included_documents, 2);
    choices.set_included(&p, &chapter, false);
    assert!(!choices.include.contains_key(&chapter));
    choices.set_included(&p, &first, true);
    let plan = CollationPlan::build_for_book(&p, &choices, Some(&part));
    assert_eq!((plan.included_documents, plan.total_words), (1, 1));
    assert_eq!(plan.chapters[0].scenes[0].id, first);
    choices.set_included(&p, &first, false);
    assert_eq!(CollationPlan::build(&p, &choices).included_documents, 0);
    choices.set_included(&p, &part, true);
    assert!(choices.is_default());
    assert_eq!(p.structure, before);

    p.set_section_excluded(&part, true).unwrap();
    choices.set_included(&p, &part, true);
    choices.set_included(&p, &first, false);
    assert_eq!(CollationPlan::build(&p, &choices).total_words, 2);
    choices.reset_overrides();
    assert_eq!(CollationPlan::build(&p, &choices).included_documents, 0);
}

#[test]
fn scoped_collation_keeps_temporary_choices_on_the_root_and_its_ancestors() {
    let (_dir, mut p) = empty_project();
    let series = p.new_folder("Series", None, None, None).unwrap();
    let book = p.new_folder("First", Some(&series), None, None).unwrap();
    p.new_document("Opening", Some(&book), None, None, "A beginning.", |_| {}).unwrap();
    let mut scoped = CollationOverrides::for_root(Some(book.clone()));
    scoped.include.insert(series, false);
    assert_eq!(CollationPlan::build(&p, &scoped).total_words, 0);
    scoped.include.insert(book.clone(), true);
    assert_eq!(CollationPlan::build(&p, &scoped).total_words, 2);

    p.set_section_excluded(&book, true).unwrap();
    let included = CollationPlan::build(&p, &scoped);
    assert_eq!(included.total_words, 2);
    assert!(included.items.iter().all(|item| item.binder_excluded && !item.excluded));
}

#[test]
fn export_uses_the_selected_book_only_when_collate_has_no_folder_scope() {
    let (_dir, mut p) = empty_project();
    let first = p.new_folder("First", None, None, None).unwrap();
    let second = p.new_folder("Second", None, None, None).unwrap();
    p.new_document("Opening", Some(&first), None, None, "First book.", |_| {}).unwrap();
    p.new_document("Departure", Some(&second), None, None, "The second book.", |_| {}).unwrap();

    let mut choices = CollationOverrides::default();
    choices.include.insert(second.clone(), false);
    let plan = CollationPlan::build_for_book(&p, &choices, Some(&second));
    assert_eq!(plan.root.as_ref(), Some(&second));
    assert_eq!(plan.total_words, 0);

    choices.root = Some(first.clone());
    let plan = CollationPlan::build_for_book(&p, &choices, Some(&second));
    assert_eq!(plan.root, Some(first));
    assert_eq!(plan.total_words, 2);
}

#[test]
fn section_continues_prose_and_keeps_the_reveal_at_its_source() {
    use crate::structure::Opening;
    let (dir, mut p) = empty_project();
    let chapter = p.new_folder("Arrival", None, None, None).unwrap();
    let first = p.new_document("Before", Some(&chapter), None, None, "The door opened.", |_| {}).unwrap();
    let folder = p.new_folder("Reveal", Some(&chapter), None, Some(CollationHint::Section)).unwrap();
    let second = p.new_document("After", Some(&folder), None, Some(CollationHint::Section), "Nobody.", |_| {}).unwrap();
    p.set_navigation(&second, Opening::RevealAfterPageTurn, true).unwrap();
    let p = Project::open(dir.path()).unwrap();
    assert_eq!(p.manifest.format, crate::manifest::SECTION_FORMAT);
    assert_eq!(p.numbered_hints()[&folder], "Section 1");
    assert_eq!(p.numbered_hints()[&second], "Section 2");
    let plan = CollationPlan::default_for(&p, None);
    assert_eq!(plan.chapters.len(), 1);
    assert_eq!(plan.chapters[0].id, chapter);
    assert!(plan.chapters[0].divisions.is_empty());
    assert!(plan.chapters[0].scenes[1].continue_prev);
    let book = crate::manuscript::Book::from_collation(&p, &plan, &BookOptions::default(), false).unwrap();
    assert_eq!(book.chapters[0].scenes.len(), 1);
    assert_eq!(book.chapters[0].scenes[0].blocks.len(), 2);
    assert_eq!(book.navigation.block(&first, 1), Opening::RevealAfterPageTurn);
    assert_eq!(book.navigation.block_source(&first, 1), Some(&second));
}

#[test]
fn ephemeral_overrides_and_continue_joins_do_not_mutate_structure() {
    let (_dir, mut p) = empty_project();
    let ch = p.new_folder("One", None, None, None).unwrap();
    let _s1 = p.new_document("Beat A", Some(&ch), None, None, "First paragraph.", |_| {}).unwrap();
    let s2 = p.new_document("Beat B", Some(&ch), None, None, "Second paragraph.", |_| {}).unwrap();
    let before = p.structure.clone();

    let mut overrides = CollationOverrides::default();
    overrides.designations.insert(s2.clone(), CollationRole::Continue);
    let plan = CollationPlan::build(&p, &overrides);
    assert_eq!(plan.chapters.len(), 1);
    assert_eq!(plan.chapters[0].scenes.len(), 2);
    assert!(!plan.chapters[0].scenes[0].continue_prev);
    assert!(plan.chapters[0].scenes[1].continue_prev);

    let book = crate::manuscript::Book::from_collation(&p, &plan, &BookOptions::default(), false).unwrap();
    assert_eq!(book.chapters.len(), 1);
    // Continue merges Beat B directly onto Beat A so no scene break is emitted between them.
    assert_eq!(book.chapters[0].scenes.len(), 1);
    assert_eq!(book.chapters[0].scenes[0].blocks.len(), 2);
    assert_eq!(p.structure, before);
}

#[test]
fn visible_break_survives_split_merge_and_overrides_a_temporary_join() {
    use crate::manuscript::{Block, sample::{Sample, Selection}};
    let (_dir, mut p) = empty_project();
    let ch = p.new_folder("One", None, None, None).unwrap();
    let prose = "First.\n\n- - -\n\nLast.";
    let first = p.new_document("First", Some(&ch), None, None, prose, |_| {}).unwrap();
    let last = p.split_document(&first, 9, "Last").unwrap();
    assert!(p.document(&last).unwrap().meta().visible_break);
    let middle = p.new_document("Cut", Some(&ch), Some(1), None, "Cut.", |_| {}).unwrap();
    let mut overrides = CollationOverrides::default();
    overrides.include.insert(middle, false);
    overrides.designations.insert(last.clone(), CollationRole::Continue);
    p.manifest.export.scene_break = Some(String::new());
    let plan = CollationPlan::build(&p, &overrides);
    let sample = Sample::from_collation_with_styles(
        &p, &plan, &Selection::default(), &crate::draft::effective_styles(&p.manifest.styles),
    ).unwrap();
    assert_eq!(sample.book.chapters[0].scenes.len(), 2);
    assert_eq!(sample.scenes().last().unwrap().marker.as_deref(), Some("*"));
    let only = Sample::new(&p, Some(&last), &Selection::default()).unwrap();
    assert_eq!(only.scenes().next().unwrap().marker, None);
    p.merge_documents(&first, &last, false).unwrap();
    let merged = p.document(&first).unwrap().prose();
    assert_eq!(merged, prose);
    assert!(matches!(crate::manuscript::parse(merged).blocks.as_slice(), [_, Block::VisibleBreak, _]));
}

#[test]
fn sample_resolves_openings_and_promotes_visible_children() {
    use crate::structure::Opening;
    use crate::manuscript::sample::{Sample, Selection};
    let (dir, mut p) = empty_project();
    let part = p.new_folder("Part", None, None, Some(CollationHint::Part)).unwrap();
    let first = p.new_document("First", Some(&part), None, None, "First.", |_| {}).unwrap();
    let second = p.new_folder("Second", Some(&part), None, Some(CollationHint::Chapter)).unwrap();
    let a = p.new_document("A", Some(&second), None, None, "A.", |_| {}).unwrap();
    let b = p.new_document("B", Some(&second), None, None, "B.", |_| {}).unwrap();
    p.set_navigation(&part, Opening::Recto, false).unwrap();
    p.set_navigation(&second, Opening::Continue, true).unwrap();
    p.set_navigation(&b, Opening::NewPage, true).unwrap();
    let p = Project::open(dir.path()).unwrap();
    let selection = Selection { chapters: "2".into(), ..Default::default() };
    let sample = Sample::new(&p, None, &selection).unwrap();
    let book = sample.book;
    assert_eq!(book.navigation.heading(&part), Opening::Recto);
    assert_eq!(book.navigation.heading(&second), Opening::Continue);
    assert_eq!(book.navigation.block(&b, 0), Opening::NewPage);
    assert_eq!(book.navigation_contents().len(), 1);
    assert_eq!(book.navigation_contents()[0].0, 0);
    assert_eq!(book.contents().len(), 2);
    assert!(p.structure.section(&first).unwrap().show_in_contents);
    let mut overrides = CollationOverrides::default();
    overrides.designations.insert(b.clone(), CollationRole::Continue);
    let plan = CollationPlan::build(&p, &overrides);
    let book = crate::manuscript::Book::from_collation(&p, &plan, &BookOptions::default(), false).unwrap();
    assert_eq!(book.navigation.block(&a, 1), Opening::NewPage);
}

#[test]
fn reveal_belongs_to_the_split_document_and_survives_a_temporary_join() {
    use crate::structure::Opening;
    let (dir, mut p) = empty_project();
    let chapter = p.new_folder("Chapter", None, None, Some(CollationHint::Chapter)).unwrap();
    let first = p.new_document("Setup", Some(&chapter), None, None, "Setup.\n\nAnswer.", |_| {}).unwrap();
    let second = p.split_document(&first, 8, "Reveal").unwrap();
    let id = p.structure.section_of(&second).unwrap().id.clone();
    let before = p.document(&second).unwrap().to_text();
    p.set_navigation(&id, Opening::RevealAfterPageTurn, true).unwrap();
    let p = Project::open(dir.path()).unwrap();
    assert_eq!(p.document(&second).unwrap().to_text(), before);
    assert_eq!(p.structure.section(&id).unwrap().opening, Opening::RevealAfterPageTurn);
    let mut overrides = CollationOverrides::default();
    overrides.designations.insert(id.clone(), CollationRole::Continue);
    let plan = CollationPlan::build(&p, &overrides);
    let book = crate::manuscript::Book::from_collation(&p, &plan, &BookOptions::default(), false).unwrap();
    assert_eq!(book.navigation.block(&first, 1), Opening::RevealAfterPageTurn, "{:?}", book.navigation);
    assert_eq!(book.navigation.block_source(&first, 1), Some(&id));
}

#[test]
fn group_hint_is_transparent() {
    let (_dir, mut p) = empty_project();
    let seq = p.new_folder("Heist Sequence", None, None, Some(CollationHint::Group)).unwrap();
    let ch1 = p.new_folder("Planning", Some(&seq), None, None).unwrap();
    p.new_document("Map", Some(&ch1), None, None, "Staring at blueprints.", |_| {}).unwrap();

    let plan = CollationPlan::default_for(&p, None);
    assert_eq!(plan.chapters.len(), 1);
    assert!(plan.chapters[0].divisions.is_empty());
    assert_eq!(plan.chapters[0].title, "Planning");
    assert_eq!(plan.chapters[0].numbered, Some(1));
}

#[test]
fn plate_hint_opens_unnumbered_untitled_chapter_and_upgrades_format() {
    let (_dir, p) = empty_project();
    let mut p = crate::project::older_format(p);
    let plate = p.new_document("Harbour Map", None, None, Some(CollationHint::Plate), "![Map](media/map.png){.plate}", |_| {}).unwrap();
    assert_eq!(p.manifest.format, crate::manifest::IMAGE_FORMAT);

    let plan = CollationPlan::default_for(&p, None);
    assert_eq!(plan.chapters.len(), 1);
    assert_eq!(plan.chapters[0].id, plate);
    assert_eq!(plan.chapters[0].numbered, None);
    assert!(!plan.chapters[0].print_title);
}

mod properties;
