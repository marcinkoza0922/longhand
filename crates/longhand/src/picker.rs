//! Pickers: a fuzzy-filtered list in a dialog (`docs/design/ui/keymaps.md`).
//!
//! One component serves the command palette, the scene and entity pickers,
//! and the questions a command asks ("Move scene to chapter…"). The opener
//! supplies the items, most relevant first, and what to do with the one the
//! writer picks. Where the writer can make what is picked from, the picker
//! can make one of what they typed ([`Create`]). Matching and ranking are
//! ours ([`find`], [`crate::fuzzy`]); GPUI Kit's `Command` component only
//! draws the list and handles the keys ([`render`]).

use std::rc::Rc;

use gpui_kit::component::command::CommandState;
use gpui_kit::component::{IndexPath, WindowExt as _};
use gpui_kit::*;

mod find;
mod render;
#[cfg(test)]
pub mod testing;

use find::find;

actions!(
    picker,
    [
        /// Search every command by name.
        Commands,
        /// Open a scene by title.
        Scenes,
        /// Find a Codex entry by name or alias.
        Entities,
        Notes,
        Research,
        LastDocument,
        /// Find any scene, chapter or Codex entry.
        Everything,
        /// Return to a recently opened item.
        Recent,
        /// Find a comment or suggestion in the open scene.
        Annotations,
        /// Search the manual's sections, by heading and by text.
        Manual,
        /// In a picker of places to go: open the selected one in the other pane.
        PickToSide,
        /// Open a prompt to create an item from a picker.
        PromptCreate,
    ]
);

#[derive(Clone)]
pub struct PickerItem {
    pub label: SharedString,
    /// Optional SVG asset path drawn before the label.
    pub icon: Option<SharedString>,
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
    /// Render the item's label in this font family (for font preview pickers).
    pub font_family: Option<SharedString>,
    /// Can't be used here: drawn dim and listed after the others. It can
    /// still be picked, and then says why not.
    pub dimmed: bool,
    /// Beside a dimmed item, in place of its detail: where it can be used.
    pub note: Option<SharedString>,
}

impl PickerItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            detail: None,
            keys: None,
            aliases: &[],
            search_text: None,
            keywords: Vec::new(),
            font_family: None,
            dimmed: false,
            note: None,
        }
    }

    pub fn icon(mut self, path: impl Into<SharedString>) -> Self {
        self.icon = Some(path.into());
        self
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

    pub fn font_family(mut self, family: impl Into<SharedString>) -> Self {
        self.font_family = Some(family.into());
        self
    }

    /// It can't be used here, only where `note` says (if that can be said).
    pub fn dimmed(mut self, note: Option<SharedString>) -> Self {
        self.dimmed = true;
        self.note = note;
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
type OnCreate = Box<dyn Fn(String, &mut Window, &mut App)>;

/// What a picker can make from the text typed, as its command is called:
/// "New thread".
struct Create {
    label: SharedString,
    hint: Option<SharedString>,
}

impl Create {
    fn new(label: SharedString) -> Self {
        Self { label, hint: None }
    }

    /// The label of the row that makes it: `New thread “Smugglers”`.
    fn row(&self, typed: &str) -> String {
        format!("{} “{typed}”", self.label)
    }

    /// What says so before anything is typed.
    fn hint(&self) -> SharedString {
        if let Some(hint) = &self.hint {
            return hint.clone();
        }
        let mut chars = self.label.chars();
        let what: String = chars.next().map(|c| c.to_lowercase().chain(chars).collect()).unwrap_or_default();
        format!("Not listed? Type a name to make a {what}.").into()
    }
}

/// Part of the list, under its own heading.
pub struct Section {
    pub heading: SharedString,
    /// Which of the picker's items, by index. One can be in several.
    pub items: Vec<usize>,
}

/// Rows shown together, under a heading or (while typing) none.
struct Group {
    heading: Option<SharedString>,
    rows: Vec<Match>,
}

struct Match {
    item: usize,
    positions: Vec<usize>,
    /// Where in the item's search text the query was found, shown instead
    /// of the detail.
    snippet: Option<SharedString>,
}

pub struct Picker {
    /// Apply once, after the command component has installed its rows.
    pub(crate) initial_row: Option<usize>,
    state: Entity<CommandState>,
    items: Vec<PickerItem>,
    haystacks: Vec<String>,
    /// What is listed now, never with an empty group.
    groups: Vec<Group>,
    /// The parts of the list with nothing typed; none for one plain list.
    sections: Vec<Section>,
    placeholder: SharedString,
    on_pick: Option<OnPick>,
    /// Runs instead with `Ctrl+Enter` or a `Ctrl+click`, in a picker of places
    /// to go: opens the item in the other pane.
    on_side: Option<OnPick>,
    /// In a picker that can create: what it makes.
    create: Option<Create>,
    /// Optional button to ask for a name without replacing the current query.
    on_create: Option<OnCreate>,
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
    /// one if nothing matches) picks [`Picked::New`]. `create` is what it
    /// makes, as "New thread".
    pub fn open_or_create(
        placeholder: impl Into<SharedString>,
        items: Vec<PickerItem>,
        create: impl Into<SharedString>,
        on_pick: impl FnOnce(Picked, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Picker> {
        let on_pick: OnPick = Box::new(on_pick);
        Self::open_inner(placeholder.into(), items, Some(Create::new(create.into())), on_pick, None, None, window, cx)
    }

    #[expect(clippy::too_many_arguments, reason = "the one constructor behind the `open*` functions; window and context take two slots")]
    fn open_inner(
        placeholder: SharedString,
        items: Vec<PickerItem>,
        create: Option<Create>,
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
                initial_row: None,
                state: cx.new(|cx| CommandState::new(window, cx)),
                items,
                haystacks,
                groups: Vec::new(),
                sections: Vec::new(),
                placeholder,
                on_pick: Some(on_pick),
                on_side: None,
                create,
                on_create: None,
                query: String::new(),
                on_preview,
                on_dismiss,
                restore_focus,
                help: "keyboard.md#pickers",
            };
            picker.set_query("");
            picker
        });
        #[cfg(test)]
        testing::opened(picker.downgrade(), cx);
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

    /// With nothing typed, list the items in parts with headings. Items in
    /// none are only found by typing.
    pub fn set_sections(&mut self, sections: Vec<Section>) {
        self.sections = sections;
        let query = self.query.clone();
        self.set_query(&query);
    }

    fn set_query(&mut self, query: &str) {
        self.query = query.trim().to_owned();
        let of_section = |section: &Section| {
            let rows = section.items.iter().map(|&item| Match { item, positions: Vec::new(), snippet: None }).collect();
            Group { heading: Some(section.heading.clone()), rows }
        };
        self.groups = if self.query.is_empty() && !self.sections.is_empty() {
            self.sections.iter().map(of_section).collect()
        } else {
            let mut rows = find(&self.items, &self.haystacks, query);
            // The row that creates: `items.len()` stands for it.
            let named = self.items.iter().any(|i| i.label.trim().to_lowercase() == self.query.to_lowercase());
            if self.create.is_some() && !self.query.is_empty() && !named {
                rows.push(Match { item: self.items.len(), positions: Vec::new(), snippet: None });
            }
            vec![Group { heading: None, rows }]
        };
        self.groups.retain(|group| !group.rows.is_empty());
    }

    /// The item on a row; `items.len()` for the row that creates.
    fn item_at(&self, index: IndexPath) -> Option<usize> {
        self.groups.get(index.section)?.rows.get(index.row).map(|m| m.item)
    }

    /// Start with `query` typed in the field, as when one place hands a
    /// search over to another ("Search the manual for …").
    pub fn type_query(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.set_query(query);
        self.state.update(cx, |state, cx| state.set_query(query.to_owned(), window, cx));
        cx.notify();
    }

    /// The items can open in the other pane too, as `on_side` does.
    pub fn set_side(&mut self, on_side: impl FnOnce(usize, &mut Window, &mut App) + 'static) {
        self.on_side = Some(only_items(on_side));
    }

    pub fn set_create_prompt(&mut self, prompt: impl Fn(String, &mut Window, &mut App) + 'static) {
        self.on_create = Some(Box::new(prompt));
    }

    /// Override the footer hint shown before anything is typed in a create-enabled picker.
    pub fn set_create_hint(&mut self, hint: impl Into<SharedString>) {
        if let Some(create) = &mut self.create {
            create.hint = Some(hint.into());
        }
    }

    fn prompt_create(&mut self, _: &PromptCreate, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(prompt) = &self.on_create {
            prompt(self.query.clone(), window, cx);
        }
    }

    fn on_pick_to_side(&mut self, _: &PickToSide, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.state.read(cx).selected_index() {
            self.pick(index, true, window, cx);
        }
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

    /// The selection is on a row: preview its item (not the row that creates).
    fn preview(&mut self, index: IndexPath, window: &mut Window, cx: &mut Context<Self>) {
        let item = self.item_at(index).filter(|&item| item < self.items.len());
        if let (Some(item), Some(on_preview)) = (item, self.on_preview.clone()) {
            on_preview(item, window, cx);
        }
    }

    fn pick(&mut self, index: IndexPath, to_side: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.item_at(index) else { return };
        let picked = if item == self.items.len() { Picked::New(self.query.clone()) } else { Picked::Item(item) };
        self.finish(picked, to_side, window, cx);
    }

    pub fn finish(&mut self, picked: Picked, to_side: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(on_pick) = self.on_pick.take() else { return };
        let on_pick = self.on_side.take().filter(|_| to_side).unwrap_or(on_pick);
        window.close_dialog(cx);
        if let Some(focus) = &self.restore_focus {
            focus.focus(window, cx);
        }
        on_pick(picked, window, cx);
    }
}

/// An `on_pick` for a picker without a row that creates: only items are picked.
fn only_items(on_pick: impl FnOnce(usize, &mut Window, &mut App) + 'static) -> OnPick {
    Box::new(move |picked, window, cx| {
        if let Picked::Item(ix) = picked {
            on_pick(ix, window, cx);
        }
    })
}

/// A keybinding as the writer types it: `Ctrl+Shift+P`, `Space f`.
pub fn format_binding(binding: &KeyBinding) -> SharedString {
    crate::keys::format_binding(binding).into()
}
