//! Shared planning fields for manuscript roles, documents and folders.

use gpui_kit::component::{ActiveTheme as _, StyledExt as _, v_flex};
use gpui_kit::*;
use longhand_core::{Project, Slug};

use super::Page;

impl Page {
    pub(super) fn render_project_root(&self, _: &Project, cx: &Context<Self>) -> Div {
        v_flex().gap_2()
            .debug_selector(|| "manuscript-fields".into())
            .child(div().text_base().font_semibold().child("Manuscript fields"))
            .child(div().text_sm().text_color(cx.theme().muted_foreground)
                .child("Choose a role on the left to add fields for planning. To assign a role, right-click a document or folder in the binder and choose Change role…"))
    }

    pub(super) fn render_level_detail(&self, id: &Slug, p: &Project, cx: &Context<Self>) -> Div {
        let Some(level) = p.levels().field_type(id) else { return self.render_project_root(p, cx) };
        v_flex().gap_3().child(self.render_field_list(format!("level:{id}"), format!("{} fields", level.name), p, cx))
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
