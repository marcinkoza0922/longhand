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
use crate::choice_select::{ChoiceDelegate, ChoiceItem, ChoiceValue};
use crate::codex::Cards;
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

    pub(super) fn on_pov_event(
        &mut self,
        _: &Entity<SelectState<ChoiceDelegate<Slug>>>,
        event: &SelectEvent<ChoiceDelegate<Slug>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SelectEvent::Confirm(Some(choice)) = event else { return };
        match choice.clone() {
            ChoiceValue::None => self.apply(|meta| meta.pov = None, cx),
            ChoiceValue::Item(id) => self.apply(|meta| meta.pov = Some(id), cx),
            ChoiceValue::Create(name) => {
                let (what, _) = self.cards.types.new_entry(Some("character"));
                let current = self.scene_meta().and_then(|meta| meta.pov.clone());
                self.sync_pov(current.as_ref(), true, window, cx);
                self.create(what, name, |form, id, cx| form.apply(|meta| meta.pov = Some(id), cx), cx);
            }
        }
    }

    pub(super) fn sync_pov(&mut self, current: Option<&Slug>, force: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !force && self.pov.read(cx).is_open() {
            return;
        }
        let delegate = pov_delegate(&self.cards, current);
        if !self.pov_delegate.same_source(&delegate) {
            self.pov_delegate = delegate.clone();
            self.pov.update(cx, |select, cx| select.set_items(delegate, window, cx));
        }
        let target = match current {
            Some(id) => ChoiceValue::Item(id.clone()),
            None => ChoiceValue::None,
        };
        if self.pov.read(cx).selected_value() != Some(&target) {
            self.pov.update(cx, |select, cx| select.set_selected_value(&target, window, cx));
        }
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

    /// Ask for the point-of-view character: characters (including subtypes),
    /// the built-in narrator (unless a character fills that role), and "None".
    pub(crate) fn pick_pov(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Subject::Scene(info) = &self.subject else { return };
        let current = info.meta.pov.clone();
        let character = Slug::new("character").ok();
        let mut choices: Vec<(Slug, String, String)> = self
            .cards
            .values()
            .filter(|c| character.as_ref().is_some_and(|ch| c.matches_type(ch)))
            .map(|c| (c.id.clone(), c.name.clone(), c.type_name.clone()))
            .collect();
        if longhand_core::scene::should_include_narrator(
            choices.iter().map(|(id, name, _)| (id.as_str(), name.as_str())),
        ) {
            choices.push((
                longhand_core::scene::narrator_slug(),
                longhand_core::scene::NARRATOR_NAME.to_owned(),
                "not a character".to_owned(),
            ));
        }
        choices.sort_by_cached_key(|(_, name, _)| name.to_lowercase());
        let mut targets: Vec<Option<Slug>> = choices.iter().map(|(id, _, _)| Some(id.clone())).collect();
        let mut items: Vec<PickerItem> = choices
            .into_iter()
            .map(|(id, name, type_name)| {
                let detail = if current.as_ref() == Some(&id) {
                    format!("{type_name} · current")
                } else {
                    type_name
                };
                PickerItem::new(name).detail(detail)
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

/// The POV dropdown's choices: characters (including subtypes), the built-in
/// narrator (unless a character fills that role), then "None".
pub(super) fn pov_delegate(cards: &Cards, current: Option<&Slug>) -> ChoiceDelegate<Slug> {
    let character = Slug::new("character").ok();
    let entries: Vec<_> = cards
        .values()
        .filter(|c| character.as_ref().is_some_and(|ch| c.matches_type(ch)))
        .collect();
    let mut items: Vec<ChoiceItem<Slug>> = entries
        .iter()
        .map(|c| {
            let detail = (c.type_id.as_str() != "character").then(|| c.type_name.clone().into());
            ChoiceItem::item(c.name.clone(), detail, c.id.clone())
        })
        .collect();
    if longhand_core::scene::should_include_narrator(entries.iter().map(|c| (c.id.as_str(), c.name.as_str()))) {
        items.push(ChoiceItem::item(
            longhand_core::scene::NARRATOR_NAME,
            Some("Not a character".into()),
            longhand_core::scene::narrator_slug(),
        ));
    }
    items.sort_by_cached_key(|item| item.label.to_lowercase());
    if let Some(id) = current
        && !items.iter().any(|item| item.value == ChoiceValue::Item(id.clone()))
    {
        let label = cards.get(id).map_or_else(
            || {
                if id.as_str() == longhand_core::scene::NARRATOR_ID {
                    longhand_core::scene::NARRATOR_NAME.to_owned()
                } else {
                    id.to_string()
                }
            },
            |c| c.name.clone(),
        );
        items.push(ChoiceItem::item(label, None, id.clone()));
    }
    items.push(ChoiceItem::none("None", Some("No point-of-view character".into())));
    let (_, create) = cards.types.new_entry(Some("character"));
    ChoiceDelegate::new(items, Some(create.into()))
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
