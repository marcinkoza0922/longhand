//! The toolbar swatches act on the editor and selection that opened them.

use super::*;
use crate::color_picker::{Choice, Custom, Picker, Sample, Target};
use gpui_kit::component::popover::Popover;

impl SceneEditor {
    pub(super) fn color_menu(&self, ink: &str, cx: &Context<Self>) -> Popover {
        let editor = cx.weak_entity();
        let name = match ink {
            "" | "auto" => "Automatic",
            _ => self.palette.as_ref().map_or(ink, |p| p.read(cx).label(ink)),
        };
        let trigger = text_color_button(ink, name, cx);
        Picker::popover("color", trigger, self.quick_color.clone(), move |open, w, cx| {
            if let Some(editor) = editor.upgrade() {
                editor.update(cx, |e, cx| {
                    if *open {
                        e.open_colors(w, cx);
                    } else {
                        e.close_colors(w, cx);
                    }
                });
            }
        })
    }

    fn close_colors(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.quick_color = None;
        self.keep_selection_with(None, cx);
        self.focus(w, cx);
        cx.notify();
    }

    fn open_colors(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(palette) = self.palette.as_ref() else { return };
        let theme = crate::theme::document::current(cx);
        let (ink, paper) = self.first_colors(cx);
        let sample = Sample {
            automatic_ink: ink.is_none(),
            automatic_paper: paper.is_none(),
            ink: ink.unwrap_or(theme.foreground),
            paper: paper.unwrap_or(theme.page),
            words: String::new(),
            target: Target::Text,
        };
        let current = self.current_format(cx);
        let palette = palette.clone();
        let picker = cx.new(|cx| Picker::draft("color", current.value("color"), sample, &palette, w, cx).quick());
        if let Some(focus) = picker.read(cx).first_focus() {
            self.keep_selection_with(Some(focus.clone()), cx);
            w.defer(cx, move |w, cx| focus.focus(w, cx));
        }
        let text = self.text.clone();
        let range = self.selection(cx);
        cx.subscribe_in(&picker, w, move |editor, picker, choice: &Choice, w, cx| {
            editor.close_colors(w, cx);
            if editor.text != text || editor.selection(cx) != range || picker.read(cx).unchanged() {
                return;
            }
            let mut props = Properties::default();
            if let Some(value) = choice.property()
                && props.set("color", &value)
            {
                editor.format_draft(&Change::Character(props), w, cx);
            }
        })
        .detach();
        cx.subscribe_in(&picker, w, |editor, picker, action: &Custom, w, cx| {
            editor.close_colors(w, cx);
            match action {
                Custom::Pick => cx.emit(Request("color")),
                Custom::Manage => Picker::manage_dialog(picker.clone(), w, cx),
            }
        })
        .detach();
        self.quick_color = Some(picker);
        cx.notify();
    }
}
