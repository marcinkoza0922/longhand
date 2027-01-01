//! Algorithm that resolves a binder tree into a [`CollationPlan`]: subtree
//! exclusion filtering, bottom-up folder height detection, explicit hint
//! resolution and ephemeral override application.

use std::collections::HashMap;

mod navigation;
pub use navigation::Navigation;

use super::{
    CollatedChapter, CollatedItem, CollatedScene, CollationOverrides, CollationPlan, CollationRole, CollationRule,
    DesignationSource, compute_draft_marks,
};
use crate::structure::{CollationHint, Section, SectionRole};
use crate::{Project, Slug};

impl CollationPlan {
    /// Default collation for `project`, optionally scoped to a single folder `root`.
    pub fn default_for(project: &Project, root: Option<&Slug>) -> Self {
        Self::build_for_book(project, &CollationOverrides::default(), root)
    }

    /// Build a collation plan from `project` with optional ephemeral `overrides`.
    pub fn build(project: &Project, overrides: &CollationOverrides) -> Self {
        Self::build_for_book(project, overrides, None)
    }

    /// An explicit Collate scope stays fixed. Otherwise follow the book selected
    /// in Export without pinning later previews to it (docs/spec/interchange.md#io-011).
    pub fn build_for_book(project: &Project, overrides: &CollationOverrides, book: Option<&Slug>) -> Self {
        let root = overrides.root.as_ref().or(book);
        let levels = project.levels();
        let all = &project.structure.sections;
        let range = match root {
            Some(root) => project.structure.subtree(root).unwrap_or(0..0),
            None => 0..all.len(),
        };
        let slice = all.get(range).unwrap_or_default();
        let root_is_doc = root.is_some()
            && slice.first().is_some_and(|s| s.is_file(levels) || !s.scenes.is_empty());
        let root_skip = usize::from(root.is_some() && !slice.is_empty() && !root_is_doc);
        let scoped = slice.get(root_skip..).unwrap_or_default();

        let id_to_ix: HashMap<&Slug, usize> = scoped.iter().enumerate().map(|(i, s)| (&s.id, i)).collect();
        let parents: Vec<Option<usize>> =
            scoped.iter().map(|s| s.parent.as_ref().and_then(|p| id_to_ix.get(p).copied())).collect();
        let depths = compute_depths(&parents);

        // Scoping skips folder headings but keeps their exclusions and this
        // run's choices on those folders (docs/spec/interchange.md#io-009).
        let (mut root_binder_excluded, mut root_excluded) = (false, false);
        if let Some(id) = root {
            for section in project.structure.ancestors(id).into_iter().chain(slice.iter().take(root_skip)) {
                root_binder_excluded |= section.excluded;
                root_excluded = overrides.excluded(section, root_excluded);
            }
        }
        let mut binder_excluded = Vec::with_capacity(scoped.len());
        let mut excluded = Vec::with_capacity(scoped.len());
        for (ix, section) in scoped.iter().enumerate() {
            let parent_binder = parents
                .get(ix)
                .copied()
                .flatten()
                .and_then(|p| binder_excluded.get(p).copied())
                .unwrap_or(root_binder_excluded);
            binder_excluded.push(section.excluded || parent_binder);

            let parent_eff = parents
                .get(ix)
                .copied()
                .flatten()
                .and_then(|p| excluded.get(p).copied())
                .unwrap_or(root_excluded);
            excluded.push(overrides.excluded(section, parent_eff));
        }

        let mut children: Vec<Vec<usize>> = vec![Vec::new(); scoped.len()];
        for (ix, parent) in parents.iter().enumerate() {
            if let Some(p) = parent
                && let Some(list) = children.get_mut(*p)
            {
                list.push(ix);
            }
        }
        let heights = compute_folder_heights(scoped, &children, &excluded, overrides, levels);

        let mut roles = Vec::with_capacity(scoped.len());
        let mut sources = Vec::with_capacity(scoped.len());
        let mut in_chapter = vec![false; scoped.len()];
        let mut transparent_depths = vec![0usize; scoped.len()];

        for (ix, section) in scoped.iter().enumerate() {
            let parent = parents.get(ix).copied().flatten();
            let parent_in_chapter = parent.and_then(|p| in_chapter.get(p).copied()).unwrap_or(false);
            let eff_depth = parent.and_then(|p| transparent_depths.get(p).copied()).unwrap_or(0);
            let is_doc = section.is_file(levels);
            let height = heights.get(ix).copied().unwrap_or(0);

            let (role, source) = if root_is_doc && ix == 0 && !overrides.designations.contains_key(&section.id) {
                (CollationRole::Scene, DesignationSource::Auto)
            } else {
                resolve_role(
                    section,
                    is_doc,
                    parent_in_chapter,
                    eff_depth,
                    height,
                    overrides,
                    levels,
                )
            };
            roles.push(role);
            sources.push(source);

            if let Some(slot) = in_chapter.get_mut(ix) {
                *slot = parent_in_chapter || role.is_chapter_like();
            }
            let next_depth = if is_doc || role == CollationRole::Group { eff_depth } else { eff_depth + 1 };
            if let Some(slot) = transparent_depths.get_mut(ix) {
                *slot = next_depth;
            }
        }

        let (mut chapters, chapter_numbers, included_documents) =
            assemble_chapters(scoped, &parents, &excluded, &roles, levels);
        navigation::resolve_breaks(project, &mut chapters);

        let mut item_words = vec![0usize; scoped.len()];
        for ix in (0..scoped.len()).rev() {
            let own: usize = scoped
                .get(ix)
                .map(|s| s.scenes.iter().map(|id| project.document_word_count(id)).sum())
                .unwrap_or(0);
            let child_sum: usize = children
                .get(ix)
                .map(|kids| {
                    kids.iter()
                        .filter(|&&k| !excluded.get(k).copied().unwrap_or(false))
                        .map(|&k| item_words.get(k).copied().unwrap_or(0))
                        .sum()
                })
                .unwrap_or(0);
            if let Some(slot) = item_words.get_mut(ix) {
                *slot = own + child_sum;
            }
        }

        let total_words: usize = scoped
            .iter()
            .enumerate()
            .filter(|(ix, _)| !excluded.get(*ix).copied().unwrap_or(false))
            .flat_map(|(_, s)| s.scenes.iter())
            .map(|id| project.document_word_count(id))
            .sum();

        let (item_marks, draft_marks) = compute_draft_marks(project, scoped, &children, &excluded);

        let items = scoped
            .iter()
            .enumerate()
            .map(|(ix, section)| CollatedItem {
                id: section.id.clone(),
                parent: section.parent.clone(),
                title: section.title.clone(),
                depth: depths.get(ix).copied().unwrap_or(0),
                is_document: section.is_file(levels),
                excluded: excluded.get(ix).copied().unwrap_or(false),
                binder_excluded: binder_excluded.get(ix).copied().unwrap_or(false),
                role: roles.get(ix).copied().unwrap_or(CollationRole::Group),
                source: sources.get(ix).copied().unwrap_or(DesignationSource::Auto),
                chapter_number: chapter_numbers.get(ix).copied().flatten(),
                words: item_words.get(ix).copied().unwrap_or(0),
                draft_marks: item_marks.get(ix).copied().unwrap_or_default(),
            })
            .collect();

        Self {
            root: root.cloned(),
            rule: overrides.rule,
            items,
            chapters,
            total_words,
            included_documents,
            draft_marks,
        }
    }
}

fn divisions_snapshot(active: &[(usize, Slug, String)]) -> Vec<(Slug, String, u8)> {
    active
        .iter()
        .enumerate()
        .map(|(d, (_, id, title))| {
            let lvl = u8::try_from((d + 1).min(4)).unwrap_or(4);
            (id.clone(), title.clone(), lvl)
        })
        .collect()
}

fn assemble_chapters(
    scoped: &[Section],
    parents: &[Option<usize>],
    excluded: &[bool],
    roles: &[CollationRole],
    levels: &crate::levels::Levels,
) -> (Vec<CollatedChapter>, Vec<Option<usize>>, usize) {
    let mut chapters: Vec<CollatedChapter> = Vec::new();
    let mut chapter_numbers: Vec<Option<usize>> = vec![None; scoped.len()];
    let mut next_chapter_num = 1usize;
    let mut open_chapter_ix: Option<usize> = None;
    let mut open_chapter_section: Option<usize> = None;
    let mut active_divisions: Vec<(usize, Slug, String)> = Vec::new();
    let mut unnumbered_run = false;
    let mut path: Vec<usize> = Vec::new();
    let mut included_documents = 0usize;

    for (ix, section) in scoped.iter().enumerate() {
        let target_parent = parents.get(ix).copied().flatten();
        while path.last().copied() != target_parent {
            let Some(closed) = path.pop() else { break };
            if open_chapter_section == Some(closed) {
                open_chapter_section = None;
                open_chapter_ix = None;
            }
            if active_divisions.last().is_some_and(|(div_ix, _, _)| *div_ix == closed) {
                active_divisions.pop();
                unnumbered_run = false;
            }
        }
        path.push(ix);

        if excluded.get(ix).copied().unwrap_or(false) {
            continue;
        }

        let role = roles.get(ix).copied().unwrap_or(CollationRole::Group);
        if section.is_file(levels) {
            included_documents += 1;
        }

        match role {
            CollationRole::Division(_) => {
                open_chapter_section = None;
                open_chapter_ix = None;
                unnumbered_run = false;
                active_divisions.push((ix, section.id.clone(), section.title.clone()));
                if !section.scenes.is_empty() {
                    let scenes = section
                        .scenes
                        .iter()
                        .cloned()
                        .map(|id| CollatedScene { id, continue_prev: false })
                        .collect();
                    chapters.push(CollatedChapter {
                        id: section.id.clone(),
                        title: section.title.clone(),
                        numbered: None,
                        print_title: false,
                        divisions: divisions_snapshot(&active_divisions),
                        scenes,
                    });
                }
            }
            CollationRole::Chapter => {
                let num = next_chapter_num;
                next_chapter_num += 1;
                if let Some(slot) = chapter_numbers.get_mut(ix) {
                    *slot = Some(num);
                }
                let scenes = section
                    .scenes
                    .iter()
                    .cloned()
                    .map(|id| CollatedScene { id, continue_prev: false })
                    .collect();
                chapters.push(CollatedChapter {
                    id: section.id.clone(),
                    title: section.title.clone(),
                    numbered: Some(num),
                    print_title: true,
                    divisions: divisions_snapshot(&active_divisions),
                    scenes,
                });
                open_chapter_ix = Some(chapters.len() - 1);
                open_chapter_section = Some(ix);
                unnumbered_run = false;
            }
            CollationRole::Special(hint) => {
                let scenes = section
                    .scenes
                    .iter()
                    .cloned()
                    .map(|id| CollatedScene { id, continue_prev: false })
                    .collect();
                chapters.push(CollatedChapter {
                    id: section.id.clone(),
                    title: section.title.clone(),
                    numbered: None,
                    print_title: hint != CollationHint::Plate,
                    divisions: divisions_snapshot(&active_divisions),
                    scenes,
                });
                open_chapter_ix = Some(chapters.len() - 1);
                open_chapter_section = Some(ix);
                unnumbered_run = false;
            }
            CollationRole::Scene | CollationRole::Continue => {
                let cont = role == CollationRole::Continue;
                if !section.scenes.is_empty() {
                    if let Some(chap_ix) = open_chapter_ix
                        && let Some(chap) = chapters.get_mut(chap_ix)
                    {
                        for (i, id) in section.scenes.iter().enumerate() {
                            chap.scenes.push(CollatedScene {
                                id: id.clone(),
                                continue_prev: cont && i == 0 && !chap.scenes.is_empty(),
                            });
                        }
                    } else if unnumbered_run && let Some(chap) = chapters.last_mut() {
                        for (i, id) in section.scenes.iter().enumerate() {
                            chap.scenes.push(CollatedScene {
                                id: id.clone(),
                                continue_prev: cont && i == 0 && !chap.scenes.is_empty(),
                            });
                        }
                    } else {
                        let scenes = section
                            .scenes
                            .iter()
                            .cloned()
                            .map(|id| CollatedScene { id, continue_prev: false })
                            .collect();
                        chapters.push(CollatedChapter {
                            id: section.id.clone(),
                            title: section.title.clone(),
                            numbered: None,
                            print_title: false,
                            divisions: divisions_snapshot(&active_divisions),
                            scenes,
                        });
                        unnumbered_run = true;
                    }
                }
            }
            CollationRole::Group => {
                if !section.scenes.is_empty() {
                    if let Some(chap_ix) = open_chapter_ix
                        && let Some(chap) = chapters.get_mut(chap_ix)
                    {
                        for id in &section.scenes {
                            chap.scenes.push(CollatedScene { id: id.clone(), continue_prev: false });
                        }
                    } else if unnumbered_run && let Some(chap) = chapters.last_mut() {
                        for id in &section.scenes {
                            chap.scenes.push(CollatedScene { id: id.clone(), continue_prev: false });
                        }
                    } else {
                        let scenes = section
                            .scenes
                            .iter()
                            .cloned()
                            .map(|id| CollatedScene { id, continue_prev: false })
                            .collect();
                        chapters.push(CollatedChapter {
                            id: section.id.clone(),
                            title: section.title.clone(),
                            numbered: None,
                            print_title: false,
                            divisions: divisions_snapshot(&active_divisions),
                            scenes,
                        });
                        unnumbered_run = true;
                    }
                }
            }
        }
    }

    (chapters, chapter_numbers, included_documents)
}

fn compute_depths(parents: &[Option<usize>]) -> Vec<usize> {
    let mut depths = Vec::with_capacity(parents.len());
    for parent in parents {
        let d = parent.and_then(|p| depths.get(p).copied()).map_or(0, |d| d + 1);
        depths.push(d);
    }
    depths
}

fn compute_folder_heights(
    scoped: &[Section],
    children: &[Vec<usize>],
    excluded: &[bool],
    overrides: &CollationOverrides,
    levels: &crate::levels::Levels,
) -> Vec<usize> {
    let mut heights = vec![0usize; scoped.len()];
    for ix in (0..scoped.len()).rev() {
        let Some(section) = scoped.get(ix) else { continue };
        if section.is_file(levels) {
            continue;
        }
        let mut max_child_folder_height: Option<usize> = None;
        if let Some(kids) = children.get(ix) {
            for &k in kids {
                if excluded.get(k).copied().unwrap_or(false) {
                    continue;
                }
                let Some(child) = scoped.get(k) else { continue };
                if child.is_file(levels) {
                    continue;
                }
                let child_override = overrides.designations.get(&child.id).copied();
                let child_hint = child.effective_hint(levels);
                let is_group = child_override == Some(CollationRole::Group)
                    || (child_override.is_none()
                        && (matches!(child_hint, Some(CollationHint::Group | CollationHint::Section))
                            || (child.hint.is_none() && child.role == Some(SectionRole::Plain))));
                let ch = heights.get(k).copied().unwrap_or(0);
                let effective = if is_group {
                    if ch == 0 { continue } else { ch }
                } else {
                    ch + 1
                };
                max_child_folder_height = Some(max_child_folder_height.map_or(effective, |m| m.max(effective)));
            }
        }
        if let Some(slot) = heights.get_mut(ix) {
            *slot = max_child_folder_height.unwrap_or(0);
        }
    }
    heights
}

fn resolve_role(
    section: &Section,
    is_doc: bool,
    parent_in_chapter: bool,
    eff_depth: usize,
    height: usize,
    overrides: &CollationOverrides,
    levels: &crate::levels::Levels,
) -> (CollationRole, DesignationSource) {
    if let Some(&role) = overrides.designations.get(&section.id) {
        return (role, DesignationSource::Override);
    }
    if let Some(hint) = section.effective_hint(levels) {
        return (CollationRole::from_hint(hint, is_doc), DesignationSource::Hint);
    }
    if overrides.rule == CollationRule::Auto && section.role == Some(SectionRole::Plain) {
        let role = if is_doc { CollationRole::Scene } else { CollationRole::Group };
        return (role, DesignationSource::Auto);
    }

    let role = match overrides.rule {
        CollationRule::Auto => {
            if is_doc {
                if parent_in_chapter { CollationRole::Scene } else { CollationRole::Chapter }
            } else if parent_in_chapter {
                CollationRole::Group
            } else if height == 0 {
                CollationRole::Chapter
            } else if height == 1 {
                CollationRole::Division(CollationHint::Part)
            } else {
                CollationRole::Division(CollationHint::Book)
            }
        }
        CollationRule::ChaptersAndScenes => {
            if is_doc {
                if parent_in_chapter { CollationRole::Scene } else { CollationRole::Chapter }
            } else if parent_in_chapter {
                CollationRole::Group
            } else {
                CollationRole::Chapter
            }
        }
        CollationRule::PartsChaptersScenes => {
            if is_doc {
                if parent_in_chapter { CollationRole::Scene } else { CollationRole::Chapter }
            } else if parent_in_chapter {
                CollationRole::Group
            } else if eff_depth == 0 {
                CollationRole::Division(CollationHint::Part)
            } else {
                CollationRole::Chapter
            }
        }
        CollationRule::EveryDocumentChapter => {
            if is_doc { CollationRole::Chapter } else { CollationRole::Group }
        }
        CollationRule::SingleRun => {
            if is_doc { CollationRole::Scene } else { CollationRole::Group }
        }
    };
    (role, DesignationSource::Auto)
}
