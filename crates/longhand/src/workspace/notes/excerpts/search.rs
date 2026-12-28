//! Show a saved field in the inspector without activating the address.

use super::*;
use longhand_core::search::{Field, WebField, WebPart};
use std::ops::Range;

pub(super) struct SourceDetail {
    pub(super) page: Page,
    label: String,
    pub(super) value: Entity<TextareaState>,
    other: Vec<(String, String)>,
}

impl SourceDetail {
    pub(super) fn render(&self) -> AnyElement {
        v_flex()
            .id("source-details")
            .debug_selector(|| "source-details".into())
            .p_3()
            .gap_2()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(div().font_semibold().child(self.label.clone()))
            .child(Textarea::new(&self.value).readonly(true).aria_label(self.label.clone()))
            .children(self.other.iter().map(|(label, value)| {
                v_flex().child(div().text_xs().child(label.clone())).child(value.clone())
            }))
            .into_any_element()
    }
}

impl Workspace {
    pub(in crate::workspace) fn reveal_web_match(
        &mut self,
        field: &WebField,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<()> {
        let (page, _) = self.bookmark_page(cx)?;
        let doc = self.open_search_doc(cx)?;
        let key = Field::Web(field.clone());
        let value = doc.text(&key)?;
        let query = self.search.panel.read(cx).compiled(cx).ok()??;
        if !key.matches(&query, value).contains(&range) {
            return None;
        }

        if let Some(id) = &field.excerpt_id {
            self.reveal_capture(id, window, cx);
            let detail = self.panels.excerpts.detail.as_mut()?;
            if detail.snapshot.id != *id {
                return None;
            }
            let target = match field.part {
                WebPart::Text => &detail.quote,
                WebPart::Address => &detail.address,
                WebPart::Author | WebPart::Publication | WebPart::Accessed => {
                    let source = &detail.snapshot.source;
                    let mut offset = 0;
                    for (part, text) in [
                        (WebPart::Author, &source.author),
                        (WebPart::Publication, &source.publication),
                        (WebPart::Accessed, &source.accessed),
                    ] {
                        if part == field.part {
                            break;
                        }
                        if let Some(text) = text {
                            offset += text.len() + " · ".len();
                        }
                    }
                    let input = cx.new(|cx| TextareaState::new(window, cx).rows(3).default_value(detail.attribution.clone()));
                    input.update(cx, |input, cx| input.set_selected_range(range.start + offset..range.end + offset, cx));
                    input.focus_handle(cx).focus(window, cx);
                    detail.matched = Some(input);
                    cx.notify();
                    return Some(());
                }
            };
            target.update(cx, |input, cx| input.set_selected_range(range, cx));
            target.focus_handle(cx).focus(window, cx);
        } else {
            let input = cx.new(|cx| TextareaState::new(window, cx).rows(4).default_value(value.to_owned()));
            input.update(cx, |input, cx| input.set_selected_range(range, cx));
            let other = doc.fields.iter().filter_map(|(candidate, text)| {
                let Field::Web(web) = candidate else { return None };
                (web.excerpt_id.is_none() && candidate != &key).then(|| (candidate.label(), text.clone()))
            }).collect();
            self.panels.excerpts.detail = None;
            self.panels.excerpts.source = Some(SourceDetail { page, label: key.label(), value: input.clone(), other });
            self.set_inspector_shown(true, window, cx);
            input.focus_handle(cx).focus(window, cx);
        }
        cx.notify();
        Some(())
    }

    pub(in crate::workspace) fn clear_source_match(&mut self, cx: &mut Context<Self>) {
        if self.panels.excerpts.source.take().is_some() {
            cx.notify();
        }
    }
}

impl Browser {
    pub(in crate::workspace) fn source_detail(&self) -> Option<AnyElement> {
        self.source.as_ref().map(SourceDetail::render)
    }

    pub(in crate::workspace) fn has_source_match(&self) -> bool {
        self.source.is_some()
    }
}
