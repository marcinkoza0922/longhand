//! Ordered planning fields on regular and compact cards.

use gpui_kit::*;

use super::Corkboard;
use crate::binder::BinderRef;
use crate::manuscript::model::SceneRow;
use crate::picker::{Picker, PickerItem};
use crate::story::StoryEvent;

pub(super) fn stored(state: &toml::Table, key: &str) -> Vec<String> {
    let mut result = Vec::new();
    for id in state.get(key).and_then(toml::Value::as_array).into_iter().flatten().filter_map(toml::Value::as_str) {
        if !result.iter().any(|v| v == id) {
            result.push(id.to_owned());
        }
    }
    result
}

impl Corkboard {
    fn details(&self) -> &[String] {
        if self.compact { &self.compact_details } else { &self.details }
    }

    pub(super) fn pick_details(&self, window: &mut Window, cx: &mut Context<Self>) {
        let mut items = Vec::new();
        let mut choices = Vec::new();
        let details = self.details();
        let compact = self.compact;
        let field = |id: &str| self.manuscript.fields.iter().find(|f| f.id == id && f.scene);
        let shown: Vec<_> = details.iter().filter(|id| field(id).is_some()).cloned().collect();
        for question in self.manuscript.fields.iter().filter(|f| f.scene) {
            let mut next = shown.clone();
            let action = if shown.contains(&question.id) {
                next.retain(|id| id != &question.id);
                "Hide"
            } else {
                next.push(question.id.clone());
                "Show"
            };
            items.push(PickerItem::new(question.name.clone()).detail(action));
            choices.push(next);
        }
        for (index, id) in shown.iter().enumerate() {
            let Some(question) = field(id) else { continue };
            for (direction, dest) in [("up", index.checked_sub(1)), ("down", index.checked_add(1))] {
                let Some(dest) = dest.filter(|dest| *dest < shown.len()) else { continue };
                let mut next = shown.clone();
                next.swap(index, dest);
                items.push(PickerItem::new(format!("Move {} {direction}", question.name)));
                choices.push(next);
            }
        }
        let title = if items.is_empty() {
            "Add a scene field in Project settings › Fields"
        } else if compact {
            "Choose details for compact cards…"
        } else {
            "Choose details for regular cards…"
        };
        let view = cx.entity().downgrade();
        Picker::open(
            title,
            items,
            move |ix, _, cx| {
                let Some(next) = choices.get(ix) else { return };
                view.update(cx, |this, cx| {
                    if compact {
                        this.compact_details.clone_from(next);
                    } else {
                        this.details.clone_from(next);
                    }
                    this.list.remeasure();
                    this.scroll_to_selection();
                    cx.emit(StoryEvent::StateChanged);
                    cx.notify();
                })
                .ok(); // Window closed.
            },
            window,
            cx,
        )
        .update(cx, |picker, _| picker.set_help("planning.md#the-corkboard"));
    }

    pub(super) fn render_details(&self, scene: &SceneRow, cx: &mut Context<Self>) -> Vec<AnyElement> {
        self.details()
            .iter()
            .filter_map(|id| {
                let field = self.manuscript.fields.iter().find(|f| f.scene && f.id == *id)?;
                let value = scene.answers.get(id)?.as_ref().map_or("—", |a| a.display.as_str());
                let line = format!("{} · {value}", field.name);
                let key = field.key.clone();
                let target = scene.id().clone();
                Some(
                    div()
                        .id(SharedString::from(format!("card-{target}-{key}")))
                        .debug_selector(|| format!("card-{target}-{key}"))
                        .flex_none()
                        .w_full()
                        .truncate()
                        .text_xs()
                        .cursor_pointer()
                        .hover(|s| s.underline())
                        .tooltip(crate::keys::tip(line.clone()))
                        .child(line.replace('\n', " "))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.focus.focus(window, cx);
                            this.select(Some(target.clone()), cx);
                            cx.emit(StoryEvent::EditField {
                                target: BinderRef::Scene(target.clone()),
                                key: key.clone(),
                            });
                        }))
                        .into_any_element(),
                )
            })
            .collect()
    }
}
