//! Right-pane Project root editor and level management prompts.

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::structure::schema::LevelChange;
use longhand_core::{Project, Slug};

use super::tree_rows::{depth_px, manuscript_pill};
use super::{Page, SchemaNode};

/// Why a Project level cannot currently be deleted, or `None` if it can.
pub(super) fn level_delete_block_reason(p: &Project, id: &Slug) -> Option<String> {
    let levels = p.levels();
    if levels.has_children(id) {
        return Some("Delete or move its sublevels first".into());
    }
    let count = p.structure.sections.iter().filter(|s| &s.level == id).count();
    if count > 0 {
        let what = levels.get(id).map_or_else(|| format!("{count} sections"), |l| l.count(count));
        return Some(format!("Delete or move its {what} first"));
    }
    if levels.count() == 1 {
        return Some("A project needs at least one level".into());
    }
    None
}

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

    pub(super) fn prompt_add_level(&mut self, parent: Option<Slug>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ws) = self.workspace.upgrade() else { return };
        let levels = ws.read(cx).project.levels().clone();
        if !levels.can_add_child(parent.as_ref()) {
            self.error = Some("A manuscript has five levels at most.".into());
            cx.notify();
            return;
        }
        let (title, detail) = match parent.as_ref().and_then(|pid| levels.get(pid)) {
            Some(parent_level) => (
                format!("New sublevel of {}", parent_level.name),
                "Name, singular (for example “Chapter” or “Part”)".to_owned(),
            ),
            None => (
                "New level".to_owned(),
                "Name, singular (for example “Part”, “Act” or “Book”)".to_owned(),
            ),
        };
        let page = cx.entity().downgrade();
        ws.update(cx, |ws, cx| {
            ws.prompt(
                title,
                detail,
                String::new(),
                "Create",
                move |ws, name, window, cx| {
                    let name = name.trim().to_owned();
                    let change = LevelChange::Add { parent: parent.clone(), name: name.clone() };
                    ws.project.plan_levels(&change).map_err(|e| e.to_string())?;
                    let ws_handle = cx.entity().downgrade();
                    let page = page.clone();
                    let parent_match = parent.clone();
                    window.defer(cx, move |window, cx| {
                        ws_handle
                            .update(cx, |ws, cx| {
                                if let Err(e) = ws.change_levels(change, window, cx) {
                                    ws.report(e.into(), cx);
                                } else if let Some(added) = ws
                                    .project
                                    .levels()
                                    .iter()
                                    .find(|l| l.parent == parent_match && l.name == name)
                                    .map(|l| l.id.clone())
                                {
                                    page.update(cx, |page, cx| {
                                        if let Some(pid) = &parent_match {
                                            page.collapsed.remove(&format!("level:{pid}"));
                                        }
                                        page.select_node(SchemaNode::Level(added), cx);
                                    })
                                    .ok();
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
        let [project_color, _] = crate::theme::section_colors(cx);
        let manuscript_color = crate::theme::manuscript_color(cx);
        let levels = p.levels();

        let header = h_flex()
            .gap_2()
            .flex_wrap()
            .items_center()
            .child(div().flex_1().text_base().font_semibold().child("Project"))
            .child(
                Button::new("project-add-level")
                    .debug_selector(|| "project-add-level".into())
                    .xsmall()
                    .outline()
                    .icon(IconName::Plus)
                    .label("New level…")
                    .on_click(cx.listener(|this, _, w, cx| this.prompt_add_level(None, w, cx))),
            );

        let intro = div()
            .text_sm()
            .text_color(theme.muted_foreground)
            .child("Organize your project’s structural levels. Use + in the tree to add sublevels, drag levels to rearrange them, or select a level to edit its fields.");

        let mut list = v_flex().gap_1().pt_1().child(
            div()
                .text_xs()
                .font_semibold()
                .text_color(theme.muted_foreground)
                .child("LEVELS"),
        );
        for level in levels.tree_order() {
            let depth = levels.ancestors(&level.id).len();
            let is_ms = level.role.is_some();
            let is_leaf = levels.is_leaf(&level.id);
            let count = p.structure.sections.iter().filter(|s| s.level == level.id).count();
            let fields_count = p.manifest.manuscript.fields.iter().filter(|f| f.on_level(&level.id)).count();
            let mut meta = vec![
                if is_leaf { "text file".to_owned() } else { "folder".to_owned() },
                format!("id: {}", level.id),
            ];
            if levels.has_manuscript_ancestor(&level.id) && !level.in_book {
                meta.push("excluded from manuscript".into());
            }
            meta.push(level.count(count));
            if fields_count > 0 {
                meta.push(format!("{fields_count} {}", if fields_count == 1 { "field" } else { "fields" }));
            }
            let id_sel = level.id.clone();
            let id_del = level.id.clone();
            let block = level_delete_block_reason(p, &level.id);
            let icon_path = if is_ms {
                LucideIcon::BookMarked.path()
            } else if is_leaf {
                LucideIcon::FileText.path()
            } else {
                LucideIcon::Folder.path()
            };
            let icon_color = if is_ms { manuscript_color } else { project_color };
            let del_selector = format!("project-delete-{}", level.id);
            list = list.child(
                h_flex()
                    .id(SharedString::from(format!("project-level-row-{}", level.id)))
                    .ml(depth_px(0., depth, 16.))
                    .gap_2()
                    .px_2()
                    .py_1p5()
                    .rounded_sm()
                    .border_1()
                    .border_color(if is_ms { manuscript_color.opacity(0.45) } else { theme.border })
                    .when(is_ms, |row| row.bg(manuscript_color.opacity(0.06)))
                    .items_center()
                    .child(Icon::empty().path(icon_path).small().text_color(icon_color))
                    .child(
                        v_flex()
                            .id(SharedString::from(format!("project-level-select-{}", level.id)))
                            .flex_1()
                            .min_w_0()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.select_node(SchemaNode::Level(id_sel.clone()), cx);
                            }))
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .items_center()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_semibold()
                                            .when(is_ms, |d| d.text_color(manuscript_color))
                                            .truncate()
                                            .child(level.name.clone()),
                                    )
                                    .children(is_ms.then(|| manuscript_pill(manuscript_color))),
                            )
                            .child(div().text_xs().text_color(theme.muted_foreground).truncate().child(meta.join(" · "))),
                    )
                    .child(
                        Button::new(SharedString::from(del_selector.clone()))
                            .debug_selector(move || del_selector)
                            .xsmall()
                            .danger()
                            .label("Delete")
                            .disabled(block.is_some())
                            .tooltip(block.unwrap_or_else(|| "Delete this level".into()))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.run_level_change(LevelChange::Delete(id_del.clone()), w, cx);
                            })),
                    ),
            );
        }

        v_flex().gap_3().child(header).child(intro).child(list)
    }
}
