//! Keep each chapter and scene in its own coordinate system. Neither a
//! chapter missing from the return nor a moved scene shifts a later match.

use std::collections::BTreeMap;

use super::align::{Match, align};
use super::reader::Return;
use super::{Paragraph, Scene};
use crate::Slug;
use crate::vcs::snapshot::submission::Record;

pub(super) struct Sent<'a> {
    pub id: &'a Slug,
    pub p: &'a Paragraph,
    pub current: Vec<(&'a Slug, usize)>,
    pub confirm: bool,
}

/// When a scene was split, a verbatim match in another scene in the same
/// book is a candidate only. Do not fuzzy-match across scene boundaries.
pub(super) fn passages<'a>(
    record: &'a Record,
    scenes: &'a BTreeMap<Slug, Scene>,
    doc: &mut Return,
) -> (Vec<Sent<'a>>, BTreeMap<usize, Match>) {
    let mut by_text: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (id, scene) in scenes {
        for (i, p) in scene.paragraphs.iter().enumerate() {
            by_text.entry(p.text.as_str()).or_default().push((id, i));
        }
    }
    let mut chapters = Vec::new();
    let mut sent = Vec::new();
    for chapter in &record.paragraphs {
        let start = sent.len();
        for scene in &chapter.scenes {
            let current: Vec<_> =
                scenes.get(&scene.id).into_iter().flat_map(|s| &s.paragraphs).map(|p| p.text.as_str()).collect();
            let text: Vec<_> = scene.paragraphs.iter().map(|p| p.text.as_str()).collect();
            for (p, found) in scene.paragraphs.iter().zip(align(&current, &text)) {
                if p.text.is_empty() {
                    continue;
                }
                let mut places: Vec<_> = found.candidates.into_iter().map(|i| (&scene.id, i)).collect();
                let mut confirm = found.confirm;
                if !places.iter().any(|(_, i)| current.get(*i) == Some(&p.text.as_str()))
                    && let Some(elsewhere) = by_text.get(p.text.as_str())
                {
                    places.extend(elsewhere);
                    confirm = true;
                }
                sent.push(Sent { id: &scene.id, p, current: places, confirm });
            }
        }
        chapters.push(start..sent.len());
    }

    // A return may contain only one chapter, or have lost all its styles.
    let mut scope = None;
    let mut groups: BTreeMap<Option<usize>, Vec<usize>> = BTreeMap::new();
    for (i, line) in doc.lines.iter().enumerate() {
        if line.heading {
            let headings: Vec<_> = record
                .paragraphs
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.heading.is_empty() && c.heading.trim() == line.before.trim())
                .map(|(i, _)| i)
                .collect();
            scope = match headings.as_slice() {
                [one] => Some(*one),
                _ => None,
            };
            if line.before != line.text
                || scope.is_none()
                    && !record.paragraphs.iter().any(|c| c.divisions.contains(&line.before) || c.heading == line.before)
            {
                doc.warnings.insert("Check chapter headings separately. Only scene prose can become suggestions.");
            }
        } else if !line.before.is_empty() || !line.text.is_empty() {
            groups.entry(scope).or_default().push(i);
        }
    }
    let mut matched = BTreeMap::new();
    for (scope, indices) in groups {
        let range = scope.and_then(|i| chapters.get(i).cloned()).unwrap_or(0..sent.len());
        let baseline: Vec<_> = sent.get(range.clone()).unwrap_or_default().iter().map(|s| s.p.text.as_str()).collect();
        let returned: Vec<_> = indices.iter().filter_map(|&i| doc.lines.get(i)).map(|l| l.before.as_str()).collect();
        for (i, mut found) in indices.into_iter().zip(align(&baseline, &returned)) {
            // A wholly inserted paragraph never replaces missing prose.
            if doc.lines.get(i).is_some_and(|l| l.before.is_empty()) {
                found = Match::default();
            }
            for candidate in &mut found.candidates {
                *candidate += range.start;
            }
            matched.insert(i, found);
        }
    }
    (sent, matched)
}
