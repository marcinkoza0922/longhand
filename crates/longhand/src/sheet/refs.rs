//! Single-value reference dropdowns and multi-value reference chips on a
//! Codex entity dossier (Codex entries, scenes, sections, threads, and
//! multi-select enums).

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{FieldDef, FieldKind};

use super::{Control, EntitySheet, EntitySheetEvent, card};
use crate::choice_select::{ChoiceDelegate, ChoiceItem, ChoiceValue};
use crate::create::Create;

impl EntitySheet {
    /// The name to show for a referenced id, and whether the entity exists.
    pub(super) fn ref_label(&self, id: &str) -> (SharedString, bool) {
        match Slug::new(id).ok().and_then(|slug| self.cards.get(&slug)) {
            Some(card) => (card.name.clone().into(), true),
            None => (format!("{id} (missing)").into(), false),
        }
    }

    pub(super) fn build_ref_delegate(
        &self,
        def: &FieldDef,
        targets: &[(String, String)],
        current: Option<&str>,
    ) -> ChoiceDelegate<String> {
        let mut items = Vec::new();
        let create_label = if def.kind == FieldKind::Ref {
            items.push(ChoiceItem::none("None", Some("No reference".into())));
            let mut cards: Vec<_> = self
                .cards
                .values()
                .filter(|card| def.to.as_ref().is_none_or(|to| card.matches_type(to)))
                .filter(|card| card.id != self.meta.id)
                .collect();
            cards.sort_by_key(|card| card.name.to_lowercase());
            for card in cards {
                items.push(ChoiceItem::item(
                    card.name.clone(),
                    Some(card.type_name.clone().into()),
                    card.id.to_string(),
                ));
            }
            if let Some(id) = current
                && !items.iter().any(|item| item.value == ChoiceValue::Item(id.to_owned()))
            {
                items.push(ChoiceItem::item(format!("{id} (missing)"), None, id.to_owned()));
            }
            let (_, create) = self.cards.types.new_entry(def.to.as_ref().map(Slug::as_str));
            Some(create.into())
        } else {
            items.push(ChoiceItem::none("None", None));
            for (id, label) in targets {
                let detail = (id != label).then(|| SharedString::from(id.clone()));
                items.push(ChoiceItem::item(label.clone(), detail, id.clone()));
            }
            if let Some(id) = current
                && !items.iter().any(|item| item.value == ChoiceValue::Item(id.to_owned()))
            {
                items.push(ChoiceItem::item(format!("{id} (missing)"), None, id.to_owned()));
            }
            (def.kind == FieldKind::Thread).then(|| "New thread".into())
        };
        ChoiceDelegate::new(items, create_label)
    }

    pub(super) fn build_ref_select(
        &self,
        ix: usize,
        def: &FieldDef,
        targets: &[(String, String)],
        current: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Entity<SelectState<ChoiceDelegate<String>>>, Subscription) {
        let delegate = self.build_ref_delegate(def, targets, current);
        let initial = match current {
            Some(id) => ChoiceValue::Item(id.to_owned()),
            None => ChoiceValue::None,
        };
        let select = cx.new(|cx| {
            let mut state = SelectState::new(delegate, None, window, cx).searchable(true);
            state.set_selected_value(&initial, window, cx);
            state
        });
        let subscription = cx.subscribe_in(
            &select,
            window,
            move |this, _, event: &SelectEvent<ChoiceDelegate<String>>, window, cx| {
                this.on_ref_select(ix, event, window, cx);
            },
        );
        (select, subscription)
    }

    fn on_ref_select(
        &mut self,
        ix: usize,
        event: &SelectEvent<ChoiceDelegate<String>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SelectEvent::Confirm(Some(choice)) = event else { return };
        match choice.clone() {
            ChoiceValue::None => self.put_ref(ix, None, false, cx),
            ChoiceValue::Item(id) => self.put_ref(ix, Some(id), false, cx),
            ChoiceValue::Create(name) => {
                let Some(def) = self.fields.get(ix).map(|f| f.def.clone()) else { return };
                self.sync_ref_select(ix, true, window, cx);
                let what = if def.kind == FieldKind::Thread {
                    crate::create::What::Thread
                } else {
                    self.cards.types.new_entry(def.to.as_ref().map(Slug::as_str)).0
                };
                let this = cx.entity().downgrade();
                cx.emit(EntitySheetEvent::Create(Create::new(what, name, move |id, _, cx| {
                    this.update(cx, |sheet, cx| {
                        sheet.put_ref(ix, Some(id.to_string()), false, cx);
                        sheet.refs_dirty = true;
                    })
                    .ok(); // closed since
                })));
            }
        }
    }

    pub(super) fn sync_ref_select(&mut self, ix: usize, force: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((select, def, targets)) = self.fields.get(ix).and_then(|f| match &f.control {
            Control::RefSelect(select) => Some((select.clone(), f.def.clone(), f.targets.clone())),
            Control::Line(_) | Control::Long(_) | Control::Choice(_) | Control::Bool | Control::List(_) | Control::Ref => {
                None
            }
        }) else {
            return;
        };
        if !force && select.read(cx).is_open() {
            return;
        }
        let current = self.ref_ids(ix).into_iter().next();
        let delegate = self.build_ref_delegate(&def, &targets, current.as_deref());
        let target = match current {
            Some(id) => ChoiceValue::Item(id),
            None => ChoiceValue::None,
        };
        select.update(cx, |state, cx| {
            state.set_items(delegate, window, cx);
            if state.selected_value() != Some(&target) {
                state.set_selected_value(&target, window, cx);
            }
        });
    }

    pub(super) fn refresh_ref_selects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for ix in 0..self.fields.len() {
            self.sync_ref_select(ix, false, window, cx);
        }
    }

    pub(super) fn render_ref_select(
        &self,
        ix: usize,
        select: &Entity<SelectState<ChoiceDelegate<String>>>,
        def: &FieldDef,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let current = self.ref_ids(ix).into_iter().next();
        let is_none = current.is_none();
        let found = current.as_deref().is_none_or(|id| {
            if def.kind == FieldKind::Ref {
                self.ref_label(id).1
            } else {
                self.fields.get(ix).is_some_and(|f| f.targets.iter().any(|(key, _)| key == id))
            }
        });
        let theme = cx.theme();
        let (danger, border, input_border, muted, page_bg, ring) = (
            theme.danger,
            theme.border,
            theme.input,
            theme.muted_foreground,
            theme.background,
            theme.ring,
        );
        let search_placeholder = match def.kind {
            FieldKind::Ref | FieldKind::Thread => "Search or type a new name…",
            FieldKind::Scene
            | FieldKind::Section
            | FieldKind::Enum
            | FieldKind::List
            | FieldKind::Text
            | FieldKind::Longtext
            | FieldKind::Number
            | FieldKind::Quantity
            | FieldKind::Date
            | FieldKind::Time
            | FieldKind::Bool
            | FieldKind::Facts
            | FieldKind::Knowledge
            | FieldKind::Appearance
            | FieldKind::AppearanceTable
            | FieldKind::Lexicon
            | FieldKind::Travel => "Search…",
        };
        let box_el = div()
            .flex_1()
            .min_w_0()
            .rounded(px(4.))
            .border_1()
            .border_color(if is_none { border.opacity(0.85) } else { input_border })
            .bg(page_bg)
            .hover(move |s| s.border_color(input_border))
            .focus(move |s| s.border_color(ring))
            .debug_selector(move || format!("ref-{ix}"))
            .child(
                Select::new(select)
                    .small()
                    .h_auto()
                    .min_h(card::zpx(28., cx))
                    .appearance(false)
                    .px_2()
                    .menu_width(px(240.))
                    .text_size(card::text_sm(cx))
                    .accessibility_label(def.label())
                    .search_placeholder(search_placeholder)
                    .when(is_none, |s| s.text_color(muted))
                    .when(!found, |s| s.text_color(danger)),
            );
        h_flex()
            .w_full()
            .items_center()
            .gap_1()
            .child(box_el)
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
            .into_any_element()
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
        let (danger, border, muted, muted_bg) = (theme.danger, theme.border, theme.muted_foreground, theme.muted);
        let pick = cx.listener(move |this, _: &ClickEvent, window, cx| this.pick_ref(ix, window, cx));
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
    }
}
