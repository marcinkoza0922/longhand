//! Right-pane editors for individual Project levels, Scene and orphaned
//! targets from removed levels.

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::structure::schema::LevelChange;
use longhand_core::{Project, Slug};

use super::Page;
use super::project::level_delete_block_reason;
use super::tree_rows::manuscript_pill;
use crate::keys;
use crate::sheet::form_row;

impl Page {
    pub(super) fn render_level_detail(&self, id: &Slug, p: &Project, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let [project_color, _] = crate::theme::section_colors(cx);
        let manuscript_color = crate::theme::manuscript_color(cx);
        let levels = p.levels();
        let Some(level) = levels.get(id) else {
            return self.render_project_root(p, cx);
        };
        let is_ms = level.role.is_some();
        let under_ms = levels.has_manuscript_ancestor(id);
        let above_ms = levels.has_manuscript_descendant(id);
        let count = p.structure.sections.iter().filter(|s| &s.level == id).count();
        let live_name = self.live_level_name(id, &level.name, cx);
        let block = level_delete_block_reason(p, id);
        let icon_path = if is_ms { LucideIcon::BookMarked.path() } else { LucideIcon::Folder.path() };
        let icon_color = if is_ms { manuscript_color } else { project_color };

        let id_del = id.clone();
        let header = h_flex()
            .gap_2()
            .items_center()
            .flex_wrap()
            .child(Icon::empty().path(icon_path).small().text_color(icon_color))
            .child(
                div()
                    .text_base()
                    .font_semibold()
                    .when(is_ms, |d| d.text_color(manuscript_color))
                    .child(live_name.clone()),
            )
            .children(is_ms.then(|| manuscript_pill(manuscript_color)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "id: {} · {} {}",
                        level.id,
                        count,
                        if count == 1 { "section" } else { "sections" }
                    )),
            )
            .child(
                Button::new("level-delete")
                    .debug_selector(|| "level-delete".into())
                    .xsmall()
                    .danger()
                    .label("Delete")
                    .disabled(block.is_some())
                    .tooltip(block.unwrap_or_else(|| "Delete this level".into()))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.run_level_change(LevelChange::Delete(id_del.clone()), w, cx);
                    })),
            );

        let name_row = self.level_name.as_ref().filter(|(active, _, _)| active == id).map(|(_, input, _)| {
            form_row("Name", cx).child(div().flex_1().min_w_0().child(Input::new(input).small()))
        });

        let mut options = h_flex().gap_4().flex_wrap();
        let mut has_options = false;

        // "Include in manuscript" (default on) for non-manuscript levels that sit inside or form a manuscript.
        if !is_ms && !above_ms {
            has_options = true;
            let level_id = id.clone();
            options = options.child(
                div()
                    .id("schema-level-in-book")
                    .debug_selector(|| "schema-level-in-book".into())
                    .tooltip(keys::tip(
                        "On, its titles are printed in manuscript exports. Off, it only helps you plan.",
                    ))
                    .child(
                        Checkbox::new("schema-level-in-book-box")
                            .label("Include in manuscript")
                            .checked(level.in_book)
                            .on_click(cx.listener(move |this, on: &bool, window, cx| {
                                this.run_level_change(
                                    LevelChange::InBook { level: level_id.clone(), in_book: *on },
                                    window,
                                    cx,
                                );
                            })),
                    ),
            );
        }

        // "Manuscript" does not appear at sublevels of a manuscript level.
        if !under_ms {
            has_options = true;
            let level_id = id.clone();
            let tip = if above_ms {
                "A sublevel is already a manuscript"
            } else {
                "Each section at this level is its own manuscript with its own title, numbering and exports."
            };
            options = options.child(
                div()
                    .id("schema-level-manuscripts")
                    .debug_selector(|| "schema-level-manuscripts".into())
                    .tooltip(keys::tip(tip))
                    .child(
                        Checkbox::new("schema-level-manuscripts-box")
                            .label("Manuscript")
                            .checked(is_ms)
                            .disabled(above_ms)
                            .on_click(cx.listener(move |this, on: &bool, window, cx| {
                                this.run_level_change(
                                    LevelChange::Manuscript { level: level_id.clone(), on: *on },
                                    window,
                                    cx,
                                );
                            })),
                    ),
            );
        }

        let target = format!("level:{id}");
        v_flex()
            .gap_3()
            .child(header)
            .child(v_flex().gap_2().children(name_row).when(has_options, |d| d.child(options)))
            .child(self.render_field_list(target, format!("{live_name} fields"), p, cx))
    }

    pub(super) fn render_scene_detail(&self, p: &Project, cx: &Context<Self>) -> Div {
        v_flex()
            .gap_3()
            .child(div().text_base().font_semibold().child("Scene"))
            .child(self.render_field_list("scene".into(), "Scene fields".into(), p, cx))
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
                            .child("These field definitions belong to a level that is no longer in Project. Delete them here if you no longer need them."),
                    ),
            )
            .child(self.render_field_list(target.to_owned(), "Orphaned fields".into(), p, cx))
    }
}
