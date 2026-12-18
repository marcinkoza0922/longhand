//! Split tree-based schema editor for Project structure, planning fields and
//! Codex types (`docs/design/ui/novel-settings.md`).

use std::collections::HashSet;

use gpui_kit::component::input::InputState;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::entity::EntityType;
use longhand_core::fields::Field;
use longhand_core::{Project, Slug};

use super::super::Workspace;
use crate::workspace::{Doc, doc::NoteDoc};

mod codex;
pub(in crate::workspace) use codex::codex_delete_block_reason;
mod dragging;
mod editor;
mod field_dialog;
mod level;
mod list;
mod project;
mod tree;
mod tree_rows;

/// What is selected in the left-hand schema tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum SchemaNode {
    Project,
    Level(Slug),
    MissingLevel(String),
    Codex,
    CodexType(Slug),
}

impl SchemaNode {
    pub(super) fn from_target(target: &str) -> Self {
        if target == "project" {
            return Self::Project;
        }
        if target == "codex" {
            return Self::Codex;
        }
        if target == "scene"
            && let Ok(slug) = Slug::new("scene")
        {
            return Self::Level(slug);
        }
        if let Some(id) = target.strip_prefix("level:")
            && let Ok(slug) = Slug::new(id)
        {
            return Self::Level(slug);
        }
        if let Some(id) = target.strip_prefix("codex:")
            && let Ok(slug) = Slug::new(id)
        {
            return Self::CodexType(slug);
        }
        Self::MissingLevel(target.to_owned())
    }
}

pub(in crate::workspace) struct Page {
    workspace: WeakEntity<Workspace>,
    node: SchemaNode,
    /// Tree keys that the user explicitly collapsed.
    collapsed: HashSet<String>,
    /// Tree keys of Codex types that the user explicitly expanded.
    expanded_types: HashSet<String>,
    /// Expand ancestor Codex types of `node` on the next render (avoids
    /// re-entering `Workspace` when `select` is called during an update).
    expand_selected_ancestors: bool,
    /// Live name input for the currently selected Project level.
    level_name: Option<(Slug, Entity<InputState>, Subscription)>,
    /// Active drop highlight in the left-hand schema tree.
    tree_drop: Option<dragging::TreeDrop>,
    /// Active drop highlight in the right-hand field list.
    field_drop: Option<dragging::FieldDrop>,
    error: Option<String>,
}

impl Page {
    pub(super) fn new(workspace: WeakEntity<Workspace>) -> Self {
        Self {
            workspace,
            node: SchemaNode::Project,
            collapsed: HashSet::new(),
            expanded_types: HashSet::new(),
            expand_selected_ancestors: false,
            level_name: None,
            tree_drop: None,
            field_drop: None,
            error: None,
        }
    }

    pub(in crate::workspace) fn select(&mut self, target: String, cx: &mut Context<Self>) {
        self.node = SchemaNode::from_target(&target);
        self.expand_selected_ancestors = matches!(self.node, SchemaNode::CodexType(_));
        self.level_name = None;
        self.error = None;
        cx.notify();
    }

    pub(super) fn select_node(&mut self, node: SchemaNode, cx: &mut Context<Self>) {
        if self.node != node {
            self.level_name = None;
        }
        self.expand_selected_ancestors = matches!(node, SchemaNode::CodexType(_));
        self.node = node;
        self.error = None;
        cx.notify();
    }

    pub(in crate::workspace) fn set_error(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }

    pub(in crate::workspace) fn on_levels_changed(
        &mut self,
        replaced: Option<&(Slug, Slug)>,
        cx: &mut Context<Self>,
    ) {
        if let Some((old, new)) = replaced
            && self.node == SchemaNode::Level(old.clone())
        {
            self.node = SchemaNode::Level(new.clone());
            self.level_name = None;
        }
        self.error = None;
        cx.notify();
    }

    pub(in crate::workspace) fn on_codex_type_renamed(&mut self, old: &Slug, new: &Slug, cx: &mut Context<Self>) {
        if self.node == SchemaNode::CodexType(old.clone()) {
            self.node = SchemaNode::CodexType(new.clone());
            self.expanded_types.insert(format!("codex:{new}"));
        }
        cx.notify();
    }

    pub(in crate::workspace) fn on_codex_type_deleted(
        &mut self,
        id: &Slug,
        reassigned_to: Option<&Slug>,
        cx: &mut Context<Self>,
    ) {
        if self.node == SchemaNode::CodexType(id.clone()) {
            self.node = reassigned_to.cloned().map_or(SchemaNode::Codex, SchemaNode::CodexType);
            if let SchemaNode::CodexType(next) = &self.node {
                self.expanded_types.insert(format!("codex:{next}"));
            }
        }
        self.error = None;
        cx.notify();
    }

    pub(super) fn codex_id(&self) -> Option<Slug> {
        match &self.node {
            SchemaNode::CodexType(id) => Some(id.clone()),
            SchemaNode::Project
            | SchemaNode::Level(_)
            | SchemaNode::MissingLevel(_)
            | SchemaNode::Codex => None,
        }
    }

    pub(super) fn definitions(&self, p: &Project) -> Vec<Field> {
        if let Some(id) = self.codex_id() {
            let target = format!("codex:{id}");
            return p
                .entity_type(&id)
                .into_iter()
                .flat_map(|ty| &ty.fields)
                .map(|def| def.field(&target))
                .collect();
        }
        p.manifest.manuscript.fields.clone()
    }

    pub(super) fn definitions_for(&self, target: &str, p: &Project) -> Vec<Field> {
        if let Some(id) = target.strip_prefix("codex:").and_then(|s| Slug::new(s).ok()) {
            return p
                .entity_type(&id)
                .into_iter()
                .flat_map(|ty| &ty.fields)
                .map(|def| def.field(target))
                .collect();
        }
        p.manifest
            .manuscript
            .fields
            .iter()
            .filter(|f| f.target == target || (target == "level:scene" && f.target == "scene"))
            .cloned()
            .collect()
    }

    pub(super) fn target_title(&self, target: &str, p: &Project) -> String {
        if target == "scene" {
            return "Scene".into();
        }
        if let Some(id) = target.strip_prefix("codex:").and_then(|s| Slug::new(s).ok())
            && let Some(ty) = p.entity_type(&id)
        {
            return ty.name.clone();
        }
        p.levels()
            .iter()
            .find(|level| target.strip_prefix("level:") == Some(level.id.as_str()))
            .map_or_else(|| format!("Missing {target}"), |l| l.name.clone())
    }

    /// Live display name for a level (including unsaved edits in `level_name`).
    pub(super) fn live_level_name(&self, id: &Slug, fallback: &str, cx: &App) -> String {
        if let Some((active, input, _)) = &self.level_name
            && active == id
        {
            let typed = input.read(cx).value().trim().to_owned();
            if !typed.is_empty() {
                return typed;
            }
        }
        fallback.to_owned()
    }

    /// Toggle collapse/expand on a tree row.
    pub(super) fn toggle_tree(&mut self, key: String, is_codex_type: bool, cx: &mut Context<Self>) {
        if is_codex_type {
            if !self.expanded_types.remove(&key) {
                self.expanded_types.insert(key);
            }
        } else if !self.collapsed.remove(&key) {
            self.collapsed.insert(key);
        }
        cx.notify();
    }

    pub(super) fn is_expanded(&self, key: &str, is_codex_type: bool) -> bool {
        if is_codex_type {
            self.expanded_types.contains(key)
        } else {
            !self.collapsed.contains(key)
        }
    }
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(ws) = self.workspace.upgrade() else {
            return v_flex().size_full();
        };
        let project_levels_missing = match &self.node {
            SchemaNode::Level(id) => ws.read(cx).project.levels().get(id).is_none(),
            SchemaNode::CodexType(id) => ws.read(cx).project.entity_type(id).is_none(),
            SchemaNode::Project | SchemaNode::MissingLevel(_) | SchemaNode::Codex => false,
        };
        if project_levels_missing {
            match &self.node {
                SchemaNode::Level(_) => {
                    self.node = SchemaNode::Project;
                    self.level_name = None;
                }
                SchemaNode::CodexType(_) => {
                    self.node = SchemaNode::Codex;
                }
                SchemaNode::Project | SchemaNode::MissingLevel(_) | SchemaNode::Codex => {}
            }
        }
        if let SchemaNode::Level(id) = self.node.clone() {
            let current_name = ws.read(cx).project.levels().get(&id).map(|l| l.name.clone());
            if let Some(name) = current_name {
                self.ensure_level_input(id, name, window, cx);
            }
        }

        if std::mem::take(&mut self.expand_selected_ancestors)
            && let SchemaNode::CodexType(id) = &self.node
        {
            for anc in ws.read(cx).project.entity_type_ancestors(id) {
                self.expanded_types.insert(format!("codex:{anc}"));
            }
        }
        if !cx.has_active_drag() && (self.tree_drop.is_some() || self.field_drop.is_some()) {
            self.tree_drop = None;
            self.field_drop = None;
        }
        let p = &ws.read(cx).project;
        let tree = self.render_tree(p, cx);
        let detail = match self.node.clone() {
            SchemaNode::Project => self.render_project_root(p, cx),
            SchemaNode::Level(id) => self.render_level_detail(&id, p, cx),
            SchemaNode::MissingLevel(target) => self.render_missing_detail(&target, p, cx),
            SchemaNode::Codex => self.render_codex_root(p, cx),
            SchemaNode::CodexType(id) => self.render_codex_type(&id, p, cx),
        };
        let error = self.error.clone().map(|e| {
            div()
                .mt_2()
                .px_3()
                .py_2()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().danger)
                .text_sm()
                .text_color(cx.theme().danger)
                .child(e)
        });
        let right = v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .px_5()
            .py_4()
            .gap_3()
            .child(detail)
            .children(error)
            .overflow_y_scrollbar()
            .id("schema-detail-scroll");
        h_flex().size_full().items_start().child(tree).child(right)
    }
}

impl Workspace {
    pub(super) fn save_schema(
        &mut self,
        id: &Slug,
        ty: EntityType,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Slug, String> {
        let old = self
            .project
            .entity_type(id)
            .ok_or("Type removed.")?
            .plural
            .clone();
        let new_plural = ty.plural.clone();
        let new_id = self.project.save_entity_type(id, ty).map_err(|e| e.to_string())?;
        if new_id != *id {
            self.documents_moved(|item| {
                (item == &crate::binder::BinderRef::EntityType(id.clone()))
                    .then(|| crate::binder::BinderRef::EntityType(new_id.clone()))
            });
            // Reload open sheets in case their `type:` frontmatter changed on disk.
            if let Some(crate::binder::BinderRef::Entity(eid)) = self.pane.target().cloned()
                && self.project.entity(&eid).is_some()
            {
                self.close_open(cx);
                self.open_entity(eid, false, window, cx);
            }
        }
        for pane in self.panes() {
            let (sheet, schema) = match pane.open.as_ref().map(|o| &o.doc) {
                Some(Doc::Entity(sheet))
                    if sheet
                        .read(cx)
                        .entity_type()
                        .and_then(|t| t.id.as_ref())
                        .is_some_and(|open_id| self.project.entity_type_is_or_subtype_of(open_id, &new_id)) =>
                {
                    let open_id = sheet.read(cx).meta(cx).kind;
                    (sheet, self.project.resolved_entity_type(&open_id))
                }
                Some(Doc::Note(NoteDoc::Fields { sheet, meta }))
                    if meta
                        .kind()
                        .is_some_and(|open_id| self.project.entity_type_is_or_subtype_of(&open_id, &new_id)) =>
                {
                    (sheet, self.note_type(meta))
                }
                _ => continue,
            };
            if let Some(schema) = schema {
                sheet.update(cx, |sheet, cx| sheet.set_schema(schema, &self.project, window, cx));
            }
        }
        self.codex_changed(cx);
        self.search_changed(cx);
        self.refresh_planning(cx);
        if old != new_plural {
            self.commit_move(&format!("codex/{old}"), &format!("codex/{new_plural}"), cx);
        } else {
            self.schedule_commit(cx);
        }
        Ok(new_id)
    }
}
