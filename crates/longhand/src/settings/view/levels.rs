//! The manuscript's levels (`docs/design/sections/manuscript-levels.md`,
//! "Changing the schema"): under their row, each level from the top down
//! with its name, whether it is required and in the book, and buttons to add
//! one above it and to remove it; then the presets. A change goes through
//! the source, which asks first when it does something to the novel.

use std::collections::HashMap;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::levels::{Level, Levels, MAX_LEVELS, PRESETS};
use longhand_core::structure::schema::LevelChange;

use super::SettingsView;
use crate::keys;
use crate::settings::file;
use crate::settings::registry::Setting;

/// Names for a level added, the first that no level has.
const NEW_NAMES: &[&str] = &["Part", "Book", "Act", "Section", "Volume"];
/// The same for one below the lowest.
const NEW_LOWEST: &[&str] = &["Chapter", "Sequence", "Section"];

/// Why a level can't be added, and why the last one can't go.
const FULL: &str = "A novel has four levels at most";
const ONLY: &str = "A novel has at least one level";

/// The name fields, by level.
pub(super) type LevelFields = HashMap<Slug, (Entity<InputState>, Subscription)>;

impl SettingsView {
    /// The levels the setting has now.
    fn levels(&self, setting: &Setting, cx: &App) -> Levels {
        let value = file::get(&self.source.table(cx), setting.key).cloned();
        value.and_then(|v| v.try_into().ok()).unwrap_or_default()
    }

    /// Make the name field of each level that has none, and show its name in
    /// it unless the writer is typing there.
    pub(super) fn sync_levels(&mut self, setting: &'static Setting, window: &mut Window, cx: &mut Context<Self>) {
        let levels = self.levels(setting, cx);
        self.level_fields.retain(|id, _| levels.get(id).is_some());
        for level in levels.iter() {
            if let Some((input, _)) = self.level_fields.get(&level.id) {
                let typing = input.focus_handle(cx).contains_focused(window, cx);
                if !typing && input.read(cx).value() != level.name.as_str() {
                    input.update(cx, |input, cx| input.set_value(level.name.clone(), window, cx));
                }
                continue;
            }
            let input = cx.new(|cx| InputState::new(window, cx).default_value(level.name.clone()));
            let id = level.id.clone();
            let subscription = cx.subscribe_in(&input, window, move |this, input, event, window, cx| match event {
                InputEvent::PressEnter { .. } | InputEvent::Blur => {
                    let name = input.read(cx).value().trim().to_owned();
                    this.rename_level(setting, &id, name, window, cx);
                }
                InputEvent::Change | InputEvent::Focus => {}
            });
            self.level_fields.insert(level.id.clone(), (input, subscription));
        }
    }

    /// Enter on the row: into the first level's name.
    pub(super) fn focus_levels(&self, setting: &Setting, window: &mut Window, cx: &mut App) {
        let levels = self.levels(setting, cx);
        let first = levels.iter().next().and_then(|level| self.level_fields.get(&level.id));
        if let Some(focus) = first.map(|(input, _)| input.focus_handle(cx)) {
            focus.focus(window, cx);
        }
    }

    fn rename_level(&mut self, setting: &'static Setting, id: &Slug, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let levels = self.levels(setting, cx);
        if levels.get(id).is_some_and(|level| level.name != name) {
            self.change_levels(setting, LevelChange::Rename { level: id.clone(), name }, window, cx);
        }
    }

    /// Ask the source for a change to the levels.
    pub fn change_levels(&mut self, setting: &'static Setting, change: LevelChange, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only(cx) {
            return;
        }
        let changed = self.source.clone().change_levels(change, window, cx);
        self.set_error(setting.key, changed.err(), cx);
    }

    pub(super) fn render_levels(&mut self, setting: &'static Setting, read_only: bool, cx: &mut Context<Self>) -> AnyElement {
        let levels = self.levels(setting, cx);
        let full = levels.count() >= MAX_LEVELS;
        let mut list = v_flex().mt_2().gap_1();
        for (ix, level) in levels.iter().enumerate() {
            list = list.child(self.render_level(setting, &levels, ix, level, read_only, cx));
        }
        let below = new_name(&levels, NEW_LOWEST);
        let add_below = Button::new("settings-level-below")
            .ghost()
            .xsmall()
            .icon(IconName::Plus)
            .label(format!("Add a level below {}", levels.lowest().name))
            .when(full, |button| button.tooltip(FULL))
            .disabled(read_only || full)
            .on_click(cx.listener(move |this, _, window, cx| {
                let change = LevelChange::Add { at: MAX_LEVELS, name: below.clone(), required: true };
                this.change_levels(setting, change, window, cx);
            }));
        let names: Vec<&str> = levels.iter().map(|level| level.name.as_str()).collect();
        let series = levels.manuscript().is_some();
        let presets = PRESETS.iter().enumerate().map(|(ix, preset)| {
            Button::new(("settings-levels-preset", ix))
                .outline()
                .xsmall()
                .label(preset.join(" › "))
                .selected(!series && names == *preset)
                .disabled(read_only)
                .on_click(cx.listener(move |this, _, window, cx| {
                    let names = preset.iter().map(|name| (*name).to_owned()).collect();
                    this.change_levels(setting, LevelChange::Preset(names), window, cx);
                }))
        });
        let presets = h_flex()
            .flex_wrap()
            .gap_2()
            .pt_2()
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child("Or choose"))
            .children(presets)
            .child(Button::new("settings-levels-series").outline().xsmall().label("Series")
                .selected(series).disabled(read_only || series || full)
                .tooltip("Add Manuscript above the current levels and keep the existing book together")
                .on_click(cx.listener(move |this, _, window, cx| {
                    let table = this.source.table(cx);
                    let title = table.get("title").and_then(toml::Value::as_str).unwrap_or("Manuscript 1").to_owned();
                    this.change_levels(setting, LevelChange::Series { title }, window, cx);
                })));
        list.child(h_flex().child(add_below)).child(presets)
            .when(full && !series, |list| list.child(div().text_xs().text_color(cx.theme().muted_foreground)
                .child("Four levels is the limit. To make a series, use the top level as your manuscripts or leave the structure as it is.")))
            .into_any_element()
    }

    fn render_level(
        &self,
        setting: &'static Setting,
        levels: &Levels,
        ix: usize,
        level: &Level,
        read_only: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let muted = cx.theme().muted_foreground;
        let lowest = levels.is_lowest(&level.id);
        let name = self.level_fields.get(&level.id).map(|(input, _)| Input::new(input).small().disabled(read_only));
        let check = |id: &'static str, label: &'static str, on: bool, tip: String, change: fn(Slug, bool) -> LevelChange| {
            let level = level.id.clone();
            let tip: SharedString = tip.into();
            div().id((id, ix)).tooltip(keys::tip(tip)).child(
                Checkbox::new((ElementId::from(id), "box")).label(label).checked(on).disabled(read_only).on_click(
                    cx.listener(move |this, on: &bool, window, cx| {
                        this.change_levels(setting, change(level.clone(), *on), window, cx);
                    }),
                ),
            )
        };
        let options = if lowest {
            div().text_xs().text_color(muted).child("Holds the scenes; always in the book").into_any_element()
        } else if level.role.is_some() {
            div().text_xs().text_color(muted).child("Required · Supplies the book title").into_any_element()
        } else {
            let below = longhand_core::levels::plural(&levels.lowest().lower());
            h_flex()
                .gap_4()
                .child(check(
                    "settings-level-required",
                    "Required",
                    level.required,
                    format!("On, all {below} must be in a {}. Off, some may stand on their own, as a prologue does.", level.lower()),
                    |level, required| LevelChange::Require { level, required },
                ))
                .child(check(
                    "settings-level-in-book",
                    "In the book",
                    level.in_book,
                    "On, its titles are printed in exports. Off, it only helps you plan.".into(),
                    |level, in_book| LevelChange::InBook { level, in_book },
                ))
                .into_any_element()
        };
        let options = v_flex().gap_1().child(options).when(ix == 0 && !lowest, |row| {
            row.child(check(
                "settings-level-manuscripts", "Each section at this level is a manuscript", level.role.is_some(),
                "Use this level for a series. Every chapter must belong to a manuscript.".into(),
                |_, on| LevelChange::Manuscripts(on),
            ))
        });
        let above = new_name(levels, NEW_NAMES);
        let removed = level.id.clone();
        let full = levels.count() >= MAX_LEVELS;
        h_flex()
            .gap_3()
            .pl_2()
            .child(div().flex_none().w(px(180.)).children(name))
            .child(div().flex_1().min_w_0().child(options))
            .child(
                Button::new(("settings-level-add", ix))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Plus)
                    .tooltip(if full { FULL.to_owned() } else { format!("Add a level above {}", level.name) })
                    .disabled(read_only || full || level.role.is_some())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let change = LevelChange::Add { at: ix, name: above.clone(), required: false };
                        this.change_levels(setting, change, window, cx);
                    })),
            )
            .child(
                Button::new(("settings-level-remove", ix))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .tooltip(if levels.count() == 1 { ONLY.to_owned() } else { format!("Remove {}", level.name) })
                    .disabled(read_only || levels.count() == 1 || (lowest && levels.count() == 2 && levels.manuscript().is_some()))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.change_levels(setting, LevelChange::Remove(removed.clone()), window, cx);
                    })),
            )
    }
}

/// The first of `names` that no level has, or "Level 2" and on.
fn new_name(levels: &Levels, names: &[&str]) -> String {
    let free = |name: &String| !levels.iter().any(|level| level.name.to_lowercase() == name.to_lowercase());
    let numbered = (2..).map(|n| format!("Level {n}"));
    names.iter().map(|name| (*name).to_owned()).chain(numbered).find(free).unwrap_or_default()
}
