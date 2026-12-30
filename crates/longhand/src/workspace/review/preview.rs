//! Resolve the selected Issues location against its current document.
use super::*;
use crate::story::issues_view::{Preview, Row};
use crate::workspace::Doc;
use longhand_core::review::{Availability, Document, Location, ReviewKey};
use longhand_core::story::stale::prose_hash;

impl Workspace {
    pub(super) fn preview_source(&self, row: &Row, loc: &Location, cx: &App) -> Option<Preview> {
        self.current_preview(row, loc, cx).or_else(|| {
            Some(Preview {
                text: loc.excerpt.clone(),
                range: None,
                recorded: true,
            })
        })
    }

    fn current_preview(&self, row: &Row, loc: &Location, cx: &App) -> Option<Preview> {
        if loc.availability != Availability::Current {
            return None;
        }
        let mut range = loc.range.clone();
        let text = match &loc.document {
            Document::Scene(id) => {
                let editor = self
                    .panes()
                    .filter_map(|pane| pane.open.as_ref())
                    .find_map(|open| open.editor_for_scene(id, cx));
                let text = if let Some(editor) = editor {
                    let editor = editor.read(cx);
                    if let ReviewKey::Scene(_, note) = &row.summary.key {
                        range = Some(editor.annotations().range(note)?);
                    }
                    editor.text(cx)
                } else {
                    self.project.scene(id)?.prose().to_owned()
                };
                if let ReviewKey::Issue(issue) = &row.summary.key {
                    let placed = self.project.finding(issue)?;
                    let passage = placed
                        .passages()
                        .find(|(p, _)| Some(&p.id) == loc.id.as_ref())?
                        .0;
                    range = Some(passage.locate(&text)?);
                }
                text
            }
            Document::Entry(id) => {
                let entry = self.project.entity(id)?;
                let sheet = self.panes().find_map(|pane| {
                    let Doc::Entity(sheet) = &pane.open.as_ref()?.doc else {
                        return None;
                    };
                    let sheet = sheet.read(cx);
                    (sheet.id() == id).then_some(sheet)
                });
                let meta = sheet.map_or_else(|| entry.meta().clone(), |s| s.meta(cx));
                if let Some(field) = &loc.field {
                    let value = meta.field(field)?;
                    if range.is_none() && serde_json::from_str::<serde_json::Value>(&loc.excerpt).ok().as_ref() != Some(&value) {
                        return None;
                    }
                    value
                        .as_str()
                        .map_or_else(|| value.to_string(), str::to_owned)
                } else {
                    let mut text = sheet.map_or_else(|| entry.prose().to_owned(), |s| s.prose(cx));
                    if range.is_none() {
                        for field in self.project.entity_type_effective_fields(&meta.kind) {
                            if let Some(value) = meta.field(&field.key) {
                                let value = value
                                    .as_str()
                                    .map_or_else(|| value.to_string(), str::to_owned);
                                text.push_str(&format!("\n{} · {value}", field.label()));
                            }
                        }
                    }
                    text
                }
            }
        };
        if let ReviewKey::Language { revision, .. } = &row.summary.key {
            if &prose_hash(&text) != revision {
                return None;
            }
        } else if matches!(loc.document, Document::Entry(_)) && range.is_some() {
            let anchor = if let ReviewKey::Issue(id) = &row.summary.key {
                self.project
                    .finding(id)?
                    .finding()
                    .entries
                    .iter()
                    .find(|e| Some(&e.id) == loc.id.as_ref())?
                    .anchor
                    .as_ref()?
            } else {
                row.note.as_ref()?.anchor.as_ref()?
            };
            range = Some(anchor.locate(&text)?);
        }
        if let Some(match_range) = &range {
            let quote = text.get(match_range.clone())?;
            if matches!(
                row.summary.key,
                ReviewKey::Issue(_) | ReviewKey::Language { .. }
            ) && quote != loc.excerpt
            {
                return None;
            }
        }
        let mut preview = Preview { text, range, recorded: false };
        if matches!(loc.document, Document::Scene(_)) {
            hide_markers(&mut preview);
        }
        Some(preview)
    }
}

/// Validate and locate against the original source first. Only the copy
/// shown in Issues uses display offsets, including for repeated phrases.
fn hide_markers(preview: &mut Preview) {
    use longhand_core::markdown::{ConcealKind, concealed};
    let mut text = String::new();
    let mut copied = 0;
    let mut range = preview.range.clone();
    for marker in concealed(&preview.text) {
        if !matches!(marker.kind, ConcealKind::Marker | ConcealKind::Quote) {
            continue;
        }
        let hidden = marker.range;
        text.push_str(preview.text.get(copied..hidden.start).unwrap_or_default());
        if let (Some(original), Some(shown)) = (&preview.range, &mut range) {
            let removed = |at: usize| at.saturating_sub(hidden.start).min(hidden.len());
            shown.start -= removed(original.start);
            shown.end -= removed(original.end);
        }
        copied = hidden.end;
    }
    if copied > 0 {
        text.push_str(preview.text.get(copied..).unwrap_or_default());
        preview.text = text;
        preview.range = range;
    }
}

#[cfg(test)]
mod tests {
    use super::{Preview, hide_markers};

    #[test]
    fn preview_highlights_the_same_occurrence_across_formatting() {
        let text = "*café*\n\n[E. V.]{.smallcaps} **café**.".to_owned();
        let start = text.rfind("café").unwrap();
        let mut preview = Preview { text, range: Some(start..start + "café".len()), recorded: false };
        hide_markers(&mut preview);
        assert_eq!(preview.text, "café\n\nE. V. café.");
        let range = preview.range.unwrap();
        assert_eq!(range.start, preview.text.rfind("café").unwrap());
        assert_eq!(&preview.text[range], "café");
    }
}
