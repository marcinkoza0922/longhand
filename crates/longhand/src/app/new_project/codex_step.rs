//! Steps 2 and 3 of the New Project dialog: choosing Genre & World setting,
//! and previewing or customizing the initial Codex entity types.

use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{EntityType, GenrePreset, WorldSetting, codex_preset_types, custom_entity_subtype};

use super::NewProjectForm;

/// One toggleable Codex type in Step 3.
pub(super) struct TypeChoice {
    pub id: Slug,
    pub ty: EntityType,
    pub enabled: bool,
}

impl TypeChoice {
    pub(super) fn from_preset(genre: GenrePreset, world: WorldSetting) -> Vec<Self> {
        codex_preset_types(genre, world)
            .into_iter()
            .map(|(id, ty)| Self { id, ty, enabled: true })
            .collect()
    }
}

impl NewProjectForm {
    pub(super) fn select_genre(&mut self, genre: GenrePreset, cx: &mut Context<Self>) {
        if self.genre != genre {
            self.genre = genre;
            self.codex_types = TypeChoice::from_preset(self.genre, self.world);
            cx.notify();
        }
    }

    pub(super) fn select_world(&mut self, world: WorldSetting, cx: &mut Context<Self>) {
        if self.world != world {
            self.world = world;
            self.codex_types = TypeChoice::from_preset(self.genre, self.world);
            cx.notify();
        }
    }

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
        if self.codex_types.iter().any(|t| t.id == id) {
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
        let parent = Slug::new("concept").expect("valid built-in slug");
        let (id, ty) = custom_entity_subtype(parent, id, &name, plural);
        self.codex_types.push(TypeChoice { id, ty, enabled: true });
        self.custom_type_input.update(cx, |input, cx| input.set_value("", window, cx));
        self.error = None;
        cx.notify();
    }

    pub(super) fn render_genre_world_step(&self, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let mut genres = v_flex().gap_1();
        for (ix, genre) in GenrePreset::ALL.into_iter().enumerate() {
            let selected = self.genre == genre;
            let sel = format!("new-project-genre-{ix}");
            genres = genres.child(
                h_flex()
                    .id(SharedString::from(sel.clone()))
                    .debug_selector(move || sel)
                    .px_2p5()
                    .py_1p5()
                    .rounded_md()
                    .border_1()
                    .border_color(if selected { theme.primary } else { theme.border })
                    .bg(if selected { theme.list_active } else { transparent_black() })
                    .cursor_pointer()
                    .hover(|s| s.bg(theme.list_hover))
                    .on_click(cx.listener(move |this, _, _, cx| this.select_genre(genre, cx)))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().text_sm().font_semibold().child(genre.label()))
                            .child(div().text_xs().text_color(theme.muted_foreground).child(genre.description())),
                    ),
            );
        }

        let mut worlds = h_flex().gap_2();
        for (ix, world) in WorldSetting::ALL.into_iter().enumerate() {
            let selected = self.world == world;
            let sel = format!("new-project-world-{ix}");
            worlds = worlds.child(
                v_flex()
                    .id(SharedString::from(sel.clone()))
                    .debug_selector(move || sel)
                    .flex_1()
                    .min_w_0()
                    .px_2p5()
                    .py_2()
                    .rounded_md()
                    .border_1()
                    .border_color(if selected { theme.primary } else { theme.border })
                    .bg(if selected { theme.list_active } else { transparent_black() })
                    .cursor_pointer()
                    .hover(|s| s.bg(theme.list_hover))
                    .on_click(cx.listener(move |this, _, _, cx| this.select_world(world, cx)))
                    .child(div().text_sm().font_semibold().child(world.label()))
                    .child(div().text_xs().text_color(theme.muted_foreground).child(world.description())),
            );
        }

        v_flex()
            .gap_3()
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_xs().font_semibold().text_color(theme.muted_foreground).child("SETTING"))
                    .child(worlds),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_xs().font_semibold().text_color(theme.muted_foreground).child("GENRE"))
                    .child(genres),
            )
    }

    pub(super) fn render_codex_step(&self, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let rows = self.codex_types.iter().enumerate().map(|(ix, choice)| {
            let field_names: Vec<String> = choice.ty.fields.iter().take(6).map(|f| f.label()).collect();
            let detail = if field_names.is_empty() {
                "Notes only".to_owned()
            } else {
                let mut s = field_names.join(", ");
                if choice.ty.fields.len() > 6 {
                    s.push_str(", …");
                }
                s
            };
            let is_subtype = choice.ty.parent.is_some();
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
                    Checkbox::new(SharedString::from(format!("codex-type-{ix}")))
                        .small()
                        .checked(choice.enabled)
                        .label(choice.ty.name.clone())
                        .on_click(cx.listener(move |this, on: &bool, _, cx| {
                            if let Some(slot) = this.codex_types.get_mut(ix) {
                                slot.enabled = *on;
                                cx.notify();
                            }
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
                    .child("Events and Facts are always included under Codex. Choose the entry types to start with:"),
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
                    .child(div().flex_1().min_w_0().child(Input::new(&self.custom_type_input).small()))
                    .child(
                        Button::new("new-project-add-type")
                            .small()
                            .outline()
                            .icon(IconName::Plus)
                            .label("Add type")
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
                    .child("You can add, edit, or customize Codex types and fields anytime in Manuscript settings › Schemas."),
            )
    }
}

impl super::LonghandApp {
    /// Zero-friction quick start: create a blank novel in `default_projects_dir()`
    /// and open the first scene immediately.
    pub(in crate::app) fn quick_start_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let base = super::default_projects_dir();
        let (path, title) = next_untitled_project(&base);
        match longhand_core::Project::create_with_preset(&path, title, longhand_core::levels::ProjectPreset::ChapterOnly, &[]) {
            Ok(project) => self.show_project(project, crate::workspace::Start::Writing, window, cx),
            Err(e) => self.show_error(e.to_string(), cx),
        }
    }
}

fn next_untitled_project(base: &std::path::Path) -> (std::path::PathBuf, String) {
    let first = base.join("Untitled Novel");
    if !first.exists() {
        return (first, "Untitled Novel".to_owned());
    }
    for n in 2..1000 {
        let title = format!("Untitled Novel {n}");
        let path = base.join(&title);
        if !path.exists() {
            return (path, title);
        }
    }
    (base.join("Untitled Novel"), "Untitled Novel".to_owned())
}
