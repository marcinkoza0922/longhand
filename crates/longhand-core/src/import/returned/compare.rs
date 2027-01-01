//! Turn paragraph pairs into independently selectable changes. Any
//! overlap with a writer's edit stays in the preview for comparison.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use super::align::{Change, Match, changes, project};
use super::matching::{Sent, passages};
use super::reader::{Comment, Line, Return};
use super::source::{context, place};
use super::{Group, Item, Scene, submission};
use crate::Slug;

struct Pairs<'a> {
    scenes: &'a BTreeMap<Slug, Scene>,
    sent: Vec<Sent<'a>>,
    matched: BTreeMap<usize, Match>,
    record: &'a submission::Record,
}

pub(super) fn items(record: &submission::Record, scenes: &BTreeMap<Slug, Scene>, doc: &mut Return) -> Vec<Item> {
    let (sent, matched) = passages(record, scenes, doc);
    let pairs = Pairs { scenes, sent, matched, record };
    let mut items = Vec::new();
    for (&index, found) in &pairs.matched {
        let Some(line) = doc.lines.get(index) else { continue };
        let base = found.candidates.first().and_then(|&i| pairs.sent.get(i));
        let Some(base) = base else {
            if !line.text.is_empty() {
                items.push(pairs.insertion(index, line, doc));
            }
            continue;
        };
        if line.text == base.p.text {
            continue;
        }
        for change in line.edits(&base.p.text) {
            let (author, date) = attribution(line, &change.new, &doc.editor);
            let replacement = line.text.get(change.new.clone()).expect("diff uses word boundaries");
            let old = base.p.text.get(change.old.clone()).expect("diff uses word boundaries");
            let mut item = Item {
                group: Group::Unmatched,
                author,
                date,
                sent: base.p.text.clone(),
                returned: line.text.clone(),
                current: String::new(),
                comment: None,
                places: Vec::new(),
                key: String::new(),
                detail: if old.is_empty() {
                    format!("Insert “{replacement}”")
                } else if replacement.is_empty() {
                    format!("Delete “{old}”")
                } else {
                    format!("“{old}” → “{replacement}”")
                },
            };
            item.key = pairs.key(&(base.id, &base.p.source, &change.old, replacement, &item.author));
            if !line.unsupported {
                pairs.locate(found, &mut item, &change.old, Some(replacement));
            }
            items.push(item);
        }
    }
    for comment in &doc.comments {
        items.push(pairs.comment(comment, doc));
    }
    items
}

impl Pairs<'_> {
    fn key(&self, fields: &impl serde::Serialize) -> String {
        let data = serde_json::to_vec(&(self.record.draft.id, fields)).expect("plain text and offsets serialize");
        submission::fingerprint(&data)
    }

    fn comment(&self, note: &Comment, doc: &Return) -> Item {
        let mut item = Item {
            group: Group::Unmatched,
            author: author(&note.author),
            date: note.date.clone(),
            comment: Some(note.body.clone()),
            detail: "Place this comment manually".into(),
            sent: String::new(),
            returned: String::new(),
            current: String::new(),
            places: Vec::new(),
            key: self.key(&(&note.id, &note.body, &note.author, &note.date)),
        };
        let (Some((i, start)), Some((j, end))) = (note.start, note.end) else { return item };
        if i != j {
            if let Some(lines) = doc.lines.get(i..=j) {
                item.returned = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
            }
            return item;
        }
        let Some(line) = doc.lines.get(i) else { return item };
        item.returned.clone_from(&line.text);
        let Some(found) = self.matched.get(&i) else { return item };
        let Some(base) = found.candidates.first().and_then(|&i| self.sent.get(i)) else { return item };
        item.sent.clone_from(&base.p.text);
        let Some(quote) = line.text.get(start..end) else { return item };
        item.detail = if quote.is_empty() { context(&line.text, &(start..end)) } else { format!("On “{quote}”") };
        if !line.unsupported {
            let reverse: Vec<_> =
                line.edits(&item.sent).into_iter().map(|c| Change { old: c.new, new: c.old }).collect();
            if let Some(range) = project(&(start..end), &reverse) {
                self.locate(found, &mut item, &range, None);
            } else {
                item.group = Group::Conflict;
                item.current = base
                    .current
                    .first()
                    .and_then(|(id, i)| self.scenes.get(*id)?.paragraphs.get(*i))
                    .map(|p| p.text.clone())
                    .unwrap_or_default();
            }
        }
        item
    }

    fn locate(&self, found: &Match, item: &mut Item, old: &Range<usize>, replacement: Option<&str>) {
        let mut confirm = found.confirm;
        let mut seen = BTreeSet::new();
        for sent in found.candidates.iter().filter_map(|&i| self.sent.get(i)) {
            // Different sent text requires a different diff. Do not carry a
            // replacement computed for the first candidate to that line.
            if sent.p.text != item.sent {
                continue;
            }
            confirm |= sent.confirm;
            for &(id, index) in &sent.current {
                if !seen.insert((id, index)) {
                    continue;
                }
                let Some(scene) = self.scenes.get(id) else { continue };
                let Some(now) = scene.paragraphs.get(index) else { continue };
                if item.current.is_empty() {
                    item.current.clone_from(&now.text);
                }
                let local = changes(&item.sent, &now.text);
                if let Some(new) = replacement
                    && (now.text == item.returned
                        || local.iter().any(|c| c.old == *old && now.text.get(c.new.clone()) == Some(new)))
                {
                    item.group = Group::AlreadyApplied;
                    continue;
                }
                let Some(range) = project(old, &local) else {
                    item.group = Group::Conflict;
                    continue;
                };
                if let Some(mut target) = place(id, scene, index, range, replacement) {
                    if confirm {
                        // Identical lines need words from outside this
                        // paragraph to tell their occurrences apart.
                        if let Some(prev) = index.checked_sub(1).and_then(|i| scene.paragraphs.get(i)) {
                            let from = prev.text.ceil_char_boundary(prev.text.len().saturating_sub(40));
                            let tail = prev.text.get(from..).unwrap_or_default();
                            target.context = format!("{tail} ¶ {}", target.context);
                        }
                        if let Some(next) = scene.paragraphs.get(index + 1) {
                            let to = next.text.floor_char_boundary(40.min(next.text.len()));
                            let head = next.text.get(..to).unwrap_or_default();
                            target.context.push_str(&format!(" ¶ {head}"));
                        }
                    }
                    item.places.push(target);
                }
            }
        }
        if !item.places.is_empty() {
            item.group = if confirm || item.places.len() > 1 {
                Group::Ambiguous
            } else if item.comment.is_some() {
                Group::Comment
            } else {
                Group::Edit
            };
        }
    }

    /// A completely new paragraph needs two consecutive sent neighbours
    /// still together in the same document. Never extend a truncated sample.
    fn insertion(&self, i: usize, line: &Line, doc: &Return) -> Item {
        let (author, date) = attribution(line, &(0..line.text.len()), &doc.editor);
        let mut item = Item {
            group: Group::Unmatched,
            author,
            date,
            sent: String::new(),
            returned: line.text.clone(),
            current: String::new(),
            comment: None,
            places: Vec::new(),
            key: String::new(),
            detail: "No reliable match in the sent sample".into(),
        };
        let pair = |i| {
            let found = self.matched.get(&i)?;
            let [at] = found.candidates.as_slice() else { return None };
            let base = self.sent.get(*at)?;
            let [(_, j)] = base.current.as_slice() else { return None };
            (!found.confirm && !base.confirm).then_some((*at, base, *j))
        };
        let (Some((a, left, j)), Some((b, right, k))) = (i.checked_sub(1).and_then(pair), pair(i + 1)) else {
            return item;
        };
        if b != a + 1 || left.id != right.id || line.unsupported {
            return item;
        }
        let Some(scene) = self.scenes.get(left.id) else { return item };
        let (Some(before), Some(after)) = (scene.paragraphs.get(j), scene.paragraphs.get(k)) else { return item };
        if before.text != left.p.text || after.text != right.p.text {
            return item;
        }
        item.key = self.key(&(left.id, left.p.source.end, &line.text, &item.author));
        item.sent = format!("{}\n{}", before.text, after.text);
        if k == j + 2 && scene.paragraphs.get(j + 1).is_some_and(|p| p.text == line.text) {
            item.group = Group::AlreadyApplied;
            item.current = format!("{}\n{}\n{}", before.text, line.text, after.text);
        } else if k == j + 1
            && let Some(target) = super::source::between(left.id, scene, j, &line.text)
        {
            item.group = Group::Edit;
            item.current.clone_from(&item.sent);
            item.detail = "Insert paragraph between these lines".into();
            item.places.push(target);
        }
        item
    }
}

fn author(name: &str) -> String {
    if name.is_empty() { "Reader".into() } else { name.into() }
}

impl Line {
    /// A tracked deletion of one of two identical words tells us exactly
    /// which occurrence went. Only trust those offsets when the entire
    /// pre-revision paragraph agrees with the sent copy. With mixed plain
    /// and tracked changes, compare the final text once instead.
    fn edits(&self, sent: &str) -> Vec<Change> {
        if self.before != sent || self.revisions.is_empty() {
            return changes(sent, &self.text);
        }
        let mut edits: Vec<Change> = Vec::new();
        for r in &self.revisions {
            if let Some(last) = edits.last_mut()
                && last.old.end == r.before.start
                && last.new.end == r.range.start
            {
                last.old.end = r.before.end;
                last.new.end = r.range.end;
            } else {
                edits.push(Change { old: r.before.clone(), new: r.range.clone() });
            }
        }
        // Some editors mark a whole sentence as deleted and reinserted
        // for one word. Keep formatting on its unchanged words.
        let mut result = Vec::new();
        for edit in edits {
            if edit.old.is_empty() || edit.new.is_empty() {
                result.push(edit);
                continue;
            }
            let old = sent.get(edit.old.clone()).expect("revision offsets in pre-revision text");
            let new = self.text.get(edit.new.clone()).expect("revision offsets in accepted text");
            for c in changes(old, new) {
                result.push(Change {
                    old: edit.old.start + c.old.start..edit.old.start + c.old.end,
                    new: edit.new.start + c.new.start..edit.new.start + c.new.end,
                });
            }
        }
        result
    }
}

fn attribution(line: &Line, range: &Range<usize>, editor: &str) -> (String, String) {
    let mut authors = BTreeSet::new();
    let mut date = String::new();
    for revision in &line.revisions {
        let r = &revision.range;
        if (r.start < range.end && r.end > range.start)
            || (r.is_empty() && (range.start..=range.end).contains(&r.start))
        {
            authors.insert(author(&revision.author));
            date.clone_from(&revision.date);
        }
    }
    if authors.is_empty() {
        authors.insert(author(editor));
    }
    (authors.into_iter().collect::<Vec<_>>().join(", "), date)
}
