//! Private highlight choices, with a shared preview for the editor and Highlights.

use super::*;
use crate::color_picker::{Choice, Custom, Picker, Sample, Target};
use crate::editor::draft::Screen;
use gpui_kit::component::WindowExt as _;
use longhand_core::color_palette::Slot;
use longhand_theme::Color;

fn value(color: HighlightColor) -> String {
    if color == HighlightColor::Gold {
        Slot::GOLD.key().to_owned()
    } else {
        color.name()
    }
}

pub(crate) fn label(color: HighlightColor, palette: &longhand_core::color_palette::ColorPalette) -> String {
    palette.label(&value(color)).to_owned()
}

pub(crate) fn recent(color: HighlightColor, cx: &mut App) {
    if matches!(color, HighlightColor::Rgb(_)) {
        Screen::remember_highlight(&value(color), cx);
    }
}

pub(crate) fn chosen(choice: Choice, original: HighlightColor, unchanged: bool) -> HighlightColor {
    if unchanged {
        return original;
    }
    match choice {
        Choice::Slot(Slot::GOLD) => HighlightColor::Gold,
        Choice::Slot(slot) => HighlightColor::Palette(slot),
        Choice::Rgb(color) => HighlightColor::from_hex(&color.to_hex()).expect("picker emits six RGB digits"),
        Choice::Automatic | Choice::Mixed | Choice::Inherit => original,
    }
}

pub(crate) fn picker(
    current: HighlightColor,
    words: String,
    colors: (Option<Color>, Option<Color>),
    palette: &Entity<crate::color_picker::Palette>,
    w: &mut Window,
    cx: &mut Context<Picker>,
) -> Picker {
    let theme = crate::theme::document::current(cx);
    let tint = ink(current, cx).to_rgb();
    let seed = Color {
        r: tint.r,
        g: tint.g,
        b: tint.b,
        a: 1.,
    };
    let sample = Sample {
        automatic_ink: colors.0.is_none(),
        automatic_paper: colors.1.is_none(),
        words,
        ink: colors.0.unwrap_or(theme.foreground),
        paper: colors.1.unwrap_or(theme.page),
        target: Target::Highlight,
    };
    let choice = Slot::parse(&value(current)).map_or(Choice::Rgb(seed), Choice::Slot);
    Picker::new(choice, seed, sample, palette, w, cx)
}

pub(crate) fn dialog(picker: Entity<Picker>, w: &mut Window, cx: &mut App) {
    let first = std::cell::Cell::new(true);
    w.open_dialog(cx, move |dialog, w, cx| {
        if first.replace(false) {
            picker.update(cx, |p, cx| p.focus(w, cx));
        }
        let content = picker.clone();
        let cancel = picker.clone();
        dialog
            .title("Highlight color")
            .w(px(520.))
            .child(picker.clone())
            .on_cancel(move |_, w, cx| !cancel.update(cx, |p, cx| p.back(w, cx)))
            .on_ok(move |_, w, cx| {
                content.update(cx, |p, cx| p.apply(w, cx));
                false
            })
    });
}

#[derive(Clone)]
struct Passage {
    range: std::ops::Range<usize>,
    text: SharedString,
    mark: Option<String>,
    paint: bool,
    current: HighlightColor,
}

impl ProseEditor {
    pub(super) fn open_highlight_picker(&mut self, quick: bool, w: &mut Window, cx: &mut Context<Self>) {
        if !self.can_highlight() {
            return;
        }
        let Some(palette) = self.palette.clone() else { return };
        let (enabled, current) = self.highlight_target(cx);
        let paint = self.highlighting(cx) || !enabled;
        let range = self.passage_range(cx);
        let mark = self
            .annotations()
            .highlight_at(&range)
            .map(|(a, r)| (a.id.clone(), r.clone()));
        let words = if paint {
            String::new()
        } else {
            let sample = mark.as_ref().map_or_else(|| range.clone(), |(_, r)| r.clone());
            self.sample_range(sample)
        };
        let target = Passage {
            range,
            text: self.text.clone(),
            mark: mark.map(|(id, _)| id),
            paint,
            current: current.filter(|_| !paint).unwrap_or_else(|| pen(cx)),
        };
        self.show_highlight_picker(target, words, palette, quick, w, cx);
    }

    fn show_highlight_picker(
        &mut self,
        target: Passage,
        words: String,
        palette: Entity<crate::color_picker::Palette>,
        quick: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let colors = self.first_colors(cx);
        let picker = cx.new(|cx| {
            let picker = picker(target.current, words.clone(), colors, &palette, w, cx)
                .apply_seed(!target.paint && target.mark.is_none());
            if quick { picker.quick() } else { picker }
        });
        if quick {
            if let Some(focus) = picker.read(cx).first_focus() {
                self.keep_selection_with(Some(focus.clone()), cx);
                w.defer(cx, move |w, cx| focus.focus(w, cx));
            }
            self.highlighter.quick = Some(picker.clone());
            let snapshot = target.clone();
            cx.subscribe_in(&picker, w, move |editor, picker, action: &Custom, w, cx| {
                editor.close_highlight_picker(w, cx);
                match action {
                    Custom::Pick => {
                        editor.show_highlight_picker(snapshot.clone(), words.clone(), palette.clone(), false, w, cx)
                    }
                    Custom::Manage => Picker::manage_dialog(picker.clone(), w, cx),
                }
            })
            .detach();
            cx.notify();
        } else {
            dialog(picker.clone(), w, cx);
        }
        cx.subscribe_in(&picker, w, move |editor, picker, choice: &Choice, w, cx| {
            if quick {
                editor.close_highlight_picker(w, cx);
            } else {
                w.close_dialog(cx);
                editor.focus(w, cx);
            }
            if !editor.can_highlight() {
                return;
            }
            if !target.paint {
                let mark = editor.annotations().highlight_at(&target.range).map(|(a, _)| &a.id);
                if editor.text != target.text
                    || editor.passage_range(cx) != target.range
                    || mark != target.mark.as_ref()
                {
                    return;
                }
            }
            let color = chosen(*choice, target.current, picker.read(cx).unchanged());
            editor.apply_highlight_color(color, target.paint, cx);
        })
        .detach();
    }

    pub(super) fn close_highlight_picker(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.highlighter.quick = None;
        self.keep_selection_with(None, cx);
        self.focus(w, cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{Choice, HighlightColor, Slot, chosen};

    #[test]
    fn gold_and_legacy_colors_keep_their_identity_on_unchanged_submission() {
        let gold = Choice::Slot(Slot::GOLD);
        let stored = HighlightColor::Rgb(0xffdf75);
        assert_eq!(chosen(gold, stored, true), stored);
        assert_eq!(chosen(gold, HighlightColor::Blue, true), HighlightColor::Blue);
        assert_eq!(chosen(gold, HighlightColor::Blue, false), HighlightColor::Gold);
    }
}
