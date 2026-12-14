//! Pickers: a fuzzy-filtered list in a dialog (`docs/design.md` §8).
//!
//! One component serves the command palette, the scene and entity pickers,
//! and the questions a command asks ("Move scene to chapter…"). The opener
//! supplies the items, most relevant first, and what to do with the one the
//! writer picks. Matching and ranking are ours ([`crate::fuzzy`]); GPUI Kit's
//! `Command` component only draws the list and handles the keys.

use std::rc::Rc;

use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::fuzzy;

actions!(
    picker,
    [
        /// Search every command by name.
        Commands,
        /// Open a scene by title.
        Scenes,
        /// Find a story-bible entry by name or alias.
        Entities,
        /// Find any scene, chapter or story-bible entry.
        Everything,
        /// Return to a recently opened item.
        Recent,
        /// Find a comment or suggestion in the open scene.
        Annotations,
    ]
);

#[derive(Clone)]
pub struct PickerItem {
    pub label: SharedString,
    /// Muted text after the label: a chapter, an entity type.
    pub detail: Option<SharedString>,
    /// A key hint at the end of the row.
    pub keys: Option<SharedString>,
    /// Exact names that put this item first (`w` for Save), as in a modal
    /// editor's `:` command line. Not fuzzy-matched.
    pub aliases: &'static [&'static str],
}

impl PickerItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self { label: label.into(), detail: None, keys: None, aliases: &[] }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn keys(mut self, keys: Option<SharedString>) -> Self {
        self.keys = keys;
        self
    }

    pub fn aliases(mut self, aliases: &'static [&'static str]) -> Self {
        self.aliases = aliases;
        self
    }

    /// The text the query is matched against: the label, then the detail.
    fn haystack(&self) -> String {
        match &self.detail {
            Some(detail) => format!("{} {detail}", self.label),
            None => self.label.to_string(),
        }
    }
}

type OnPick = Box<dyn FnOnce(usize, &mut Window, &mut App)>;
type OnPreview = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type OnDismiss = Box<dyn FnOnce(&mut App)>;

struct Match {
    item: usize,
    positions: Vec<usize>,
}

pub struct Picker {
    state: Entity<CommandState>,
    items: Vec<PickerItem>,
    haystacks: Vec<String>,
    matches: Vec<Match>,
    placeholder: SharedString,
    on_pick: Option<OnPick>,
    /// Runs as the selection moves onto an item (the theme picker's preview).
    on_preview: Option<OnPreview>,
    /// Runs if the picker closes without a pick.
    on_dismiss: Option<OnDismiss>,
    /// Where focus goes back to when the picker closes.
    restore_focus: Option<FocusHandle>,
}

impl Picker {
    /// Open a picker in a dialog. `on_pick` runs with the index of the chosen
    /// item, after the dialog has closed and focus is back where it was.
    pub fn open(
        placeholder: impl Into<SharedString>,
        items: Vec<PickerItem>,
        on_pick: impl FnOnce(usize, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Picker> {
        Self::open_inner(placeholder.into(), items, Box::new(on_pick), None, None, window, cx)
    }

    /// Like [`Self::open`], and `on_preview` runs with the index of each
    /// item the selection moves onto; `on_dismiss` runs if the picker closes
    /// without a pick (Escape, a click outside).
    pub fn open_with_preview(
        placeholder: impl Into<SharedString>,
        items: Vec<PickerItem>,
        on_preview: impl Fn(usize, &mut Window, &mut App) + 'static,
        on_pick: impl FnOnce(usize, &mut Window, &mut App) + 'static,
        on_dismiss: impl FnOnce(&mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Picker> {
        let (preview, dismiss): (OnPreview, OnDismiss) = (Rc::new(on_preview), Box::new(on_dismiss));
        Self::open_inner(placeholder.into(), items, Box::new(on_pick), Some(preview), Some(dismiss), window, cx)
    }

    fn open_inner(
        placeholder: SharedString,
        items: Vec<PickerItem>,
        on_pick: OnPick,
        on_preview: Option<OnPreview>,
        on_dismiss: Option<OnDismiss>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Picker> {
        let restore_focus = window.focused(cx);
        let picker = cx.new(|cx| {
            let haystacks = items.iter().map(PickerItem::haystack).collect();
            // Closing without a pick: the dialog drops the picker.
            cx.on_release(|picker: &mut Picker, cx| {
                if picker.on_pick.is_some()
                    && let Some(on_dismiss) = picker.on_dismiss.take()
                {
                    on_dismiss(cx);
                }
            })
            .detach();
            let mut picker = Self {
                state: cx.new(|cx| CommandState::new(window, cx)),
                items,
                haystacks,
                matches: Vec::new(),
                placeholder,
                on_pick: Some(on_pick),
                on_preview,
                on_dismiss,
                restore_focus,
            };
            picker.set_query("");
            picker
        });
        let first_render = std::cell::Cell::new(true);
        let content = picker.clone();
        window.open_dialog(cx, move |dialog, window, cx| {
            if first_render.replace(false) {
                let state = content.read(cx).state.clone();
                state.update(cx, |state, cx| state.focus(window, cx));
            }
            dialog.w(px(600.)).close_button(false).margin_top(px(80.)).p_0().child(content.clone())
        });
        picker
    }

    fn set_query(&mut self, query: &str) {
        self.matches = fuzzy::rank(query, self.haystacks.iter().map(String::as_str))
            .into_iter()
            .map(|r| Match { item: r.index, positions: r.positions })
            .collect();
        // An exact alias wins, typed with or without a leading `:`.
        let typed = query.trim().trim_start_matches(':');
        if let Some(item) = self.items.iter().position(|i| i.aliases.contains(&typed)) {
            self.matches.retain(|m| m.item != item);
            self.matches.insert(0, Match { item, positions: Vec::new() });
        }
    }

    fn preview(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let (Some(item), Some(on_preview)) = (self.matches.get(row).map(|m| m.item), self.on_preview.clone()) {
            on_preview(item, window, cx);
        }
    }

    fn pick(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.matches.get(row).map(|m| m.item) else { return };
        let Some(on_pick) = self.on_pick.take() else { return };
        window.close_dialog(cx);
        if let Some(focus) = &self.restore_focus {
            focus.focus(window, cx);
        }
        on_pick(item, window, cx);
    }
}

impl Render for Picker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, highlight) = (theme.muted_foreground, theme.blue);
        let rows = self.matches.iter().map(|m| {
            let item = self.items[m.item].clone();
            let ranges = fuzzy::highlight_ranges(&item.label, &m.positions, item.label.len());
            CommandItem::new().label(item.label.clone()).child(move |_, _| {
                let style = HighlightStyle { color: Some(highlight), font_weight: Some(FontWeight::BOLD), ..Default::default() };
                let label = StyledText::new(item.label.clone()).with_highlights(ranges.iter().map(|r| (r.clone(), style)));
                h_flex()
                    .w_full()
                    .gap_3()
                    .child(div().flex_none().child(label))
                    .children(item.detail.clone().map(|d| div().flex_1().min_w_0().truncate().text_color(muted).child(d)))
                    .when(item.detail.is_none(), |this| this.child(div().flex_1()))
                    .children(item.keys.clone().map(|k| Kbd::label(k).flex_none()))
            })
        });
        let this = cx.entity().downgrade();
        let on_query = {
            let this = this.clone();
            move |query: &str, window: &mut Window, cx: &mut App| {
                this.update(cx, |picker, cx| {
                    picker.set_query(query);
                    // The selection is back on the first row, which is now
                    // another item: GPUI Kit doesn't count that as a move.
                    picker.preview(0, window, cx);
                    cx.notify();
                })
                .ok();
            }
        };
        let on_select = {
            let this = this.clone();
            move |index: component::IndexPath, window: &mut Window, cx: &mut App| {
                this.update(cx, |picker, cx| picker.preview(index.row, window, cx)).ok();
            }
        };
        let on_confirm = Rc::new(move |index: component::IndexPath, window: &mut Window, cx: &mut App| {
            this.update(cx, |picker, cx| picker.pick(index.row, window, cx)).ok();
        });
        Command::new(&self.state)
            .when(self.on_preview.is_some(), |this| this.on_select(on_select))
            .filterable(false)
            .bordered(false)
            .large()
            .placeholder(self.placeholder.clone())
            .max_h(px(420.))
            .items(rows)
            .on_query(on_query)
            .on_confirm(move |index, window, cx| on_confirm(index, window, cx))
    }
}

/// A keybinding as the writer types it: `Ctrl+Shift+P`, `Space F`.
pub fn format_binding(binding: &KeyBinding) -> SharedString {
    binding
        .keystrokes()
        .iter()
        .map(|k| {
            Kbd::format(&Keystroke { modifiers: *k.modifiers(), key: k.key().into(), key_char: None })
        })
        .collect::<Vec<_>>()
        .join(" ")
        .into()
}
