//! Writer-owned highlights shared by single-document and combined Draft views.

use std::ops::Range;

use super::{AUTHOR_HUMAN, Annotation, Kind, DocumentAnnotations};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HighlightColor {
    #[default]
    Gold,
    Green,
    Blue,
    Pink,
    Red,
    Rgb(u32),
    Palette(crate::color_palette::Slot),
}

impl HighlightColor {
    const NAMED: [Self; 5] = [Self::Gold, Self::Green, Self::Blue, Self::Pink, Self::Red];

    pub fn from_hex(value: &str) -> Option<Self> {
        let digits = value.strip_prefix('#')?;
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(digits, 16).ok().map(Self::Rgb)
    }

    pub fn name(self) -> String {
        match self {
            Self::Gold => "Gold",
            Self::Green => "Green",
            Self::Blue => "Blue",
            Self::Pink => "Pink",
            Self::Red => "Red",
            Self::Palette(slot) => slot.key(),
            Self::Rgb(value) => return format!("#{value:06X}"),
        }
        .to_owned()
    }
}

impl Annotation {
    /// Missing and unrecognized colors use the original Review tint. Keep
    /// unknown values intact until the writer explicitly picks a color.
    pub fn highlight_color(&self) -> HighlightColor {
        let Some(value) = self.extra.get("highlight_color").and_then(|v| v.as_str()) else {
            return HighlightColor::default();
        };
        HighlightColor::from_hex(value)
            .or_else(|| crate::color_palette::Slot::parse(value).map(HighlightColor::Palette))
            .or_else(|| {
                HighlightColor::NAMED
                    .into_iter()
                    .find(|c| value.eq_ignore_ascii_case(&c.name()))
            })
            .unwrap_or_default()
    }

    fn set_highlight_color(&mut self, color: HighlightColor) {
        self.extra
            .insert("highlight_color".into(), color.name().to_ascii_lowercase().into());
    }

    fn is_highlight(&self) -> bool {
        self.kind == Kind::ReaderHighlight && self.author == AUTHOR_HUMAN && self.status.is_open()
    }
}

type Snapshot = (Annotation, Option<Range<usize>>);

/// One stroke can change several records. Check all of them before replay.
#[derive(Clone, Debug)]
pub struct HighlightChange {
    before: Vec<Snapshot>,
    after: Vec<Snapshot>,
    range: Range<usize>,
}

impl HighlightChange {
    pub fn removed(&self) -> bool {
        self.after.is_empty()
    }

    pub fn range(&self) -> &Range<usize> {
        &self.range
    }

    pub fn replay(&self, notes: &mut DocumentAnnotations, undo: bool) -> bool {
        let (expected, target) = if undo {
            (&self.after, &self.before)
        } else {
            (&self.before, &self.after)
        };
        if expected.iter().any(|(a, _)| notes.get(&a.id) != Some(a))
            || target.iter().any(|(a, _)| {
                notes.get(&a.id).is_some() && !expected.iter().any(|(old, _)| old.id == a.id)
            })
        {
            return false;
        }
        for (a, _) in expected {
            if !target.iter().any(|(new, _)| new.id == a.id) {
                notes.remove(&a.id);
            }
        }
        for (mark, range) in target {
            notes.restore_mark(mark, range);
        }
        true
    }
}

impl DocumentAnnotations {
    /// A selection targets the exact mark. A caret targets the shortest
    /// highlight under it, so removal doesn't require selecting it again.
    pub fn highlight_at(&self, selection: &Range<usize>) -> Option<(&Annotation, &Range<usize>)> {
        self.iter()
            .filter(|(a, _)| a.is_highlight())
            .filter_map(|(a, r)| Some((a, r?)))
            .filter(|(_, r)| *r == selection || (selection.is_empty() && r.contains(&selection.start)))
            .min_by_key(|(_, r)| r.len())
    }

    pub fn erase_highlight(&mut self, at: usize) -> Option<HighlightChange> {
        let id = self.highlight_at(&(at..at))?.0.id.clone();
        self.edit_highlight(&id, None)
    }

    /// Edit exactly one listed mark, including a mark whose anchor is unplaced.
    pub fn edit_highlight(&mut self, id: &str, color: Option<HighlightColor>) -> Option<HighlightChange> {
        let mark = self.get(id).filter(|a| a.is_highlight())?.clone();
        let range = self.range(id);
        let after = if let Some(color) = color {
            if mark.highlight_color() == color {
                return None;
            }
            self.update(id, |a| a.set_highlight_color(color));
            vec![(self.get(id)?.clone(), range.clone())]
        } else {
            self.remove(id);
            Vec::new()
        };
        Some(HighlightChange {
            before: vec![(mark, range.clone())],
            after,
            range: range.unwrap_or_default(),
        })
    }

    /// Recolor whole marks touched by the stroke and join adjoining marks
    /// of the resulting color, including chains from older drafts.
    fn paint(&mut self, stroke: Range<usize>, prose: &str, color: HighlightColor) -> Option<HighlightChange> {
        let mut candidates: Vec<_> = self.iter()
            .filter(|(a, _)| a.is_highlight())
            .filter_map(|(a, r)| Some((a, r?)))
            .filter(|(a, r)| !r.is_empty() && (a.highlight_color() == color
                || (r.start < stroke.end && stroke.start < r.end)))
            .collect();
        let mut range = stroke;
        let mut before = Vec::new();
        loop {
            let count = candidates.len();
            candidates.retain(|(a, r)| {
                if r.start > range.end || r.end < range.start {
                    return true;
                }
                range.start = range.start.min(r.start);
                range.end = range.end.max(r.end);
                before.push(((*a).clone(), Some((*r).clone())));
                false
            });
            if count == candidates.len() {
                break;
            }
        }
        if prose.get(range.clone())?.trim().is_empty() {
            return None;
        }
        before.sort_by_key(|(_, r)| r.as_ref().map(|r| r.start));
        let id = if let Some(((first, old), rest)) = before.split_first() {
            if rest.is_empty() && old.as_ref() == Some(&range) && first.highlight_color() == color {
                return None;
            }
            let id = first.id.clone();
            for (mark, _) in rest {
                self.remove(&mark.id);
            }
            if old.as_ref() != Some(&range) {
                self.place(&id, range.clone(), prose);
            }
            if first.highlight_color() != color {
                self.update(&id, |mark| mark.set_highlight_color(color));
            }
            id
        } else {
            let mut mark = Annotation::new(Kind::ReaderHighlight, AUTHOR_HUMAN);
            mark.set_highlight_color(color);
            self.add(mark, Some(range.clone()), prose)
        };
        Some(HighlightChange {
            before,
            after: vec![(self.get(&id)?.clone(), Some(range.clone()))],
            range,
        })
    }

    /// Toggle with the last pen color, or choose a color to add or recolor.
    pub fn highlight(
        &mut self,
        selection: Range<usize>,
        prose: &str,
        pen: HighlightColor,
        choice: Option<HighlightColor>,
    ) -> Option<HighlightChange> {
        if let Some((mark, range)) = self.highlight_at(&selection) {
            let range = range.clone();
            if let Some(color) = choice {
                return self.paint(range, prose, color);
            }
            let id = mark.id.clone();
            return self.edit_highlight(&id, None);
        }
        if selection.is_empty() {
            return None;
        }
        self.paint(selection, prose, choice.unwrap_or(pen))
    }

    pub fn place_highlight(&mut self, id: &str, range: Range<usize>, prose: &str) -> Option<HighlightChange> {
        let note = self.get(id).filter(|a| a.is_highlight())?.clone();
        if self.range(id).is_some() || prose.get(range.clone())?.trim().is_empty() {
            return None;
        }
        self.place(id, range.clone(), prose);
        Some(HighlightChange {
            before: vec![(note, None)],
            after: vec![(self.get(id)?.clone(), Some(range.clone()))],
            range,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlight_strokes_recolor_and_bridge_in_one_undo_step() {
        let mut notes = DocumentAnnotations::default();
        let prose = "Mara and Jo";
        let blue = HighlightColor::Blue;
        let gold = HighlightColor::Gold;
        notes.highlight(0..4, prose, gold, None).unwrap();
        notes.highlight(1..3, prose, blue, Some(blue)).unwrap();
        assert_eq!(notes.highlight_at(&(0..4)).unwrap().0.highlight_color(), blue);
        assert!(notes.highlight(1..3, prose, blue, Some(blue)).is_none());
        notes.highlight(9..11, prose, blue, None).unwrap();
        let bridge = notes.highlight(4..9, prose, blue, Some(blue)).unwrap();
        assert_eq!(notes.iter().count(), 1);
        assert!(notes.highlight_at(&(0..11)).is_some());
        assert!(bridge.replay(&mut notes, true));
        assert!(notes.highlight_at(&(0..4)).is_some());
        assert!(notes.highlight_at(&(9..11)).is_some());
        assert!(bridge.replay(&mut notes, false));
        assert!(notes.erase_highlight(6).is_some());
        assert!(notes.is_empty());
    }

    #[test]
    fn custom_ink_survives_save_and_reopen() {
        let mut notes = DocumentAnnotations::default();
        let color = HighlightColor::from_hex("#01aBCd").unwrap();
        assert_eq!(color.name(), "#01ABCD");
        notes.highlight(0..4, "Mara", color, None).unwrap();
        let (saved, errors) = DocumentAnnotations::parse(&notes.to_jsonl("Mara"));
        assert!(errors.is_empty());
        assert_eq!(saved.iter().next().unwrap().0.highlight_color(), color);
        for invalid in ["#123", "123456", "#+12345", "#12345Z", "#FFFFFFFF"] {
            assert_eq!(HighlightColor::from_hex(invalid), None);
        }
    }

    #[test]
    fn legacy_highlights_recolor_without_losing_their_identity_or_other_marks() {
        let mut notes = DocumentAnnotations::default();
        let prose = "Mára waited.";
        let id = notes.add(Annotation::new(Kind::ReaderHighlight, AUTHOR_HUMAN), Some(0..5), prose);
        let original = notes.get(&id).unwrap().clone();
        assert_eq!(original.highlight_color(), HighlightColor::Gold);
        let color = HighlightColor::Blue;
        let change = notes.highlight(1..1, prose, HighlightColor::Gold, Some(color)).unwrap();
        let comment = notes.add(Annotation::new(Kind::Comment, AUTHOR_HUMAN), Some(0..5), prose);
        let (mut saved, errors) = DocumentAnnotations::parse(&notes.to_jsonl(prose));
        assert!(errors.is_empty());
        saved.attach(prose);
        assert_eq!(saved.get(&id).unwrap().highlight_color(), color);
        assert!(change.replay(&mut saved, true));
        assert_eq!(saved.get(&id), Some(&original));
        assert!(change.replay(&mut saved, false));
        assert!(saved.get(&comment).is_some());
        let removal = saved.highlight(0..5, prose, color, None).unwrap();
        assert!(saved.get(&id).is_none());
        assert!(!change.replay(&mut saved, true));
        assert!(removal.replay(&mut saved, true));
        assert_eq!(saved.get(&id).unwrap().highlight_color(), color);
    }
}
