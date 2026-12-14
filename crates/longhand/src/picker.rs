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

/// What the writer picked: an item, or (in a picker that can create) the
/// text they typed, trimmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picked {
    Item(usize),
    New(String),
}

type OnPick = Box<dyn FnOnce(Picked, &mut Window, &mut App)>;

/// The label of the row that creates what was typed (`New pass “…”`).
type CreateLabel = Box<dyn Fn(&str) -> String>;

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
    /// In a picker that can create: the label of the row that does.
    create: Option<CreateLabel>,
    /// What the writer typed, trimmed.
    query: String,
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
        let on_pick = move |picked, window: &mut Window, cx: &mut App| {
            if let Picked::Item(ix) = picked {
                on_pick(ix, window, cx);
            }
        };
        Self::open_with(placeholder, items, None, on_pick, window, cx)
    }

    /// A picker that can also make something new from what the writer
    /// types: while the text names no item exactly, a last row (the only
    /// one if nothing matches) labelled `create(text)` picks
    /// [`Picked::New`].
    pub fn open_or_create(
        placeholder: impl Into<SharedString>,
        items: Vec<PickerItem>,
        create: impl Fn(&str) -> String + 'static,
        on_pick: impl FnOnce(Picked, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Picker> {
        Self::open_with(placeholder, items, Some(Box::new(create)), on_pick, window, cx)
    }

    fn open_with(
        placeholder: impl Into<SharedString>,
        items: Vec<PickerItem>,
        create: Option<CreateLabel>,
        on_pick: impl FnOnce(Picked, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Picker> {
        let restore_focus = window.focused(cx);
        let picker = cx.new(|cx| {
            let haystacks = items.iter().map(PickerItem::haystack).collect();
            let mut picker = Self {
                state: cx.new(|cx| CommandState::new(window, cx)),
                items,
                haystacks,
                matches: Vec::new(),
                placeholder: placeholder.into(),
                on_pick: Some(Box::new(on_pick)),
                create,
                query: String::new(),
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
        // The row that creates: `items.len()` stands for it.
        self.query = query.trim().to_owned();
        let named = self.items.iter().any(|i| i.label.trim().eq_ignore_ascii_case(&self.query));
        if self.create.is_some() && !self.query.is_empty() && !named {
            self.matches.push(Match { item: self.items.len(), positions: Vec::new() });
        }
    }

    fn pick(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.matches.get(row).map(|m| m.item) else { return };
        let Some(on_pick) = self.on_pick.take() else { return };
        window.close_dialog(cx);
        if let Some(focus) = &self.restore_focus {
            focus.focus(window, cx);
        }
        let picked = if item == self.items.len() { Picked::New(self.query.clone()) } else { Picked::Item(item) };
        on_pick(picked, window, cx);
    }
}

impl Render for Picker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, highlight) = (theme.muted_foreground, theme.blue);
        let rows = self.matches.iter().map(|m| {
            let item = match (self.items.get(m.item), &self.create) {
                (Some(item), _) => item.clone(),
                (None, Some(create)) => PickerItem::new(create(&self.query)),
                (None, None) => PickerItem::new(""),
            };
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
            move |query: &str, _: &mut Window, cx: &mut App| {
                this.update(cx, |picker, cx| {
                    picker.set_query(query);
                    cx.notify();
                })
                .ok();
            }
        };
        let on_confirm = Rc::new(move |index: component::IndexPath, window: &mut Window, cx: &mut App| {
            this.update(cx, |picker, cx| picker.pick(index.row, window, cx)).ok();
        });
        Command::new(&self.state)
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
