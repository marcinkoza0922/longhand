//! Map visible Word offsets back through formatting and note references.
//! Check the result by rendering the proposed source edit on a copy.

use std::ops::Range;

use super::{Paragraph, Place, Scene, body_paragraphs};
use crate::{Slug, format, markdown};

fn source(scene: &Scene, p: &Paragraph, visible: &Range<usize>) -> Option<Range<usize>> {
    let mut hidden =
        markdown::concealed(&scene.prose).into_iter().filter(|m| p.source.contains(&m.range.start)).peekable();
    let mut at = p.source.start;
    let mut spans = Vec::new();
    for (i, c) in p.text.char_indices() {
        while let Some(m) = hidden.next_if(|m| m.range.start == at) {
            at = m.range.end;
        }
        let next = scene.prose.get(at..p.source.end)?.chars().next()?;
        if next != c && !(next == '\n' && c == ' ') {
            return None;
        }
        spans.push((i, at));
        at += c.len_utf8();
    }
    spans.push((p.text.len(), at));
    let offset = |key| spans.iter().find(|(i, _)| *i == key).map(|(_, pos)| *pos);
    let start = offset(visible.start)?;
    if visible.is_empty() {
        return Some(start..start);
    }
    let (i, c) = p.text.get(..visible.end)?.char_indices().next_back()?;
    Some(start..offset(i)? + c.len_utf8())
}

fn literal(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if matches!(c, '\\' | '*' | '_' | '[' | ']' | '<' | '>' | '&' | '~' | '^' | '\u{60}') {
            out.push('\\');
        }
        if c == '\n' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

pub(super) fn between(id: &Slug, scene: &Scene, j: usize, text: &str) -> Option<Place> {
    let left = scene.paragraphs.get(j)?;
    let right = scene.paragraphs.get(j + 1)?;
    let at = right.source.start;
    if !scene.prose.get(..at)?.ends_with("\n\n") {
        return None;
    }
    let insert = format!("{}\n\n", literal(text));
    let mut proposed = scene.prose.clone();
    proposed.insert_str(at, &insert);
    let after = body_paragraphs(&proposed);
    if after.len() != scene.paragraphs.len() + 1 || after.get(j + 1)?.text != text {
        return None;
    }
    Some(Place {
        scene: id.clone(),
        range: at..at,
        replacement: Some(insert),
        label: format!("{} · before ¶{}", scene.label, j + 2),
        context: format!("{} ⟦⟧ {}", left.text, right.text),
    })
}

pub(super) fn context(text: &str, range: &Range<usize>) -> String {
    let Some((before, rest)) = text.split_at_checked(range.start) else { return text.into() };
    let Some((what, after)) = rest.split_at_checked(range.len()) else { return text.into() };
    let start = before.ceil_char_boundary(before.len().saturating_sub(80));
    let end = after.floor_char_boundary(80.min(after.len()));
    format!("{}⟦{what}⟧{}", before.get(start..).unwrap_or_default(), after.get(..end).unwrap_or_default())
}

pub(super) fn place(
    id: &Slug,
    scene: &Scene,
    index: usize,
    visible: Range<usize>,
    replacement: Option<&str>,
) -> Option<Place> {
    let p = scene.paragraphs.get(index)?;
    let mut range = source(scene, p, &visible)?;
    let context = context(&p.text, &visible);
    let mut change = None;
    if let Some(new) = replacement {
        // Never consume a note or guess which side of it an insertion belongs on.
        if p.references
            .iter()
            .any(|&(i, _)| (visible.start < i && i < visible.end) || (visible.is_empty() && i == visible.start))
        {
            return None;
        }
        let edit = format::prose::replace(&scene.prose, range, &literal(new), None);
        let mut expected = p.text.clone();
        expected.replace_range(visible, new);
        let after = body_paragraphs(&edit.apply(&scene.prose));
        let texts = scene
            .paragraphs
            .iter()
            .enumerate()
            .map(|(i, old)| if i == index { expected.as_str() } else { old.text.as_str() })
            .filter(|s| !s.is_empty());
        let notes = |ps: &[Paragraph]| ps.iter().flat_map(|p| p.references.iter().map(|r| r.1)).collect::<Vec<_>>();
        if !texts.eq(after.iter().map(|p| p.text.as_str()).filter(|s| !s.is_empty()))
            || notes(&after) != notes(&scene.paragraphs)
        {
            return None;
        }
        range = edit.range;
        change = Some(edit.text);
    }
    Some(Place {
        label: format!("{} · ¶{}", scene.label, index + 1),
        context,
        scene: id.clone(),
        range,
        replacement: change,
    })
}
