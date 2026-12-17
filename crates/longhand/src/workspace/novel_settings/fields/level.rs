//! Right-pane editors for individual Project levels, Scene and orphaned
//! targets from removed levels.

use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::levels::MAX_LEVELS;
use longhand_core::structure::schema::LevelChange;
use longhand_core::{Project, Slug};

use super::project::FULL;
use super::{Page, preview};
use crate::keys;
use crate::sheet::form_row;

impl Page {
    pub(super) fn render_level_detail(&self, id: &Slug, p: &Project, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let levels = p.levels();
        let Some((ix, level)) = levels.iter().enumerate().find(|(_, l)| &l.id == id) else {
            return self.render_project_root(p, cx);
        };
        let lowest = levels.is_lowest(id);
        let only = levels.count() == 1;
        let full = levels.count() >= MAX_LEVELS;
        let series = levels.manuscript().is_some();
        let blocked_series = lowest && levels.count() == 2 && series;
        let count = p.structure.sections.iter().filter(|s| &s.level == id).count();
        let live_name = self.live_level_name(id, &level.name, cx);

        let id_rep = id.clone();
        let id_rem = id.clone();
        let header = v_flex()
            .gap_1()
            .child(
                h_flex()
                    .gap_2()
                    .items_baseline()
                    .flex_wrap()
                    .child(div().text_base().font_semibold().child(live_name.clone()))
                    .child(div().text_xs().text_color(theme.muted_foreground).child(format!(
                        "Level · id: {} · {} {}",
                        level.id,
                        count,
                        if count == 1 { "section" } else { "sections" }
                    ))),
            )
            .child(
                h_flex()
                    .gap_1p5()
                    .flex_wrap()
                    .child(
                        Button::new("level-add-above")
                            .debug_selector(|| "level-add-above".into())
                            .xsmall()
                            .outline()
                            .icon(IconName::Plus)
                            .label("Level above")
                            .disabled(full || level.role.is_some())
                            .tooltip(if full { FULL } else { "Add a level above this one" })
                            .on_click(cx.listener(move |this, _, w, cx| this.prompt_add_level(ix, false, w, cx))),
                    )
                    .child(
                        Button::new("level-add-below")
                            .debug_selector(|| "level-add-below".into())
                            .xsmall()
                            .outline()
                            .icon(IconName::Plus)
                            .label("Level below")
                            .disabled(full)
                            .tooltip(if full { FULL } else { "Add a level below this one" })
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.prompt_add_level(ix + 1, lowest, w, cx);
                            })),
                    )
                    .child(
                        Button::new("level-replace")
                            .debug_selector(|| "level-replace".into())
                            .xsmall()
                            .outline()
                            .label("Replace…")
                            .tooltip("Replace this level with a new name and fresh ID")
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.prompt_replace_level(id_rep.clone(), only, w, cx);
                            })),
                    )
                    .child(
                        Button::new("level-remove")
                            .debug_selector(|| "level-remove".into())
                            .xsmall()
                            .outline()
                            .label(if only { "Delete…" } else { "Remove…" })
                            .disabled(blocked_series)
                            .tooltip(if blocked_series {
                                "Turn off Series on the outer level before removing this level"
                            } else if only {
                                "Delete this level by replacing it with a new one"
                            } else {
                                "Remove this level"
                            })
                            .on_click(cx.listener(move |this, _, w, cx| {
                                if only {
                                    this.prompt_replace_level(id_rem.clone(), true, w, cx);
                                } else {
                                    this.run_level_change(LevelChange::Remove(id_rem.clone()), w, cx);
                                }
                            })),
                    ),
            );

        let name_row = self.level_name.as_ref().filter(|(active, _, _)| active == id).map(|(_, input, _)| {
            form_row("Name", cx).child(div().flex_1().min_w_0().child(Input::new(input).small()))
        });

        let check = |cid: &'static str, label: &'static str, on: bool, tip: String, change: fn(Slug, bool) -> LevelChange| {
            let level = id.clone();
            let tip: SharedString = tip.into();
            div().id(cid).tooltip(keys::tip(tip)).child(
                Checkbox::new((ElementId::from(cid), "box")).label(label).checked(on).on_click(
                    cx.listener(move |this, on: &bool, window, cx| {
                        this.run_level_change(change(level.clone(), *on), window, cx);
                    }),
                ),
            )
        };

        let rules = if lowest {
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child("Holds the scenes · always required and printed in exports.")
                .into_any_element()
        } else if level.role.is_some() {
            div()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child("Required · each section at this level supplies its own book title and exports separately.")
                .into_any_element()
        } else {
            let below = longhand_core::levels::plural(&levels.lowest().lower());
            h_flex()
                .gap_4()
                .flex_wrap()
                .child(check(
                    "schema-level-required",
                    "Required",
                    level.required,
                    format!(
                        "On, every {below} must belong to a {}. Off, some may stand alone, as a prologue does.",
                        level.lower()
                    ),
                    |level, required| LevelChange::Require { level, required },
                ))
                .child(check(
                    "schema-level-in-book",
                    "In the book",
                    level.in_book,
                    "On, its titles are printed in exports. Off, it only helps you plan.".into(),
                    |level, in_book| LevelChange::InBook { level, in_book },
                ))
                .into_any_element()
        };

        let series_toggle = (ix == 0 && !lowest).then(|| {
            check(
                "schema-level-manuscripts",
                "Each section at this level is a manuscript",
                level.role.is_some(),
                "Use this level for a series. Every chapter must belong to a manuscript.".into(),
                |_, on| LevelChange::Manuscripts(on),
            )
        });

        let target = format!("level:{id}");
        let fields = self.definitions_for(&target, p);
        v_flex()
            .gap_3()
            .child(header)
            .child(v_flex().gap_2().children(name_row).child(rules).children(series_toggle))
            .child(self.render_field_list(target, format!("{live_name} fields"), p, cx))
            .child(preview::project_binder_preview(self, p, Some(id), false, cx))
            .child(preview::form_preview(&format!("Inspector preview — {live_name}"), &[], &fields, None, cx))
    }

    pub(super) fn render_scene_detail(&self, p: &Project, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let fields = self.definitions_for("scene", p);
        let builtin = [
            ("Title", "Opening scene"),
            ("Status", "Draft ▾"),
            ("POV", "Choose entry…"),
            ("Synopsis", "Short summary…"),
        ];
        v_flex()
            .gap_3()
            .child(
                v_flex()
                    .gap_0p5()
                    .child(div().text_base().font_semibold().child("Scene"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Writing unit · always at the bottom of Project. Custom fields appear in the scene inspector and planning views."),
                    ),
            )
            .child(self.render_field_list("scene".into(), "Scene fields".into(), p, cx))
            .child(preview::project_binder_preview(self, p, None, true, cx))
            .child(preview::form_preview("Inspector preview — Scene", &builtin, &fields, None, cx))
    }

    pub(super) fn render_missing_detail(&self, target: &str, p: &Project, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        v_flex()
            .gap_3()
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_base().font_semibold().child(format!("Missing {target}")))
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child("These field definitions belong to a level that is no longer in Project. Remove them here if you no longer need them."),
                    ),
            )
            .child(self.render_field_list(target.to_owned(), "Orphaned fields".into(), p, cx))
    }
}
