//! Ordered planning fields on regular and compact cards.

use gpui_kit::*;

use super::super::dropdown::{Dropdown, Host, Row};
use super::Corkboard;
use crate::manuscript::model::SceneRow;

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
    pub(super) fn details_menu(&self, menu: &Dropdown, cx: &mut Context<Self>) -> AnyElement {
        menu.render(
            Some("Custom manuscript fields have been removed".into()),
            vec![Row::new("Open project settings", ())],
            |this, (), window, cx| {
                this.dismiss(window, cx);
                window.dispatch_action(Box::new(crate::workspace::ManageSchemas), cx);
            },
            cx,
        )
    }

    pub(super) fn render_details(&self, _scene: &SceneRow, _cx: &mut Context<Self>) -> Vec<AnyElement> {
        Vec::new()
    }
}
