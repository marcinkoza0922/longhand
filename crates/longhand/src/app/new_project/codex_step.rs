//! Step 3 of project setup, choosing the initial Codex types.

use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::custom_entity_subtype;

use super::NewProjectForm;

impl NewProjectForm {
    pub(super) fn add_custom_type(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.custom_type_input.read(cx).value().trim().to_owned();
        if name.is_empty() {
            return;
        }
        let Some(id) = Slug::from_title(&name) else {
            self.error = Some("Enter a type name with letters or digits.".into());
            cx.notify();
            return;
        };
        if self.codex_types.iter().any(|(existing, _)| *existing == id) {
            self.error = Some(format!("A Codex type with ID “{id}” is already in the list."));
            cx.notify();
            return;
        }
        let plural = Slug::from_title(&longhand_core::levels::plural(&name)).unwrap_or_else(|| id.clone());
        if longhand_core::entity::RESERVED_FOLDERS.contains(&plural.as_str()) {
            self.error = Some(format!("“{plural}” is reserved for built-in Codex items."));
            cx.notify();
            return;
        }
        let parent_raw = self
            .custom_type_parent
            .read(cx)
            .selected_value()
            .cloned()
            .flatten()
            .unwrap_or_else(|| "concept".to_owned());
        let parent = Slug::new(parent_raw).unwrap_or_else(|_| Slug::new("concept").expect("valid built-in slug"));
        let sub_id = Slug::new(format!("{parent}-{id}")).unwrap_or_else(|_| id.clone());
        if self.codex_types.iter().any(|(existing, _)| *existing == sub_id) {
            self.error = Some(format!("A Codex subtype with ID “{sub_id}” is already in the list."));
            cx.notify();
            return;
        }
        let (id, ty) = custom_entity_subtype(parent, sub_id, &name, plural);
        self.codex_types.add(id, ty);
        self.custom_type_input.update(cx, |input, cx| input.set_value("", window, cx));
        self.error = None;
        cx.notify();
    }

    pub(super) fn render_codex_step(&self, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let parents = self.codex_types.iter().enumerate().filter(|(_, (_, ty))| ty.parent.is_none());
        let ordered = parents.flat_map(|(ix, choice)| {
            let subtypes =
                self.codex_types.iter().enumerate().filter(move |(_, (_, ty))| ty.parent.as_ref() == Some(&choice.0));
            std::iter::once((ix, choice)).chain(subtypes)
        });
        let rows = ordered.map(|(ix, (id, ty))| {
            let enabled = self.codex_types.enabled(id, ty);
            let id = id.clone();
            let is_subtype = ty.parent.is_some();
            let detail = if is_subtype {
                let field_names: Vec<String> = ty.fields.iter().take(4).map(|f| f.label()).collect();
                if field_names.is_empty() {
                    "Starter subtype".to_owned()
                } else {
                    format!("Subtype · {}", field_names.join(", "))
                }
            } else {
                let field_names: Vec<String> = ty.fields.iter().take(5).map(|f| f.label()).collect();
                if field_names.is_empty() {
                    "Built-in".to_owned()
                } else {
                    let mut s = field_names.join(", ");
                    if ty.fields.len() > 5 {
                        s.push_str(", …");
                    }
                    s
                }
            };
            let selector = format!("codex-type-{id}");
            h_flex()
                .debug_selector(move || format!("new-project-codex-row-{ix}"))
                .items_center()
                .gap_2()
                .px_2()
                .py_1()
                .rounded_sm()
                .border_1()
                .border_color(border.opacity(0.6))
                .when(is_subtype, |el| el.ml_4())
                .child(
                    Checkbox::new(SharedString::from(selector.clone()))
                        .debug_selector(move || selector)
                        .small()
                        .checked(enabled)
                        .label(ty.name.clone())
                        .on_click(cx.listener(move |this, on: &bool, _, cx| {
                            this.codex_types.set_enabled(id.clone(), *on);
                            cx.notify();
                        })),
                )
                .child(div().flex_1().min_w_0().text_xs().text_color(muted).truncate().child(detail))
        });

        v_flex()
            .gap_2p5()
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child("Choose which categories to show in the binder and which subtypes to create. All 16 categories stay available."),
            )
            .child(
                v_flex()
                    .gap_1()
                    .max_h(px(260.))
                    .pr_3()
                    .children(rows)
                    .overflow_y_scrollbar()
                    .id("new-project-codex-list"),
            )
            .child(
                h_flex()
                    .gap_1p5()
                    .child(div().w(px(140.)).child(Select::new(&self.custom_type_parent).small()))
                    .child(div().debug_selector(|| "new-project-subtype-name".into()).flex_1().min_w_0()
                        .child(Input::new(&self.custom_type_input).small()))
                    .child(
                        Button::new("new-project-add-type")
                            .debug_selector(|| "new-project-add-type".into())
                            .small()
                            .outline()
                            .icon(IconName::Plus)
                            .label("Add subtype")
                            .on_click(cx.listener(|this, _, window, cx| this.add_custom_type(window, cx))),
                    ),
            )
            .child(
                div()
                    .px_2p5()
                    .py_1p5()
                    .rounded_sm()
                    .bg(theme.secondary.opacity(0.4))
                    .text_xs()
                    .text_color(muted)
                    .child("You can show or hide built-in fields, add custom fields, or create subtypes anytime in Manuscript settings › Schemas."),
            )
    }
}
