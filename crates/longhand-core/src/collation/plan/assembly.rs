//! Assemble numbered chapters and unnumbered runs, retaining scene boundaries.

use super::super::{CollatedChapter, CollatedScene, CollationRole};
use crate::structure::{Section, CollationHint};
use crate::{Project, Slug};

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

pub(super) fn assemble_chapters(
    project: &Project,
    scoped: &[Section],
    parents: &[Option<usize>],
    excluded: &[bool],
    roles: &[CollationRole],
) -> (Vec<CollatedChapter>, Vec<Option<usize>>, usize) {
    let levels = project.levels();
    let mut started = std::collections::HashSet::new();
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
                        .map(|id| CollatedScene { id, continue_prev: false, scene_folder: None })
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
                    .map(|id| CollatedScene { id, continue_prev: false, scene_folder: None })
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
                    .map(|id| CollatedScene { id, continue_prev: false, scene_folder: None })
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
                // A Scene folder starts a new scene on its first surviving
                // prose, even when the first child is a continuation.
                let has_prose = section.scenes.iter().any(|id| {
                    project.document(id).is_some_and(|file| !file.prose().trim().is_empty())
                });
                let scene_folder = path.iter().rev().skip(1).find(|ix| roles.get(**ix) == Some(&CollationRole::Scene))
                    .and_then(|ix| scoped.get(*ix)).filter(|s| !s.is_file(levels)).map(|s| s.id.clone());
                let mut first_in_scene = false;
                for ix in path.iter().filter(|ix| roles.get(**ix) == Some(&CollationRole::Scene)) {
                    if !started.contains(ix) {
                        first_in_scene = true;
                        if has_prose {
                            started.insert(*ix);
                        }
                    }
                }
                let cont = role == CollationRole::Continue && !first_in_scene;
                if !section.scenes.is_empty() {
                    if let Some(chap_ix) = open_chapter_ix
                        && let Some(chap) = chapters.get_mut(chap_ix)
                    {
                        for (i, id) in section.scenes.iter().enumerate() {
                            chap.scenes.push(CollatedScene {
                                id: id.clone(),
                                scene_folder: scene_folder.clone(),
                                continue_prev: cont && i == 0 && !chap.scenes.is_empty(),
                            });
                        }
                    } else if unnumbered_run && let Some(chap) = chapters.last_mut() {
                        for (i, id) in section.scenes.iter().enumerate() {
                            chap.scenes.push(CollatedScene {
                                id: id.clone(),
                                scene_folder: scene_folder.clone(),
                                continue_prev: cont && i == 0 && !chap.scenes.is_empty(),
                            });
                        }
                    } else {
                        let scenes = section
                            .scenes
                            .iter()
                            .cloned()
                            .map(|id| CollatedScene { id, continue_prev: false, scene_folder: scene_folder.clone() })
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
                            chap.scenes.push(CollatedScene { id: id.clone(), continue_prev: false, scene_folder: None });
                        }
                    } else if unnumbered_run && let Some(chap) = chapters.last_mut() {
                        for id in &section.scenes {
                            chap.scenes.push(CollatedScene { id: id.clone(), continue_prev: false, scene_folder: None });
                        }
                    } else {
                        let scenes = section
                            .scenes
                            .iter()
                            .cloned()
                            .map(|id| CollatedScene { id, continue_prev: false, scene_folder: None })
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
