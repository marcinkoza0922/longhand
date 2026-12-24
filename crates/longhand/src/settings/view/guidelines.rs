//! The prebaked agent guidelines control for Manuscript settings › Agent
//! instructions: one switch per entry in `PREBAKED_GUIDELINES`, writing the
//! enabled IDs to `manuscript.agent.guidelines` (or the active book override).

use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::manifest::PREBAKED_GUIDELINES;

use super::SettingsView;
use crate::settings::registry::Setting;

impl SettingsView {
    pub(super) fn render_guidelines(
        &mut self,
        setting: &'static Setting,
        value: Option<&toml::Value>,
        read_only: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let enabled: Vec<String> = value
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(toml::Value::as_str)
            .map(str::to_owned)
            .collect();
        let muted = cx.theme().muted_foreground;
        let mut list = v_flex().mt_2().gap_1();
        for (ix, guideline) in PREBAKED_GUIDELINES.iter().enumerate() {
            let on = enabled.iter().any(|id| id == guideline.id);
            let id = guideline.id;
            list = list.child(
                h_flex()
                    .gap_4()
                    .items_start()
                    .py_1()
                    .pl_2()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().text_sm().font_semibold().child(guideline.label))
                            .child(div().text_xs().text_color(muted).child(guideline.description)),
                    )
                    .child(
                        Switch::new(("settings-guideline", ix))
                            .checked(on)
                            .disabled(read_only)
                            .accessibility_label(guideline.label)
                            .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                                this.set_guideline(setting, id, *checked, cx);
                            })),
                    ),
            );
        }
        list.into_any_element()
    }

    fn set_guideline(
        &mut self,
        setting: &'static Setting,
        id: &str,
        on: bool,
        cx: &mut Context<Self>,
    ) {
        if self.read_only(cx) {
            return;
        }
        let mut enabled: Vec<String> = self
            .value(setting, cx)
            .and_then(|v| v.as_array().cloned())
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect();
        enabled.retain(|g| g != id);
        if on {
            enabled.push(id.to_owned());
        }
        let value = (!enabled.is_empty())
            .then(|| toml::Value::Array(enabled.into_iter().map(toml::Value::String).collect()));
        self.write(setting, value, cx);
    }
}
