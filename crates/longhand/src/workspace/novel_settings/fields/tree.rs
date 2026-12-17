//! Left-hand live schema tree showing Project's nested levels and Scene,
//! and every Codex type with its nested subtypes. Supports drag-and-drop
//! reparenting and reordering in both trees.

use std::collections::BTreeSet;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::{Project, Slug};

use super::dragging::{DraggedSchema, TreeDrop};
use super::tree_rows::{BranchStyle, DropMark};
use super::{Page, SchemaNode};

impl Page {
    pub(super) fn render_tree(&self, p: &Project, cx: &Context<Self>) -> Stateful<Div> {
        let theme = cx.theme();
        let [project_color, codex_color] = crate::theme::section_colors(cx);
        let manuscript_color = crate::theme::manuscript_color(cx);
        let mut rows: Vec<AnyElement> = Vec::new();

        // ---- Project root ----
        let project_open = self.is_expanded("project", false);
        let levels = p.levels();
        let project_root = self
            .root_row(
                "project",
                "schema-project",
                "Project",
                LucideIcon::BookOpen.path(),
                project_color,
                project_open,
                self.node == SchemaNode::Project,
                self.tree_drop == Some(TreeDrop::ProjectRoot),
                Some(
                    Button::new("tree-add-top-level")
                        .debug_selector(|| "tree-add-top-level".into())
                        .ghost()
                        .xsmall()
                        .icon(IconName::Plus)
                        .tooltip("New level…")
                        .on_click(cx.listener(|this, _, w, cx| {
                            cx.stop_propagation();
                            this.prompt_add_level(None, w, cx);
                        })),
                ),
                cx.listener(|this, _, _, cx| this.select_node(SchemaNode::Project, cx)),
                cx,
            )
            .on_drag_move(cx.listener(|this, event: &DragMoveEvent<DraggedSchema>, _, cx| {
                let inside = event.bounds.contains(&event.event.position);
                if !inside {
                    if this.tree_drop == Some(TreeDrop::ProjectRoot) {
                        this.set_tree_drop(None, cx);
                    }
                    return;
                }
                let valid = matches!(event.drag(cx), DraggedSchema::Level { id, .. } if this
                    .workspace
                    .upgrade()
                    .is_some_and(|ws| Self::resolve_level_drop(id, &TreeDrop::ProjectRoot, &ws.read(cx).project).is_some()));
                this.set_tree_drop(valid.then_some(TreeDrop::ProjectRoot), cx);
            }))
            .on_drop(cx.listener(|this, dragged: &DraggedSchema, w, cx| {
                this.handle_tree_drop(dragged, TreeDrop::ProjectRoot, w, cx);
            }));
        rows.push(project_root.into_any_element());

        if project_open {
            for level in levels.children(None) {
                self.push_project_level(&mut rows, level, 1, p, project_color, manuscript_color, cx);
            }
            // Scene leaf at the bottom of Project (applies to every scene in the project).
            let scene_selected = self.node == SchemaNode::Scene;
            rows.push(
                self.branch_row(
                    "scene",
                    "schema-scene".into(),
                    1,
                    "Scene",
                    BranchStyle {
                        icon_path: LucideIcon::FileText.path(),
                        icon_color: project_color,
                        label_color: None,
                        manuscript_pill: None,
                        count_badge: None,
                        drop_mark: DropMark::None,
                    },
                    false,
                    false,
                    scene_selected,
                    None,
                    |_, _, _| {},
                    cx.listener(|this, _, _, cx| this.select_node(SchemaNode::Scene, cx)),
                    cx,
                )
                .into_any_element(),
            );
            // Orphaned fields for removed levels.
            let mut missing = BTreeSet::new();
            for f in &p.manifest.manuscript.fields {
                if f.target != "scene"
                    && !levels.iter().any(|l| f.on_level(&l.id))
                    && missing.insert(f.target.clone())
                {
                    let target = f.target.clone();
                    let selected = self.node == SchemaNode::MissingLevel(target.clone());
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
        let codex_root = self
            .root_row(
                "codex",
                "schema-codex",
                "Codex",
                LucideIcon::Library.path(),
                codex_color,
                codex_open,
                self.node == SchemaNode::Codex,
                self.tree_drop == Some(TreeDrop::CodexRoot),
                Some(
                    Button::new("schema-new")
                        .debug_selector(|| "schema-new".into())
                        .ghost()
                        .xsmall()
                        .icon(IconName::Plus)
                        .tooltip("New Codex type…")
                        .on_click(cx.listener(|this, _, w, cx| {
                            cx.stop_propagation();
                            if let Some(ws) = this.workspace.upgrade() {
                                ws.update(cx, |ws, cx| ws.new_schema_type(w, cx));
                            }
                        })),
                ),
                cx.listener(|this, _, _, cx| this.select_node(SchemaNode::Codex, cx)),
                cx,
            )
            .on_drag_move(cx.listener(|this, event: &DragMoveEvent<DraggedSchema>, _, cx| {
                let inside = event.bounds.contains(&event.event.position);
                if !inside {
                    if this.tree_drop == Some(TreeDrop::CodexRoot) {
                        this.set_tree_drop(None, cx);
                    }
                    return;
                }
                let valid = matches!(event.drag(cx), DraggedSchema::CodexType { id, .. } if this
                    .workspace
                    .upgrade()
                    .is_some_and(|ws| Self::resolve_codex_drop(id, &TreeDrop::CodexRoot, &ws.read(cx).project).is_some()));
                this.set_tree_drop(valid.then_some(TreeDrop::CodexRoot), cx);
            }))
            .on_drop(cx.listener(|this, dragged: &DraggedSchema, w, cx| {
                this.handle_tree_drop(dragged, TreeDrop::CodexRoot, w, cx);
            }));
        rows.push(codex_root.into_any_element());

        if codex_open {
            let roots = p.entity_type_children(None);
            if roots.is_empty() {
                rows.push(
                    div()
                        .pl(px(28.))
                        .py_1()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("No Codex types yet.")
                        .into_any_element(),
                );
            } else {
                for (id, ty) in roots {
                    self.push_codex_type(&mut rows, id, ty, 1, p, codex_color, cx);
                }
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
            .child(
                v_flex()
                    .id("schema-tree-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .py_1p5()
                    .gap_0p5()
                    .children(rows),
            )
    }

    #[expect(clippy::too_many_arguments, reason = "recursive Project level tree builder")]
    fn push_project_level(
        &self,
        rows: &mut Vec<AnyElement>,
        level: &longhand_core::levels::Level,
        depth: usize,
        p: &Project,
        project_color: Hsla,
        manuscript_color: Hsla,
        cx: &Context<Self>,
    ) {
        let levels = p.levels();
        let children = levels.children(Some(&level.id));
        let has_children = !children.is_empty();
        let key = format!("level:{}", level.id);
        let open = has_children && self.is_expanded(&key, false);
        let selected = self.node == SchemaNode::Level(level.id.clone());
        let name = self.live_level_name(&level.id, &level.name, cx);
        let is_ms = level.role.is_some();
        let can_add = levels.can_add_child(Some(&level.id));
        let add_selector = format!("tree-add-{key}");
        let id_add = level.id.clone();
        let key_toggle = key.clone();
        let id_sel = level.id.clone();
        let drop_mark = match &self.tree_drop {
            Some(TreeDrop::LevelBefore(t)) if t == &level.id => DropMark::Before,
            Some(TreeDrop::LevelInto(t)) if t == &level.id => DropMark::Into,
            Some(TreeDrop::LevelAfter(t)) if t == &level.id => DropMark::After,
            _ => DropMark::None,
        };
        let style = BranchStyle {
            icon_path: if is_ms { LucideIcon::BookMarked.path() } else { LucideIcon::Folder.path() },
            icon_color: if is_ms { manuscript_color } else { project_color },
            label_color: is_ms.then_some(manuscript_color),
            manuscript_pill: is_ms.then_some(manuscript_color),
            count_badge: None,
            drop_mark,
        };
        let drag_payload = DraggedSchema::Level {
            id: level.id.clone(),
            name: SharedString::from(name.clone()),
            grip: Point::default(),
        };
        let target_move = level.id.clone();
        let target_drop = level.id.clone();
        let row = self
            .branch_row(
                &key,
                format!("schema-{key}"),
                depth,
                &name,
                style,
                has_children,
                open,
                selected,
                Some(
                    Button::new(SharedString::from(add_selector.clone()))
                        .debug_selector(move || add_selector)
                        .ghost()
                        .xsmall()
                        .icon(IconName::Plus)
                        .disabled(!can_add)
                        .tooltip(if can_add {
                            format!("Add sublevel to {name}")
                        } else {
                            "A manuscript has four levels at most".to_owned()
                        })
                        .on_click(cx.listener(move |this, _, w, cx| {
                            cx.stop_propagation();
                            this.prompt_add_level(Some(id_add.clone()), w, cx);
                        })),
                ),
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.toggle_tree(key_toggle.clone(), false, cx);
                }),
                cx.listener(move |this, _, _, cx| this.select_node(SchemaNode::Level(id_sel.clone()), cx)),
                cx,
            )
            .on_drag(drag_payload, |dragged, grip, _, cx| cx.new(|_| dragged.clone().with_grip(grip)))
            .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedSchema>, _, cx| {
                let inside = event.bounds.contains(&event.event.position);
                if !inside {
                    let is_mine = matches!(
                        &this.tree_drop,
                        Some(TreeDrop::LevelBefore(t) | TreeDrop::LevelInto(t) | TreeDrop::LevelAfter(t))
                            if t == &target_move
                    );
                    if is_mine {
                        this.set_tree_drop(None, cx);
                    }
                    return;
                }
                let DraggedSchema::Level { id, .. } = event.drag(cx) else { return };
                let candidate = level_drop_zone(&target_move, event.bounds, event.event.position.y);
                let valid = this
                    .workspace
                    .upgrade()
                    .is_some_and(|ws| Self::resolve_level_drop(id, &candidate, &ws.read(cx).project).is_some());
                this.set_tree_drop(valid.then_some(candidate), cx);
            }))
            .on_drop(cx.listener(move |this, dragged: &DraggedSchema, w, cx| {
                let drop = match this.tree_drop.clone() {
                    Some(d @ (TreeDrop::LevelBefore(_) | TreeDrop::LevelInto(_) | TreeDrop::LevelAfter(_))) => d,
                    _ => TreeDrop::LevelInto(target_drop.clone()),
                };
                this.handle_tree_drop(dragged, drop, w, cx);
            }));
        rows.push(row.into_any_element());

        if open {
            for child in children {
                self.push_project_level(rows, child, depth + 1, p, project_color, manuscript_color, cx);
            }
        }
    }

    #[expect(clippy::too_many_arguments, reason = "recursive Codex type tree builder")]
    fn push_codex_type(
        &self,
        rows: &mut Vec<AnyElement>,
        id: &Slug,
        ty: &longhand_core::entity::EntityType,
        depth: usize,
        p: &Project,
        color: Hsla,
        cx: &Context<Self>,
    ) {
        let key = format!("codex:{id}");
        let children = p.entity_type_children(Some(id));
        let has_children = !children.is_empty();
        let open = has_children && self.is_expanded(&key, true);
        let selected = self.node == SchemaNode::CodexType(id.clone());
        let icon_path = crate::assets::type_icon(p.entity_type_effective_icon(id));
        let count = p.entities_in_subtree(id).len();
        let badge = (count > 0).then(|| format!("{count}"));
        let id_add = id.clone();
        let add_selector = format!("tree-add-{key}");
        let key_toggle = key.clone();
        let id_sel = id.clone();
        let drop_mark = if self.tree_drop == Some(TreeDrop::CodexInto(id.clone())) {
            DropMark::Into
        } else {
            DropMark::None
        };
        let drag_payload = DraggedSchema::CodexType {
            id: id.clone(),
            name: SharedString::from(ty.name.clone()),
            grip: Point::default(),
        };
        let target_move = id.clone();
        let target_drop = id.clone();
        let row = self
            .branch_row(
                &key,
                format!("schema-{key}"),
                depth,
                &ty.name,
                BranchStyle {
                    icon_path,
                    icon_color: color,
                    label_color: None,
                    manuscript_pill: None,
                    count_badge: badge,
                    drop_mark,
                },
                has_children,
                open,
                selected,
                Some(
                    Button::new(SharedString::from(add_selector.clone()))
                        .debug_selector(move || add_selector)
                        .ghost()
                        .xsmall()
                        .icon(IconName::Plus)
                        .tooltip(format!("Add subtype to {}", ty.name))
                        .on_click(cx.listener(move |this, _, w, cx| {
                            cx.stop_propagation();
                            if let Some(ws) = this.workspace.upgrade() {
                                ws.update(cx, |ws, cx| ws.new_schema_subtype(Some(id_add.clone()), w, cx));
                            }
                        })),
                ),
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.toggle_tree(key_toggle.clone(), true, cx);
                }),
                cx.listener(move |this, _, _, cx| this.select_node(SchemaNode::CodexType(id_sel.clone()), cx)),
                cx,
            )
            .on_drag(drag_payload, |dragged, grip, _, cx| cx.new(|_| dragged.clone().with_grip(grip)))
            .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<DraggedSchema>, _, cx| {
                let inside = event.bounds.contains(&event.event.position);
                if !inside {
                    if this.tree_drop == Some(TreeDrop::CodexInto(target_move.clone())) {
                        this.set_tree_drop(None, cx);
                    }
                    return;
                }
                let DraggedSchema::CodexType { id, .. } = event.drag(cx) else { return };
                let candidate = TreeDrop::CodexInto(target_move.clone());
                let valid = this
                    .workspace
                    .upgrade()
                    .is_some_and(|ws| Self::resolve_codex_drop(id, &candidate, &ws.read(cx).project).is_some());
                this.set_tree_drop(valid.then_some(candidate), cx);
            }))
            .on_drop(cx.listener(move |this, dragged: &DraggedSchema, w, cx| {
                this.handle_tree_drop(dragged, TreeDrop::CodexInto(target_drop.clone()), w, cx);
            }));
        rows.push(row.into_any_element());
        if open {
            for (child_id, child_ty) in children {
                self.push_codex_type(rows, child_id, child_ty, depth + 1, p, color, cx);
            }
        }
    }
}

/// Top 25% of a level row inserts before it, bottom 25% after it, middle 50%
/// reparents inside it.
fn level_drop_zone(target: &Slug, bounds: Bounds<Pixels>, y: Pixels) -> TreeDrop {
    let h = bounds.size.height;
    if h <= px(0.) {
        return TreeDrop::LevelInto(target.clone());
    }
    let rel = (y - bounds.top()) / h;
    if rel < 0.25 {
        TreeDrop::LevelBefore(target.clone())
    } else if rel > 0.75 {
        TreeDrop::LevelAfter(target.clone())
    } else {
        TreeDrop::LevelInto(target.clone())
    }
}
