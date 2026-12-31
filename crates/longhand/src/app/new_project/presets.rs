//! Keyboard and pointer choices for the starting structure, genre and world.

use gpui_base::actions::Confirm;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::entity::{GenrePreset, WorldSetting};
use longhand_core::levels::ProjectPreset;

use super::NewProjectForm;
use crate::choice_button::toggle;

fn option(
    selector: String,
    label: &'static str,
    description: &'static str,
    selected: bool,
    multi: bool,
    cx: &App,
) -> Radio {
    let theme = cx.theme();
    Radio::new(SharedString::from(selector.clone()))
        .debug_selector(move || selector)
        .accessibility_label(label)
        .w_full()
        .px_2()
        .py_0p5()
        .rounded_md()
        .when(selected, |row| row.bg(theme.list_active))
        .hover(|row| row.bg(theme.list_hover))
        // Arrow keys already select the focused radio. Enter here must not
        // submit the enclosing Create project dialog.
        .on_action(|_: &Confirm, _, cx| cx.stop_propagation())
        .child(
            v_flex()
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .when(multi, |d| d.text_color(crate::theme::manuscript_color(cx)))
                        .child(label),
                )
                .child(div().text_xs().text_color(theme.muted_foreground).child(description)),
        )
}

impl NewProjectForm {
    pub(super) fn render_presets(&self, cx: &mut Context<Self>) -> RadioGroup {
        RadioGroup::vertical("structure")
            .flex_none()
            .gap_1()
            .selected_index(ProjectPreset::ALL.iter().position(|preset| *preset == self.preset))
            .children(ProjectPreset::ALL.into_iter().enumerate().map(|(ix, preset)| {
                option(
                    format!("new-project-preset-{ix}"),
                    preset.label(),
                    preset.description(),
                    self.preset == preset,
                    matches!(preset, ProjectPreset::Series | ProjectPreset::Anthology),
                    cx,
                )
            }))
            .on_change(cx.listener(|this, ix: &usize, _, cx| {
                if let Some(preset) = ProjectPreset::ALL.get(*ix) {
                    this.preset = *preset;
                    cx.notify();
                }
            }))
    }

    fn select_world(&mut self, secondary: bool, cx: &mut Context<Self>) {
        self.world = if secondary { WorldSetting::SecondaryWorld } else { WorldSetting::RealWorld };
        self.codex_types.change_preset(self.genre, self.world);
        cx.notify();
    }

    pub(super) fn render_genre_world_step(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let genres = RadioGroup::vertical("genre")
            .flex_none()
            .gap_1()
            .selected_index(GenrePreset::ALL.iter().position(|genre| *genre == self.genre))
            .children(GenrePreset::ALL.into_iter().enumerate().map(|(ix, genre)| {
                option(
                    format!("new-project-genre-{ix}"),
                    genre.label(),
                    genre.description(),
                    self.genre == genre,
                    false,
                    cx,
                )
            }))
            .on_change(cx.listener(|this, ix: &usize, _, cx| {
                if let Some(genre) = GenrePreset::ALL.get(*ix) {
                    this.genre = *genre;
                    this.codex_types.change_preset(this.genre, this.world);
                    cx.notify();
                }
            }));
        let secondary = self.world == WorldSetting::SecondaryWorld;
        let worlds = h_flex()
            .items_center()
            .on_action(cx.listener(move |this, _: &Confirm, _, cx| this.select_world(!secondary, cx)))
            .child(div().debug_selector(|| "new-project-world".into()).child(toggle(
                "world",
                WorldSetting::RealWorld.label(),
                WorldSetting::SecondaryWorld.label(),
                secondary,
                cx.listener(|this, checked: &bool, _, cx| this.select_world(*checked, cx)),
            )));
        v_flex()
            .gap_3()
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_xs().font_semibold().text_color(muted).child("Setting"))
                    .child(worlds)
                    .child(div().text_xs().text_color(muted).child(self.world.description())),
            )
            .child(
                v_flex().gap_1().child(div().text_xs().font_semibold().text_color(muted).child("Genre")).child(genres),
            )
    }
}
