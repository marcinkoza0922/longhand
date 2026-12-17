//! Drawing an entity sheet: the header, the fields (references as chips),
//! the fields its type doesn't define, and the prose under them.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{FieldDef, FieldKind};

use super::{
    CONTEXT, Control, EntitySheet, EntitySheetEvent, FIELDS_CONTEXT, Field, form_row, provenance_badge, tab_moves_focus,
};
use crate::date_panel;

impl EntitySheet {
    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let type_name = match &self.ty {
            Some(ty) => ty.name.clone(),
            None => format!("{} (type not found)", self.note.as_deref().unwrap_or(self.meta.kind.as_str())),
        };
        let group = self.group.as_ref().map(|group| {
            div()
                .debug_selector(|| "sheet-group".into())
                .w(px(150.))
                .child(Select::new(group).xsmall().menu_width(px(180.)))
        });
        if self.note.is_some() {
            let what = match &self.ty {
                Some(_) => format!("Note · {type_name} fields"),
                None => format!("Note · {type_name}"),
            };
            return v_flex()
                .gap_1()
                .child(div().py_1().truncate().text_2xl().font_semibold().child(self.meta.name.clone()))
                .child(
                    h_flex()
                        .gap_2()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(div().debug_selector(|| "sheet-note".into()).child(what))
                        .children(group),
                );
        }
        let badge = provenance_badge(self.meta.provenance, cx);
        let stale = (!self.stale.is_empty()).then(|| {
            let scenes: Vec<String> = (self.stale.iter())
                .map(|s| if s.missing { format!("{} (deleted)", s.title) } else { s.title.clone() })
                .collect();
            let id = self.meta.id.clone();
            h_flex()
                .debug_selector(|| "sheet-stale".into())
                .gap_2()
                .text_xs()
                .text_color(theme.warning)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(format!("● Scenes changed since this was written: {}", scenes.join(", "))),
                )
                .child(
                    Button::new("sheet-mark-up-to-date")
                        .outline()
                        .xsmall()
                        .label("Mark up to date")
                        .tooltip("It has been checked against these scenes")
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(EntitySheetEvent::MarkUpToDate(id.clone())))),
                )
        });
        v_flex()
            .gap_1()
            .child(Input::new(&self.name).appearance(false).large().px_0().text_2xl().font_semibold())
            .child(
                h_flex()
                    .gap_2()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(div().text_color(theme.foreground).child(type_name))
                    .children(group)
                    .child(self.meta.id.to_string())
                    .child(badge),
            )
            .children(stale)
    }

    fn render_field(&self, ix: usize, field: &Field, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, danger) = (theme.muted_foreground, theme.danger);
        let control = match &field.control {
            Control::Line(input) if field.def.kind == FieldKind::Date => {
                let choose = cx.listener(move |_, _, _, cx| cx.emit(EntitySheetEvent::ChooseDate(ix)));
                let button = SharedString::from(format!("sheet-choose-{}", field.def.key));
                date_panel::field(input, field.def.label(), button, choose).into_any_element()
            }
            Control::Line(input) => Input::new(input).small().into_any_element(),
            Control::Long(input) => Textarea::new(input).small().into_any_element(),
            Control::Choice(select) => {
                div().w(px(220.)).child(Select::new(select).small().menu_width(px(220.))).into_any_element()
            }
            Control::Ref => self.render_ref(ix, &field.def, cx).into_any_element(),
        };
        form_row(field.def.label(), cx).child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_0p5()
                .child(control)
                .children(self.date_shown(field, cx).map(|shown| match shown {
                    Ok(date) => div().text_xs().child(date),
                    Err(why) => div().text_xs().text_color(danger).child(why),
                }))
                .children(field.error.clone().map(|e| div().text_xs().text_color(danger).child(e)))
                .when(!field.def.help.is_empty(), |this| {
                    this.child(div().text_xs().text_color(muted).child(field.def.help.clone()))
                }),
        )
    }

    /// The name to show for a referenced id, and whether the entity exists.
    pub(super) fn ref_label(&self, id: &str) -> (SharedString, bool) {
        match Slug::new(id).ok().and_then(|slug| self.cards.get(&slug)) {
            Some(card) => (card.name.clone().into(), true),
            None => (format!("{id} (missing)").into(), false),
        }
    }

    fn render_ref(&self, ix: usize, def: &FieldDef, cx: &mut Context<Self>) -> impl IntoElement {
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
        let (danger, border) = (theme.danger, theme.border);
        let pick = cx.listener(move |this, _: &ClickEvent, window, cx| this.pick_ref(ix, window, cx));
        if def.multiple {
            let chips = ids.into_iter().enumerate().map(|(n, id)| {
                let (label, found) = label_for(&id);
                let open = id.clone();
                let remove = id.clone();
                h_flex()
                    .gap_0p5()
                    .pl_1()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(border)
                    .when(def.kind == FieldKind::Enum, |chip| {
                        chip.child(div().text_sm().when(!found, |d| d.text_color(danger)).child(label.clone()))
                    })
                    .when(def.kind != FieldKind::Enum, |chip| {
                        chip.child(
                            Button::new(SharedString::from(format!("ref-{ix}-open-{n}")))
                                .ghost()
                                .xsmall()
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
                            .icon(IconName::Close)
                            .tooltip("Remove")
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.remove_ref(ix, &remove, cx))),
                    )
            });
            h_flex().flex_wrap().gap_1().children(chips).child(
                Button::new(SharedString::from(format!("ref-{ix}-add")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .label("Add…")
                    .tooltip("Choose a value to add")
                    .on_click(pick),
            )
        } else {
            let current = ids.into_iter().next();
            let (label, found) = match &current {
                Some(id) => label_for(id),
                None => ("None".into(), true),
            };
            h_flex()
                .gap_1()
                .child(
                    Button::new(SharedString::from(format!("ref-{ix}")))
                        .outline()
                        .small()
                        .label(label)
                        .when(!found, |this| this.text_color(danger))
                        .tooltip("Choose…")
                        .on_click(pick),
                )
                .children(current.map(|id| {
                    Button::new(SharedString::from(format!("ref-{ix}-open")))
                        .ghost()
                        .xsmall()
                        .icon(IconName::ExternalLink)
                        .tooltip("Open")
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open_ref(ix, &id, cx)))
                }))
        }
    }

    fn render_others(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let note = if self.ty.is_some() {
            "Not part of the type; kept as they are."
        } else {
            "There is no such type; fields are kept as they are."
        };
        v_flex()
            .gap_1()
            .pt_2()
            .child(
                h_flex()
                    .gap_2()
                    .text_xs()
                    .child(div().text_color(cx.theme().foreground).font_semibold().child("Other fields"))
                    .child(div().text_color(muted).child(note)),
            )
            .children(self.others.iter().map(|(label, text)| {
                form_row(label.clone(), cx).child(div().flex_1().min_w_0().py_0p5().text_sm().child(text.clone()))
            }))
    }
}

impl Render for EntitySheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.group_changed)
            && let Some(select) = &self.group
        {
            let value = self.meta.group.clone();
            select.update(cx, |select, cx| select.set_selected_value(&value, window, cx));
        }
        let width = crate::editor::prose_column_width(self.body.read(cx).focus_mode(), window, cx);
        let this = cx.entity().downgrade();
        let desk_side = |id| {
            let this = this.clone();
            crate::page::desk_side(id, move |window, cx| {
                this.update(cx, |this, cx| this.focus(window, cx)).ok(); // gone with its window
            })
        };
        let rows: Vec<_> =
            self.fields.iter().enumerate().map(|(ix, field)| self.render_field(ix, field, cx).into_any_element()).collect();
        let column = v_flex()
            .w_full()
            .max_w(width)
            .px_6()
            .gap_2()
            .children(rows)
            .when(!self.others.is_empty(), |this| this.child(self.render_others(cx)));
        let header = div()
            .flex()
            .debug_selector(|| "entity-sheet-header".into())
            .flex_none()
            .justify_center()
            .key_context(FIELDS_CONTEXT)
            .child(desk_side("header-desk-left"))
            .child(div().w_full().max_w(width).px_6().pt_4().pb_2().child(self.render_header(cx)))
            .child(desk_side("header-desk-right"));
        // As tall as the fields, at most 40% of the sheet, so the prose
        // always has room; the fields scroll inside it. (The scrollbar
        // wrapper takes this element's height, which would otherwise be
        // 100%.)
        let fields = div()
            .id("entity-sheet-fields")
            .key_context(FIELDS_CONTEXT)
            .flex_none()
            .h_auto()
            .max_h(relative(0.4))
            .pb_3()
            .flex()
            .justify_center()
            .child(desk_side("fields-desk-left"))
            .child(column)
            .child(desk_side("fields-desk-right"));
        let show_form = !self.body.read(cx).focus_mode() || self.form_open;
        v_flex()
            .size_full()
            .relative()
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::on_focus_fields))
            .on_action(cx.listener(Self::on_focus_prose))
            .child(crate::page::backdrop(width, cx))
            .when(show_form, |this| {
                this.child(tab_moves_focus(header))
                    .child(tab_moves_focus(fields).overflow_y_scrollbar())
                    .child(crate::page::rule(width, cx))
            })
            .child(div().flex_1().min_h_0().child(self.body.clone()))
    }
}
