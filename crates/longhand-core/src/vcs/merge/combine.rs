//! Produce both resolutions of a document. They differ only at disputed
//! edits. In particular, choosing a paragraph never drops an independent
//! change elsewhere in the same scene.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use similar::{Algorithm, DiffTag, capture_diff_slices};

use super::{Entry, Repository, Result, vcs};
use crate::Slug;
use crate::structure::{STRUCTURE_FILE, Structure};
use crate::vcs::{is_binary, snapshot::CATALOGUE};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Options {
    pub local: Option<Entry>,
    pub incoming: Option<Entry>,
}

impl Options {
    fn same(entry: Option<Entry>) -> Self {
        Self { local: entry, incoming: entry }
    }
}

pub(super) fn combine(
    repo: &Repository,
    path: &str,
    base: Option<Entry>,
    local: Option<Entry>,
    incoming: Option<Entry>,
) -> Result<Options> {
    if local == incoming || incoming == base {
        return Ok(Options::same(local));
    }
    if local == base {
        return Ok(Options::same(incoming));
    }
    let conflict = Options { local, incoming };
    // A transcript is one edition. Combining cue lines can splice different imports.
    if path.starts_with("transcripts/") { return Ok(conflict); }
    let (Some((left_mode, left)), Some((right_mode, right))) = (local, incoming) else {
        return Ok(conflict);
    };
    let records = path == CATALOGUE || (path.starts_with("annotations/") || path.starts_with("entry-annotations/"))
        && path.ends_with(".jsonl");
    let log = path.starts_with("stats/") && path.ends_with(".jsonl");
    if base.is_none() && !records && !log {
        return Ok(conflict);
    }
    let mode = if base.is_some_and(|(mode, _)| mode == left_mode) { right_mode } else { left_mode };
    let read = |id| -> Result<Option<String>> {
        let blob = repo.find_blob(id).map_err(vcs)?;
        Ok((!is_binary(&blob.data)).then(|| std::str::from_utf8(&blob.data).ok().map(str::to_owned)).flatten())
    };
    let before = match base {
        Some((_, id)) => read(id)?,
        None => Some(String::new()),
    };
    let (Some(old), Some(ours), Some(theirs)) = (before, read(left)?, read(right)?) else {
        return Ok(conflict);
    };
    let resolve = |prefer_local| {
        if records {
            by_id(&old, &ours, &theirs, prefer_local)
        } else if path.starts_with("issues/") {
            let id = Slug::new(path.strip_prefix("issues/")?.strip_suffix(".toml")?).ok()?;
            crate::issue::merge_replies(&id, &old, &ours, &theirs)
        } else if path.starts_with("suggestions/") {
            None
        } else if log && ours.starts_with(&old) && theirs.starts_with(&old) {
            Some(format!("{ours}{}", theirs.strip_prefix(&old)?))
        } else if path == STRUCTURE_FILE {
            structure(&old, &ours, &theirs, prefer_local)
        } else {
            merge_text(path, &old, &ours, &theirs, prefer_local)
        }
    };
    let (Some(a), Some(b)) = (resolve(true), resolve(false)) else { return Ok(conflict) };
    let store = |s: &str| repo.write_blob(s.as_bytes()).map(|id| Some((mode, id.detach()))).map_err(vcs);
    Ok(Options { local: store(&a)?, incoming: store(&b)? })
}

fn merge_text(path: &str, old: &str, ours: &str, theirs: &str, prefer_local: bool) -> Option<String> {
    let merge = |base: &str, left: &str, right: &str| {
        sequence(&lines(base), &lines(left), &lines(right), prefer_local).concat()
    };
    if let Some(page) = crate::note::NotePath::page_path(path)
        && !page.is_plain_text()
        && [old, ours, theirs].into_iter().any(crate::note::bookmark::marked)
    {
        let [base, left, right] = [old, ours, theirs].map(|text| crate::note::Note::parse(&page, text));
        let original = base.bookmark_header()?;
        let a = left.bookmark_header()?;
        let b = right.bookmark_header()?;
        // Keep each header intact, including quotations and source details. Only the observations participate in line merging.
        let header = if a == original { b } else if b == original || a == b { a } else { return None };
        return Some(format!("{header}{}", merge(base.prose(), left.prose(), right.prose())));
    }
    Some(merge(old, ours, theirs))
}

fn lines(s: &str) -> Vec<&str> {
    s.split_inclusive('\n').collect()
}

fn pick<T: PartialEq>(base: T, local: T, other: T, prefer_local: bool) -> T {
    if other == base || (prefer_local && local != base) { local } else { other }
}

fn by_id(base: &str, local: &str, incoming: &str, prefer_local: bool) -> Option<String> {
    let mut order = Vec::new();
    let mut seen = BTreeSet::new();
    let mut parse = |text: &str| {
        let mut map = BTreeMap::new();
        for line in text.lines().filter(|s| !s.trim().is_empty()) {
            let value: serde_json::Value = serde_json::from_str(line).ok()?;
            let id = value.get("id")?.as_str()?.to_owned();
            if seen.insert(id.clone()) {
                order.push(id.clone());
            }
            if map.insert(id, line.to_owned()).is_some() {
                return None;
            }
        }
        Some(map)
    };
    let (left, right, old) = (parse(local)?, parse(incoming)?, parse(base)?);
    let mut result = String::new();
    for id in order {
        if let Some(line) = pick(old.get(&id), left.get(&id), right.get(&id), prefer_local) {
            result.push_str(line);
            result.push('\n');
        }
    }
    Some(result)
}

/// A scene list is an ordered field. Interleaving two different moves
/// can duplicate a scene or silently invent a third reading order. Keep
/// unrelated chapters and changes to other fields on the same chapter.
fn structure(base: &str, local: &str, incoming: &str, prefer_local: bool) -> Option<String> {
    let parse = |s| toml::from_str::<Structure>(s).ok();
    let (old, left, right) = (parse(base)?, parse(local)?, parse(incoming)?);
    let ids = |s: &Structure| s.sections.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
    let order = ordered(&ids(&old), &ids(&left), &ids(&right), prefer_local);
    let mut result = Structure::default();
    for id in order {
        let (a, b, c) = (old.section(&id), left.section(&id), right.section(&id));
        let section = if let (Some(a), Some(b), Some(c)) = (a, b, c) {
            let mut section = b.clone();
            section.title = pick(&a.title, &b.title, &c.title, prefer_local).clone();
            section.template = pick(&a.template, &b.template, &c.template, prefer_local).clone();
            section.level = pick(&a.level, &b.level, &c.level, prefer_local).clone();
            section.parent = pick(&a.parent, &b.parent, &c.parent, prefer_local).clone();
            section.scenes = ordered(&a.scenes, &b.scenes, &c.scenes, prefer_local);
            section
        } else {
            pick(a, b, c, prefer_local)?.clone()
        };
        result.sections.push(section);
    }
    result.validate().ok()?;
    toml::to_string_pretty(&result).ok()
}

/// Choose between conflicting orders of shared IDs. Additions unique
/// to either draft stay before their next surviving neighbour. If both
/// insert into the same gap, the choice determines which comes first.
fn ordered(old: &[Slug], left: &[Slug], right: &[Slug], prefer_left: bool) -> Vec<Slug> {
    let shared: BTreeSet<_> = old.iter().chain(left.iter().filter(|id| right.contains(id))).collect();
    let common = |list: &[Slug]| list.iter().filter(|id| shared.contains(id)).cloned().collect::<Vec<_>>();
    let (a, b) = (common(left), common(right));
    let order = pick(old, &a, &b, prefer_left);
    let mut gaps = BTreeMap::<Option<&Slug>, Vec<Slug>>::new();
    let sides = if prefer_left { [left, right] } else { [right, left] };
    for side in sides {
        let mut pending = Vec::new();
        for id in side {
            if !shared.contains(id) {
                pending.push(id.clone());
            } else if order.contains(id) {
                gaps.entry(Some(id)).or_default().append(&mut pending);
            }
        }
        gaps.entry(None).or_default().append(&mut pending);
    }
    let mut result = Vec::new();
    for id in order {
        result.extend(gaps.remove(&Some(id)).unwrap_or_default());
        result.push(id.clone());
    }
    result.extend(gaps.remove(&None).unwrap_or_default());
    result
}

struct Edit<'a, T> {
    range: Range<usize>,
    replacement: &'a [T],
}

fn edits<'a, T: Eq + std::hash::Hash + Ord>(base: &[T], new: &'a [T]) -> Vec<Edit<'a, T>> {
    let mut out = Vec::new();
    for op in capture_diff_slices(Algorithm::Myers, base, new) {
        if op.tag() == DiffTag::Equal {
            continue;
        }
        let range = op.old_range();
        let replacement = new.get(op.new_range()).expect("diff is within the new sequence");
        if range.len() == replacement.len() {
            // Keep independently edited neighbouring paragraphs separate.
            for (index, item) in range.zip(replacement) {
                out.push(Edit { range: index..index + 1, replacement: std::slice::from_ref(item) });
            }
        } else {
            out.push(Edit { range, replacement });
        }
    }
    out
}

fn overlap(a: &Range<usize>, b: &Range<usize>) -> bool {
    a == b || a.start < b.end && b.start < a.end
}

fn sequence<T: Clone + Eq + std::hash::Hash + Ord>(
    base: &[T],
    local: &[T],
    incoming: &[T],
    prefer_local: bool,
) -> Vec<T> {
    let (first, second) = if prefer_local { (local, incoming) } else { (incoming, local) };
    let mut selected = edits(base, first);
    let mut others = edits(base, second);
    others.retain(|edit| !selected.iter().any(|e| overlap(&edit.range, &e.range)));
    selected.extend(others);
    selected.sort_by_key(|e| (e.range.start, e.range.end));
    let mut out = Vec::new();
    let mut pos = 0;
    for edit in selected {
        out.extend_from_slice(base.get(pos..edit.range.start).expect("sorted disjoint edits"));
        out.extend_from_slice(edit.replacement);
        pos = edit.range.end;
    }
    out.extend_from_slice(base.get(pos..).expect("diff is within the base"));
    out
}
