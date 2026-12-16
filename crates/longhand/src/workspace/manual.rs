//! The manual in the workspace (`docs/design/ui/help.md`): opening it,
//! F1 for the focused panel, and searching it.

use gpui_kit::*;

use super::{Doc, Help, OpenDoc, OpenManual, Workspace};

actions!(
    workspace,
    [
        /// Open the manual's Keyboard chapter: presets, keymap files, pickers, the palette.
        KeyboardReference,
    ]
);
use crate::binder::BinderRef;
use crate::bottom_panel::Tab;
use crate::manual::{self, view::ManualView};
use crate::picker::{self, Picker, PickerItem};

/// The manual's entry in the UI state's `views`: where it was.
pub(super) const VIEW_KEY: &str = "manual";

pub(super) fn view_state(location: &str) -> toml::Table {
    toml::Table::from_iter([("location".to_owned(), toml::Value::from(location))])
}

impl Workspace {
    /// Open the manual at `location` (`keyboard.md#pickers`), or where it
    /// was last. If it is open, go there in it.
    pub(super) fn open_manual(
        &mut self,
        location: Option<&str>,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_open(&BinderRef::Manual, window, cx);
        if let Some(Doc::Manual(view)) = self.pane.open.as_ref().map(|open| &open.doc) {
            if let Some(location) = location {
                view.update(cx, |view, cx| view.go_to(location, true, cx));
            }
        } else {
            let again = location.map(str::to_owned);
            let open = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.open_manual(again.as_deref(), focus, window, cx)
            };
            if !self.may_open(open, window, cx) {
                return;
            }
            let remembered = self.view_states.get(VIEW_KEY).and_then(|state| state.get("location")?.as_str());
            let location = location.or(remembered).unwrap_or(manual::DEFAULT_HELP).to_owned();
            let view = cx.new(|cx| ManualView::new(&location, window, cx));
            let subscription = cx.observe(&view, |_, _, _| {});
            self.set_open(
                OpenDoc { target: BinderRef::Manual, doc: Doc::Manual(view), _subscription: subscription },
                cx,
            );
        }
        if focus {
            self.focus_open(window, cx);
        }
    }

    /// F1: the section about the focused panel.
    pub(super) fn on_help(&mut self, _: &Help, window: &mut Window, cx: &mut Context<Self>) {
        let requested = cx.has_global::<manual::HelpRequest>().then(|| cx.remove_global::<manual::HelpRequest>().0);
        let section = requested.unwrap_or_else(|| match manual::help_for(&window.context_stack()) {
            // The bottom panel's Diagnostics tab is spelling and grammar.
            "agents.md#review" if self.bottom_panel.read(cx).tab() == Tab::Diagnostics => {
                "annotations.md#spelling-and-grammar"
            }
            section => section,
        });
        self.open_manual(Some(section), true, window, cx);
    }

    pub(super) fn on_open_manual(&mut self, _: &OpenManual, window: &mut Window, cx: &mut Context<Self>) {
        self.open_manual(None, true, window, cx);
    }

    pub(super) fn on_keyboard_reference(&mut self, _: &KeyboardReference, window: &mut Window, cx: &mut Context<Self>) {
        self.open_manual(Some("keyboard.md"), true, window, cx);
    }

    /// Search every section of the manual, by heading and by text.
    pub(super) fn on_pick_manual(&mut self, _: &picker::Manual, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        pick_manual_section(
            None,
            move |location, window, cx| {
                this.update(cx, |ws, cx| ws.open_manual(Some(&location), true, window, cx)).ok();
            },
            window,
            cx,
        );
    }
}

/// Open "Search the manual…", a picker over every section by heading and by
/// text, with `query` typed if given. `on_pick` gets the chosen section's
/// location (`keyboard.md#pickers`). The welcome screen opens it too
/// (`app/welcome_manual.rs`).
pub fn pick_manual_section(
    query: Option<&str>,
    on_pick: impl FnOnce(String, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let (locations, items): (Vec<String>, Vec<PickerItem>) = manual_items(true, cx).into_iter().unzip();
    let picker = Picker::open(
        "Search the manual…",
        items,
        move |ix, window, cx| {
            if let Some(location) = locations.get(ix).cloned() {
                on_pick(location, window, cx);
            }
        },
        window,
        cx,
    );
    picker.update(cx, |picker, cx| {
        picker.set_help("getting-started.md#getting-help");
        if let Some(query) = query {
            picker.type_query(query, window, cx);
        }
    });
}

/// Every section of the manual as a picker item ("Keyboard › Pickers"), with
/// where it is and its keywords; with `text`, its words are searched too.
pub(super) fn manual_items(text: bool, cx: &App) -> Vec<(String, PickerItem)> {
    let mut items = Vec::new();
    for chapter in manual::chapters() {
        let mut keywords = manual::section_keywords(chapter.source);
        for section in manual::sections(&manual::expand(chapter.source, cx)) {
            let (label, location) = if section.anchor.is_empty() {
                (chapter.title.clone(), chapter.file.to_owned())
            } else {
                (format!("{} › {}", chapter.title, section.title), format!("{}#{}", chapter.file, section.anchor))
            };
            let mut item = PickerItem::new(label);
            if let Some(ix) = keywords.iter().position(|(anchor, _)| *anchor == section.anchor) {
                item = item.keywords(keywords.swap_remove(ix).1);
            }
            if text {
                item = item.search_text(manual::search_text(&section));
            } else {
                item = item.detail("Manual");
            }
            items.push((location, item));
        }
    }
    items
}
