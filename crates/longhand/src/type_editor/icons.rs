//! Search the bundled Lucide names. Only draw the visible rows of icons.

use std::cell::Cell;
use std::ops::Range;

use super::TypeEditor;
use crate::assets::{Assets, type_icon};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;

const FIRST: [&str; 10] =
    ["user", "users", "map-pin", "castle", "trees", "ship", "sailboat", "swords", "book-open", "scroll"];
const COLUMNS: usize = FIRST.len();

fn icons() -> Vec<String> {
    let mut names: Vec<_> = Assets
        .list("icons/")
        .unwrap_or_default()
        .iter()
        .filter_map(|path| Some(path.strip_prefix("icons/")?.strip_suffix(".svg")?.to_owned()))
        .collect();
    names.sort_unstable();
    names.sort_by_key(|name| FIRST.iter().position(|n| n == name).unwrap_or(COLUMNS));
    names
}

impl TypeEditor {
    pub(super) fn set_icon(&mut self, icon: Option<String>, cx: &mut Context<Self>) {
        if self.ty.icon != icon {
            self.ty.icon = icon;
            self.error = None;
            cx.notify();
        }
    }

    pub(super) fn icon_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        Button::new("type-icon")
            .small()
            .child(Icon::empty().path(type_icon(self.ty.icon.as_deref())).small())
            .label(self.ty.icon.clone().unwrap_or_else(|| "General".into()))
            .tooltip("Choose a binder icon")
            .on_click(cx.listener(|this, _, window, cx| this.choose_icon(window, cx)))
    }

    pub(super) fn choose_icon(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let owner = cx.entity().downgrade();
        let picker = cx.new(|cx| IconPicker::new(owner, window, cx));
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                picker.read(cx).search.read(cx).focus_handle(cx).focus(window, cx);
            }
            let active = picker.clone();
            dialog.title("Choose a binder icon").w(px(488.)).child(picker.clone()).on_ok(move |_, _, cx| {
                let grid = active.read(cx);
                let Some(name) = grid.names.get(grid.selected).cloned() else { return false };
                let owner = grid.owner.clone();
                owner.update(cx, |editor, cx| editor.set_icon(Some(name), cx)).ok(); // closed with the project
                true
            })
        });
    }
}

struct IconPicker {
    owner: WeakEntity<TypeEditor>,
    search: Entity<InputState>,
    all: Vec<String>,
    names: Vec<String>,
    selected: usize,
    scroll: UniformListScrollHandle,
}

impl IconPicker {
    fn new(owner: WeakEntity<TypeEditor>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search Lucide icons"));
        cx.subscribe_in(&search, window, |this, search, event: &InputEvent, window, cx| match event {
            InputEvent::Change => {
                let query = search.read(cx).value().trim().to_lowercase().replace(' ', "-");
                this.names = this.all.iter().filter(|name| name.contains(&query)).cloned().collect();
                this.names.sort_by_key(|name| (!query.is_empty() && name != &query, !name.starts_with(&query)));
                this.selected = 0;
                this.scroll.scroll_to_item(0, ScrollStrategy::Top);
                cx.notify();
            }
            InputEvent::PressEnter { .. } => {
                if let Some(name) = this.names.get(this.selected) {
                    this.pick(Some(name.clone()), window, cx);
                }
            }
            InputEvent::Focus | InputEvent::Blur => {}
        })
        .detach();
        let all = icons();
        Self { owner, search, names: all.clone(), all, selected: 0, scroll: UniformListScrollHandle::new() }
    }

    fn pick(&self, icon: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.owner.update(cx, |editor, cx| editor.set_icon(icon, cx)).ok(); // the editor may have closed
        window.close_dialog(cx);
    }

    fn navigate(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        self.selected = match key.key.as_str() {
            "up" => self.selected.saturating_sub(COLUMNS),
            "down" => self.selected + COLUMNS,
            "left" if key.modifiers.alt => self.selected.saturating_sub(1),
            "right" if key.modifiers.alt => self.selected + 1,
            _ => return,
        }
        .min(self.names.len().saturating_sub(1));
        self.scroll.scroll_to_item(self.selected / COLUMNS, ScrollStrategy::Nearest);
        cx.stop_propagation();
        cx.notify();
    }

    fn rows(&mut self, rows: Range<usize>, _: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let accent = cx.theme().accent;
        rows.map(|row| {
            let first = row * COLUMNS;
            let buttons = self.names.iter().skip(first).take(COLUMNS).enumerate().map(|(i, name)| {
                let name = name.clone();
                let mut tile = div()
                    .id(("icon", first + i))
                    .size(px(40.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_md()
                    .cursor_pointer()
                    .hover(move |tile| tile.bg(accent))
                    .tooltip(crate::keys::tip(name.clone()))
                    .child(Icon::empty().path(format!("icons/{name}.svg")))
                    .on_click(cx.listener(move |this, _, window, cx| this.pick(Some(name.clone()), window, cx)));
                if first + i == self.selected {
                    tile = tile.bg(accent);
                }
                tile
            });
            h_flex().h(px(42.)).gap(px(2.)).children(buttons).into_any_element()
        })
        .collect()
    }
}

impl Render for IconPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.names.len().div_ceil(COLUMNS);
        let list = uniform_list("icon-grid", count, cx.processor(Self::rows)).track_scroll(&self.scroll).size_full();
        let label = self.names.get(self.selected).map_or("No icons found", String::as_str).to_owned();
        v_flex()
            .gap_2()
            .capture_key_down(cx.listener(Self::navigate))
            .child(Input::new(&self.search))
            .child(div().relative().h(px(252.)).child(list).vertical_scrollbar(&self.scroll))
            .child(
                h_flex().justify_between().text_sm().child(label).child(
                    Button::new("general-icon")
                        .ghost()
                        .small()
                        .label("Use general icon")
                        .on_click(cx.listener(|this, _, window, cx| this.pick(None, window, cx))),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_first_row_is_bundled_and_the_rest_is_searchable() {
        let names = super::icons();
        assert_eq!(&names[..super::COLUMNS], &super::FIRST);
        assert!(names.len() > 1000);
    }
}
