//! Rendering single and multi-value reference fields (Codex entries, scenes,
//! sections, threads, multi-select enums) on a Codex entity dossier.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{FieldDef, FieldKind};

use super::{EntitySheet, card};

impl EntitySheet {
    /// The name to show for a referenced id, and whether the entity exists.
    pub(super) fn ref_label(&self, id: &str) -> (SharedString, bool) {
        match Slug::new(id).ok().and_then(|slug| self.cards.get(&slug)) {
            Some(card) => (card.name.clone().into(), true),
            None => (format!("{id} (missing)").into(), false),
        }
    }

    pub(super) fn render_ref(&self, ix: usize, def: &FieldDef, cx: &mut Context<Self>) -> impl IntoElement {
        let ids = self.ref_ids(ix);
        let label_for = |id: &str| {
            if def.kind == FieldKind::Ref {
                return self.ref_label(id);
            }
            let label = self.fields.get(ix).and_then(|f| f.targets.iter().find(|(key, _)| key == id));
            match label {
                Some((_, name)) => (name.clone().into(), true),
                None => (format!("{id} (missing)").into(), false),
            }
        };
        let theme = cx.theme();
        let (danger, border, input_border, muted, muted_bg, page_bg, group_box) = (
            theme.danger,
            theme.border,
            theme.input,
            theme.muted_foreground,
            theme.muted,
            theme.background,
            theme.group_box,
        );
        let pick = cx.listener(move |this, _: &ClickEvent, window, cx| this.pick_ref(ix, window, cx));
        if def.multiple {
            let chips = ids.into_iter().enumerate().map(|(n, id)| {
                let (label, found) = label_for(&id);
                let open = id.clone();
                let remove = id.clone();
                h_flex()
                    .items_center()
                    .gap_0p5()
                    .pl_2()
                    .pr_0p5()
                    .rounded(px(4.))
                    .bg(muted_bg)
                    .border_1()
                    .border_color(border)
                    .when(def.kind == FieldKind::Enum, |chip| {
                        chip.child(div().text_size(card::text_sm(cx)).when(!found, |d| d.text_color(danger)).child(label.clone()))
                    })
                    .when(def.kind != FieldKind::Enum, |chip| {
                        chip.child(
                            Button::new(SharedString::from(format!("ref-{ix}-open-{n}")))
                                .ghost()
                                .xsmall()
                                .h_auto()
                                .text_size(card::text_xs(cx))
                                .label(label)
                                .when(!found, |this| this.text_color(danger))
                                .tooltip("Open")
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open_ref(ix, &open, cx))),
                        )
                    })
                    .child(
                        Button::new(SharedString::from(format!("ref-{ix}-remove-{n}")))
                            .ghost()
                            .xsmall()
                            .tab_stop(false)
                            .icon(IconName::Close)
                            .tooltip("Remove")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.remove_ref(ix, &remove, cx))),
                    )
            });
            h_flex().min_h(px(28.)).flex_wrap().items_center().gap_1p5().children(chips).child(
                Button::new(SharedString::from(format!("ref-{ix}-add")))
                    .outline()
                    .xsmall()
                    .icon(IconName::Plus)
                    .label("Add…")
                    .text_color(muted)
                    .tooltip("Choose a value to add")
                    .on_click(pick),
            )
        } else {
            let current = ids.into_iter().next();
            let is_none = current.is_none();
            let (label, found) = match &current {
                Some(id) => label_for(id),
                None => ("None".into(), true),
            };
            let picker_box = h_flex()
                .flex_1()
                .min_w_0()
                .min_h(card::zpx(28., cx))
                .rounded(px(4.))
                .border_1()
                .border_color(if is_none { border.opacity(0.8) } else { input_border })
                .bg(if is_none { group_box } else { page_bg })
                .hover(move |s| s.border_color(input_border).bg(page_bg))
                .items_center()
                .child(
                    Button::new(SharedString::from(format!("ref-{ix}")))
                        .ghost()
                        .small()
                        .h_auto()
                        .w_full()
                        .px_2()
                        .py_1()
                        .tooltip("Choose…")
                        .on_click(pick)
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(card::text_sm(cx))
                                        .truncate()
                                        .when(is_none, |d| d.text_color(muted).opacity(0.8))
                                        .when(!found, |d| d.text_color(danger))
                                        .child(label),
                                )
                                .child(Icon::new(IconName::ChevronDown).xsmall().text_color(muted)),
                        ),
                );
            h_flex()
                .w_full()
                .items_center()
                .gap_1()
                .child(picker_box)
                .children(current.map(|id| {
                    Button::new(SharedString::from(format!("ref-{ix}-open")))
                        .outline()
                        .small()
                        .tab_stop(false)
                        .icon(IconName::ExternalLink)
                        .text_color(muted)
                        .tooltip("Open")
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open_ref(ix, &id, cx)))
                }))
        }
    }
}
