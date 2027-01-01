//! Three-way merge of a document's annotations, for when the file changed on
//! disk while Longhand held its own version (`docs/design/agents/conflicts.md`).

use std::collections::HashSet;
use std::ops::Range;

use super::{Anchor, Annotation, Line, DocumentAnnotations};

impl DocumentAnnotations {
    pub(crate) fn conflicts(&self, base: &Self, theirs: &Self) -> bool {
        base.items.iter().chain(&self.items).any(|item| {
            let old = base.get(&item.id);
            let ours = self.get(&item.id);
            let other = theirs.get(&item.id);
            let same = |a: Option<&Annotation>, b: Option<&Annotation>| match (a, b) {
                (Some(a), Some(b)) => same_record(a, b),
                (None, None) => true,
                (Some(_), None) | (None, Some(_)) => false,
            };
            !same(ours, old) && !same(other, old) && !same(ours, other)
        })
    }

    /// Merge a version of the file changed by someone else (`theirs`, read
    /// from disk and attached to `prose`) into these annotations (`ours`),
    /// three ways by id against `base` (the file as last read). Added on
    /// either side are kept; changed on one side take that side; changed on
    /// both, ours wins; deleted on one side and unchanged on the other are
    /// deleted (`docs/design/agents/conflicts.md`). Unparsed lines of
    /// `theirs` are kept. `self` and `theirs` must be attached to `prose`.
    ///
    /// - An annotation's record (body, status, replacement…) and its place
    ///   merge separately: typing near a comment moves it in ours, which
    ///   doesn't count as changing it, so an agent resolving it still wins.
    ///   Its place is ours unless theirs re-anchored it (a different quote,
    ///   prefix or suffix) and ours didn't.
    /// - Deleted on one side and changed on the other: ours wins, so one we
    ///   deleted stays deleted and one we changed (or replied to) stays.
    /// - Replies whose comment the merge deleted are deleted with it.
    /// - The result keeps the order of `theirs`, the file on disk; what only
    ///   ours has goes at the end. Unparsed lines are taken from `theirs`.
    pub fn merge(&mut self, base: &DocumentAnnotations, theirs: &DocumentAnnotations, prose: &str) {
        let ours = std::mem::take(self);
        let mut out = DocumentAnnotations::default();
        let contains = |set: &Self, id: &str| set.ignored.iter().any(|i| i.id == id);
        out.ignored.extend(ours.ignored.iter().filter(|i| !contains(base, &i.id) || contains(theirs, &i.id)).cloned());
        out.ignored.extend(theirs.ignored.iter().filter(|i| !contains(base, &i.id) && !contains(&ours, &i.id)).cloned());
        let mut seen = HashSet::new();

        for line in &theirs.lines {
            let ix = match line {
                Line::Raw(raw) => {
                    out.lines.push(Line::Raw(raw.clone()));
                    continue;
                }
                Line::Parsed(ix) => *ix,
            };
            let Some((t, t_range)) = theirs.at(ix) else { continue };
            if !seen.insert(t.id.clone()) {
                continue; // a duplicate id in their file: the first one counts
            }
            let merged = match (base.get(&t.id), ours.index(&t.id).and_then(|o| ours.at(o))) {
                // Added by them.
                (None, None) => Some((t.clone(), t_range.clone())),
                // Deleted by us: gone, whether or not they changed it.
                (Some(_), None) => None,
                // Added on both sides under one id (unlikely): ours.
                (None, Some((o, o_range))) => Some((o.clone(), o_range.clone())),
                (Some(b), Some((o, o_range))) => {
                    let mut item = if same_record(o, b) { t.clone() } else { o.clone() };
                    let moved_by_them = !same_anchor(&t.anchor, &b.anchor);
                    let moved_by_us = !same_anchor(&o.anchor, &b.anchor);
                    let range = if moved_by_them && !moved_by_us {
                        item.anchor = t.anchor.clone();
                        t_range.clone()
                    } else {
                        item.anchor = o.anchor.clone();
                        o_range.clone()
                    };
                    Some((item, range))
                }
            };
            if let Some((item, range)) = merged {
                out.push(item, range, prose);
            }
        }

        for line in &ours.lines {
            let Line::Parsed(ix) = line else { continue };
            let Some((o, o_range)) = ours.at(*ix) else { continue };
            if seen.contains(&o.id) {
                continue;
            }
            let keep = match base.get(&o.id) {
                // Added by us.
                None => true,
                // Deleted by them: kept only if we changed it, or replied to it.
                Some(b) => {
                    !same_record(o, b)
                        || ours.replies(&o.id).any(|r| base.get(&r.id).is_none())
                }
            };
            if keep {
                seen.insert(o.id.clone());
                out.push(o.clone(), o_range.clone(), prose);
            }
        }

        // Replies to a comment the merge deleted go with it.
        let kept: HashSet<&str> = out.items.iter().map(|a| a.id.as_str()).collect();
        let gone: Vec<String> = [&ours.items, &theirs.items, &base.items]
            .into_iter()
            .flatten()
            .filter(|a| !kept.contains(a.id.as_str()))
            .map(|a| a.id.clone())
            .collect();
        for id in gone {
            if out.items.iter().any(|a| a.reply_to.as_deref() == Some(id.as_str())) {
                out.remove(&id);
            }
        }
        *self = out;
    }

    /// Append an annotation with its range (dropped if it isn't a range of
    /// `prose`).
    fn push(&mut self, item: Annotation, range: Option<Range<usize>>, prose: &str) {
        let range = range.filter(|r| prose.get(r.clone()).is_some());
        self.lines.push(Line::Parsed(self.items.len()));
        self.items.push(item);
        self.ranges.push(range);
    }
}

/// Whether two versions of an annotation say the same, wherever they are.
fn same_record(a: &Annotation, b: &Annotation) -> bool {
    let strip = |a: &Annotation| Annotation { anchor: None, ..a.clone() };
    strip(a) == strip(b)
}

/// Whether two anchors pick the same text. The hint, a byte offset, moves
/// with any edit before it and doesn't count.
fn same_anchor(a: &Option<Anchor>, b: &Option<Anchor>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.quote == b.quote && a.prefix == b.prefix && a.suffix == b.suffix && a.extra == b.extra,
        (None, None) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests;
