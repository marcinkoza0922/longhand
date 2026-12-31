//! Insert a rectangular block in the manuscript and move through its cells.
use gpui_kit::*;
use gpui_base::StyledExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::{WindowExt as _, input::{Input, InputState}};
use longhand_core::cells::{self, Kind};

use super::{InsertGrid, InsertTable, SceneEditor};

impl SceneEditor {
    pub(super) fn on_insert_table(&mut self, _: &InsertTable, window: &mut Window, cx: &mut Context<Self>) {
        self.open_cells(Kind::Table, window, cx);
    }

    pub(super) fn on_insert_grid(&mut self, _: &InsertGrid, window: &mut Window, cx: &mut Context<Self>) {
        self.open_cells(Kind::Grid, window, cx);
    }

    fn open_cells(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        if (!self.formatted_scene() && !self.inline_boundaries) || self.read_only || self.block_suggesting(cx) {
            return;
        }
        let rows = cx.new(|cx| InputState::new(window, cx).default_value("2"));
        let columns = cx.new(|cx| InputState::new(window, cx).default_value("2"));
        let editor = cx.entity().downgrade();
        let at = self.passage_range(cx).end;
        let text = self.text.clone();
        let error = std::rc::Rc::new(std::cell::Cell::new(false));
        let first = std::cell::Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                rows.update(cx, |s, cx| s.focus(window, cx));
            }
            let field = |name, input: &Entity<InputState>| {
                div().flex_1().v_flex().gap_1().child(name).child(Input::new(input))
            };
            let (rows_ok, columns_ok) = (rows.clone(), columns.clone());
            let (editor, text, error_ok) = (editor.clone(), text.clone(), error.clone());
            dialog.title(format!("Insert {}", kind.name())).w(px(340.))
                .child(div().h_flex().gap_3()
                    .child(field("Rows (1–32)", &rows))
                    .child(field("Columns (1–6)", &columns)))
                .when(error.get(), |d| d.child(div().text_color(cx.theme().danger)
                    .child("Choose 1–32 rows and 1–6 columns.")))
                .on_ok(move |_, window, cx| {
                    let size = |input: &Entity<InputState>, cx: &App| input.read(cx).value().trim().parse().unwrap_or_default();
                    let Some(edit) = cells::insert(&text, at, kind, size(&rows_ok, cx), size(&columns_ok, cx)) else {
                        error_ok.set(true);
                        window.refresh();
                        return false;
                    };
                    window.close_dialog(cx);
                    // The editor can close while the dialog is open.
                    editor.update(cx, |editor, cx| {
                        if editor.text == text {
                            editor.apply(edit, window, cx);
                            editor.state.update(cx, |state, cx| state.focus(window, cx));
                        }
                    }).ok();
                    false
                })
        });
    }

    pub(super) fn move_cell(&mut self, previous: bool, cx: &mut Context<Self>) -> bool {
        if !self.formatted_scene() && !self.inline_boundaries { return false; }
        let position = self.passage_range(cx).end;
        let ranges = cells::ranges(&self.text);
        let Some(index) = ranges.iter().position(|r| r.start <= position && position <= r.end) else { return false };
        let next = if previous { index.checked_sub(1) } else { Some(index + 1) };
        let Some(next) = next.and_then(|i| ranges.get(i)) else { return true };
        let next = next.start;
        self.state.update(cx, |state, cx| state.set_selected_range(next..next, cx));
        true
    }
}
