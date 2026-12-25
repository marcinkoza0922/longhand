//! Reparenting Codex types and reordering planning fields.

use gpui_kit::component::{ActiveTheme as _, StyledExt as _};
use gpui_kit::*;
use longhand_core::entity::builtins;
use longhand_core::{Project, Slug};

use super::{Page, SchemaNode};

/// What is being dragged inside the left-hand schema tree.
#[derive(Clone)]
pub(super) enum DraggedSchema {
    CodexType { id: Slug, name: SharedString, grip: Point<Pixels> },
}

impl DraggedSchema {
    fn label_and_grip(&self) -> (SharedString, Point<Pixels>) {
        match self {
            Self::CodexType { name, grip, .. } => (name.clone(), *grip),
        }
    }

    pub(super) fn with_grip(self, grip: Point<Pixels>) -> Self {
        match self {
            Self::CodexType { id, name, .. } => Self::CodexType { id, name, grip },
        }
    }
}

impl Render for DraggedSchema {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (label, grip) = self.label_and_grip();
        drag_chip(label, grip, cx)
    }
}

/// Where a dragged schema tree node would land.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TreeDrop {
    CodexInto(Slug),
}

/// What is being dragged inside the right-hand field list.
#[derive(Clone)]
pub(super) struct DraggedField {
    pub(super) target: String,
    pub(super) key: String,
    pub(super) name: SharedString,
    pub(super) grip: Point<Pixels>,
}

impl Render for DraggedField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        drag_chip(self.name.clone(), self.grip, cx)
    }
}

/// Where a dragged field row would land within the same target's own fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FieldDrop {
    pub(super) target: String,
    pub(super) key: String,
    pub(super) after: bool,
}

fn drag_chip(label: SharedString, grip: Point<Pixels>, cx: &App) -> Div {
    let theme = cx.theme();
    div().pl(grip.x + px(14.)).pt(grip.y + px(10.)).child(
        div()
            .px_2()
            .py_0p5()
            .max_w(px(220.))
            .truncate()
            .text_sm()
            .font_medium()
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .child(label),
    )
}

impl Page {
    pub(super) fn set_tree_drop(&mut self, next: Option<TreeDrop>, cx: &mut Context<Self>) {
        if self.tree_drop != next {
            self.tree_drop = next;
            cx.notify();
        }
    }

    pub(super) fn set_field_drop(&mut self, next: Option<FieldDrop>, cx: &mut Context<Self>) {
        if self.field_drop != next {
            self.field_drop = next;
            cx.notify();
        }
    }

    /// Resolve a proposed Codex type drop into its new parent (`Some(Some(parent))`
    /// = subtype of `parent` within the same top-level family).
    pub(super) fn resolve_codex_drop(dragged: &Slug, drop: &TreeDrop, p: &Project) -> Option<Option<Slug>> {
        if builtins::is_builtin_top_level(dragged) {
            return None;
        }
        let ty = p.entity_type(dragged)?;
        let new_parent = match drop {
            TreeDrop::CodexInto(target) => {
                if target == dragged || p.entity_type_ancestors(target).iter().any(|a| a == dragged) {
                    return None;
                }
                if p.entity_type_root(dragged) != p.entity_type_root(target) {
                    return None;
                }
                Some(target.clone())
            }
        };
        if ty.parent == new_parent {
            return None;
        }
        p.check_sibling_type_name(new_parent.as_ref(), &ty.name, Some(dragged)).ok()?;
        Some(new_parent)
    }

    /// Apply a drop in the left-hand schema tree.
    pub(super) fn handle_tree_drop(
        &mut self,
        dragged: &DraggedSchema,
        drop: TreeDrop,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tree_drop = None;
        let Some(ws) = self.workspace.upgrade() else { return };
        match dragged {
            DraggedSchema::CodexType { id, .. } => {
                let new_parent = Self::resolve_codex_drop(id, &drop, &ws.read(cx).project);
                if let Some(new_parent) = new_parent {
                    self.reparent_codex_type(id, new_parent, window, cx);
                }
            }
        }
        cx.notify();
    }

    fn reparent_codex_type(
        &mut self,
        id: &Slug,
        new_parent: Option<Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ws) = self.workspace.upgrade() else { return };
        let res = ws.update(cx, |ws, cx| {
            ws.save_both(cx)?;
            let mut ty = ws.project.entity_type(id).ok_or("This type was removed.")?.clone();
            let active_before = ws.project.entity_type_effective_fields(id);
            let next_inherited: std::collections::HashSet<String> = new_parent
                .as_ref()
                .map(|pid| {
                    ws.project
                        .entity_type_resolved_fields(pid)
                        .into_iter()
                        .map(|f| f.def.key)
                        .collect()
                })
                .unwrap_or_default();
            // Keep any previously inherited active field that the new parent
            // does not supply, and drop own fields now provided by the new parent.
            let mut next_own = Vec::new();
            for field in active_before {
                if !next_inherited.contains(&field.key) {
                    next_own.push(field);
                }
            }
            ty.parent = new_parent.clone();
            ty.fields = next_own;
            ty.hidden_fields.retain(|k| next_inherited.contains(k));
            ty.shown_fields.retain(|k| next_inherited.contains(k));
            ws.save_schema(id, ty, window, cx)
        });
        match res {
            Ok(new_id) => {
                if let Some(pid) = &new_parent {
                    self.expanded_types.insert(format!("codex:{pid}"));
                }
                if new_id != *id {
                    self.on_codex_type_renamed(id, &new_id, cx);
                } else {
                    self.select_node(SchemaNode::CodexType(new_id), cx);
                }
                self.error = None;
            }
            Err(e) => {
                self.error = Some(e);
            }
        }
        cx.notify();
    }

    /// Reorder an own field within the same target via drag-and-drop.
    pub(super) fn handle_field_drop(
        &mut self,
        dragged: &DraggedField,
        onto_key: &str,
        after: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.field_drop = None;
        if dragged.key == onto_key {
            cx.notify();
            return;
        }
        let Some(ws) = self.workspace.upgrade() else { return };
        let before = self.definitions(&ws.read(cx).project);
        let Some(from_ix) = before.iter().position(|f| f.target == dragged.target && f.key == dragged.key) else {
            cx.notify();
            return;
        };
        let mut fields = before.clone();
        let moved = fields.remove(from_ix);
        let Some(onto_ix) = fields.iter().position(|f| f.target == dragged.target && f.key == onto_key) else {
            cx.notify();
            return;
        };
        let insert_ix = if after { onto_ix + 1 } else { onto_ix };
        fields.insert(insert_ix, moved);
        if fields != before {
            self.apply(&before, fields, false, None, window, cx);
        } else {
            cx.notify();
        }
    }
}
