//! Compare draft membership with a walk of the generated tree.

use super::*;
use proptest::prelude::*;
use std::fs;

#[derive(Debug)]
struct Document {
    ancestors: Vec<bool>,
    excluded: bool,
    words: usize,
}

fn document() -> impl Strategy<Value = Document> {
    (
        prop::collection::vec(any::<bool>(), 0..=3),
        any::<bool>(),
        1usize..=8,
    )
        .prop_map(|(ancestors, excluded, words)| Document {
            ancestors,
            excluded,
            words,
        })
}

fn materialize(
    p: &mut Project,
    root: Option<&Slug>,
    cases: &[Document],
) -> Vec<(Slug, usize)> {
    let mut expected = Vec::new();
    for case in cases {
        let mut parent = root.cloned();
        for flag in &case.ancestors {
            let folder = p.new_folder("Folder", parent.as_ref(), None, None).unwrap();
            p.set_section_excluded(&folder, *flag).unwrap();
            parent = Some(folder);
        }
        let prose = vec!["word"; case.words].join(" ");
        let document_id = p
            .new_document("Scene", parent.as_ref(), None, None, &prose, |_| {})
            .unwrap();
        let section = p.structure.section_of(&document_id).unwrap().id.clone();
        p.set_section_excluded(&section, case.excluded).unwrap();
        if !case.excluded && !case.ancestors.contains(&true) {
            expected.push((document_id, case.words));
        }
    }
    expected
}

fn check(p: &Project, book: Option<&Slug>, expected: &[(Slug, usize)]) {
    assert!(p.problems.is_empty(), "{:?}", p.problems);
    let order: Vec<_> = expected.iter().map(|(id, _)| id.clone()).collect();
    let words = expected.iter().map(|(_, count)| count).sum::<usize>();
    if book.is_none() {
        assert_eq!(p.reading_order(), order);
        assert_eq!(p.manuscript_word_count(), words);
    }
    let plan = CollationPlan::default_for(p, book);
    let scenes: Vec<_> = plan
        .chapters
        .iter()
        .flat_map(|chapter| &chapter.scenes)
        .map(|scene| scene.id.clone())
        .collect();
    assert_eq!(scenes, order);
    assert_eq!(plan.total_words, words);
}

// docs/spec/interchange.md#io-009
#[test]
fn lifting_book_exclusion_restores_only_locally_included_scenes() {
    let (_dir, mut p) = empty_project();
    let book = p.convert_to_series("Harbour").unwrap();
    p.set_section_excluded(&book, true).unwrap();
    let cases = [
        Document { ancestors: vec![false], excluded: false, words: 2 },
        Document { ancestors: vec![true], excluded: false, words: 3 },
        Document { ancestors: vec![], excluded: true, words: 4 },
    ];
    let expected = materialize(&mut p, Some(&book), &cases);
    assert_eq!(expected.len(), 1);
    let mut p = Project::open(p.root()).unwrap();
    check(&p, None, &[]);
    check(&p, Some(&book), &[]);
    p.set_section_excluded(&book, false).unwrap();
    let p = Project::open(p.root()).unwrap();
    check(&p, None, &expected);
    check(&p, Some(&book), &expected);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]

    // docs/spec/project.md#project-013
    #[test]
    fn draft_follows_excluded_subtrees(mut cases in prop::collection::vec(document(), 0..=7), empty in any::<bool>()) {
        let (_dir, mut p) = empty_project();
        let aside = p.new_folder("Aside", None, None, None).unwrap();
        p.set_section_excluded(&aside, true).unwrap();
        let moving = p.new_folder("Moving", None, None, Some(CollationHint::Chapter)).unwrap();
        p.set_section_excluded(&moving, empty).unwrap();
        let first = p.new_document("Scene", Some(&moving), None, None, "one two", |_| {}).unwrap();
        let mut expected = Vec::new();
        if !empty {
            expected.push((first, 2));
        }
        if empty {
            for case in &mut cases {
                case.excluded = true;
            }
        }
        expected.extend(materialize(&mut p, None, &cases));
        let mut p = Project::open(p.root()).unwrap();
        check(&p, None, &expected);
        let structure = p.structure.clone();
        let files: Vec<_> = p.documents().map(|(id, _)| p.document_path(id))
            .map(|path| (fs::read(&path).unwrap(), path)).collect();
        p.move_section(&moving, Some(&aside)).unwrap();
        let remaining: Vec<_> = expected.iter().skip(usize::from(!empty)).cloned().collect();
        check(&p, None, &remaining);
        assert_eq!(p.structure.section(&moving).unwrap().excluded, empty);
        p.move_section_beside(&moving, &aside, true).unwrap();
        check(&p, None, &expected);
        let p = Project::open(p.root()).unwrap();
        check(&p, None, &expected);
        assert_eq!(p.structure, structure);
        for (bytes, path) in files {
            assert_eq!(fs::read(path).unwrap(), bytes);
        }
    }

    #[test]
    fn books_keep_their_own_collation(
        cases in prop::collection::vec(document(), 2..=8), split in 1usize..=7,
        excluded in any::<(bool, bool)>()
    ) {
        let (_dir, mut p) = empty_project();
        let first = p.convert_to_series("Harbour").unwrap();
        let second = p.create_section(&Slug::new("manuscript").unwrap(), "Sea", Some(&first)).unwrap();
        let (left, right) = cases.split_at(split.min(cases.len() - 1));
        let mut all = Vec::new();
        let mut books = Vec::new();
        for (book, documents, flag) in [(first, left, excluded.0), (second, right, excluded.1)] {
            p.set_section_excluded(&book, flag).unwrap();
            let local = materialize(&mut p, Some(&book), documents);
            if !flag {
                all.extend(local.iter().cloned());
            }
            books.push((book, flag, local));
        }
        let mut p = Project::open(p.root()).unwrap();
        check(&p, None, &all);
        let mut restored = Vec::new();
        for (book, flag, local) in &books {
            check(&p, Some(book), if *flag { &[] } else { local });
            p.set_section_excluded(book, false).unwrap();
            restored.extend(local.iter().cloned());
        }
        let p = Project::open(p.root()).unwrap();
        check(&p, None, &restored);
        for (book, _, expected) in books {
            check(&p, Some(&book), &expected);
        }
    }
}
