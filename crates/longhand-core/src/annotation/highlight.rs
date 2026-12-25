//! Writer-owned highlights shared by drafting and Review mode.

use std::ops::Range;

use super::{AUTHOR_HUMAN, Annotation, Kind, SceneAnnotations};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HighlightColor {
    #[default]
    Gold,
    Green,
    Blue,
    Pink,
    Red,
    Rgb(u32),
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

/// Only the affected record, so undo cannot roll back unrelated annotations.
#[derive(Clone, Debug)]
pub struct HighlightChange {
    id: String,
    before: Option<Snapshot>,
    after: Option<Snapshot>,
}

impl HighlightChange {
    pub fn removed(&self) -> bool {
        self.after.is_none()
    }

    /// The source range affected by this change, including the former
    /// range when a highlight has been removed.
    pub fn range(&self) -> &Range<usize> {
        self.after
            .iter()
            .chain(&self.before)
            .find_map(|(_, r)| r.as_ref())
            .expect("one side is a placed highlight")
    }

    pub fn replay(&self, notes: &mut SceneAnnotations, undo: bool) -> bool {
        let (expected, target) = if undo {
            (&self.after, &self.before)
        } else {
            (&self.before, &self.after)
        };
        let current = notes.get(&self.id);
        if current != expected.as_ref().map(|(a, _)| a) {
            return false;
        }
        if let Some((mark, range)) = target {
            notes.restore_mark(mark, range);
        } else {
            notes.remove(&self.id);
        }
        true
    }
}

impl SceneAnnotations {
    /// A selection targets the exact mark. A caret targets the shortest
    /// highlight under it, so removal doesn't require selecting it again.
    pub fn highlight_at(&self, selection: &Range<usize>) -> Option<(&Annotation, &Range<usize>)> {
        self.iter()
            .filter(|(a, _)| a.is_highlight())
            .filter_map(|(a, r)| Some((a, r?)))
            .filter(|(_, r)| *r == selection || (selection.is_empty() && r.contains(&selection.start)))
            .min_by_key(|(_, r)| r.len())
    }

    /// Toggle with the last pen color, or choose a color to add or recolor.
    pub fn highlight(
        &mut self,
        selection: Range<usize>,
        prose: &str,
        pen: HighlightColor,
        choice: Option<HighlightColor>,
    ) -> Option<HighlightChange> {
        let existing = self.highlight_at(&selection);
        let before = existing.map(|(a, r)| (a.clone(), Some(r.clone())));
        let id = if let Some((a, _)) = &before {
            if let Some(color) = choice {
                if a.highlight_color() == color {
                    return None;
                }
                self.update(&a.id, |mark| mark.set_highlight_color(color));
            } else {
                self.remove(&a.id);
            }
            a.id.clone()
        } else {
            if prose.get(selection.clone())?.trim().is_empty() {
                return None;
            }
            let mut note = Annotation::new(Kind::ReaderHighlight, AUTHOR_HUMAN);
            note.set_highlight_color(choice.unwrap_or(pen));
            self.add(note, Some(selection), prose)
        };
        let after = self.get(&id).map(|a| (a.clone(), self.range(&id)));
        Some(HighlightChange { id, before, after })
    }

    pub fn place_highlight(&mut self, id: &str, range: Range<usize>, prose: &str) -> Option<HighlightChange> {
        let note = self.get(id).filter(|a| a.is_highlight())?.clone();
        if self.range(id).is_some() || prose.get(range.clone())?.trim().is_empty() {
            return None;
        }
        self.place(id, range.clone(), prose);
        Some(HighlightChange {
            id: id.to_owned(),
            before: Some((note, None)),
            after: Some((self.get(id)?.clone(), Some(range))),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_ink_survives_save_and_reopen() {
        let mut notes = SceneAnnotations::default();
        let color = HighlightColor::from_hex("#01aBCd").unwrap();
        assert_eq!(color.name(), "#01ABCD");
        notes.highlight(0..4, "Mara", color, None).unwrap();
        let (saved, errors) = SceneAnnotations::parse(&notes.to_jsonl("Mara"));
        assert!(errors.is_empty());
        assert_eq!(saved.iter().next().unwrap().0.highlight_color(), color);
        for invalid in ["#123", "123456", "#+12345", "#12345Z", "#FFFFFFFF"] {
            assert_eq!(HighlightColor::from_hex(invalid), None);
        }
    }

    #[test]
    fn legacy_highlights_recolor_without_losing_their_identity_or_other_marks() {
        let mut notes = SceneAnnotations::default();
        let prose = "Mára waited.";
        let id = notes.add(Annotation::new(Kind::ReaderHighlight, AUTHOR_HUMAN), Some(0..5), prose);
        let original = notes.get(&id).unwrap().clone();
        assert_eq!(original.highlight_color(), HighlightColor::Gold);
        let color = HighlightColor::Blue;
        let change = notes.highlight(1..1, prose, HighlightColor::Gold, Some(color)).unwrap();
        let comment = notes.add(Annotation::new(Kind::Comment, AUTHOR_HUMAN), Some(0..5), prose);
        let (mut saved, errors) = SceneAnnotations::parse(&notes.to_jsonl(prose));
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
