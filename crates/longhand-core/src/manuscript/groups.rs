//! One traversal for the export and the submission selector. Consecutive
//! documents outside chapters share an unnumbered run until a printed
//! division or chapter intervenes. Plain folders never break the run.

use crate::structure::Section;
use crate::{Project, Slug};

pub(super) fn reading_order<'a>(project: &Project, sections: &'a [Section]) -> Vec<(&'a Section, Vec<Slug>)> {
    let levels = project.levels();
    let mut groups: Vec<(&Section, Vec<Slug>)> = Vec::new();
    let mut divisions: Vec<&Slug> = Vec::new();
    let mut unnumbered = false;
    let mut chapter: Option<&Slug> = None;
    // Track the printed ancestors of each item. A section scope starts
    // a fresh stack even if it has a parent outside the selected book.
    let mut path: Vec<&Section> = Vec::new();
    for item in sections {
        while path.last().is_some_and(|s| Some(&s.id) != item.parent.as_ref()) {
            let Some(previous) = path.pop() else { break };
            if chapter == Some(&previous.id) {
                chapter = None;
            }
            if divisions.last() == Some(&&previous.id) {
                divisions.pop();
                unnumbered = false;
            }
        }
        path.push(item);
        if item.is_chapter(levels) {
            chapter = Some(&item.id);
            unnumbered = false;
            groups.push((item, item.scenes.clone()));
        } else if chapter.is_some() {
            if let Some((_, scenes)) = groups.last_mut() {
                scenes.extend(item.scenes.iter().cloned());
            }
        } else {
            if item.prints_heading(levels) || item.is_manuscript(levels) {
                divisions.push(&item.id);
                unnumbered = false;
            }
            if !item.scenes.is_empty() {
                if unnumbered && let Some((_, scenes)) = groups.last_mut() {
                    scenes.extend(item.scenes.iter().cloned());
                } else {
                    groups.push((item, item.scenes.clone()));
                    unnumbered = true;
                }
            }
        }
    }
    groups
}
