//! Paper, typography, openings, numbering and named print styles.
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::{Selectable as _, StyledExt as _, h_flex};
use longhand_core::manuscript::SpineMode;
use longhand_core::project::edition::{Folios, Restart};

use super::super::ExportEvent;
use super::*;
use crate::sheet::form_row;

fn row(label: &'static str, input: &Field, cx: &App) -> Div {
    form_row(label, cx).child(div().flex_1().min_w_0().child(Input::new(input).small()))
}

fn note(text: &'static str, cx: &App) -> Div {
    div().text_xs().text_color(cx.theme().muted_foreground).child(text)
}

fn toggle(label: &'static str, checked: bool, set: fn(&mut Edition, bool), cx: &mut Cx) -> Checkbox {
    Checkbox::new(label).label(label).checked(checked).on_click(cx.listener(move |this, value: &bool, _, cx| {
        if let Some(d) = &mut this.designer {
            set(&mut d.switches, *value);
            cx.notify();
        }
    }))
}

fn options<T: Copy + Eq + 'static>(
    choices: &[(T, &'static str)],
    current: T,
    set: fn(&mut Designer, T),
    cx: &mut Cx,
) -> Div {
    h_flex().gap_1().flex_wrap().children(choices.iter().map(|&(value, label)| {
        Button::new(label).small().compact().label(label).selected(current == value).on_click(cx.listener(
            move |this, _, _, cx| {
                if let Some(d) = &mut this.designer {
                    set(d, value);
                    cx.notify();
                }
            },
        ))
    }))
}

impl Designer {
    pub(in crate::export::dialog) fn render(&self, title: &str, cx: &mut Cx) -> Div {
        let changed = self.changed(cx);
        let back = if changed { "Discard & go back" } else { "‹ All formats" };
        let mut bar = h_flex()
            .gap_2()
            .flex_wrap()
            .child(Button::new("leave-edition").small().ghost().label(back).on_click(cx.listener(|this, _, _, cx| {
                this.designer = None;
                this.message = None;
                cx.notify();
            })))
            .child(
                div().debug_selector(|| "save-edition".into()).child(
                    Button::new("save-edition")
                        .small()
                        .outline()
                        .label("Save edition")
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(ExportEvent::SaveEdition))),
                ),
            );
        if self.original.is_some() {
            bar = bar.child(Button::new("copy-edition").small().ghost().label("Make a copy").on_click(cx.listener(
                |this, _, window, cx| {
                    if let Some(d) = &mut this.designer {
                        d.original = None;
                        let name = format!("{} copy", value(&d.name, cx));
                        d.name.update(cx, |field, cx| field.set_value(name, window, cx));
                        cx.notify();
                    }
                },
            )));
        }
        let tabs = options(
            &[
                (Tab::Paper, "Paper"),
                (Tab::Text, "Type"),
                (Tab::Pages, "Pages"),
                (Tab::Matter, "Matter"),
                (Tab::Styles, "Styles"),
            ],
            self.tab,
            |d, v| d.tab = v,
            cx,
        );
        let panel = match self.tab {
            Tab::Paper => self.paper(cx),
            Tab::Text => self.typography(cx),
            Tab::Pages => self.pages(cx),
            Tab::Matter => self.matter(cx),
            Tab::Styles => self.mappings(cx),
        };
        let status = if changed {
            "Unsaved · Export uses this preview. Save edition to keep these settings."
        } else {
            "Saved in this project"
        };
        v_flex()
            .gap_2()
            .w_full()
            .flex_none()
            .child(bar)
            .child(div().text_sm().font_semibold().truncate().child(format!("Print edition · {title}")))
            .child(row("Name", &self.name, cx))
            .child(note(status, cx))
            .child(tabs)
            .child(div().h(px(1.)).bg(cx.theme().border))
            .child(panel)
    }

    fn paper(&self, cx: &mut Cx) -> Div {
        let sizes = [("Digest", "5.5", "8.5"), ("A5", "5.827", "8.268"), ("6 × 9", "6", "9")];
        let presets = h_flex().gap_1().children(sizes.map(|(label, width, height)| {
            Button::new(label).small().outline().label(label).on_click(cx.listener(move |this, _, w, cx| {
                if let Some(d) = &this.designer {
                    d.width.update(cx, |field, cx| field.set_value(width, w, cx));
                    d.height.update(cx, |field, cx| field.set_value(height, w, cx));
                }
            }))
        }));
        let facing = self.switches.facing;
        v_flex()
            .gap_2()
            .child(heading("Trim and margins · inches", cx))
            .child(presets)
            .child(row("Width", &self.width, cx))
            .child(row("Height", &self.height, cx))
            .child(toggle("Mirror margins on facing pages", facing, |e, v| e.facing = v, cx))
            .child(row(if facing { "Inside" } else { "Left" }, &self.inside, cx))
            .child(row(if facing { "Outside" } else { "Right" }, &self.outside, cx))
            .child(row("Top", &self.top, cx))
            .child(row("Bottom", &self.bottom, cx))
            .child(row("Gutter", &self.gutter, cx))
            .child(note("The gutter adds binding space to the inside or left margin.", cx))
            .child(row("Bleed", &self.bleed, cx))
            .child(note("0.125 in for full-bleed print (0 for standard trim).", cx))
            .child(heading("Spread spine", cx))
            .child(options(
                &[
                    (SpineMode::Continuous, "Continuous"),
                    (SpineMode::Gutter, "Gutter-safe"),
                    (SpineMode::Overlap, "Binding overlap"),
                ],
                self.switches.spread_spine,
                |d, v| d.switches.spread_spine = v,
                cx,
            ))
    }

    fn typography(&self, cx: &mut Cx) -> Div {
        let e = &self.switches;
        v_flex()
            .gap_2()
            .child(heading("Body", cx))
            .child(row("Family", &self.font, cx))
            .child(note("Bundled families include Libertinus Serif, Courier Prime and DejaVu Sans Mono.", cx))
            .child(row("Size · pt", &self.points, cx))
            .child(row("Leading · em", &self.leading, cx))
            .child(note("Leading adds space between lines in multiples of the type size.", cx))
            .child(heading("Openings", cx))
            .child(toggle("Start chapters and parts on the right", e.recto, |e, v| e.recto = v, cx))
            .child(row("Above title · in", &self.sink, cx))
            .child(toggle("Drop cap at chapter openings", e.drop_cap, |e, v| e.drop_cap = v, cx))
            .child(toggle("Indent first paragraphs", e.indent_first, |e, v| e.indent_first = v, cx))
            .child(heading("Page breaks", cx))
            .child(toggle("Keep the last two lines together", e.prevent_widows, |e, v| e.prevent_widows = v, cx))
            .child(toggle("Keep the first two lines together", e.prevent_orphans, |e, v| e.prevent_orphans = v, cx))
    }

    fn pages(&self, cx: &mut Cx) -> Div {
        v_flex().gap_2()
            .child(heading("Running heads", cx))
            .child(row("Even pages", &self.verso, cx))
            .child(row("Odd pages", &self.recto, cx))
            .child(note("Enter a short head, {title} or {byline}. Leave blank to omit.", cx))
            .child(heading("Page numbers", cx))
            .child(options(&[(Folios::Center, "Center"), (Folios::Outside, "Outside"), (Folios::None, "Omit")],
                self.switches.folios, |d,v| d.switches.folios = v, cx))
            .child(heading("Count from", cx))
            .child(options(&[(Restart::Continuous, "First page"), (Restart::Body, "Body"), (Restart::Chapter, "First chapter")],
                self.switches.restart, |d,v| d.switches.restart = v, cx))
            .child(note("Body includes the opening part. Chapter openings omit heads. Matter, part titles and blank pages omit both.", cx))
    }

    fn mappings(&self, cx: &mut Cx) -> Div {
        if self.styles.is_empty() {
            return v_flex()
                .child(note("Create a named draft style in Format to give it a different look in print.", cx));
        }
        let mut list = v_flex().gap_2().child(note(
            "Empty fields keep the draft style. Reset removes its formatting first. Direct formatting still applies.",
            cx,
        ));
        for (index, style) in self.styles.iter().enumerate() {
            list = list.child(div().text_sm().child(style.name.clone())).child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(Input::new(&style.font).small()))
                    .child(div().w(px(64.)).child(Input::new(&style.size).small()))
                    .child(Checkbox::new(("reset-style", index)).checked(style.reset).label("Reset").on_click(
                        cx.listener(move |this, value: &bool, _, cx| {
                            if let Some(s) = this.designer.as_mut().and_then(|d| d.styles.get_mut(index)) {
                                s.reset = *value;
                                cx.notify();
                            }
                        }),
                    )),
            );
        }
        list
    }
}
