//! Ordered extra pages around the text, with ordinary multiline inputs.
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::{Disableable as _, h_flex};

use super::*;

impl Leaf {
    pub(super) fn new(kind: Matter, window: &mut Window, cx: &mut Cx) -> Self {
        let text = if let Matter::Text { title, body } = &kind {
            let heading = field(title, "Optional heading", window, cx);
            let content = cx.new(|cx| {
                TextareaState::new(window, cx).auto_grow(2, 6).placeholder("Page text").default_value(body.clone())
            });
            cx.observe(&content, |_, _, cx| cx.notify()).detach();
            Some((heading, content))
        } else {
            None
        };
        Self { kind, text }
    }

    pub(super) fn read(&self, cx: &App) -> Matter {
        match &self.text {
            Some((title, body)) => Matter::Text { title: value(title, cx), body: body.read(cx).value().to_string() },
            None => self.kind.clone(),
        }
    }

    fn label(&self) -> &'static str {
        match self.kind {
            Matter::Title => "Title page",
            Matter::Contents => "Contents",
            Matter::Blank => "Blank page",
            Matter::Text { .. } => "Text",
        }
    }
}

impl Designer {
    fn leaves(&mut self, front: bool) -> &mut Vec<Leaf> {
        if front { &mut self.front } else { &mut self.back }
    }

    pub(super) fn matter(&self, cx: &mut Cx) -> Div {
        let mut panel = v_flex().gap_3();
        for (front, title, leaves) in [(true, "Front matter", &self.front), (false, "Back matter", &self.back)] {
            let mut section = v_flex().gap_2().child(heading(title, cx));
            for (i, item) in leaves.iter().enumerate() {
                let action = |label: &'static str, dest: Option<usize>, disabled: bool| {
                    Button::new(SharedString::from(format!("{title}-{label}-{i}")))
                        .xsmall()
                        .outline()
                        .label(label)
                        .disabled(disabled)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let Some(d) = &mut this.designer else { return };
                            let items = d.leaves(front);
                            if i >= items.len() {
                                return;
                            }
                            match dest {
                                Some(j) if j < items.len() => items.swap(i, j),
                                Some(_) => return,
                                None => {
                                    items.remove(i);
                                }
                            }
                            cx.notify();
                        }))
                };
                section = section.child(
                    h_flex()
                        .gap_1()
                        .child(div().flex_1().text_sm().child(format!("{} · {}", i + 1, item.label())))
                        .child(action("↑", i.checked_sub(1), i == 0))
                        .child(action("↓", Some(i + 1), i + 1 == leaves.len()))
                        .child(action("Remove", None, false)),
                );
                if let Some((title, body)) = &item.text {
                    section = section.child(Input::new(title).small()).child(Textarea::new(body).small());
                }
            }
            let text = |title: &str| Matter::Text { title: title.to_string(), body: String::new() };
            let choices = [
                ("Title", Matter::Title),
                ("Contents", Matter::Contents),
                ("Blank", Matter::Blank),
                ("Dedication", text("Dedication")),
                ("Acknowledgements", text("Acknowledgements")),
                ("Text", text("")),
            ];
            section = section.child(h_flex().flex_wrap().gap_1().children(choices.map(|(label, kind)| {
                Button::new(SharedString::from(format!("add-{title}-{label}")))
                    .xsmall()
                    .outline()
                    .label(format!("+ {label}"))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        if let Some(d) = &mut this.designer {
                            d.leaves(front).push(Leaf::new(kind.clone(), w, cx));
                            cx.notify();
                        }
                    }))
            })));
            panel = panel.child(section);
        }
        panel
    }
}
