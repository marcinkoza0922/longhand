//! Two ways to create a project.
//! - **Start writing…** asks for a title and folder before opening the first scene.
//! - **Customize project…** offers a 3-step guided setup (Basics & Structure → Genre &
//!   World → Codex Schema) with **Create project** available at every step.

use std::cell::Cell;
use std::path::PathBuf;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::entity::{EntityType, GenrePreset, WorldSetting};
use longhand_core::filename::project_folder;
use longhand_core::levels::{ProjectPreset, SpecialLeaf};
use longhand_core::{Project, Slug};

use super::LonghandApp;
use crate::sheet::{Choice, ChoiceState, choice_state};
use crate::workspace::Start;

mod codex_step;
use codex_step::TypeChoice;
mod title;
use title::next_untitled_project;


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Structure,
    GenreWorld,
    Codex,
}

impl Step {
    const ALL: [Self; 3] = [Self::Structure, Self::GenreWorld, Self::Codex];

    const fn label(self) -> &'static str {
        match self {
            Self::Structure => "1. Structure",
            Self::GenreWorld => "2. Genre & World",
            Self::Codex => "3. Codex",
        }
    }
}

struct NewProjectForm {
    quick: bool,
    step: Step,
    name: Entity<InputState>,
    location: PathBuf,
    preset: ProjectPreset,
    specials: Vec<SpecialLeaf>,
    genre: GenrePreset,
    world: WorldSetting,
    codex_types: Vec<TypeChoice>,
    custom_type_parent: Entity<ChoiceState>,
    custom_type_input: Entity<InputState>,
    error: Option<String>,
    _subs: Vec<Subscription>,
}

impl NewProjectForm {
    fn new(quick: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let location = cx.global::<crate::config::Config>().startup.projects_dir();
        let title = if quick { next_untitled_project(&location).1 } else { "My Novel".to_owned() };
        let name = cx.new(|cx| InputState::new(window, cx).default_value(title).placeholder("Project name"));
        let custom_type_input = cx.new(|cx| InputState::new(window, cx).placeholder("Add subtype (e.g. Spell, Starship)…"));
        let parent_choices: Vec<Choice> = longhand_core::entity::builtins::BUILTIN_IDS
            .iter()
            .filter_map(|raw| {
                let id = Slug::new(*raw).ok()?;
                let ty = longhand_core::entity::builtins::builtin_type(&id)?;
                Some(Choice::new(ty.name.clone(), Some((*raw).to_owned())))
            })
            .collect();
        let custom_type_parent = choice_state(parent_choices, Some("concept".to_owned()), window, cx);
        let sub_name = cx.subscribe(&name, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.error = None;
                cx.notify();
            }
        });
        let sub_custom = cx.subscribe_in(&custom_type_input, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.add_custom_type(window, cx);
            }
        });
        let genre = GenrePreset::default();
        let world = WorldSetting::default();
        Self {
            quick,
            step: Step::Structure,
            name,
            location,
            preset: ProjectPreset::ActChapter,
            specials: Vec::new(),
            genre,
            world,
            codex_types: TypeChoice::from_preset(genre, world),
            custom_type_parent,
            custom_type_input,
            error: None,
            _subs: vec![sub_name, sub_custom],
        }
    }

    fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.name.update(cx, |input, cx| {
            let len = input.text().len();
            input.set_selected_range(0..len, cx);
            input.focus(window, cx);
        });
    }

    fn toggle_special(&mut self, special: SpecialLeaf, checked: bool, cx: &mut Context<Self>) {
        if checked {
            if !self.specials.contains(&special) {
                self.specials.push(special);
            }
        } else {
            self.specials.retain(|s| *s != special);
        }
        cx.notify();
    }

    fn choose_location(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            directory: Some(self.location.clone()),
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose folder".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else { return };
            let Some(dir) = paths.into_iter().next() else { return };
            this.update_in(cx, |this, window, cx| {
                if this.quick && this.name.read(cx).value() == next_untitled_project(&this.location).1 {
                    let title = next_untitled_project(&dir).1;
                    this.name.update(cx, |input, cx| input.set_value(title, window, cx));
                }
                this.location = dir;
                this.error = None;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn target_path(&self, cx: &App) -> Result<(PathBuf, String), String> {
        let title = self.name.read(cx).value().trim().to_owned();
        if title.is_empty() {
            return Err("Enter a project name.".into());
        }
        if title.contains('/') || title.contains('\\') || title == "." || title == ".." {
            return Err("Project name cannot contain path separators.".into());
        }
        Ok((project_folder(self.location.join(&title)), title))
    }

    fn selected_types(&self) -> Vec<(Slug, EntityType)> {
        self.codex_types
            .iter()
            .filter_map(|choice| {
                if longhand_core::entity::builtins::is_builtin_top_level(&choice.id) {
                    let mut ty = choice.ty.clone();
                    ty.show_when_empty = Some(choice.enabled);
                    Some((choice.id.clone(), ty))
                } else {
                    choice.enabled.then(|| (choice.id.clone(), choice.ty.clone()))
                }
            })
            .collect()
    }

    fn render_special_column(&self, heading: &'static str, items: &[SpecialLeaf], cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let mut col = v_flex().flex_1().min_w_0().gap_1().child(div().text_xs().text_color(muted).child(heading));
        for &special in items {
            let checked = self.specials.contains(&special);
            let selector = format!("new-project-special-{}", special.key());
            col = col.child(
                div().debug_selector(move || selector).child(
                    Checkbox::new(SharedString::from(format!("special-{}", special.key())))
                        .small()
                        .label(special.name())
                        .checked(checked)
                        .on_click(cx.listener(move |this, value: &bool, _, cx| {
                            this.toggle_special(special, *value, cx);
                        })),
                ),
            );
        }
        col
    }

    fn render_fields(&self, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let title = self.name.read(cx).value().trim().to_owned();
        let preview_path = if title.is_empty() {
            self.location.display().to_string()
        } else {
            project_folder(self.location.join(&title)).display().to_string()
        };

        v_flex()
            .gap_2p5()
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_xs().font_semibold().text_color(theme.muted_foreground).child("Project title *"))
                    .child(Input::new(&self.name)),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_xs().font_semibold().text_color(theme.muted_foreground).child("Save folder"))
                    .child(
                        Button::new("new-project-choose-location")
                            .debug_selector(|| "new-project-choose-location".into())
                            .outline()
                            .w_full()
                            .child(
                                h_flex().w_full().gap_2()
                                    .child(Icon::empty().path(LucideIcon::FolderOpen.path()).small())
                                    .child(div().flex_1().min_w_0().truncate().child(self.location.display().to_string()))
                            )
                            .on_click(cx.listener(|this, _, w, cx| this.choose_location(w, cx))),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .truncate()
                            .child(format!("Creates {preview_path}")),
                    ),
            )
    }
    fn render_structure_step(&self, cx: &mut Context<Self>) -> Div {
        let front = self.render_special_column("Front matter", &SpecialLeaf::FRONT, cx);
        let back = self.render_special_column("Back matter", &SpecialLeaf::BACK, cx);
        let fields = self.render_fields(cx);
        let theme = cx.theme();
        let manuscript_color = crate::theme::manuscript_color(cx);
        let mut presets = v_flex().gap_1();
        for (ix, preset) in ProjectPreset::ALL.into_iter().enumerate() {
            let selected = self.preset == preset;
            let is_multi = matches!(preset, ProjectPreset::Series | ProjectPreset::Anthology);
            let selector = format!("new-project-preset-{ix}");
            let border = if selected {
                if is_multi { manuscript_color } else { theme.primary }
            } else {
                theme.border
            };
            let bg = if selected {
                if is_multi { manuscript_color.opacity(0.1) } else { theme.list_active }
            } else {
                transparent_black()
            };
            presets = presets.child(
                h_flex()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector)
                    .gap_2()
                    .px_2p5()
                    .py_1()
                    .rounded_md()
                    .border_1()
                    .border_color(border)
                    .bg(bg)
                    .cursor_pointer()
                    .hover(|row| row.bg(theme.list_hover))
                    .items_center()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.preset = preset;
                        cx.notify();
                    }))
                    .child(
                        Icon::empty()
                            .path(if is_multi { LucideIcon::BookMarked.path() } else { LucideIcon::BookOpen.path() })
                            .small()
                            .text_color(if is_multi { manuscript_color } else { theme.muted_foreground }),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .when(is_multi, |d| d.text_color(manuscript_color))
                                    .child(preset.label()),
                            )
                            .child(div().text_xs().text_color(theme.muted_foreground).child(preset.description())),
                    ),
            );
        }

        let specials = h_flex()
            .gap_4()
            .items_start()
            .px_2p5()
            .py_1p5()
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .child(front)
            .child(back);

        fields
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_xs().font_semibold().text_color(theme.muted_foreground).child("STARTING STRUCTURE"))
                    .child(presets),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_xs().font_semibold().text_color(theme.muted_foreground).child("SPECIAL SECTIONS"))
                    .child(specials),
            )
    }
}

impl Render for NewProjectForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (primary, muted, danger) = {
            let theme = cx.theme();
            (theme.primary, theme.muted_foreground, theme.danger)
        };
        let step_bar = h_flex().gap_1().children(Step::ALL.into_iter().enumerate().map(|(ix, s)| {
            let active = self.step == s;
            Button::new(("new-project-step", ix))
                .debug_selector(move || format!("new-project-step-{ix}"))
                .ghost()
                .xsmall()
                .label(s.label())
                .when(active, |b| b.text_color(primary).font_semibold())
                .when(!active, |b| b.text_color(muted))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.step = s;
                    cx.notify();
                }))
        }));

        let body = match self.step {
            Step::Structure if self.quick => self.render_fields(cx),
            Step::Structure => self.render_structure_step(cx),
            Step::GenreWorld => self.render_genre_world_step(cx),
            Step::Codex => self.render_codex_step(cx),
        };

        let nav = h_flex()
            .justify_between()
            .pt_1()
            .child(match self.step {
                Step::Structure => div().into_any_element(),
                Step::GenreWorld => Button::new("new-project-back")
                    .ghost()
                    .xsmall()
                    .label("← Structure")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.step = Step::Structure;
                        cx.notify();
                    }))
                    .into_any_element(),
                Step::Codex => Button::new("new-project-back")
                    .ghost()
                    .xsmall()
                    .label("← Genre & World")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.step = Step::GenreWorld;
                        cx.notify();
                    }))
                    .into_any_element(),
            })
            .child(match self.step {
                Step::Structure => Button::new("new-project-next")
                    .debug_selector(|| "new-project-next".into())
                    .ghost()
                    .xsmall()
                    .label("Customize genre & Codex →")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.step = Step::GenreWorld;
                        cx.notify();
                    }))
                    .into_any_element(),
                Step::GenreWorld => Button::new("new-project-next")
                    .debug_selector(|| "new-project-next".into())
                    .ghost()
                    .xsmall()
                    .label("Review Codex schema →")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.step = Step::Codex;
                        cx.notify();
                    }))
                    .into_any_element(),
                Step::Codex => div().into_any_element(),
            });

        v_flex()
            .debug_selector(|| "new-project-dialog".into())
            .gap_2p5()
            .when(!self.quick, |d| d.child(step_bar))
            .child(body)
            .when(!self.quick, |d| d.child(nav))
            .children(self.error.clone().map(|e| {
                div()
                    .px_2p5()
                    .py_1p5()
                    .rounded_sm()
                    .border_1()
                    .border_color(danger)
                    .text_xs()
                    .text_color(danger)
                    .child(e)
            }))
    }
}

impl LonghandApp {
    pub(super) fn open_new_project_dialog(&mut self, quick: bool, window: &mut Window, cx: &mut Context<Self>) {
        let form = cx.new(|cx| NewProjectForm::new(quick, window, cx));
        let app = cx.entity().downgrade();
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                form.update(cx, |f, cx| f.focus(window, cx));
            }
            let (form_ok, app_ok) = (form.clone(), app.clone());
            dialog
                .title(if quick { "Start writing" } else { "Customize project" })
                .w(px(if quick { 440. } else { 540. }))
                .child(form.clone())
                .footer(
                    DialogFooter::new()
                        .child(
                            DialogClose::new()
                                .trigger(|button| button.debug_selector(|| "cancel-new-project".into()).label("Cancel")),
                        )
                        .child(
                            DialogAction::new().child(
                                Button::new("confirm-new-project")
                                    .debug_selector(|| "confirm-new-project".into())
                                    .primary()
                                    .label("Create project"),
                            ),
                        ),
                )
                .on_ok(move |_, window, cx| {
                    let (path, title, preset, specials, types) = match form_ok.read_with(cx, |f, cx| {
                        f.target_path(cx).map(|(p, t)| (p, t, f.preset, f.specials.clone(), f.selected_types()))
                    }) {
                        Ok(ok) => ok,
                        Err(e) => {
                            form_ok.update(cx, |f, cx| {
                                f.error = Some(e);
                                cx.notify();
                            });
                            return false;
                        }
                    };
                    let result = if quick {
                        Project::create_with_preset(&path, title, ProjectPreset::ChapterOnly, &[])
                    } else {
                        Project::create_with_setup(&path, title, preset, &specials, &types)
                    };
                    match result {
                        Ok(project) => {
                            let app_show = app_ok.clone();
                            window.defer(cx, move |window, cx| {
                                app_show.update(cx, |app, cx| app.show_project(project, Start::Writing, window, cx)).ok();
                            });
                            true
                        }
                        Err(e) => {
                            form_ok.update(cx, |f, cx| {
                                f.error = Some(e.to_string());
                                cx.notify();
                            });
                            false
                        }
                    }
                })
        });
    }
}
