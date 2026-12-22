//! Flat manuscript field targets and the nested, editable Codex types.

use std::collections::BTreeSet;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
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
        let mut rows: Vec<AnyElement> = Vec::new();

        // ---- Project root ----
        let project_open = self.is_expanded("project", false);
        let levels = p.levels();
        let project_root = self
            .root_row(
                "project",
                "schema-project",
                "Manuscript",
                LucideIcon::BookOpen.path(),
                project_color,
                project_open,
                self.node == SchemaNode::Project,
                false,
                None,
                cx.listener(|this, _, _, cx| this.select_node(SchemaNode::Project, cx)),
                cx,
            );
        rows.push(project_root.into_any_element());

        if project_open {
            // Standard manuscript planning targets are Folder and Document, plus any
            // legacy level target that already has custom fields defined on disk.
            let visible_levels: Vec<_> = levels
                .field_types()
                .filter(|level| {
                    matches!(level.id.as_str(), "folder" | "document")
                        || p.manifest.manuscript.fields.iter().any(|f| f.on_level(&level.id))
                })
                .collect();
            for level in visible_levels {
                let id = level.id.clone();
                let key = format!("level:{id}");
                let count = self.definitions_for(&key, p).len();
                let icon = match id.as_str() {
                    "folder" => LucideIcon::Folder,
                    "document" | "scene" => LucideIcon::FileText,
                    _ => LucideIcon::BookOpen,
                };
                rows.push(self.branch_row(
                    &key, format!("schema-{key}"), 1, &level.name,
                    BranchStyle {
                        icon_path: icon.path(), icon_color: project_color, label_color: None,
                        count_badge: (count > 0).then(|| count.to_string()), drop_mark: DropMark::None,
                    },
                    false, false, self.node == SchemaNode::Level(id.clone()), None,
                    |_, _, _| {},
                    cx.listener(move |this, _, _, cx| this.select_node(SchemaNode::Level(id.clone()), cx)), cx,
                ).into_any_element());
            }
            // Orphaned fields for removed levels (or legacy "scene" fields when no `scene` level exists).
            let mut missing = BTreeSet::new();
            for f in &p.manifest.manuscript.fields {
                let known = levels.field_types().any(|l| f.on_level(&l.id))
                    || (f.target == "scene" && levels.field_types().any(|l| l.id.as_str() == "scene"));
                if !known && missing.insert(f.target.clone()) {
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
                    .flex_1()
                    .min_h_0()
                    .py_1p5()
                    .pr_3()
                    .gap_0p5()
                    .children(rows)
                    .overflow_y_scrollbar()
                    .id("schema-tree-scroll"),
            )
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
                let DraggedSchema::CodexType { id, .. } = event.drag(cx);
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
