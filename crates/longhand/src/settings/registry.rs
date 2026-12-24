//! The settings registry (`docs/design/ui/settings.md#the-registry`): every
//! setting is one [`Setting`], with its file and key, page and group, name,
//! description, search keywords, control, default and manual section. The
//! Settings page, Project settings, their search and the reset buttons are all
//! built from it.
//!
//! The writer's settings (`config.toml`) are in [`config_table`]; a novel's
//! (`longhand.toml`) in [`novel_table`].

mod config_table;
mod novel_table;

pub use novel_table::VERSION_CONTROL_PAGE;

use longhand_core::num::LossyFrom as _;

/// Which file a setting is kept in, and so which place shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// The writer's own settings, `~/.config/longhand/config.toml`: the
    /// Settings page.
    Config,
    /// The novel's settings, its `longhand.toml`: Project settings.
    Novel,
}

impl Scope {
    /// The file's name, as a row's tooltip names it.
    pub fn file(self) -> &'static str {
        match self {
            Self::Config => "config.toml",
            Self::Novel => "longhand.toml",
        }
    }

    /// The place that shows the scope's settings.
    pub fn title(self) -> &'static str {
        match self {
            Self::Config => "Settings",
            Self::Novel => "Manuscript settings",
        }
    }

    /// The other place.
    pub fn other(self) -> Self {
        match self {
            Self::Config => Self::Novel,
            Self::Novel => Self::Config,
        }
    }
}

/// One setting.
#[derive(Debug)]
pub struct Setting {
    pub scope: Scope,
    /// The TOML key, dotted from the top of the file: `prose.size`.
    pub key: &'static str,
    /// The page it is on, one of [`pages`].
    pub page: &'static str,
    /// The group within the page.
    pub group: &'static str,
    pub name: &'static str,
    /// Additional guidance, empty when the label and control suffice.
    pub description: &'static str,
    /// Words a writer might search for that appear in none of the above.
    pub keywords: &'static [&'static str],
    pub control: Control,
    /// The value when the file doesn't set it.
    pub default: Lit,
    /// The manual's section that explains it: `appearance.md#themes`.
    pub manual: &'static str,
}

/// The one setting a settings file doesn't keep: the novel's remote, which
/// is git's (`remote.origin.url` in `.git/config`), so git sees it too.
pub const GIT_REMOTE: &str = "remote.origin.url";

impl Setting {
    /// `config.toml: prose.size`, for the row's tooltip.
    pub fn file_key(&self) -> String {
        if self.key == GIT_REMOTE {
            return format!("git config: {GIT_REMOTE}");
        }
        format!("{}: {}", self.scope.file(), self.key)
    }

    /// Whether `value` makes it differ from its default, so it is marked
    /// and can be reset. One the file must have is never "changed".
    pub fn is_changed(&self, value: Option<&toml::Value>) -> bool {
        match self.default {
            Lit::Required => false,
            Lit::Absent | Lit::Bool(_) | Lit::Int(_) | Lit::Float(_) | Lit::Str(_) | Lit::List(_) => {
                !self.default.is(value)
            }
        }
    }

    /// The keys it writes: its own, and for Grammar rules the list of rules
    /// turned on as well.
    pub fn keys(&self) -> Vec<&'static str> {
        match &self.control {
            Control::Rules { enabled } => vec![self.key, enabled],
            Control::Templates => vec!["templates.chapters", "templates.scenes", "templates.offer.chapters", "templates.offer.scenes"],
            Control::Guidelines
            | Control::Multiline { .. }
            | Control::Switch
            | Control::Cover
            | Control::Fields
            | Control::Levels
            | Control::World
            | Control::Choice(_)
            | Control::Number(_)
            | Control::Text { .. }
            | Control::Line { .. }
            | Control::Lines { .. }
            | Control::Date
            | Control::Key
            | Control::Theme { .. }
            | Control::Font { .. }
            | Control::Options { .. } => vec![self.key],
        }
    }

    /// Where it is, as the manual's Configuration chapter says:
    /// `Settings › Appearance › Line height`. (A test checks the chapter.)
    #[cfg(test)]
    pub fn place(&self) -> String {
        format!("{} › {} › {}", self.scope.title(), self.page, self.name)
    }
}

/// How a setting is changed.
#[derive(Debug)]
pub enum Control {
    /// On or off.
    Switch,
    /// One of a few values.
    Choice(&'static [Choice]),
    /// A number in a range; written on Enter or when the field loses focus.
    Number(NumberRange),
    /// A line of text, written as it changes.
    Text { placeholder: &'static str },
    /// A line of text written on Enter or when its field loses focus, for a
    /// setting that costs something to apply (git's remote).
    Line { placeholder: &'static str },
    /// A list of lines, one item each.
    Lines { placeholder: &'static str },
    /// A full-width multi-line text box written as a single string.
    Multiline { placeholder: &'static str },
    /// Prebaked agent guideline switches (`PREBAKED_GUIDELINES`).
    Guidelines,
    /// A key, recorded by pressing it.
    Key,
    /// A color theme, from the installed ones, previewed as the selection
    /// moves. `absent` names what no value means; with `offer_absent` it is
    /// the first choice (otherwise it is a theme, among the others).
    Theme { absent: &'static str, offer_absent: bool },
    /// A font family, from the installed ones. `absent` names what no value
    /// means.
    Font { absent: &'static str },
    /// A date, `YYYY-MM-DD`; written on Enter or when the field loses focus.
    Date,
    /// One of values the source lists (`SettingsSource::options`), such as
    /// the novel's calendars. `absent` names what no value means.
    Options { absent: &'static str },
    /// Harper's rules, each with a switch: the setting's key lists the rules
    /// turned off, `enabled` those turned on, each only where that differs
    /// from the rule's default.
    Rules { enabled: &'static str },
    /// The manuscript's levels, each with its name and options. A change to
    /// them changes the novel's sections too, so it isn't written as a value:
    /// `SettingsSource::change_levels` makes it.
    Levels,
    Templates,
    Fields,
    World,
    /// The EPUB image chooser shared with Export.
    Cover,
}

/// A choice: what it's called and the value written.
#[derive(Debug)]
pub struct Choice {
    pub label: &'static str,
    pub value: Lit,
}

/// The bounds of a number setting.
#[derive(Debug)]
pub struct NumberRange {
    pub min: f64,
    pub max: f64,
    /// Whole numbers only.
    pub integer: bool,
    /// Shown after the field: `px`, `characters`.
    pub unit: &'static str,
}

/// A TOML value written in a table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lit {
    /// No value: the key is left out of the file.
    Absent,
    /// The file must have a value (a novel's title): there is no default to
    /// go back to, so the setting is never marked changed or reset.
    Required,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(&'static str),
    List(&'static [&'static str]),
}

impl Lit {
    pub fn to_value(self) -> Option<toml::Value> {
        Some(match self {
            Self::Absent | Self::Required => return None,
            Self::Bool(b) => toml::Value::Boolean(b),
            Self::Int(i) => toml::Value::Integer(i),
            Self::Float(f) => toml::Value::Float(f),
            Self::Str(s) => toml::Value::String(s.to_owned()),
            Self::List(items) => toml::Value::Array(items.iter().map(|i| toml::Value::String((*i).to_owned())).collect()),
        })
    }

    /// Whether `value` is this literal. No value is ever the one a
    /// required setting doesn't have.
    pub fn is(self, value: Option<&toml::Value>) -> bool {
        match self {
            Self::Required => false,
            Self::Absent | Self::Bool(_) | Self::Int(_) | Self::Float(_) | Self::Str(_) | Self::List(_) => {
                same(self.to_value().as_ref(), value)
            }
        }
    }
}

/// Whether two values are the same setting. Numbers compare as numbers,
/// close enough for an `f32` read back as an `f64` (`1.6` and
/// `1.600000023841858`), so an integer `17` is the float `17.0`.
pub fn same(a: Option<&toml::Value>, b: Option<&toml::Value>) -> bool {
    match (a.and_then(number), b.and_then(number)) {
        (Some(x), Some(y)) => (x - y).abs() <= 1e-6 * x.abs().max(1.),
        _ => a == b,
    }
}

/// A number's value, integer or float.
pub fn number(value: &toml::Value) -> Option<f64> {
    match value {
        toml::Value::Integer(i) => Some(f64::lossy_from(*i)),
        toml::Value::Float(f) => Some(*f),
        toml::Value::String(_)
        | toml::Value::Boolean(_)
        | toml::Value::Datetime(_)
        | toml::Value::Array(_)
        | toml::Value::Table(_) => None,
    }
}

/// The settings of a scope, in page order and, within a page, in the order
/// they are shown.
pub fn settings(scope: Scope) -> &'static [Setting] {
    match scope {
        Scope::Config => config_table::SETTINGS,
        Scope::Novel => novel_table::settings(),
    }
}

/// The pages of a scope, in order.
pub fn pages(scope: Scope) -> Vec<&'static str> {
    let mut pages: Vec<&'static str> = Vec::new();
    for setting in settings(scope) {
        if !pages.contains(&setting.page) {
            pages.push(setting.page);
        }
    }
    pages
}

/// The section heading a page sits under in the left rail, if any.
pub fn page_section(scope: Scope, page: &'static str) -> Option<&'static str> {
    match scope {
        Scope::Config => None,
        Scope::Novel => novel_table::page_section(page),
    }
}

/// The setting with this key.
pub fn find(scope: Scope, key: &str) -> Option<&'static Setting> {
    settings(scope).iter().find(|s| s.key == key)
}
