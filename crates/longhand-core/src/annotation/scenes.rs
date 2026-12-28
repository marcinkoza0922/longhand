//! Annotations when their scene is split or joined with another.

use std::ops::Range;

use super::{Annotation, Line, SceneAnnotations};

impl SceneAnnotations {
    /// These annotations shared between two scenes: `place` says for each
    /// whether it goes to the second, and its range there. Replies go with
    /// their comment. What has no place (orphans, lines that don't parse)
    /// stays with the first.
    pub(crate) fn split(
        &self,
        place: impl Fn(&Annotation, &Range<usize>) -> (bool, Option<Range<usize>>),
    ) -> (Self, Self) {
        let placed: Vec<(bool, Option<Range<usize>>)> =
            self.iter().map(|(item, range)| range.map_or((false, None), |range| place(item, range))).collect();
        let (mut first, mut second) = (Self::default(), Self::default());
        for line in &self.lines {
            let ix = match line {
                Line::Raw(raw) => {
                    first.lines.push(Line::Raw(raw.clone()));
                    continue;
                }
                Line::Parsed(ix) => *ix,
            };
            let (Some(item), Some((_, range))) = (self.items.get(ix), placed.get(ix)) else { continue };
            let to_second = placed.get(self.root(ix)).is_some_and(|(second, _)| *second);
            if to_second { &mut second } else { &mut first }.append(item.clone(), range.clone());
        }
        for i in &self.ignored {
            let marker = Annotation::new(super::Kind::Other("ignored-proofreading".into()), super::AUTHOR_HUMAN);
            let (next, range) = place(&marker, &i.range());
            if let Some(range) = range.filter(|r| r.len() == i.range().len()) {
                let mut moved = i.clone();
                moved.anchor.hint = range.start;
                if next { &mut second } else { &mut first }.ignored.push(moved);
            }
        }
        (first, second)
    }

    /// Put each annotation where `place` says it is now.
    pub(crate) fn moved(mut self, place: impl Fn(&Annotation, &Range<usize>) -> Option<Range<usize>>) -> Self {
        let marker = Annotation::new(super::Kind::Other("ignored-proofreading".into()), super::AUTHOR_HUMAN);
        self.ignored.retain_mut(|i| {
            let Some(r) = place(&marker, &i.range()).filter(|r| r.len() == i.range().len()) else { return false };
            i.anchor.hint = r.start;
            true
        });
        for (item, slot) in self.items.iter().zip(&mut self.ranges) {
            *slot = slot.take().and_then(|range| place(item, &range));
        }
        self
    }

    /// Add the annotations of `other`, with their ranges. One whose id is
    /// taken gets another, and its replies follow.
    pub(crate) fn join(mut self, mut other: Self) -> Self {
        self.ignored.append(&mut other.ignored);
        for ix in 0..other.items.len() {
            let Some(old) = other.items.get(ix).map(|item| item.id.clone()) else { continue };
            if self.get(&old).is_none() {
                continue;
            }
            let new = loop {
                let id = self.new_id();
                if other.get(&id).is_none() {
                    break id;
                }
            };
            for (at, item) in other.items.iter_mut().enumerate() {
                if at == ix {
                    item.id.clone_from(&new);
                }
                if item.reply_to.as_ref() == Some(&old) {
                    item.reply_to = Some(new.clone());
                }
            }
        }
        for line in &other.lines {
            match line {
                Line::Raw(raw) => self.lines.push(Line::Raw(raw.clone())),
                Line::Parsed(ix) => {
                    if let Some((item, range)) = other.at(*ix) {
                        self.append(item.clone(), range.clone());
                    }
                }
            }
        }
        self
    }

    pub(super) fn append(&mut self, item: Annotation, range: Option<Range<usize>>) {
        self.lines.push(Line::Parsed(self.items.len()));
        self.items.push(item);
        self.ranges.push(range);
    }
}
