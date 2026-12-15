//! The Grammar rules control (`docs/design/ui/novel-settings.md#the-pages`):
//! under its row, every Harper rule with a switch, what it checks, and
//! whether it is on by default. A switch names the rule in the setting's
//! key (the rules turned off) or in the rules turned on, only where that
//! differs from the rule's default.

use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::language::{Rule, rules, with_rule};
use longhand_core::manifest::LanguageSettings;

use super::SettingsView;
use crate::keys;
use crate::settings::file;
use crate::settings::registry::{Control, Setting};

impl SettingsView {
    /// The rules, one a line.
    pub(super) fn render_rules(&mut self, setting: &'static Setting, read_only: bool, cx: &mut Context<Self>) -> AnyElement {
        let settings = self.language(setting, cx);
        let file = self.scope.file();
        let theme = cx.theme();
        let (muted, accent) = (theme.muted_foreground, theme.blue);
        let mut list = v_flex().mt_2().gap_0p5();
        for (ix, rule) in rules().iter().enumerate() {
            let on = rule.is_on(&settings);
            let default = if rule.default_on { "On by default" } else { "Off by default" };
            let name = h_flex()
                .gap_2()
                .child(
                    div()
                        .id(("settings-rule-name", ix))
                        .text_sm()
                        .font_semibold()
                        .child(words(&rule.name))
                        .tooltip(keys::tip(format!("{file}: {}", rule.name))),
                )
                .child(div().text_xs().text_color(muted).child(default))
                .when(on != rule.default_on, |this| this.child(div().text_xs().text_color(accent).child("Changed")));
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
                            .child(name)
                            .child(div().text_xs().text_color(muted).child(rule.description.clone())),
                    )
                    .child(
                        Switch::new(("settings-rule", ix))
                            .checked(on)
                            .disabled(read_only)
                            .accessibility_label(rule.name.clone())
                            .on_click(cx.listener(move |this, checked: &bool, _, cx| this.set_rule(setting, rule, *checked, cx))),
                    ),
            );
        }
        list.into_any_element()
    }

    /// The rules named now: those turned off (the setting's key) and on.
    fn language(&self, setting: &Setting, cx: &App) -> LanguageSettings {
        let Control::Rules { enabled } = &setting.control else { return LanguageSettings::default() };
        let table = self.source.table(cx);
        let names = |key: &str| -> Vec<String> {
            let list = file::get(&table, key).and_then(toml::Value::as_array);
            list.into_iter().flatten().filter_map(toml::Value::as_str).map(str::to_owned).collect()
        };
        LanguageSettings { disabled_rules: names(setting.key), enabled_rules: names(enabled), ..LanguageSettings::default() }
    }

    /// Turn `rule` on or off.
    pub fn set_rule(&mut self, setting: &'static Setting, rule: &Rule, on: bool, cx: &mut Context<Self>) {
        let Control::Rules { enabled } = &setting.control else { return };
        if self.read_only(cx) {
            return;
        }
        let old = self.language(setting, cx);
        let new = with_rule(&old, rule, on);
        let lists = [(setting.key, &old.disabled_rules, &new.disabled_rules), (*enabled, &old.enabled_rules, &new.enabled_rules)];
        for (key, old, new) in lists {
            if old == new {
                continue;
            }
            let value = (!new.is_empty()).then(|| toml::Value::Array(new.iter().map(|r| toml::Value::from(r.as_str())).collect()));
            if let Err(e) = self.source.write(key, value, cx) {
                self.errors.insert(setting.key, e.into());
                cx.notify();
                return;
            }
        }
        self.errors.remove(setting.key);
        cx.notify();
    }
}

/// `AvoidCurses` → `Avoid curses`, `ABitOfPlural` → `A bit of plural`,
/// `CheckHTMLTags` → `Check HTML tags`: a rule's name as words. An acronym keeps its
/// capitals.
fn words(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    for (ix, &c) in chars.iter().enumerate() {
        let previous = ix.checked_sub(1).and_then(|p| chars.get(p)).copied();
        let next = chars.get(ix + 1).copied();
        let starts = c.is_uppercase()
            && previous.is_some_and(|p| {
                p.is_lowercase() || p.is_ascii_digit() || (p.is_uppercase() && next.is_some_and(char::is_lowercase))
            });
        if starts && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        word.push(c);
    }
    words.push(word);
    let mut out = Vec::with_capacity(words.len());
    for (ix, word) in words.into_iter().enumerate() {
        let acronym = word.chars().filter(|c| c.is_alphabetic()).count() > 1 && !word.chars().any(char::is_lowercase);
        out.push(if ix == 0 || acronym { word } else { word.to_lowercase() });
    }
    out.join(" ")
}

#[cfg(test)]
mod tests {
    #[test]
    fn rule_names_read_as_words() {
        assert_eq!(super::words("AvoidCurses"), "Avoid curses");
        assert_eq!(super::words("ABitOfPlural"), "A bit of plural");
        assert_eq!(super::words("CheckHTMLTags"), "Check HTML tags");
        assert_eq!(super::words("Dashes"), "Dashes");
    }
}
