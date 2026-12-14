//! The entity type editor: a type's name and its fields
//! (`bible/types/<id>.toml`, `docs/design.md` §3).
//!
//! STUB: the interface the workspace uses. Implemented by the sheet agent.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::EntityType;

pub const CONTEXT: &str = "TypeEditor";

pub enum TypeEditorEvent {
    /// The definition changed; the workspace saves after a pause.
    Changed,
}

pub struct TypeEditor {
    id: Slug,
    ty: EntityType,
    focus: FocusHandle,
}

impl EventEmitter<TypeEditorEvent> for TypeEditor {}

impl TypeEditor {
    /// `entities` is how many sheets use the type, shown for context.
    pub fn new(id: Slug, ty: EntityType, entities: usize, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let _ = (entities, window);
        Self { id, ty, focus: cx.focus_handle() }
    }

    pub fn id(&self) -> &Slug {
        &self.id
    }

    pub fn set_id(&mut self, id: Slug, cx: &mut Context<Self>) {
        self.id = id;
        cx.notify();
    }

    /// The definition as edited, or why it can't be saved yet (an empty
    /// name, a duplicate or invalid field key, an invalid plural).
    pub fn entity_type(&self, _cx: &App) -> Result<EntityType, String> {
        Ok(self.ty.clone())
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
    }
}

impl Render for TypeEditor {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().key_context(CONTEXT).track_focus(&self.focus).child(self.ty.name.clone())
    }
}
