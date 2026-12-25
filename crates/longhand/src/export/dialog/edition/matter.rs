//! Ordered extra pages around the text, with ordinary multiline inputs.
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::{Disableable as _, Selectable as _, h_flex};
use longhand_core::manuscript::{FitMode, SpineMode, SpreadSpine};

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
        let media = match &kind {
            Matter::Plate { path, alt, caption, .. } | Matter::Spread { path, alt, caption, .. } => {
                Some(MediaFields {
                    path: field(path, "media/image.png", window, cx),
                    alt: field(alt, "Describe the image for readers", window, cx),
                    caption: field(caption, "None", window, cx),
                })
            }
            Matter::Title | Matter::Contents | Matter::Blank | Matter::Text { .. } => None,
        };
        Self { kind, text, media }
    }

    pub(super) fn read(&self, cx: &App) -> Matter {
        match (&self.kind, &self.text, &self.media) {
            (_, Some((title, body)), _) => {
                Matter::Text { title: value(title, cx), body: body.read(cx).value().to_string() }
            }
            (Matter::Plate { fit, bleed, .. }, _, Some(m)) => Matter::Plate {
                path: value(&m.path, cx),
                alt: value(&m.alt, cx),
                caption: value(&m.caption, cx),
                fit: *fit,
                bleed: *bleed,
            },
            (Matter::Spread { spine, fit, bleed, .. }, _, Some(m)) => Matter::Spread {
                path: value(&m.path, cx),
                alt: value(&m.alt, cx),
                caption: value(&m.caption, cx),
                spine: *spine,
                fit: *fit,
                bleed: *bleed,
            },
            _ => self.kind.clone(),
        }
    }

    fn label(&self) -> &'static str {
        match self.kind {
            Matter::Title => "Title page",
            Matter::Contents => "Contents",
            Matter::Blank => "Blank page",
            Matter::Text { .. } => "Text",
            Matter::Plate { .. } => "Plate",
            Matter::Spread { .. } => "Two-page spread",
        }
    }
}

impl Designer {
    fn leaves(&mut self, front: bool) -> &mut Vec<Leaf> {
        if front { &mut self.front } else { &mut self.back }
    }

    fn media_controls(&self, front: bool, i: usize, item: &Leaf, m: &MediaFields, cx: &mut Cx) -> Div {
        let mut box_ = v_flex()
            .gap_1()
            .pl_3()
            .child(
                h_flex()
                    .gap_1()
                    .child(div().flex_1().min_w_0().child(Input::new(&m.path).small()))
                    .child(
                        Button::new(SharedString::from(format!("pick-matter-{front}-{i}")))
                            .xsmall()
                            .outline()
                            .label("Choose file…")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let Some(ws) = this.workspace.upgrade() else { return };
                                let root = ws.read(cx).project().root().to_path_buf();
                                let paths = cx.prompt_for_paths(PathPromptOptions {
                                    directory: None,
                                    files: true,
                                    directories: false,
                                    multiple: false,
                                    prompt: Some("Choose image".into()),
                                });
                                cx.spawn_in(window, async move |this, cx| {
                                    let Ok(Ok(Some(selected))) = paths.await else { return };
                                    let Some(source) = selected.into_iter().next() else { return };
                                    let Ok(rel) = cx
                                        .background_spawn(async move { longhand_core::media::add_file(&root, &source) })
                                        .await
                                    else {
                                        return;
                                    };
                                    this.update_in(cx, |this, window, cx| {
                                        let Some(d) = &mut this.designer else { return };
                                        let Some(leaf) = d.leaves(front).get(i) else { return };
                                        if let Some(mf) = &leaf.media {
                                            mf.path.update(cx, |f, cx| f.set_value(rel, window, cx));
                                        }
                                        cx.notify();
                                    })
                                    .ok();
                                })
                                .detach();
                            })),
                    ),
            )
            .child(Input::new(&m.alt).small())
            .child(Input::new(&m.caption).small());

        let (fit, bleed, spine) = match &item.kind {
            Matter::Plate { fit, bleed, .. } => (*fit, *bleed, None),
            Matter::Spread { fit, bleed, spine, .. } => (*fit, *bleed, Some(*spine)),
            Matter::Title | Matter::Contents | Matter::Blank | Matter::Text { .. } => return box_,
        };
        let fit_row = h_flex()
            .gap_1()
            .flex_wrap()
            .children([(FitMode::Contain, "Contain"), (FitMode::Cover, "Cover")].map(|(mode, label)| {
                Button::new(SharedString::from(format!("matter-fit-{front}-{i}-{label}")))
                    .xsmall()
                    .compact()
                    .label(label)
                    .selected(fit == mode)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let Some(d) = &mut this.designer else { return };
                        let Some(leaf) = d.leaves(front).get_mut(i) else { return };
                        match &mut leaf.kind {
                            Matter::Plate { fit, .. } | Matter::Spread { fit, .. } => *fit = mode,
                            Matter::Title | Matter::Contents | Matter::Blank | Matter::Text { .. } => {}
                        }
                        cx.notify();
                    }))
            }))
            .child(
                Checkbox::new(SharedString::from(format!("matter-bleed-{front}-{i}")))
                    .label("Bleed")
                    .checked(bleed)
                    .on_click(cx.listener(move |this, value: &bool, _, cx| {
                        let Some(d) = &mut this.designer else { return };
                        let Some(leaf) = d.leaves(front).get_mut(i) else { return };
                        match &mut leaf.kind {
                            Matter::Plate { bleed, .. } | Matter::Spread { bleed, .. } => *bleed = *value,
                            Matter::Title | Matter::Contents | Matter::Blank | Matter::Text { .. } => {}
                        }
                        cx.notify();
                    })),
            );
        box_ = box_.child(fit_row);
        if let Some(current_spine) = spine {
            let spine_row = h_flex().gap_1().flex_wrap().children(
                [
                    (SpreadSpine::Edition, "Edition default"),
                    (SpreadSpine::Override(SpineMode::Continuous), "Continuous"),
                    (SpreadSpine::Override(SpineMode::Gutter), "Gutter-safe"),
                    (SpreadSpine::Override(SpineMode::Overlap), "Binding overlap"),
                ]
                .map(|(mode, label)| {
                    Button::new(SharedString::from(format!("matter-spine-{front}-{i}-{label}")))
                        .xsmall()
                        .compact()
                        .label(label)
                        .selected(current_spine == mode)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let Some(d) = &mut this.designer else { return };
                            let Some(leaf) = d.leaves(front).get_mut(i) else { return };
                            if let Matter::Spread { spine, .. } = &mut leaf.kind {
                                *spine = mode;
                            }
                            cx.notify();
                        }))
                }),
            );
            box_ = box_.child(spine_row);
        }
        box_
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
                if let Some(m) = &item.media {
                    section = section.child(self.media_controls(front, i, item, m, cx));
                }
            }
            let text = |title: &str| Matter::Text { title: title.to_string(), body: String::new() };
            let plate = Matter::Plate {
                path: String::new(),
                alt: String::new(),
                caption: String::new(),
                fit: FitMode::Contain,
                bleed: false,
            };
            let spread = Matter::Spread {
                path: String::new(),
                alt: String::new(),
                caption: String::new(),
                spine: SpreadSpine::Edition,
                fit: FitMode::Contain,
                bleed: false,
            };
            let choices = [
                ("Title", Matter::Title),
                ("Contents", Matter::Contents),
                ("Blank", Matter::Blank),
                ("Dedication", text("Dedication")),
                ("Acknowledgements", text("Acknowledgements")),
                ("Text", text("")),
                ("Plate", plate),
                ("Two-page spread", spread),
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
