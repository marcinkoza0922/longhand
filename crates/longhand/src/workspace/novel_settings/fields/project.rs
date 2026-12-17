//! Right-pane Project root editor and level management prompts.

use gpui_kit::component::button::Button;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, Selectable as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::levels::{Levels, MAX_LEVELS, PRESETS};
use longhand_core::structure::schema::LevelChange;
use longhand_core::{Project, Slug};

use super::{Page, SchemaNode, preview};

const NEW_UPPER: &[&str] = &["Part", "Book", "Act", "Section", "Volume"];
const NEW_LOWEST: &[&str] = &["Chapter", "Episode", "Sequence", "Section"];
pub(super) const FULL: &str = "A project has four levels at most";

impl Page {
    pub(super) fn ensure_level_input(
        &mut self,
        id: Slug,
        current_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((active, input, _)) = &self.level_name
            && active == &id
        {
            let typing = input.focus_handle(cx).contains_focused(window, cx);
            if !typing && input.read(cx).value() != current_name.as_str() {
                input.update(cx, |input, cx| input.set_value(current_name, window, cx));
            }
            return;
        }
        let input = cx.new(|cx| InputState::new(window, cx).default_value(current_name));
        let level_id = id.clone();
        let subscription = cx.subscribe_in(&input, window, move |this, input, event, window, cx| match event {
            InputEvent::Change => cx.notify(),
            InputEvent::PressEnter { .. } | InputEvent::Blur => {
                let name = input.read(cx).value().trim().to_owned();
                this.commit_level_rename(&level_id, name, window, cx);
            }
            InputEvent::Focus => {}
        });
        self.level_name = Some((id, input, subscription));
    }

    fn commit_level_rename(&mut self, id: &Slug, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.upgrade() else { return };
        let unchanged = ws.read(cx).project.levels().get(id).is_some_and(|l| l.name == name);
        if unchanged {
            return;
        }
        self.run_level_change(LevelChange::Rename { level: id.clone(), name }, window, cx);
    }

    pub(super) fn run_level_change(&mut self, change: LevelChange, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.upgrade() else { return };
        let result = ws.update(cx, |ws, cx| ws.change_levels(change, window, cx));
        self.error = result.err();
        cx.notify();
    }

    pub(super) fn prompt_add_level(&mut self, at: usize, required: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.upgrade() else { return };
        let levels = ws.read(cx).project.levels().clone();
        if levels.count() >= MAX_LEVELS {
            self.error = Some(FULL.into());
            cx.notify();
            return;
        }
        let suggested = if at >= levels.count() {
            new_level_name(&levels, NEW_LOWEST)
        } else {
            new_level_name(&levels, NEW_UPPER)
        };
        let title = if at == 0 {
            "Add top-level item"
        } else if at >= levels.count() {
            "Add level below"
        } else {
            "Add level"
        };
        let detail = "Name for the new Project level (for example “Act”, “Book” or “Episode”).";
        let page = cx.entity().downgrade();
        ws.update(cx, |ws, cx| {
            ws.prompt(
                title,
                detail,
                suggested,
                "Add level",
                move |ws, name, window, cx| {
                    let name = name.trim().to_owned();
                    let change = LevelChange::Add { at, name: name.clone(), required };
                    ws.project.plan_levels(&change).map_err(|e| e.to_string())?;
                    let ws_handle = cx.entity().downgrade();
                    let page = page.clone();
                    window.defer(cx, move |window, cx| {
                        ws_handle
                            .update(cx, |ws, cx| {
                                if let Err(e) = ws.change_levels(change, window, cx) {
                                    ws.report(e.into(), cx);
                                } else if let Some(added) =
                                    ws.project.levels().iter().find(|l| l.name == name).map(|l| l.id.clone())
                                {
                                    page.update(cx, |page, cx| page.select_node(SchemaNode::Level(added), cx)).ok();
                                }
                            })
                            .ok();
                    });
                    Ok(())
                },
                window,
                cx,
            );
        });
    }

    pub(super) fn prompt_replace_level(&mut self, id: Slug, sole: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.upgrade() else { return };
        let Some(current) = ws.read(cx).project.levels().get(&id).map(|l| l.name.clone()) else { return };
        let title = if sole { format!("Replace “{current}”") } else { format!("Replace level “{current}”") };
        let detail = if sole {
            format!(
                "Projects need at least one level above scenes. Enter a new level name to replace {current} \
                 with a fresh ID; its sections and fields will move to the new level."
            )
        } else {
            format!(
                "Enter a new level name to replace {current} with a fresh ID; its sections and fields \
                 will move to the new level."
            )
        };
        ws.update(cx, |ws, cx| {
            ws.prompt(
                title,
                detail,
                String::new(),
                "Replace",
                move |ws, name, window, cx| {
                    let change = LevelChange::Replace { level: id.clone(), name: name.trim().to_owned() };
                    ws.project.plan_levels(&change).map_err(|e| e.to_string())?;
                    let ws_handle = cx.entity().downgrade();
                    window.defer(cx, move |window, cx| {
                        ws_handle
                            .update(cx, |ws, cx| {
                                if let Err(e) = ws.change_levels(change, window, cx) {
                                    ws.report(e.into(), cx);
                                }
                            })
                            .ok();
                    });
                    Ok(())
                },
                window,
                cx,
            );
        });
    }

    pub(super) fn render_project_root(&self, p: &Project, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let levels = p.levels();
        let full = levels.count() >= MAX_LEVELS;
        let series = levels.manuscript().is_some();
        let names: Vec<&str> = levels.iter().map(|l| l.name.as_str()).collect();

        let header = h_flex()
            .gap_2()
            .flex_wrap()
            .items_center()
            .child(div().text_base().font_semibold().child("Project"))
            .child(
                div()
                    .flex_1()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!("{} › Scene", names.join(" › "))),
            )
            .child(
                Button::new("project-add-level")
                    .debug_selector(|| "project-add-level".into())
                    .xsmall()
                    .outline()
                    .icon(IconName::Plus)
                    .label("Add top-level item")
                    .disabled(full || series)
                    .tooltip(if full {
                        FULL
                    } else if series {
                        "Manuscript is already the outermost level"
                    } else {
                        "Add a new level above the current outermost level"
                    })
                    .on_click(cx.listener(|this, _, w, cx| this.prompt_add_level(0, false, w, cx))),
            );

        let intro = div()
            .text_sm()
            .text_color(theme.muted_foreground)
            .child("Shape the levels above your scenes. Select any level or Scene in the tree to edit its rules and custom fields, or replace every default level with your own.");

        let presets = h_flex()
            .flex_wrap()
            .gap_2()
            .items_center()
            .child(div().text_xs().text_color(theme.muted_foreground).child("Presets:"))
            .children(PRESETS.iter().enumerate().map(|(ix, preset)| {
                let selector = format!("project-preset-{ix}");
                Button::new(("project-preset", ix))
                    .debug_selector(move || selector)
                    .outline()
                    .xsmall()
                    .label(preset.join(" › "))
                    .selected(!series && names == *preset)
                    .on_click(cx.listener(move |this, _, w, cx| {
                        let list = preset.iter().map(|n| (*n).to_owned()).collect();
                        this.run_level_change(LevelChange::Preset(list), w, cx);
                    }))
            }))
            .child(
                Button::new("project-series")
                    .debug_selector(|| "project-series".into())
                    .outline()
                    .xsmall()
                    .label("Series")
                    .selected(series)
                    .disabled(series || full)
                    .tooltip("Wrap the existing project in a Manuscript level for a series")
                    .on_click(cx.listener(|this, _, w, cx| {
                        let Some(ws) = this.workspace.upgrade() else { return };
                        let title = ws.read(cx).project.title().to_owned();
                        this.run_level_change(LevelChange::Series { title }, w, cx);
                    })),
            );

        let mut list = v_flex().gap_1().pt_2().child(
            div()
                .text_xs()
                .font_semibold()
                .text_color(theme.muted_foreground)
                .child("LEVELS"),
        );
        for level in levels.iter() {
            let lowest = levels.is_lowest(&level.id);
            let only = levels.count() == 1;
            let count = p.structure.sections.iter().filter(|s| s.level == level.id).count();
            let fields_count = p.manifest.manuscript.fields.iter().filter(|f| f.on_level(&level.id)).count();
            let mut meta = vec![format!("id: {}", level.id)];
            if level.role.is_some() {
                meta.push("manuscript".into());
            } else if lowest {
                meta.push("holds scenes".into());
            } else {
                meta.push(if level.required { "required".into() } else { "optional".into() });
                if !level.in_book {
                    meta.push("not in book".into());
                }
            }
            meta.push(format!("{count} {}", if count == 1 { "section" } else { "sections" }));
            if fields_count > 0 {
                meta.push(format!("{fields_count} {}", if fields_count == 1 { "field" } else { "fields" }));
            }
            let id_sel = level.id.clone();
            let id_rep = level.id.clone();
            let id_rem = level.id.clone();
            let blocked_series = lowest && levels.count() == 2 && series;
            list = list.child(
                h_flex()
                    .id(SharedString::from(format!("project-level-row-{}", level.id)))
                    .gap_2()
                    .px_2()
                    .py_1p5()
                    .rounded_sm()
                    .border_1()
                    .border_color(theme.border)
                    .items_center()
                    .child(
                        v_flex()
                            .id(SharedString::from(format!("project-level-select-{}", level.id)))
                            .flex_1()
                            .min_w_0()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.select_node(SchemaNode::Level(id_sel.clone()), cx);
                            }))
                            .child(div().text_sm().font_semibold().truncate().child(level.name.clone()))
                            .child(div().text_xs().text_color(theme.muted_foreground).truncate().child(meta.join(" · "))),
                    )
                    .child(
                        Button::new(SharedString::from(format!("project-replace-{}", level.id)))
                            .xsmall()
                            .outline()
                            .label("Replace…")
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.prompt_replace_level(id_rep.clone(), only, w, cx);
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(format!("project-remove-{}", level.id)))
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
        }

        v_flex()
            .gap_3()
            .child(header)
            .child(intro)
            .child(presets)
            .child(list)
            .child(preview::project_binder_preview(self, p, None, false, cx))
    }
}

fn new_level_name(levels: &Levels, candidates: &[&str]) -> String {
    let free = |name: &String| !levels.iter().any(|l| l.name.to_lowercase() == name.to_lowercase());
    let numbered = (2..).map(|n| format!("Level {n}"));
    candidates.iter().map(|n| (*n).to_owned()).chain(numbered).find(free).unwrap_or_default()
}
