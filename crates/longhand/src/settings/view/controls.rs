//! The controls' workings: text fields (made when a row is first drawn,
//! showing the setting's value while they don't have the keyboard),
//! numbers checked against their range, the choice and list pickers (themes
//! and fonts previewed as the selection moves), and key fields that record
//! the next key pressed.

use std::rc::Rc;

use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::*;
use longhand_core::num::LossyFrom as _;

use super::{Field, FieldInput, SettingsView};
use crate::picker::{Picker, PickerItem};
use crate::settings::registry::{self, Control, Lit, NumberRange, Setting, number, same};

impl SettingsView {
    /// Make `setting`'s text field if it has none, and show its value in it
    /// unless the writer is typing there.
    pub(super) fn sync_field(&mut self, setting: &'static Setting, window: &mut Window, cx: &mut Context<Self>) {
        let value = self.value(setting, cx);
        let text = field_text(setting, value.as_ref());
        if !self.fields.contains_key(setting.key) {
            let Some(field) = self.make_field(setting, &text, window, cx) else { return };
            self.fields.insert(setting.key, field);
            return;
        }
        let Some(field) = self.fields.get(setting.key) else { return };
        if field.focus_handle(cx).contains_focused(window, cx) {
            return;
        }
        match &field.input {
            FieldInput::Line(input) => {
                if input.read(cx).value() != text.as_str() {
                    input.update(cx, |input, cx| input.set_value(text, window, cx));
                }
            }
            FieldInput::Lines(input) => {
                if input.read(cx).value() != text.as_str() {
                    input.update(cx, |input, cx| input.set_value(text, window, cx));
                }
            }
        }
    }

    fn make_field(&mut self, setting: &'static Setting, text: &str, window: &mut Window, cx: &mut Context<Self>) -> Option<Field> {
        let on_event = move |this: &mut Self, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>| {
            this.on_field_event(setting, event, window, cx);
        };
        let field = match &setting.control {
            Control::Number(_) | Control::Text { .. } | Control::Line { .. } | Control::Date => {
                let placeholder: SharedString = if let Control::Text { placeholder } | Control::Line { placeholder } = &setting.control {
                    (*placeholder).into()
                } else if matches!(setting.control, Control::Date) {
                    "YYYY-MM-DD".into()
                } else {
                    // A number left empty: the writer's own value, if it overrides one.
                    self.source.inherited(setting.key, cx).map(|v| format!("Yours: {v}").into()).unwrap_or_default()
                };
                let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(text.to_owned()));
                let subscription = cx.subscribe_in(&input, window, move |this, _, event, window, cx| on_event(this, event, window, cx));
                Field { input: FieldInput::Line(input), _subscription: subscription }
            }
            Control::Lines { placeholder } => {
                let input = cx.new(|cx| {
                    TextareaState::new(window, cx).auto_grow(2, 6).placeholder(*placeholder).default_value(text.to_owned())
                });
                let subscription = cx.subscribe_in(&input, window, move |this, _, event, window, cx| on_event(this, event, window, cx));
                Field { input: FieldInput::Lines(input), _subscription: subscription }
            }
            Control::Switch
            | Control::Choice(_)
            | Control::Key
            | Control::Theme { .. }
            | Control::Font { .. }
            | Control::Options { .. }
            | Control::Rules { .. } => return None,
        };
        Some(field)
    }

    /// Text and lines are written as they change; a number, a date or a
    /// line on Enter or when its field loses the keyboard. Emptied, a
    /// setting with no default is removed.
    fn on_field_event(&mut self, setting: &'static Setting, event: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only(cx) {
            return;
        }
        let Some(text) = self.fields.get(setting.key).map(|f| f.text(cx)) else { return };
        match (&setting.control, event) {
            (Control::Number(range), InputEvent::PressEnter { .. }) => {
                self.commit_number(setting, range, &text, cx);
                if !self.errors.contains_key(setting.key) {
                    self.on_leave_field(&super::LeaveField, window, cx);
                }
            }
            (Control::Number(range), InputEvent::Blur) => self.commit_number(setting, range, &text, cx),
            (Control::Date | Control::Line { .. }, InputEvent::PressEnter { .. }) => {
                self.commit_text(setting, &text, cx);
                if !self.errors.contains_key(setting.key) {
                    self.on_leave_field(&super::LeaveField, window, cx);
                }
            }
            (Control::Date | Control::Line { .. }, InputEvent::Blur) | (Control::Text { .. }, InputEvent::Change) => {
                self.commit_text(setting, &text, cx);
            }
            (Control::Lines { .. }, InputEvent::Change) => {
                let lines = text.lines().map(str::trim).filter(|l| !l.is_empty()).map(toml::Value::from).collect();
                let value = toml::Value::Array(lines);
                if !same(self.value(setting, cx).as_ref(), Some(&value)) {
                    self.write(setting, Some(value), cx);
                }
            }
            _ => {}
        }
    }

    /// Write the text typed (a date only if it reads as one); empty, remove
    /// a setting that has no default.
    fn commit_text(&mut self, setting: &'static Setting, text: &str, cx: &mut Context<Self>) {
        let trimmed = text.trim();
        if matches!(setting.control, Control::Date)
            && !trimmed.is_empty()
            && let Err(e) = longhand_core::stats::parse_deadline(trimmed)
        {
            self.errors.insert(setting.key, e.into());
            cx.notify();
            return;
        }
        // Text is kept as typed; a date or a URL without stray spaces.
        let value = if matches!(setting.control, Control::Text { .. }) { text.to_owned() } else { trimmed.to_owned() };
        let value = (!value.is_empty() || setting.default != Lit::Absent).then_some(toml::Value::String(value));
        if same(self.value(setting, cx).as_ref(), value.as_ref()) {
            self.errors.remove(setting.key);
            cx.notify();
        } else {
            self.write(setting, value, cx);
        }
    }

    /// Write the number typed, if it is in range; say the range if not.
    /// Empty, remove a setting that has no default.
    fn commit_number(&mut self, setting: &'static Setting, range: &NumberRange, text: &str, cx: &mut Context<Self>) {
        if text.trim().is_empty() && setting.default == Lit::Absent {
            if self.value(setting, cx).is_some() {
                self.write(setting, None, cx);
            }
            return;
        }
        let parsed = text.trim().parse::<f64>().ok().filter(|n| n.is_finite());
        let fits = |n: f64| n >= range.min && n <= range.max && (!range.integer || n.fract() == 0.);
        match parsed.filter(|n| fits(*n)) {
            Some(n) => {
                let value = if n.fract() == 0. { toml::Value::Integer(i64::lossy_from(n)) } else { toml::Value::Float(n) };
                if same(self.value(setting, cx).as_ref(), Some(&value)) {
                    self.errors.remove(setting.key);
                    cx.notify();
                } else {
                    self.write(setting, Some(value), cx);
                }
            }
            None => {
                self.errors.insert(setting.key, range_message(range).into());
                cx.notify();
            }
        }
    }

    /// A choice's values in a picker.
    pub(super) fn open_choice(&mut self, setting: &'static Setting, window: &mut Window, cx: &mut Context<Self>) {
        let Control::Choice(choices) = &setting.control else { return };
        let current = self.value(setting, cx);
        let items = choices
            .iter()
            .map(|c| {
                let item = PickerItem::new(self.choice_label(setting, c.label, c.value, cx));
                if c.value.is(current.as_ref()) { item.detail("Current") } else { item }
            })
            .collect();
        let this = cx.entity().downgrade();
        Picker::open(
            format!("{}…", setting.name),
            items,
            move |ix, _, cx| {
                let Some(choice) = choices.get(ix) else { return };
                this.update(cx, |view, cx| view.write(setting, choice.value.to_value(), cx)).ok();
            },
            window,
            cx,
        );
    }

    /// One of the values the source lists, in a picker; what no value means
    /// first.
    pub(super) fn open_options(&mut self, setting: &'static Setting, window: &mut Window, cx: &mut Context<Self>) {
        let Control::Options { absent } = &setting.control else { return };
        let current = self.value(setting, cx);
        let mut values: Vec<(SharedString, Option<toml::Value>)> = vec![((*absent).into(), None)];
        values.extend(self.source.options(setting.key, cx).into_iter().map(|(label, value)| (label, Some(value))));
        let items = values
            .iter()
            .map(|(label, value)| {
                let item = PickerItem::new(label.clone());
                if same(value.as_ref(), current.as_ref()) { item.detail("Current") } else { item }
            })
            .collect();
        let this = cx.entity().downgrade();
        Picker::open(
            format!("{}…", setting.name),
            items,
            move |ix, _, cx| {
                let Some((_, value)) = values.get(ix) else { return };
                let value = value.clone();
                this.update(cx, |view, cx| view.write(setting, value, cx)).ok();
            },
            window,
            cx,
        );
    }

    /// What a choice's button says: its value's label, the writer's own
    /// value beside "Use my setting", an option's label.
    pub fn label(&self, setting: &Setting, value: Option<&toml::Value>, cx: &App) -> String {
        match (&setting.control, value) {
            (Control::Choice(choices), value) => match choices.iter().find(|c| c.value.is(value)) {
                Some(choice) => self.choice_label(setting, choice.label, choice.value, cx),
                None => value_label(setting, value),
            },
            (Control::Options { .. }, Some(value)) => match self.source.options(setting.key, cx).into_iter().find(|(_, v)| v == value) {
                Some((label, _)) => label.to_string(),
                None => plain(value),
            },
            _ => value_label(setting, value),
        }
    }

    /// A choice's label; "Use my setting (Where you left off)" for no value
    /// where that is the writer's own setting.
    fn choice_label(&self, setting: &Setting, label: &str, value: Lit, cx: &App) -> String {
        match (value, self.source.inherited(setting.key, cx)) {
            (Lit::Absent, Some(inherited)) => format!("{label} ({inherited})"),
            _ => label.to_owned(),
        }
    }

    /// A theme or font from the installed ones, in a picker that previews
    /// each as the selection moves.
    pub(super) fn open_list(&mut self, setting: &'static Setting, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.value(setting, cx).and_then(|v| v.as_str().map(str::to_owned));
        let mut entries: Vec<(SharedString, Option<String>, Option<String>)> = Vec::new();
        match &setting.control {
            Control::Theme { absent, offer_absent } => {
                if *offer_absent {
                    entries.push(((*absent).into(), None, Some("Light and dark themes".into())));
                }
                for theme in crate::theme::list(cx) {
                    let detail = format!("{} · {}", theme.mode.label(), theme.collection.label());
                    entries.push((theme.name.clone(), Some(theme.name.to_string()), Some(detail)));
                }
            }
            Control::Font { absent } => {
                entries.push(((*absent).into(), None, None));
                let mut fonts = cx.text_system().all_font_names();
                fonts.sort();
                fonts.dedup();
                entries.extend(fonts.into_iter().map(|f| (f.clone().into(), Some(f), None)));
            }
            Control::Switch
            | Control::Choice(_)
            | Control::Number(_)
            | Control::Text { .. }
            | Control::Line { .. }
            | Control::Lines { .. }
            | Control::Date
            | Control::Key
            | Control::Options { .. }
            | Control::Rules { .. } => {
                return;
            }
        }
        // What is chosen now, first.
        if let Some(ix) = entries.iter().position(|(_, value, _)| *value == current) {
            let entry = entries.remove(ix);
            entries.insert(0, entry);
        }
        let items = entries
            .iter()
            .map(|(label, _, detail)| {
                let item = PickerItem::new(label.clone());
                match detail {
                    Some(detail) => item.detail(detail.clone()),
                    None => item,
                }
            })
            .collect();
        let values: Rc<Vec<Option<toml::Value>>> =
            Rc::new(entries.into_iter().map(|(_, value, _)| value.map(toml::Value::String)).collect());
        let source = self.source.clone();
        let preview = {
            let (values, source) = (values.clone(), source.clone());
            move |ix: usize, _: &mut Window, cx: &mut App| {
                if let Some(value) = values.get(ix) {
                    source.preview(setting.key, Some(value.clone()), cx);
                }
            }
        };
        let this = cx.entity().downgrade();
        let pick = {
            let source = source.clone();
            move |ix: usize, _: &mut Window, cx: &mut App| {
                source.preview(setting.key, None, cx);
                let Some(value) = values.get(ix).cloned() else { return };
                this.update(cx, |view, cx| view.write(setting, value, cx)).ok();
            }
        };
        let dismiss = move |cx: &mut App| source.preview(setting.key, None, cx);
        Picker::open_with_preview(format!("{}…", setting.name), items, preview, pick, dismiss, window, cx);
    }

    /// While a key field has the keyboard, the next key pressed (with its
    /// modifiers) is its value, before any binding sees it. Tab moves on,
    /// Escape leaves it as it was.
    pub(super) fn intercept_key(&mut self, event: &KeystrokeEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = self.key_fields.iter().find(|(_, focus)| focus.is_focused(window)).map(|(key, _)| *key) else {
            return;
        };
        let stroke = &event.keystroke;
        if stroke.key == "tab" || stroke.is_modifier_key() {
            return;
        }
        cx.stop_propagation();
        if stroke.key != "escape"
            && let Some(setting) = registry::find(self.scope, key)
            && !self.read_only(cx)
        {
            self.write(setting, Some(toml::Value::String(keystroke_text(stroke))), cx);
        }
        self.on_leave_field(&super::LeaveField, window, cx);
    }
}

impl Field {
    fn text(&self, cx: &App) -> String {
        match &self.input {
            FieldInput::Line(input) => input.read(cx).value().to_string(),
            FieldInput::Lines(input) => input.read(cx).value().to_string(),
        }
    }
}

/// What a text field shows for `value`.
fn field_text(setting: &Setting, value: Option<&toml::Value>) -> String {
    match (&setting.control, value) {
        (Control::Number(_), Some(value)) => number(value).map(format_number).unwrap_or_default(),
        (Control::Lines { .. }, Some(toml::Value::Array(items))) => {
            items.iter().filter_map(toml::Value::as_str).collect::<Vec<_>>().join("\n")
        }
        (_, Some(toml::Value::String(text))) => text.clone(),
        _ => String::new(),
    }
}

/// `17`, `1.6`: a number as the writer would type it, without the noise of
/// an `f32` read back (`1.600000023841858`).
pub(super) fn format_number(n: f64) -> String {
    let rounded = (n * 10_000.).round() / 10_000.;
    format!("{rounded}")
}

/// "Between 8 and 72", for a number out of range.
pub(super) fn range_message(range: &NumberRange) -> String {
    let (min, max) = (format_number(range.min), format_number(range.max));
    if range.integer { format!("A whole number from {min} to {max}") } else { format!("Between {min} and {max}") }
}

/// What a choice, theme or font control's button says for `value`.
pub(crate) fn value_label(setting: &Setting, value: Option<&toml::Value>) -> String {
    match (&setting.control, value) {
        (Control::Choice(choices), value) => match choices.iter().find(|c| c.value.is(value)) {
            Some(choice) => choice.label.to_owned(),
            None => value.map(plain).unwrap_or_default(),
        },
        (Control::Theme { absent, .. } | Control::Font { absent } | Control::Options { absent }, None) => {
            (*absent).to_owned()
        }
        (Control::Key, Some(toml::Value::String(key))) => key_label(key),
        (Control::Number(_), Some(value)) => number(value).map_or_else(|| plain(value), format_number),
        (_, Some(value)) => plain(value),
        (_, None) => String::new(),
    }
}

/// A value as text, a string without its quotes.
fn plain(value: &toml::Value) -> String {
    if let toml::Value::String(s) = value { s.clone() } else { value.to_string() }
}

/// The default, as the reset button's tooltip names it.
pub(super) fn default_label(setting: &Setting) -> String {
    match (setting.default, &setting.control) {
        (Lit::Str(""), _) | (Lit::List(&[]), _) => "empty".to_owned(),
        (default, _) => {
            let label = value_label(setting, default.to_value().as_ref());
            if let Control::Number(range) = &setting.control
                && !range.unit.is_empty()
            {
                format!("{label} {}", range.unit)
            } else {
                label
            }
        }
    }
}

/// `space` → `Space`, `ctrl-k` → `Ctrl+K`, `,` → `,`.
pub fn key_label(key: &str) -> String {
    let parts: Vec<&str> = key.split('-').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return key.to_owned();
    }
    parts
        .iter()
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// A keystroke as keymap files write it: `space`, `ctrl-k`, `alt-,`.
pub(crate) fn keystroke_text(stroke: &Keystroke) -> String {
    let m = &stroke.modifiers;
    let mut text = String::new();
    for (on, name) in [(m.control, "ctrl-"), (m.alt, "alt-"), (m.shift, "shift-"), (m.platform, "super-"), (m.function, "fn-")] {
        if on {
            text.push_str(name);
        }
    }
    text.push_str(&stroke.key);
    text
}

#[cfg(test)]
mod tests {
    // Not `use super::*`: that would bring GPUI's `test` attribute along.
    use super::{Control, default_label, format_number, key_label, range_message, value_label};
    use crate::settings::registry::{Scope, find};

    #[test]
    fn labels_for_values() {
        assert_eq!(format_number(1.600000023841858), "1.6");
        assert_eq!(format_number(17.), "17");
        assert_eq!(key_label("space"), "Space");
        assert_eq!(key_label("ctrl-k"), "Ctrl+K");
        assert_eq!(key_label(","), ",");
        let page = find(Scope::Config, "export.page").unwrap();
        assert_eq!(value_label(page, None), "From your locale");
        assert_eq!(value_label(page, Some(&"a4".into())), "A4");
        let downscale = find(Scope::Config, "images.downscale").unwrap();
        assert_eq!(value_label(downscale, Some(&toml::Value::Integer(1920))), "1920 px");
        assert_eq!(value_label(downscale, Some(&toml::Value::Integer(1600))), "1600");
        assert_eq!(default_label(find(Scope::Config, "prose.size").unwrap()), "17 px");
        assert_eq!(default_label(find(Scope::Config, "export.contact").unwrap()), "empty");
        let quality = find(Scope::Config, "images.quality").unwrap();
        let Control::Number(range) = &quality.control else { panic!("a number") };
        assert_eq!(range_message(range), "A whole number from 1 to 100");
    }
}
