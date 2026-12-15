//! Every Harper rule a checker runs, with what it checks and whether
//! Longhand has it on when a project says nothing: for Novel settings'
//! Grammar rules (`docs/design/ui/novel-settings.md#the-pages`).

use std::sync::OnceLock;

use harper_core::Dialect;
use harper_core::linting::LintGroup;
use harper_core::spell::FstDictionary;

use super::DEFAULT_DISABLED_RULES;
use crate::manifest::LanguageSettings;

/// A Harper rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// Its name, as `disabled_rules` and `enabled_rules` write it.
    pub name: String,
    /// What it checks, in a sentence or two.
    pub description: String,
    /// On when the project's `[language]` doesn't name it.
    pub default_on: bool,
}

impl Rule {
    /// Whether it is on with these settings: `disabled_rules` wins over
    /// `enabled_rules`, which wins over the default.
    pub fn is_on(&self, settings: &LanguageSettings) -> bool {
        if settings.disabled_rules.contains(&self.name) {
            false
        } else if settings.enabled_rules.contains(&self.name) {
            true
        } else {
            self.default_on
        }
    }
}

/// Every rule, by name. Built once: the first call loads Harper's
/// dictionary, if no checker has yet.
pub fn rules() -> &'static [Rule] {
    static RULES: OnceLock<Vec<Rule>> = OnceLock::new();
    RULES.get_or_init(|| {
        let group = LintGroup::new_curated(FstDictionary::curated(), Dialect::American);
        let descriptions = group.all_descriptions();
        let mut rules: Vec<Rule> = group
            .iter_keys()
            .map(|name| Rule {
                name: name.to_owned(),
                description: plain(descriptions.get(name).copied().unwrap_or_default()),
                default_on: group.config.is_rule_enabled(name) && !DEFAULT_DISABLED_RULES.contains(&name),
            })
            .collect();
        rules.sort_by(|a, b| a.name.cmp(&b.name));
        rules.dedup_by(|a, b| a.name == b.name);
        rules
    })
}

/// `settings` with `rule` turned on or off: named in `enabled_rules` or
/// `disabled_rules` only where that differs from its default, so turning a
/// rule back to its default leaves it out of both.
pub fn with_rule(settings: &LanguageSettings, rule: &Rule, on: bool) -> LanguageSettings {
    let mut out = settings.clone();
    out.enabled_rules.retain(|r| *r != rule.name);
    out.disabled_rules.retain(|r| *r != rule.name);
    match (on, rule.default_on) {
        (true, false) => out.enabled_rules.push(rule.name.clone()),
        (false, true) => out.disabled_rules.push(rule.name.clone()),
        (true, true) | (false, false) => {}
    }
    out
}

/// A description without Markdown's code and emphasis marks.
fn plain(markdown: &str) -> String {
    markdown.replace(['`', '*'], "").split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_know_their_defaults() {
        let all = rules();
        let curses = all.iter().find(|r| r.name == "AvoidCurses").expect("Harper has AvoidCurses");
        assert!(!curses.default_on, "off in Longhand");
        let on = all.iter().find(|r| r.default_on).expect("some rule is on");
        assert!(!on.description.is_empty(), "{on:?}");

        let settings = with_rule(&LanguageSettings::default(), curses, true);
        assert_eq!(settings.enabled_rules, ["AvoidCurses"]);
        assert!(curses.is_on(&settings));
        let settings = with_rule(&settings, curses, false);
        assert_eq!(settings, LanguageSettings::default(), "back to its default: named nowhere");
        let settings = with_rule(&settings, on, false);
        assert_eq!(settings.disabled_rules, std::slice::from_ref(&on.name));
        assert!(!on.is_on(&settings));
    }
}
