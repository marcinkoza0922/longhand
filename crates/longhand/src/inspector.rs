//! The inspector: the right panel, showing context for the open item
//! (`docs/design.md` §8, Layout).
//!
//! STUB: the interface the workspace uses. Implemented by the inspector agent.

use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::scene::SceneMeta;

use crate::bible::Cards;
use crate::binder::BinderRef;

pub const CONTEXT: &str = "Inspector";

/// What the inspector shows. Built by the workspace from the project.
#[derive(Clone)]
pub enum Subject {
    None,
    Scene(SceneInfo),
    Entity(EntityInfo),
}

#[derive(Clone)]
pub struct SceneInfo {
    pub meta: SceneMeta,
    /// The chapter's title; `None` for an unplaced scene.
    pub chapter: Option<String>,
    pub words: usize,
    /// Entities mentioned in the scene's prose (as saved), most mentioned first.
    pub mentions: Vec<(Slug, usize)>,
    /// Names in the prose that more than one entity uses: the name, the
    /// entities, and how often it occurs.
    pub ambiguous: Vec<(String, Vec<Slug>, usize)>,
}

#[derive(Clone)]
pub struct EntityInfo {
    pub id: Slug,
    /// Scenes that mention the entity, in reading order: id, title, count.
    pub mentioned_in: Vec<(Slug, String, usize)>,
    /// What refers to the entity: where to go, and a label such as
    /// "POV of Dockside" or "owner of The Brass Key".
    pub referenced_by: Vec<(BinderRef, String)>,
}

pub enum InspectorEvent {
    /// The writer edited the scene's metadata in the inspector.
    SceneMetaChanged(SceneMeta),
    /// The writer picked something to open.
    Open(BinderRef),
}

pub struct Inspector {
    subject: Subject,
    cards: Cards,
    focus: FocusHandle,
}

impl EventEmitter<InspectorEvent> for Inspector {}

impl Inspector {
    pub fn new(cards: Cards, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self { subject: Subject::None, cards, focus: cx.focus_handle() }
    }

    /// Show a subject. Called whenever the open item or the project changes;
    /// for the same scene, inputs the writer is editing keep their text.
    pub fn set_subject(&mut self, subject: Subject, cards: Cards, _window: &mut Window, cx: &mut Context<Self>) {
        self.subject = subject;
        self.cards = cards;
        cx.notify();
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
    }
}

impl Render for Inspector {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let _ = (&self.subject, &self.cards);
        div().size_full().key_context(CONTEXT).track_focus(&self.focus)
    }
}
