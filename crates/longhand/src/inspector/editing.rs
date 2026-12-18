//! Editing a scene's metadata in the inspector: the title, status, synopsis,
//! word goal and point of view, each change reported whole
//! ([`InspectorEvent::SceneMeta`]).

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::component::select::{SelectEvent, SelectState};
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::scene::SceneMeta;
use longhand_core::story::TimeSpec;

use super::{Inspector, InspectorEvent, StatusItem, Subject};
use crate::create::{Create, What};
use crate::picker::{Picked, Picker, PickerItem};

pub(super) enum Draft {
    Goal(Option<u32>),
    Time(Option<Box<TimeSpec>>),
}

impl Inspector {
    /// A click can switch the inspector to another scene before GPUI reports
    /// the old input's blur. Navigation and explicit saves accept a valid
    /// value synchronously, while it still belongs to the original scene.
    pub(crate) fn accept_draft(&mut self) -> Option<SceneMeta> {
        let Subject::Scene(info) = &mut self.subject else { return None };
        match self.draft.take()? {
            Draft::Goal(goal) => info.meta.goal_words = goal,
            Draft::Time(time) => info.meta.time = time.map(|spec| *spec),
        }
        Some(info.meta.clone())
    }

    /// Change the scene's metadata and report it, if it changed.
    pub(super) fn apply(&mut self, edit: impl FnOnce(&mut SceneMeta), cx: &mut Context<Self>) {
        let Subject::Scene(info) = &mut self.subject else { return };
        let mut meta = info.meta.clone();
        edit(&mut meta);
        if meta != info.meta {
            info.meta = meta.clone();
            self.update_needed_fields(false);
            cx.emit(InspectorEvent::SceneMetaChanged(meta));
        }
        cx.notify();
    }

    pub(super) fn on_title_event(&mut self, _: &Entity<InputState>, event: &InputEvent, _: &mut Window, cx: &mut Context<Self>) {
        if matches!(event, InputEvent::Change) {
            let title = crate::scene_title::stored(&self.title.read(cx).value()).to_owned();
            self.apply(|meta| meta.title = title, cx);
        }
    }

    pub(super) fn on_status_event(
        &mut self,
        _: &Entity<SelectState<Vec<StatusItem>>>,
        event: &SelectEvent<Vec<StatusItem>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SelectEvent::Confirm(Some(status)) = event else { return };
        let status = *status;
        self.apply(|meta| meta.status = status, cx);
    }

    pub(super) fn on_synopsis_event(&mut self, _: &Entity<TextareaState>, event: &InputEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !matches!(event, InputEvent::Change) {
            return;
        }
        let synopsis = self.synopsis.read(cx).value().trim().to_owned();
        if let Subject::Section(info) = &mut self.subject {
            if info.synopsis != synopsis {
                info.synopsis.clone_from(&synopsis);
                cx.emit(InspectorEvent::SectionSynopsisChanged { section: info.id.clone(), synopsis });
                cx.notify();
            }
            return;
        }
        self.apply(|meta| meta.synopsis = synopsis, cx);
    }

    pub(super) fn on_goal_event(&mut self, _: &Entity<InputState>, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(event, InputEvent::Focus) {
            return;
        }
        self.draft = None;
        match parse_goal(&self.goal.read(cx).value()) {
            Ok(goal) => {
                self.goal_error = None;
                if matches!(event, InputEvent::Change) {
                    if self.scene_meta().is_some_and(|meta| meta.goal_words != goal) {
                        self.draft = Some(Draft::Goal(goal));
                    }
                } else {
                    self.apply(|meta| meta.goal_words = goal, cx);
                }
            }
            Err(_) if matches!(event, InputEvent::Blur) => {
                self.reset_goal(window, cx);
                self.goal_error = Some("Invalid goal. Kept the previous value.".into());
            }
            Err(message) => {
                self.goal_error = Some(message.into());
            }
        }
        cx.notify();
    }

    fn reset_goal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = self.scene_meta().and_then(|meta| meta.goal_words).map(|n| n.to_string()).unwrap_or_default();
        self.goal.update(cx, |input, cx| input.set_value(value, window, cx));
        self.goal_error = None;
    }

    /// Restore the committed value before the usual Escape binding returns
    /// focus to the editor. Blur otherwise applies the current draft.
    pub(super) fn cancel_field(&mut self, _: &super::CancelValue, window: &mut Window, cx: &mut Context<Self>) {
        self.draft = None;
        if self.goal.focus_handle(cx).is_focused(window) {
            self.reset_goal(window, cx);
        } else if self.time.focus_handle(cx).is_focused(window) {
            self.reset_time(window, cx);
        }
        window.dispatch_action(Box::new(crate::workspace::FocusEditor), cx);
        cx.notify();
    }

    /// Have something made, and use it in the form of the scene it was
    /// asked for in.
    pub(super) fn create(
        &self,
        what: What,
        name: String,
        then: impl Fn(&mut Self, Slug, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let this = cx.entity().downgrade();
        let scene = self.scene_meta().map(|meta| meta.id.clone());
        cx.emit(InspectorEvent::Create(Create::new(what, name, move |id, _, cx| {
            let used = this.update(cx, |this, cx| {
                if this.scene_meta().map(|meta| &meta.id) == scene.as_ref() {
                    then(this, id, cx);
                }
            });
            used.ok(); // gone with its window
        })));
    }

    /// Ask for the point-of-view character: characters first, then every
    /// other entry, then "None".
    pub(crate) fn pick_pov(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Subject::Scene(info) = &self.subject else { return };
        let current = info.meta.pov.clone();
        let mut cards: Vec<_> = self.cards.values().collect();
        cards.sort_by_cached_key(|c| (c.type_id.as_str() != "character", c.name.to_lowercase()));
        let mut targets: Vec<Option<Slug>> = cards.iter().map(|c| Some(c.id.clone())).collect();
        let mut items: Vec<PickerItem> = cards
            .iter()
            .map(|c| {
                let detail = if current.as_ref() == Some(&c.id) {
                    format!("{} · current", c.type_name)
                } else {
                    c.type_name.clone()
                };
                PickerItem::new(c.name.clone()).detail(detail)
            })
            .collect();
        targets.push(None);
        items.push(PickerItem::new("None").detail("no point-of-view character"));
        let (what, create) = self.cards.types.new_entry(Some("character"));
        let this = cx.entity().downgrade();
        Picker::open_or_create(
            "Point-of-view character…",
            items,
            create,
            move |picked, _, cx| {
                let this = &this;
                let asked = this.update(cx, |form, cx| match picked {
                    Picked::Item(ix) => {
                        let Some(pov) = targets.get(ix).cloned() else { return };
                        form.apply(|meta| meta.pov = pov, cx);
                    }
                    Picked::New(name) => form.create(what, name, |form, id, cx| form.apply(|meta| meta.pov = Some(id), cx), cx),
                });
                asked.ok(); // gone with its window
            },
            window,
            cx,
        );
    }
}

/// A word goal as typed: empty for none, else a positive whole number
/// (thousands separators allowed).
pub(crate) fn parse_goal(text: &str) -> Result<Option<u32>, &'static str> {
    let digits: String = text.chars().filter(|c| !matches!(c, ',' | '_' | ' ' | '\u{a0}' | '\u{202f}')).collect();
    if digits.is_empty() {
        return Ok(None);
    }
    match digits.parse::<u32>() {
        Ok(0) | Err(_) => Err("Enter a whole number of words, or leave it empty for no goal."),
        Ok(n) => Ok(Some(n)),
    }
}
