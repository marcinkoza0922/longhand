//! Left-hand live schema tree showing Project's nested levels and Scene,
//! every Codex type, its groups and every custom field.

use std::collections::BTreeSet;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Project;
use longhand_core::levels::MAX_LEVELS;

use super::tree_rows::depth_px;
use super::{Page, SchemaNode};

impl Page {
    pub(super) fn render_tree(&self, p: &Project, cx: &Context<Self>) -> Stateful<Div> {
        let theme = cx.theme();
        let [project_color, codex_color] = crate::theme::section_colors(cx);
        let mut rows: Vec<AnyElement> = Vec::new();

        // ---- Project root ----
        let project_open = self.is_expanded("project", false);
        let levels = p.levels();
        let can_add_top = levels.count() < MAX_LEVELS && levels.manuscript().is_none();
        rows.push(self.root_row(
            "project",
            "schema-project",
            "Project",
            LucideIcon::BookOpen.path(),
            project_color,
            project_open,
            self.node == SchemaNode::Project && self.editing.is_none(),
            Some(
                Button::new("tree-add-top-level")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .tooltip(if can_add_top {
                        "Add top-level item"
                    } else if levels.manuscript().is_some() {
                        "Manuscript is already the outermost level"
                    } else {
                        "A project has four levels at most"
                    })
                    .disabled(!can_add_top)
                    .on_click(cx.listener(|this, _, w, cx| this.prompt_add_level(0, false, w, cx))),
            ),
            cx.listener(|this, _, _, cx| this.select_node(SchemaNode::Project, cx)),
            cx,
        ));

        if project_open {
            self.push_project_levels(&mut rows, p, project_color, cx);
            // Orphaned fields for removed levels.
            let mut missing = BTreeSet::new();
            for f in &p.manifest.manuscript.fields {
                if f.target != "scene"
                    && !levels.iter().any(|l| f.on_level(&l.id))
                    && missing.insert(f.target.clone())
                {
                    let target = f.target.clone();
                    let selected = self.node == SchemaNode::MissingLevel(target.clone()) && self.editing.is_none();
                    let label = format!("Missing {target}");
                    let t_click = target.clone();
                    rows.push(
                        h_flex()
                            .id(SharedString::from(format!("tree-missing-{target}")))
                            .pl(px(24.))
                            .pr_2()
                            .py_1()
                            .mx_1()
                            .gap_1p5()
                            .rounded_sm()
                            .cursor_pointer()
                            .when(selected, |row| row.bg(theme.list_active).font_semibold())
                            .hover(|row| row.bg(theme.list_hover))
                            .child(div().text_xs().text_color(theme.warning).child("●"))
                            .child(div().flex_1().min_w_0().text_sm().truncate().child(label))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.select_node(SchemaNode::MissingLevel(t_click.clone()), cx);
                            }))
                            .into_any_element(),
                    );
                }
            }
        }

        // Subtle divider between Project and Codex.
        rows.push(div().my_2().mx_3().h(px(1.)).bg(theme.border).into_any_element());

        // ---- Codex root ----
        let codex_open = self.is_expanded("codex", false);
        rows.push(self.root_row(
            "codex",
            "schema-codex",
            "Codex",
            LucideIcon::Library.path(),
            codex_color,
            codex_open,
            self.node == SchemaNode::Codex && self.editing.is_none(),
            Some(
                Button::new("schema-new")
                    .debug_selector(|| "schema-new".into())
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .tooltip("New Codex type…")
                    .on_click(cx.listener(|this, _, w, cx| {
                        if let Some(ws) = this.workspace.upgrade() {
                            ws.update(cx, |ws, cx| ws.new_schema_type(w, cx));
                        }
                    })),
            ),
            cx.listener(|this, _, _, cx| this.select_node(SchemaNode::Codex, cx)),
            cx,
        ));

        if codex_open {
            let mut any_type = false;
            for (id, ty) in p.entity_types() {
                any_type = true;
                self.push_codex_type(&mut rows, id, ty, p, codex_color, cx);
            }
            if !any_type {
                rows.push(
                    div()
                        .pl(px(28.))
                        .py_1()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("No Codex types yet.")
                        .into_any_element(),
                );
            }
        }

        v_flex()
            .id("schema-tree")
            .flex_none()
            .w(px(276.))
            .h_full()
            .border_r_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .child(
                div()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(theme.border)
                    .text_xs()
                    .font_semibold()
                    .text_color(theme.muted_foreground)
                    .child("SCHEMA TREE"),
            )
            .child(v_flex().id("schema-tree-scroll").flex_1().min_h_0().overflow_y_scroll().py_1p5().gap_0p5().children(rows))
    }

    fn push_project_levels(&self, rows: &mut Vec<AnyElement>, p: &Project, color: Hsla, cx: &Context<Self>) {
        let levels = p.levels();
        for (ix, level) in levels.iter().enumerate() {
            let depth = ix + 1;
            let key = format!("level:{}", level.id);
            let open = self.is_expanded(&key, false);
            let selected = self.node == SchemaNode::Level(level.id.clone()) && self.editing.is_none();
            let name = self.live_level_name(&level.id, &level.name, cx);
            let badge = if level.role.is_some() {
                "book"
            } else if levels.is_lowest(&level.id) {
                "holds scenes"
            } else if level.required && !level.in_book {
                "req · plan"
            } else if level.required {
                "required"
            } else if !level.in_book {
                "plan only"
            } else {
                "optional"
            };
            let id = level.id.clone();
            let target = key.clone();
            let key_toggle = key.clone();
            let selector = format!("schema-{key}");
            rows.push(self.branch_row(
                &key,
                selector,
                depth,
                &name,
                Some(badge),
                LucideIcon::Folder.path(),
                color,
                open,
                selected,
                Some(
                    Button::new(SharedString::from(format!("tree-add-{key}")))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Plus)
                        .tooltip(format!("Add field to {name}"))
                        .on_click(cx.listener(move |this, _, w, cx| {
                            cx.stop_propagation();
                            this.select_node(SchemaNode::Level(id.clone()), cx);
                            this.edit(target.clone(), None, w, cx);
                        })),
                ),
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.toggle_tree(key_toggle.clone(), false, cx);
                }),
                cx.listener({
                    let id = level.id.clone();
                    move |this, _, _, cx| this.select_node(SchemaNode::Level(id.clone()), cx)
                }),
                cx,
            ));
            if open {
                self.push_fields(rows, &key, depth + 1, SchemaNode::Level(level.id.clone()), p, cx);
            }
        }

        // Scene leaf nested below the lowest level.
        let scene_depth = levels.count() + 1;
        let scene_open = self.is_expanded("scene", false);
        let scene_selected = self.node == SchemaNode::Scene && self.editing.is_none();
        rows.push(self.branch_row(
            "scene",
            "schema-scene".into(),
            scene_depth,
            "Scene",
            Some("prose"),
            LucideIcon::FileText.path(),
            color,
            scene_open,
            scene_selected,
            Some(
                Button::new("tree-add-scene")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .tooltip("Add field to Scene")
                    .on_click(cx.listener(|this, _, w, cx| {
                        cx.stop_propagation();
                        this.select_node(SchemaNode::Scene, cx);
                        this.edit("scene".into(), None, w, cx);
                    })),
            ),
            cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.toggle_tree("scene".into(), false, cx);
            }),
            cx.listener(|this, _, _, cx| this.select_node(SchemaNode::Scene, cx)),
            cx,
        ));
        if scene_open {
            self.push_fields(rows, "scene", scene_depth + 1, SchemaNode::Scene, p, cx);
        }
    }

    fn push_codex_type(
        &self,
        rows: &mut Vec<AnyElement>,
        id: &longhand_core::Slug,
        ty: &longhand_core::entity::EntityType,
        p: &Project,
        color: Hsla,
        cx: &Context<Self>,
    ) {
        let key = format!("codex:{id}");
        let open = self.is_expanded(&key, true);
        let selected = self.node == SchemaNode::CodexType(id.clone()) && self.editing.is_none() && self.details.is_none();
        let (name, _plural, icon, groups) = self.live_type_snapshot(id, ty, cx);
        let icon_path = crate::assets::type_icon(icon.as_deref());
        let count = p.entities_of(id).len();
        let badge = if count > 0 { Some(format!("{count}")) } else { None };
        let id_add = id.clone();
        let target_add = key.clone();
        let key_toggle = key.clone();
        let id_sel = id.clone();
        rows.push(self.branch_row(
            &key,
            format!("schema-{key}"),
            1,
            &name,
            badge.as_deref(),
            icon_path,
            color,
            open,
            selected,
            Some(
                Button::new(SharedString::from(format!("tree-add-{key}")))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .tooltip(format!("Add field to {name}"))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        cx.stop_propagation();
                        this.select_node(SchemaNode::CodexType(id_add.clone()), cx);
                        this.edit(target_add.clone(), None, w, cx);
                    })),
            ),
            cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.toggle_tree(key_toggle.clone(), true, cx);
            }),
            cx.listener(move |this, _, _, cx| this.select_node(SchemaNode::CodexType(id_sel.clone()), cx)),
            cx,
        ));
        if open {
            // Groups summary row — clicking opens Type details.
            let theme = cx.theme();
            let details_active = self.details.as_ref().is_some_and(|(d, _, _, _)| d == id);
            let group_text = if groups.is_empty() {
                "Groups · none".to_owned()
            } else {
                format!("Groups · {}", groups.join(", "))
            };
            let id_grp = id.clone();
            rows.push(
                h_flex()
                    .id(SharedString::from(format!("tree-groups-{id}")))
                    .pl(px(40.))
                    .pr_2()
                    .py_0p5()
                    .mx_1()
                    .gap_1p5()
                    .rounded_sm()
                    .cursor_pointer()
                    .when(details_active, |row| row.bg(theme.list_active).font_semibold())
                    .hover(|row| row.bg(theme.list_hover))
                    .child(div().text_xs().text_color(theme.muted_foreground).child("◦"))
                    .child(div().flex_1().min_w_0().text_xs().text_color(theme.muted_foreground).truncate().child(group_text))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.select_node(SchemaNode::CodexType(id_grp.clone()), cx);
                        this.edit_details(w, cx);
                    }))
                    .into_any_element(),
            );
            self.push_fields(rows, &key, 2, SchemaNode::CodexType(id.clone()), p, cx);
        }
    }

    fn push_fields(
        &self,
        rows: &mut Vec<AnyElement>,
        target: &str,
        depth: usize,
        owner: SchemaNode,
        p: &Project,
        cx: &Context<Self>,
    ) {
        let theme = cx.theme();
        let indent = depth_px(12., depth, 14.);
        let defs = self.definitions_for(target, p);
        for field in defs {
            let active_edit = self
                .editing
                .as_ref()
                .filter(|e| e.target == target && e.original.as_ref() == Some(&field));
            let (label, kind_label) = match active_edit {
                Some(edit) => {
                    let typed = edit.name.read(cx).value().trim().to_owned();
                    let name = if typed.is_empty() { field.name.clone() } else { typed };
                    (name, edit.kind(cx).label())
                }
                None => (field.name.clone(), field.kind.label()),
            };
            let selected = active_edit.is_some();
            let owner_c = owner.clone();
            let target_c = target.to_owned();
            let field_c = field.clone();
            rows.push(self.field_row(
                &format!("tree-field-{target}-{}", field.key),
                indent,
                &label,
                kind_label,
                selected,
                false,
                cx.listener(move |this, _, w, cx| {
                    this.select_node(owner_c.clone(), cx);
                    this.edit(target_c.clone(), Some(field_c.clone()), w, cx);
                }),
                theme,
            ));
        }
        // Live preview row when adding a brand new field on this target.
        if let Some(edit) = &self.editing
            && edit.target == target
            && edit.original.is_none()
        {
            let typed = edit.name.read(cx).value().trim().to_owned();
            let label = if typed.is_empty() { "New field".to_owned() } else { typed };
            rows.push(self.field_row(
                &format!("tree-field-{target}-new"),
                indent,
                &label,
                edit.kind(cx).label(),
                true,
                true,
                |_, _, _| {},
                theme,
            ));
        }
    }
}
