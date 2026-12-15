//! Pickers: a fuzzy-filtered list in a dialog (`docs/design/ui/keymaps.md`).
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
        /// Search the manual's sections, by heading and by text.
        Manual,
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
    /// More text to find the item by (a manual section's words), searched
    /// for each word of the query, after the label and detail.
    pub search_text: Option<SharedString>,
    /// Other words the item is known by ("preferences" for Settings),
    /// fuzzy-matched after the label and detail, before the search text.
    pub keywords: Vec<SharedString>,
}

impl PickerItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self { label: label.into(), detail: None, keys: None, aliases: &[], search_text: None, keywords: Vec::new() }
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

    pub fn search_text(mut self, text: impl Into<SharedString>) -> Self {
        self.search_text = Some(text.into());
        self
    }

    pub fn keywords<S: Into<SharedString>>(mut self, keywords: impl IntoIterator<Item = S>) -> Self {
        self.keywords = keywords.into_iter().map(Into::into).collect();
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
type OnPreview = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type OnDismiss = Box<dyn FnOnce(&mut App)>;

/// The label of the row that creates what was typed (`New pass “…”`).
type CreateLabel = Box<dyn Fn(&str) -> String>;

struct Match {
    item: usize,
    positions: Vec<usize>,
    /// Where in the item's search text the query was found, shown instead
    /// of the detail.
    snippet: Option<SharedString>,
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
    /// Runs as the selection moves onto an item (the theme picker's preview).
    on_preview: Option<OnPreview>,
    /// Runs if the picker closes without a pick.
    on_dismiss: Option<OnDismiss>,
    /// Where focus goes back to when the picker closes.
    restore_focus: Option<FocusHandle>,
    /// The manual's section about this picker, for F1.
    help: &'static str,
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
        Self::open_inner(placeholder.into(), items, None, only_items(on_pick), None, None, window, cx)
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
        let on_pick = only_items(on_pick);
        Self::open_inner(placeholder.into(), items, None, on_pick, Some(preview), Some(dismiss), window, cx)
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
        let on_pick: OnPick = Box::new(on_pick);
        Self::open_inner(placeholder.into(), items, Some(Box::new(create)), on_pick, None, None, window, cx)
    }

    #[expect(clippy::too_many_arguments, reason = "the one constructor behind the `open*` functions; window and context take two slots")]
    fn open_inner(
        placeholder: SharedString,
        items: Vec<PickerItem>,
        create: Option<CreateLabel>,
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
                create,
                query: String::new(),
                on_preview,
                on_dismiss,
                restore_focus,
                help: "keyboard.md#pickers",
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
        self.matches = find(&self.items, &self.haystacks, query);
        // The row that creates: `items.len()` stands for it.
        self.query = query.trim().to_owned();
        let named = self.items.iter().any(|i| i.label.trim().eq_ignore_ascii_case(&self.query));
        if self.create.is_some() && !self.query.is_empty() && !named {
            self.matches.push(Match { item: self.items.len(), positions: Vec::new(), snippet: None });
        }
    }

    /// Start with `query` typed in the field, as when one place hands a
    /// search over to another ("Search the manual for …").
    pub fn type_query(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.set_query(query);
        self.state.update(cx, |state, cx| state.set_query(query.to_owned(), window, cx));
        cx.notify();
    }

    /// The manual's section F1 opens from this picker.
    pub fn set_help(&mut self, section: &'static str) {
        self.help = section;
    }

    /// F1: close the picker and open the manual at its section.
    fn on_help(&mut self, _: &crate::workspace::Help, window: &mut Window, cx: &mut Context<Self>) {
        self.on_pick = None;
        window.close_dialog(cx);
        if let Some(focus) = &self.restore_focus {
            focus.focus(window, cx);
        }
        cx.set_global(crate::manual::HelpRequest(self.help));
        window.dispatch_action(Box::new(crate::workspace::Help), cx);
    }

    /// The selection is on `row`: preview its item (not the row that creates).
    fn preview(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let item = self.matches.get(row).map(|m| m.item).filter(|&item| item < self.items.len());
        if let (Some(item), Some(on_preview)) = (item, self.on_preview.clone()) {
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
        let picked = if item == self.items.len() { Picked::New(self.query.clone()) } else { Picked::Item(item) };
        on_pick(picked, window, cx);
    }
}

impl Render for Picker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, highlight) = (theme.muted_foreground, theme.blue);
        let rows = self.matches.iter().map(|m| {
            let mut item = match (self.items.get(m.item), &self.create) {
                (Some(item), _) => item.clone(),
                (None, Some(create)) => PickerItem::new(create(&self.query)),
                (None, None) => PickerItem::new(""),
            };
            if m.snippet.is_some() {
                item.detail = m.snippet.clone();
            }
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
        let command = Command::new(&self.state)
            .when(self.on_preview.is_some(), |this| this.on_select(on_select))
            .filterable(false)
            .bordered(false)
            .large()
            .placeholder(self.placeholder.clone())
            .max_h(px(420.))
            .items(rows)
            .on_query(on_query)
            .on_confirm(move |index, window, cx| on_confirm(index, window, cx));
        div().key_context("Picker").on_action(cx.listener(Self::on_help)).child(command)
    }
}

/// The items that match `query`, best first: fuzzy matches of the label
/// and detail, then fuzzy matches of a keyword, then items whose search text
/// has every word of the query. An exact alias comes first of all.
fn find(items: &[PickerItem], haystacks: &[String], query: &str) -> Vec<Match> {
    let mut matches: Vec<Match> = fuzzy::rank(query, haystacks.iter().map(String::as_str))
        .into_iter()
        .map(|r| Match { item: r.index, positions: r.positions, snippet: None })
        .collect();
    if !query.trim().is_empty() {
        matches.extend(keyword_matches(items, &matches, query));
    }
    let words: Vec<String> = query.split_whitespace().map(str::to_ascii_lowercase).collect();
    if !words.is_empty() {
        let matched: std::collections::HashSet<usize> = matches.iter().map(|m| m.item).collect();
        for (ix, item) in items.iter().enumerate() {
            let Some(text) = item.search_text.as_ref().filter(|_| !matched.contains(&ix)) else { continue };
            let lower = text.to_ascii_lowercase();
            if words.iter().all(|w| lower.contains(w.as_str())) {
                let at = words.first().and_then(|w| lower.find(w.as_str())).unwrap_or(0);
                matches.push(Match { item: ix, positions: Vec::new(), snippet: Some(snippet(text, at).into()) });
            }
        }
    }
    // An exact alias wins, typed with or without a leading `:`.
    let typed = query.trim().trim_start_matches(':');
    if let Some(item) = items.iter().position(|i| i.aliases.contains(&typed)) {
        matches.retain(|m| m.item != item);
        matches.insert(0, Match { item, positions: Vec::new(), snippet: None });
    }
    matches
}

/// Items not in `matched` with a keyword that fuzzy-matches `query`, best
/// match first; the keyword is shown beside the label (after the detail).
fn keyword_matches(items: &[PickerItem], matched: &[Match], query: &str) -> Vec<Match> {
    let matched: std::collections::HashSet<usize> = matched.iter().map(|m| m.item).collect();
    let keywords: Vec<(usize, &SharedString)> = (items.iter().enumerate())
        .filter(|(ix, _)| !matched.contains(ix))
        .flat_map(|(ix, item)| item.keywords.iter().map(move |k| (ix, k)))
        .collect();
    let mut seen = std::collections::HashSet::new();
    fuzzy::rank(query, keywords.iter().map(|(_, k)| k.as_ref()))
        .into_iter()
        .filter_map(|r| keywords.get(r.index))
        // The best of an item's keywords, once.
        .filter(|(ix, _)| seen.insert(*ix))
        .filter_map(|&(ix, keyword)| {
            let detail = items.get(ix)?.detail.as_ref();
            let snippet = detail.map_or_else(|| keyword.clone(), |d| format!("{d} · {keyword}").into());
            Some(Match { item: ix, positions: Vec::new(), snippet: Some(snippet) })
        })
        .collect()
}

/// An `on_pick` for a picker without a row that creates: only items are picked.
fn only_items(on_pick: impl FnOnce(usize, &mut Window, &mut App) + 'static) -> OnPick {
    Box::new(move |picked, window, cx| {
        if let Picked::Item(ix) = picked {
            on_pick(ix, window, cx);
        }
    })
}

/// Some words of `text` around byte `at`.
fn snippet(text: &str, at: usize) -> String {
    let at = text.floor_char_boundary(at);
    // Whole words: from after a space, to before one.
    let mut start = text.floor_char_boundary(at.saturating_sub(30));
    if start > 0 {
        start = text.get(start..at).and_then(|t| t.find(' ')).map_or(start, |space| start + space + 1);
    }
    let mut end = text.floor_char_boundary(at.saturating_add(90));
    if end < text.len() {
        end = text.get(at..end).and_then(|t| t.rfind(' ')).map_or(end, |space| at + space);
    }
    let mut out = String::new();
    if start > 0 {
        out.push('…');
    }
    out.push_str(text.get(start..end).unwrap_or_default().trim());
    if end < text.len() {
        out.push('…');
    }
    out
}

/// A keybinding as the writer types it: `Ctrl+Shift+P`, `Space f`.
pub fn format_binding(binding: &KeyBinding) -> SharedString {
    crate::keys::format_binding(binding).into()
}

#[cfg(test)]
mod tests {
    use super::{PickerItem, find};

    #[test]
    fn search_text_matches_after_labels() {
        let items = vec![
            PickerItem::new("Keyboard › Pickers"),
            PickerItem::new("Writing › Scenes").search_text("Each scene is a file with a dialect of Markdown."),
            PickerItem::new("Annotations › Dialects").search_text("Spelling follows the project's dialect."),
        ];
        let haystacks: Vec<String> = items.iter().map(PickerItem::haystack).collect();
        let rows = |query| find(&items, &haystacks, query).iter().map(|m| m.item).collect::<Vec<_>>();
        assert_eq!(rows("dialect"), [2, 1], "the heading first, then the text");
        assert_eq!(rows("markdown file"), [1], "every word, in any order");
        assert_eq!(rows("pickers"), [0]);
        let found = find(&items, &haystacks, "markdown");
        assert_eq!(found[0].snippet.as_deref(), Some("…is a file with a dialect of Markdown."));
    }

    #[test]
    fn keywords_match_after_labels_and_before_text() {
        let items = vec![
            PickerItem::new("Appearance › Prose typography").search_text("The font of the prose."),
            PickerItem::new("Writing › Autocorrect").keywords(["smart quotes", "typographer"]),
            PickerItem::new("Typewriter scrolling").search_text("Keeps the cursor still."),
            PickerItem::new("Settings").detail("Manual").keywords(["preferences", "options"]),
            PickerItem::new("Appearance › Themes").keywords(["typeface"]).search_text("A typeface is not a theme."),
        ];
        let haystacks: Vec<String> = items.iter().map(PickerItem::haystack).collect();
        let rows = |query| find(&items, &haystacks, query).iter().map(|m| m.item).collect::<Vec<_>>();
        assert_eq!(rows("smart quotes"), [1], "a keyword the section doesn't use");
        let typ = rows("typ");
        let tier = |rows: &[usize]| {
            let mut rows = rows.to_vec();
            rows.sort_unstable();
            rows
        };
        assert_eq!((tier(&typ[..2]), tier(&typ[2..])), (vec![0, 2], vec![1, 4]), "titles first, then keywords");
        assert_eq!(rows("prefs"), [3], "keywords match fuzzily");
        let found = find(&items, &haystacks, "options");
        assert_eq!(found[0].snippet.as_deref(), Some("Manual · options"), "the keyword beside the detail");
        assert_eq!(rows("font"), [0], "then the text");
        assert_eq!(rows(""), [0, 1, 2, 3, 4], "no query: everything once");
    }
}
