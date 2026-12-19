//! Ordered planning fields on regular and compact cards.

use gpui_kit::*;

use super::super::dropdown::{Dropdown, Host, Row};
use super::Corkboard;
use crate::binder::BinderRef;
use crate::manuscript::model::SceneRow;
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
        if self.size.is_compact() { &self.compact_details } else { &self.details }
    }

    pub(super) fn details_menu(&self, menu: &Dropdown, cx: &mut Context<Self>) -> AnyElement {
        let mut rows = Vec::new();
        let field = |id: &str| self.manuscript.fields.iter().find(|f| f.id == id && f.scene);
        let shown: Vec<_> = self.details().iter().filter(|id| field(id).is_some()).cloned().collect();
        for question in self.manuscript.fields.iter().filter(|f| f.scene) {
            let mut next = shown.clone();
            let active = shown.contains(&question.id);
            if active {
                next.retain(|id| id != &question.id);
            } else {
                next.push(question.id.clone());
            }
            let mut row = Row::new(question.name.clone(), next).checked(active);
            if let Some(index) = shown.iter().position(|id| id == &question.id) {
                row.hint = (index + 1).to_string();
            }
            rows.push(row);
        }
        let mut first = true;
        for (index, id) in shown.iter().enumerate() {
            let Some(question) = field(id) else { continue };
            for (direction, dest) in [("up", index.checked_sub(1)), ("down", index.checked_add(1))] {
                let Some(dest) = dest.filter(|dest| *dest < shown.len()) else { continue };
                let mut next = shown.clone();
                next.swap(index, dest);
                let mut row = Row::new(format!("Move {} {direction}", question.name), next);
                row.separator = first;
                first = false;
                rows.push(row);
            }
        }
        if rows.is_empty() {
            return menu.render(
                Some("Add scene fields under Schemas".into()),
                vec![Row::new("Open project settings", ())],
                |this, (), window, cx| {
                    this.dismiss(window, cx);
                    window.dispatch_action(Box::new(crate::workspace::ManageSchemas), cx);
                },
                cx,
            );
        }
        let title = if self.size.is_compact() { "Compact card details" } else { "Regular card details" };
        menu.render(
            Some(title.into()),
            rows,
            |this, next, _, cx| {
                if this.size.is_compact() {
                    this.compact_details = next;
                } else {
                    this.details = next;
                }
                this.list.remeasure();
                this.scroll_to_selection();
                cx.emit(StoryEvent::StateChanged);
                cx.notify();
            },
            cx,
        )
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
                            this.select(Some(crate::manuscript::ItemRef::Scene(target.clone())), cx);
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
