//! Keep color choices pending in the parent formatting form.

use super::*;
use crate::color_picker::Custom;
use longhand_theme::Color;

impl Panel {
    pub(super) fn colors(&self, key: &'static str, label: &'static str, cx: &mut Context<Self>) -> Div {
        let value = self.value(key, cx);
        let name = match value.as_str() {
            "" if self.editing.is_some() => "Inherit",
            "" | "auto" => "Automatic",
            hex => self.palette.read(cx).label(hex),
        };
        let trigger = Button::new(key)
            .label(name.to_owned())
            .when_some(self.color_focus.get(key), |b, focus| b.track_focus(focus))
            .when_some(draft::color(&value, key == "highlight", cx), |b, ink| {
                b.child(div().size_4().rounded_sm().bg(ink))
            });
        let picker = self
            .quick
            .as_ref()
            .filter(|(k, _)| *k == key)
            .map(|(_, picker)| picker.clone());
        let panel = cx.weak_entity();
        let popup = Picker::popover(key, trigger, picker, move |open, w, cx| {
            if let Some(panel) = panel.upgrade() {
                panel.update(cx, |p, cx| {
                    if *open {
                        p.open_color(key, true, w, cx);
                    } else {
                        p.quick = None;
                        cx.notify();
                    }
                });
            }
        });
        h_flex()
            .items_center()
            .gap_2()
            .child(div().w_32().child(label))
            .child(div().debug_selector(move || format!("field-{key}")).child(popup))
    }

    fn open_color(&mut self, key: &'static str, quick: bool, w: &mut Window, cx: &mut Context<Self>) {
        let theme = crate::theme::document::current(cx);
        let (ink, paper) = self.editor.read(cx).first_colors(cx);
        let effective = |key, first: Option<Color>, fallback| match self.value(key, cx).as_str() {
            "Mixed" => first.unwrap_or(fallback),
            value => crate::theme::document::resolve(value, key == "highlight", cx).unwrap_or(fallback),
        };
        let sample = Sample {
            automatic_ink: matches!(self.value("color", cx).as_str(), "" | "auto"),
            automatic_paper: matches!(self.value("highlight", cx).as_str(), "" | "auto"),
            words: self.sample.clone(),
            ink: effective("color", ink, theme.foreground),
            paper: effective("highlight", paper, theme.page),
            target: if key == "color" {
                Target::Text
            } else {
                Target::Background
            },
        };
        let value = self.value(key, cx);
        let value = if value.is_empty() && self.editing.is_some() {
            "Inherit"
        } else {
            &value
        };
        let palette = self.palette.clone();
        let picker = cx.new(|cx| {
            let picker = Picker::draft(key, value, sample, &palette, w, cx)
                .in_form(self.editing.is_some())
                .upgrade(self.upgrade);
            if quick { picker.quick() } else { picker }
        });
        cx.subscribe_in(&picker, w, move |panel, picker, choice: &Choice, w, cx| {
            if !picker.read(cx).unchanged()
                && let Some(value) = choice.property()
            {
                panel.put(key, &value, w, cx);
            }
            panel.quick = None;
            panel.picking = None;
            panel.focus(key, w, cx);
            cx.notify();
        })
        .detach();
        if quick {
            cx.subscribe_in(&picker, w, move |panel, picker, action: &Custom, w, cx| {
                panel.quick = None;
                match action {
                    Custom::Pick => panel.open_color(key, false, w, cx),
                    Custom::Manage => Picker::manage_dialog(picker.clone(), w, cx),
                }
            })
            .detach();
            if let Some(focus) = picker.read(cx).first_focus() {
                w.defer(cx, move |w, cx| focus.focus(w, cx));
            }
            self.quick = Some((key, picker));
        } else {
            picker.update(cx, |p, cx| p.focus(w, cx));
            self.picking = Some((key, picker));
        }
        cx.notify();
    }

    pub(super) fn return_from_color(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some((_, picker)) = &self.picking
            && picker.update(cx, |p, cx| p.back(w, cx))
        {
            return true;
        }
        let Some((key, _)) = self.picking.take().or_else(|| self.quick.take()) else {
            return false;
        };
        self.focus(key, w, cx);
        cx.notify();
        true
    }
}
