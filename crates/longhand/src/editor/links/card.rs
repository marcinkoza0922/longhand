//! Rendering the consolidated hover card for entity links, including linked
//! field details, out-of-sync drift warnings with one-click update, and
//! manual link removal.

use std::ops::Range;

use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::entity::humanize;
use longhand_core::format::Edit;
use longhand_core::mentions::Mention;

use super::super::SceneEditor;
use super::Target;
use crate::codex::EntityCard;

impl SceneEditor {
    /// The card for a linked (possibly consolidated) or ambiguous name.
    pub(super) fn render_link_card(&self, target: &Target, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let links = self.links.as_ref()?;
        let card = self.card_frame("entity-card", cx);
        let (muted, link_color, radius, accent) = {
            let theme = cx.theme();
            (theme.muted_foreground, theme.link, theme.radius, theme.accent)
        };
        let card = match target {
            Target::Entity { id, range, mentions } => {
                let entity_card = links.links.cards.get(id).cloned();
                let (name, type_name, aliases, summary, time_note) = match &entity_card {
                    Some(c) => (
                        c.name.clone(),
                        c.type_name.clone(),
                        c.aliases.clone(),
                        c.summary.clone(),
                        c.time_note.clone(),
                    ),
                    None => (id.to_string(), String::new(), Vec::new(), String::new(), None),
                };
                let field_rows = self.render_field_link_rows(entity_card.as_ref(), mentions, cx);
                let id = id.clone();
                card.cursor_pointer()
                    .on_click(cx.listener(move |this, click, _, cx| this.open_from_card(id.clone(), click, cx)))
                    .child(
                        h_flex()
                            .gap_2()
                            .items_baseline()
                            .child(div().font_semibold().child(name))
                            .child(div().text_xs().text_color(muted).child(type_name)),
                    )
                    .children(time_note.map(|note| div().text_xs().text_color(link_color).child(note)))
                    .when(!aliases.is_empty(), |card| {
                        card.child(div().text_xs().text_color(muted).child(format!("Also {}", aliases.join(", "))))
                    })
                    .children(field_rows)
                    .when(!summary.is_empty(), |card| card.child(div().pt_1().line_height(relative(1.4)).child(summary)))
                    .child(div().pt_1().text_xs().text_color(muted).child(self.open_hint(window, cx)))
                    .children(self.render_link_override_footer(range, window, cx))
            }
            Target::Ambiguous { name, .. } => {
                let ambiguous = links.finder.ambiguous().get(*name)?;
                let candidates = ambiguous.entities.iter().enumerate().map(|(ix, id)| {
                    let info = links.links.cards.get(id);
                    let name = info.map_or_else(|| id.to_string(), |c| c.name.clone());
                    let type_name = info.map(|c| c.type_name.clone()).unwrap_or_default();
                    let id = id.clone();
                    h_flex()
                        .id(("entity-candidate", ix))
                        .debug_selector(move || format!("entity-candidate-{ix}"))
                        .gap_2()
                        .items_baseline()
                        .px_2()
                        .py_0p5()
                        .rounded(radius)
                        .cursor_pointer()
                        .hover(move |s| s.bg(accent))
                        .on_click(cx.listener(move |this, click, _, cx| this.open_from_card(id.clone(), click, cx)))
                        .child(div().font_medium().child(name))
                        .child(div().text_xs().text_color(muted).child(type_name))
                });
                card.child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(format!("“{}” is not linked: more than one entry uses it.", ambiguous.name)),
                )
                .children(candidates)
            }
            Target::Annotation { .. } | Target::Finding { .. } | Target::Diagnostic { .. } => return None,
        };
        Some(card.into_any_element())
    }

    /// Show linked-field context for manual field links (e.g. `Born · 10 April 1990`)
    /// and a drift warning + one-click Update button when the Codex field changed.
    fn render_field_link_rows(
        &self,
        entity_card: Option<&EntityCard>,
        mentions: &[Mention],
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let warning = theme.warning;
        let border = theme.border;
        let mut rows: Vec<AnyElement> = Vec::new();
        for (ix, m) in mentions.iter().enumerate() {
            if !m.manual {
                continue;
            }
            let Some(field_key) = m.field.as_deref() else { continue };
            let card_field = entity_card.and_then(|c| c.field(field_key, m.field_value.as_deref()));
            let label = card_field.map_or_else(|| humanize(field_key), |f| f.label.clone());
            let prose = self.text.get(m.range.clone()).unwrap_or_default();
            let drift = card_field.and_then(|f| f.suggested_update(prose));
            let value_text = card_field.map(|f| f.value.as_str()).unwrap_or("cleared");
            let mut block = v_flex().gap_0p5().child(
                h_flex()
                    .gap_1p5()
                    .items_baseline()
                    .text_xs()
                    .child(div().text_color(muted).child(format!("{label}:")))
                    .child(div().font_medium().child(value_text.to_owned())),
            );
            if let Some(update_to) = drift {
                let range = m.range.clone();
                let next = update_to.clone();
                block = block.child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .text_xs()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(div().flex_1().text_color(warning).child(format!("Codex now says “{update_to}”")))
                        .child(
                            Button::new(("field-link-update", ix))
                                .debug_selector(move || format!("field-link-update-{ix}"))
                                .xsmall()
                                .outline()
                                .label("Update")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.update_drifted_field_link(range.clone(), next.clone(), window, cx);
                                })),
                        ),
                );
            }
            rows.push(block.into_any_element());
        }
        (!rows.is_empty()).then(|| {
            v_flex()
                .mt_1()
                .pt_1()
                .gap_1()
                .border_t_1()
                .border_color(border)
                .children(rows)
                .into_any_element()
        })
    }

    fn update_drifted_field_link(
        &mut self,
        range: Range<usize>,
        replacement: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.text.get(range.clone()).is_none() {
            return;
        }
        let end = range.start + replacement.len();
        self.hide_card(cx);
        self.apply(Edit { range, text: replacement, selection: end..end }, window, cx);
    }
}
