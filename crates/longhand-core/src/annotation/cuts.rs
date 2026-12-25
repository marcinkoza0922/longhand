//! Passages and versions kept with a scene, outside the draft. A passage
//! has a standalone Markdown copy and the exact inverse of its deletion.

use std::ops::Range;

use super::{AUTHOR_HUMAN, Anchor, Annotation, Kind, Line, SceneAnnotations};
use crate::format::{Edit, prose};

impl Annotation {
    /// Save the selected passage and plan the matching edit. Save the
    /// annotation at the start of the edit *before* removing the passage.
    pub fn cut(text: &str, selection: Range<usize>) -> Option<(Self, Edit)> {
        if text.get(selection.clone())?.trim().is_empty() {
            return None;
        }
        let mut cut = Self::new(Kind::Cut, AUTHOR_HUMAN);
        cut.body = prose::fragment(text, selection.clone());
        let edit = prose::replace(text, selection, "", None);
        let removed = text.get(edit.range.clone())?;
        if removed == edit.text || cut.body.trim().is_empty() {
            return None;
        }
        cut.original = Some(removed.to_owned());
        cut.replacement = Some(edit.text.clone());
        Some((cut, edit))
    }

    pub fn version(name: &str, text: String) -> Self {
        let mut version = Self::new(Kind::SceneVersion, AUTHOR_HUMAN);
        version.body = name.to_owned();
        version.original = Some(text);
        version
    }

    /// Text for copying, including balanced emphasis even if a selection
    /// began inside a styled run.
    pub fn cut_text(&self) -> Option<&str> {
        match self.kind {
            Kind::Cut => Some(&self.body),
            Kind::SceneVersion => self.original.as_deref(),
            Kind::Comment
            | Kind::Suggestion
            | Kind::Link
            | Kind::NoLink
            | Kind::Revision
            | Kind::NextTime
            | Kind::ReaderHighlight
            | Kind::Todo
            | Kind::Provisional
            | Kind::Other(_) => None,
        }
    }
}

/// The locations of annotations on one side of a cut or restore step.
/// Never roll back an edit to the comment itself or revive a deleted one.
#[derive(Default)]
pub struct Places(Vec<Place>);

struct Place {
    id: String,
    anchor: Option<Anchor>,
    range: Option<Range<usize>>,
}

impl SceneAnnotations {
    /// A version replaces prose alone. For a cut require a live point
    /// and the exact Markdown left by the deletion. Never guess a place.
    pub fn restore_cut(&self, id: &str, text: &str) -> Result<Edit, &'static str> {
        let cut = self.get(id).filter(|c| c.is_cut()).ok_or("The cut is gone.")?;
        let original = cut.original.as_ref().ok_or("The original text is missing.")?;
        if cut.kind == Kind::SceneVersion {
            if text == original {
                return Err("This version matches the draft.");
            }
            let at = original.floor_char_boundary(self.range(id).map_or(0, |place| place.start));
            return Ok(Edit { range: 0..text.len(), text: original.clone(), selection: at..at });
        }
        let lost = "The cut lost its place. Copy the passage and paste it where it belongs.";
        let at = self.range(id).ok_or(lost)?.start;
        let left = cut.replacement.as_deref().ok_or(lost)?;
        let after = text.get(at..).ok_or(lost)?;
        if !after.starts_with(left) {
            return Err("The formatting here changed. Copy and paste the passage instead.");
        }
        let end = at + original.len();
        Ok(Edit { range: at..at + left.len(), text: original.clone(), selection: end..end })
    }

    /// Put a previously removed annotation back with its original id and place.
    pub fn restore_entry(&mut self, annotation: Annotation, range: Option<Range<usize>>) {
        if self.items.iter().any(|a| a.id == annotation.id) {
            return;
        }
        self.lines.push(Line::Parsed(self.items.len()));
        self.items.push(annotation);
        self.ranges.push(range);
    }

    pub fn places(&self) -> Places {
        Places(
            self.iter()
                .filter(|(a, _)| !a.is_revision() && !a.is_reply())
                .map(|(a, range)| Place { id: a.id.clone(), anchor: a.anchor.clone(), range: range.cloned() })
                .collect(),
        )
    }

    /// Undo and redo supply the same text the locations were captured in.
    pub fn restore_places(&mut self, places: &Places, text: &str) {
        for place in &places.0 {
            if let Some((item, slot)) = self.index(&place.id).and_then(|ix| self.at_mut(ix)) {
                item.anchor.clone_from(&place.anchor);
                *slot = place.range.clone().filter(|r| text.get(r.clone()).is_some());
            }
        }
    }

    /// Reattach comments after restoring a version. On inserting a passage,
    /// only recover orphans whose missing quote is back in that passage.
    /// Revision marks have their own handling for the replacement.
    pub fn restored_prose(&mut self, text: &str, passage: Option<Range<usize>>) {
        for (note, slot) in self.items.iter().zip(&mut self.ranges) {
            if note.is_revision() || note.is_reply() {
                continue;
            }
            let Some(anchor) = &note.anchor else { continue };
            match &passage {
                None => *slot = anchor.locate(text),
                Some(inserted) if slot.is_none() => {
                    *slot = anchor.locate(text).filter(|r| {
                        inserted.start <= r.start
                            && r.end <= inserted.end
                            && text.get(r.clone()) == Some(anchor.quote.as_str())
                    });
                }
                Some(_) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_after_reload_reverses_the_formatted_edit() {
        for (text, selected) in [
            ("A *quiet* day.", "quiet"),
            ("A *cold grey* day.", "grey* day"),
            ("A *cold grey* day.", "cold "),
            ("Yes. Yes. No.", "Yes. "),
            ("First.\n\n**Été**.\n\nEnd.", "**Été**.\n\n"),
            ("One scene.", "One scene."),
        ] {
            let at = text.find(selected).unwrap();
            let (cut, edit) = Annotation::cut(text, at..at + selected.len()).unwrap();
            let mut notes = SceneAnnotations::default();
            let point = edit.range.start;
            let id = notes.add(cut, Some(point..point), text);
            let after = edit.apply(text);
            notes.apply_edit(edit.range, edit.text.len());
            let (mut loaded, bad) = SceneAnnotations::parse(&notes.to_jsonl(&after));
            assert!(bad.is_empty());
            loaded.attach(&after);
            assert_eq!(loaded.restore_cut(&id, &after).unwrap().apply(&after), text);
        }
    }

    #[test]
    fn an_orphan_has_a_copy_but_no_automatic_restore() {
        let (cut, _) = Annotation::cut("The *red* door.", 5..8).unwrap();
        let mut notes = SceneAnnotations::default();
        let id = notes.add(cut, Some(4..4), "The *red* door.");
        notes.attach("Somewhere else");
        assert!(notes.restore_cut(&id, "Somewhere else").is_err());
        assert_eq!(notes.get(&id).unwrap().cut_text(), Some("*red*"));
    }
}
