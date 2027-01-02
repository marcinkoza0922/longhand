//! A suggestion decision leaves a short-lived decoration over the actual prose.

use std::ops::Range;
use std::time::Duration;

use gpui_kit::component::input::TextDecoration;
use gpui_kit::*;
use longhand_core::annotation::{DocumentAnnotations, Kind, Status};

use super::super::ProseEditor;
use super::layer::suggestion_style;
use crate::arrival::fade_for;

pub(in crate::editor) const DURATION: Duration = Duration::from_millis(180);

/// Captured while the validated passage is still underlined.
pub(crate) struct SuggestionUnderline {
    id: String,
    range: Range<usize>,
    text: String,
    status: Status,
}

pub(in crate::editor) struct Dissolve {
    underline: SuggestionUnderline,
    opacity: f32,
    _task: Task<()>,
}

impl Dissolve {
    pub(super) fn still_decided(&self, annotations: &DocumentAnnotations) -> bool {
        self.underline.still_decided(annotations)
    }
}

impl SuggestionUnderline {
    fn still_decided(&self, annotations: &DocumentAnnotations) -> bool {
        annotations.get(&self.id).is_some_and(|a| a.status == self.status)
            && annotations.range(&self.id).as_ref() == Some(&self.range)
            && !overlaps_open_suggestion(annotations, &self.id, &self.range)
    }
}

fn overlaps_open_suggestion(notes: &DocumentAnnotations, id: &str, range: &Range<usize>) -> bool {
    notes.iter().any(|(a, span)| {
        a.id != id && a.kind == Kind::Suggestion && a.status.is_open()
            && span.is_some_and(|span| overlaps(span, range))
    })
}

fn overlaps(span: &Range<usize>, range: &Range<usize>) -> bool {
    !span.is_empty() && span.start < range.end && range.start < span.end
}

impl ProseEditor {
    fn has_overlapping_underline(&self, range: &Range<usize>) -> bool {
        (self.visibility.issues() && self.findings.open().any(|(_, span, _)| overlaps(span, range)))
            || (self.show_diagnostics() && self.diagnostics.diagnostics.iter().any(|d| overlaps(&d.range, range)))
    }

    pub(crate) fn suggestion_underline(&self, id: &str, accepted: bool, cx: &App) -> Option<SuggestionUnderline> {
        if cx.reduce_motion() || !self.visibility.annotation(&Kind::Suggestion) {
            return None;
        }
        let notes = &self.annotations.annotations;
        let (original, replacement) = notes.suggestion_edit(id, &self.text).ok()?;
        if original.is_empty() || overlaps_open_suggestion(notes, id, &original) || self.has_overlapping_underline(&original) {
            return None;
        }
        let quoted = self.text.get(original.clone())?;
        if !matches!(self.state.read(cx).range_location(&original), Some(gpui_base::input::RangeLocation::Visible(_))) {
            return None;
        }
        let (text, status) = if accepted { (replacement, Status::Applied) } else { (quoted.to_owned(), Status::Rejected) };
        (!text.is_empty()).then(|| SuggestionUnderline {
            id: id.to_owned(), range: original.start..original.start + text.len(), text, status,
        })
    }

    pub(crate) fn dissolve_suggestion(&mut self, underline: Option<SuggestionUnderline>, cx: &mut Context<Self>) {
        self.clear_suggestion_dissolve(cx);
        let Some(underline) = underline.filter(|mark| {
            !cx.reduce_motion() && self.visibility.annotation(&Kind::Suggestion)
                && mark.still_decided(self.annotations())
                && self.text.get(mark.range.clone()) == Some(mark.text.as_str())
                && !self.has_overlapping_underline(&mark.range)
        }) else { return };
        self.annotations.dissolve_layer.get_or_insert_with(|| {
            self.state.update(cx, |state, cx| state.create_decorations_collection(Vec::new(), cx))
        });
        let task = fade_for(DURATION, cx, |editor, factor, cx| {
            if factor == 0. || cx.reduce_motion() {
                editor.clear_suggestion_dissolve(cx);
            } else if let Some(dissolve) = &mut editor.annotations.dissolve {
                dissolve.opacity = factor;
                editor.paint_suggestion_dissolve(cx);
            }
        });
        self.annotations.dissolve = Some(Dissolve { underline, opacity: 1., _task: task });
        self.paint_suggestion_dissolve(cx);
    }

    fn paint_suggestion_dissolve(&self, cx: &mut App) {
        if let Some(layer) = &self.annotations.dissolve_layer
            && let Some(mark) = self.suggestion_dissolve_decoration(cx)
        {
            layer.set(vec![mark], cx);
        }
    }

    pub(in crate::editor) fn suggestion_dissolve_decoration(&self, cx: &App) -> Option<TextDecoration> {
        let dissolve = self.annotations.dissolve.as_ref()?;
        let style = suggestion_style(crate::theme::document::theme(cx), dissolve.opacity);
        Some(TextDecoration::new(dissolve.underline.range.clone(), style))
    }

    #[cfg(test)]
    pub(crate) fn dissolved_suggestion_range(&self) -> Option<&Range<usize>> {
        self.annotations.dissolve.as_ref().map(|dissolve| &dissolve.underline.range)
    }

    pub(in crate::editor) fn clear_suggestion_dissolve(&mut self, cx: &mut App) {
        if self.annotations.dissolve.take().is_some()
            && let Some(layer) = &self.annotations.dissolve_layer
        {
            layer.clear(cx);
        }
    }
}
