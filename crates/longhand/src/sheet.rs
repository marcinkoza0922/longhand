//! Entity sheets in the editor area: a form for the type's fields above the
//! sheet's prose (`docs/design.md` §3, Entity sheets).
//!
//! STUB: the interface the workspace uses. Implemented by the sheet agent.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::entity::{EntityMeta, EntityType};

use crate::bible::Cards;
use crate::editor::{SceneEditor, ViewMode};

pub const CONTEXT: &str = "EntitySheet";

pub enum EntitySheetEvent {
    /// A field or the prose changed; the workspace saves after a pause.
    Changed,
    /// The prose editor's selection moved.
    SelectionChanged,
    /// The writer asked to open another entity (a reference field, a link).
    OpenEntity(Slug),
}

pub struct EntitySheet {
    meta: EntityMeta,
    body: Entity<SceneEditor>,
}

impl EventEmitter<EntitySheetEvent> for EntitySheet {}

impl EntitySheet {
    /// `ty` is `None` when the sheet's type file is missing; the sheet then
    /// shows the fields it has as plain text.
    pub fn new(
        meta: EntityMeta,
        prose: &str,
        ty: Option<EntityType>,
        cards: Cards,
        view: ViewMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let _ = (ty, cards);
        let body = cx.new(|cx| SceneEditor::new(prose, view, window, cx));
        Self { meta, body }
    }

    pub fn id(&self) -> &Slug {
        &self.meta.id
    }

    /// The metadata as edited in the form.
    pub fn meta(&self, _cx: &App) -> EntityMeta {
        self.meta.clone()
    }

    pub fn prose(&self, cx: &App) -> String {
        self.body.read(cx).text(cx)
    }

    /// The prose editor, for word counts, cursor and modal state.
    pub fn body(&self) -> &Entity<SceneEditor> {
        &self.body
    }

    /// After the project's entities change (names for reference fields, links).
    pub fn set_cards(&mut self, cards: Cards, cx: &mut Context<Self>) {
        let _ = (cards, cx);
    }

    /// After the entity was saved or marked confirmed elsewhere; updates what
    /// the header shows without touching the form's inputs.
    pub fn set_provenance(&mut self, provenance: longhand_core::entity::Provenance, cx: &mut Context<Self>) {
        self.meta.provenance = provenance;
        cx.notify();
    }

    /// After the entity's id changed (Change ID…).
    pub fn set_id(&mut self, id: Slug, cx: &mut Context<Self>) {
        self.meta.id = id;
        cx.notify();
    }

    pub fn set_view(&mut self, view: ViewMode, cx: &mut Context<Self>) {
        self.body.update(cx, |b, cx| b.set_view(view, cx));
    }

    /// Focus the prose.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.body.update(cx, |b, cx| b.focus(window, cx));
    }

    /// Focus the name field, for a new entity.
    pub fn focus_name(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus(window, cx);
    }
}

impl Render for EntitySheet {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().key_context(CONTEXT).child(self.body.clone())
    }
}
