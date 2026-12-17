//! Edit one shared template and preview the unsaved changes with a
//! chapter and a short passage from the selected manuscript.

use super::*;
use crate::editor::draft;
use longhand_core::templates::NumberStyle;

impl Edit {
    pub(super) fn value(&self, cx: &App) -> Template {
        let mut t = self.draft.clone();
        t.name = self.name.read(cx).value().trim().to_owned();
        t.custom = self.custom.read(cx).value().to_string();
        if self.use_marker {
            t.marker = Some(self.marker.read(cx).value().trim().to_owned());
        }
        t
    }
}

impl Page {
    fn example<'a>(&self, project: &'a Project, cx: &App) -> Option<&'a longhand_core::structure::Section> {
        let book = self.book(cx).or_else(|| self.workspace.upgrade()?.read(cx).active_book(cx));
        let matches = |s: &&longhand_core::structure::Section| {
            book.as_ref().is_none_or(|id| project.manuscript_of(&s.id).is_some_and(|b| &b.id == id))
        };
        let mut chapters = project.chapters().filter(matches);
        let first = chapters.next()?;
        Some(
            std::iter::once(first)
                .chain(chapters)
                .find(|s| s.scenes.iter().any(|id| project.scene(id).is_some_and(|s| !s.prose().trim().is_empty())))
                .unwrap_or(first),
        )
    }

    fn heading(&self, t: &Template, p: &Project, cx: &App) -> String {
        let chapter = self.example(p, cx);
        let number = chapter.map_or(1, |s| p.chapter_number(s));
        let title = chapter.map_or("The letter", |s| s.title.as_str());
        let first = chapter
            .into_iter()
            .flat_map(|s| &s.scenes)
            .filter_map(|id| p.scene(id))
            .find(|s| !s.prose().trim().is_empty());
        let default = p.template(Kind::Scene, self.book(cx).as_ref(), t.first_scene.as_ref());
        let pov = first.map_or(default.pov.as_ref(), |s| s.meta().pov.as_ref());
        t.heading_text(number, title, p.pov_name(pov))
    }

    fn marker<'a>(&self, t: &'a Template, kind: Kind, p: &'a Project, cx: &App) -> &'a str {
        t.marker
            .as_deref()
            .or_else(|| match kind {
                Kind::Chapter => None,
                Kind::Scene => self.example(p, cx).and_then(|s| p.chapter_template(s).marker.as_deref()),
            })
            .unwrap_or_else(|| p.project_marker())
    }

    pub(super) fn summary(&self, t: &Template, kind: Kind, p: &Project, cx: &App) -> String {
        let mark = marker_label(self.marker(t, kind, p, cx));
        match kind {
            Kind::Chapter => {
                let heading = self.heading(t, p, cx).replace('\n', " / ");
                let heading = if heading.is_empty() { "No heading" } else { &heading };
                format!("{heading} · {mark}")
            }
            Kind::Scene => {
                let pov = p.pov_name(t.pov.as_ref());
                let pov = if pov.is_empty() { "No initial POV" } else { pov };
                let source = if t.marker.is_some() { "Scene" } else { "From chapter" };
                format!("{source} · {mark} · {pov}")
            }
        }
    }

    fn preview(&self, t: &Template, kind: Kind, p: &Project, cx: &App) -> Div {
        let chapter = self.example(p, cx);
        let sample = chapter
            .into_iter()
            .flat_map(|s| &s.scenes)
            .filter_map(|id| p.scene(id))
            .find(|s| !s.prose().trim().is_empty())
            .map_or_else(|| "The letter came at dusk.".to_owned(), |s| crate::scene_title::display("", s.prose()));
        let title = self.heading(t, p, cx);
        let props =
            t.style.as_ref().and_then(|id| p.manifest.styles.get(id)).map(|s| s.properties.clone()).unwrap_or_default();
        let text = StyledText::new(title.clone()).with_highlights([(0..title.len(), draft::highlight(&props, cx))]);
        let size = px((props.number("size").unwrap_or(14.) * draft::point(cx)).clamp(10., 38.));
        let heading = div()
            .text_center()
            .font_family(draft::face(&props, cx).0)
            .text_size(size)
            .when(props.get("align") == Some("left"), |v| v.text_left())
            .when(props.get("align") == Some("right"), |v| v.text_right())
            .child(text);
        let mark = self.marker(t, kind, p, cx).to_owned();
        v_flex()
            .px_3()
            .py_2()
            .rounded_md()
            .gap_1()
            .bg(cx.theme().background)
            .when(kind == Kind::Chapter && !title.is_empty(), |v| v.child(heading))
            .child(div().text_sm().truncate().child(sample))
            .child(div().text_center().min_h_5().child(mark))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(self.summary(t, kind, p, cx)))
    }

    fn number_style(&self, t: &Template, p: &Project, cx: &Context<Self>) -> Div {
        let choices = [(NumberStyle::Decimal, "Decimal (1, 2, 3)"), (NumberStyle::Roman, "Roman (I, II, III)")];
        let example = t.chapter_title(&p.levels().lowest().name, 4);
        h_flex()
            .gap_2()
            .flex_wrap()
            .text_sm()
            .child("Chapter numbers")
            .children(choices.into_iter().map(|(style, label)| {
                Button::new(label)
                    .outline()
                    .xsmall()
                    .label(label)
                    .selected(t.number_style == style)
                    .debug_selector(move || format!("number-style-{style:?}"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(edit) = &mut this.editing {
                            edit.draft.number_style = style;
                        }
                        cx.notify();
                    }))
            }))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(format!("New titles like “{example}”")))
    }

    pub(super) fn form(&self, edit: &Edit, p: &Project, cx: &Context<Self>) -> Div {
        let kind = edit.kind;
        let t = edit.value(cx);
        let mut form = v_flex().gap_2().pt_2().child(Input::new(&edit.name).small());
        if kind == Kind::Chapter {
            let options = [
                (Heading::Title, "Title"),
                (Heading::Number, "Number"),
                (Heading::Both, "Both"),
                (Heading::Custom, "Custom"),
                (Heading::Hidden, "No heading"),
            ];
            form = form.child(h_flex().gap_1().flex_wrap().children(options.into_iter().map(|(option, label)| {
                Button::new(label)
                    .outline()
                    .xsmall()
                    .label(label)
                    .selected(option == t.heading)
                    .debug_selector(move || format!("template-heading-{option:?}"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(edit) = &mut this.editing {
                            edit.draft.heading = option;
                        }
                        cx.notify();
                    }))
            })));
            form = form.child(self.number_style(&t, p, cx));
            if t.heading == Heading::Custom {
                form = form.child(Input::new(&edit.custom).small()).child(h_flex().gap_1().child("Insert").children(
                    ["{number}", "{title}", "{pov}"].into_iter().map(|key| {
                        Button::new(key).outline().xsmall().label(key).on_click(cx.listener(
                            move |this, _, window, cx| {
                                if let Some(edit) = &this.editing {
                                    edit.custom.update(cx, |input, cx| input.insert(key, window, cx));
                                    edit.custom.focus_handle(cx).focus(window, cx);
                                    cx.notify();
                                }
                            },
                        ))
                    }),
                ));
            }
            let styles = p.manifest.styles.iter().map(|(id, s)| (id.clone(), s.name.clone())).collect();
            let scenes = p.manifest.templates.scenes.iter().map(|s| (s.id.clone(), s.name.clone())).collect();
            form = form.child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(self.choose("Heading style", "Standard", t.style.as_ref(), styles, |t, v| t.style = v, cx))
                    .child(self.choose(
                        "First scene",
                        "Default",
                        t.first_scene.as_ref(),
                        scenes,
                        |t, v| t.first_scene = v,
                        cx,
                    )),
            );
        } else {
            let mut people: Vec<_> = p.entities().map(|(id, e)| (id.clone(), e.meta().name.clone())).collect();
            people.sort_by_cached_key(|(_, name)| name.to_lowercase());
            form = form.child(self.choose("Initial POV", "None", t.pov.as_ref(), people, |t, v| t.pov = v, cx));
        }
        let from = if kind == Kind::Chapter { "Project break" } else { "Chapter break" };
        let chosen = if edit.use_marker { 2 } else { usize::from(t.marker.is_some()) };
        form = form.child(h_flex().gap_1().flex_wrap().children(
            [from, "Blank space", "Marker"].into_iter().enumerate().map(|(index, label)| {
                Button::new(label).outline().xsmall().label(label).selected(index == chosen).on_click(cx.listener(
                    move |this, _, w, cx| {
                        if let Some(edit) = &mut this.editing {
                            edit.use_marker = index == 2;
                            edit.draft.marker = (index == 1).then(String::new);
                            if edit.use_marker {
                                edit.marker.focus_handle(cx).focus(w, cx);
                            }
                        }
                        cx.notify();
                    },
                ))
            }),
        ));
        if edit.use_marker {
            form = form.child(Input::new(&edit.marker).small());
        }
        let new = edit.original.is_none();
        form.child(self.preview(&t, kind, p, cx)).child(
            h_flex()
                .gap_2()
                .flex_wrap()
                .child(
                    Button::new("save-template")
                        .primary()
                        .small()
                        .label(if new { "Keep both" } else { "Save" })
                        .debug_selector(|| "save-template".into())
                        .on_click(cx.listener(|this, _, _, cx| this.save(false, cx))),
                )
                .when(new, |row| {
                    row.child(
                        Button::new("use-only")
                            .debug_selector(|| "use-only-template".into())
                            .outline()
                            .small()
                            .label("Use only this")
                            .on_click(cx.listener(|this, _, _, cx| this.save(true, cx))),
                    )
                })
                .child(Button::new("cancel-template").ghost().small().label("Cancel").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.editing = None;
                        this.error = None;
                        cx.notify();
                    },
                ))),
        )
    }

    fn choose<T: Clone + PartialEq + ToString + 'static>(
        &self,
        label: &'static str,
        empty: &'static str,
        current: Option<&T>,
        choices: Vec<(T, String)>,
        set: fn(&mut Template, Option<T>),
        cx: &Context<Self>,
    ) -> Button {
        let value = current.map_or_else(
            || empty.to_owned(),
            |v| {
                choices
                    .iter()
                    .find(|(key, _)| key == v)
                    .map_or_else(|| format!("Missing {}", v.to_string()), |(_, name)| name.clone())
            },
        );
        Button::new(label).outline().small().label(format!("{label} · {value}")).on_click(cx.listener(
            move |_, _, w, cx| {
                let page = cx.entity().downgrade();
                let mut items = vec![PickerItem::new(empty)];
                items.extend(choices.iter().map(|(id, name)| PickerItem::new(name.clone()).detail(id.to_string())));
                let values = choices.clone();
                Picker::open(
                    label,
                    items,
                    move |i, _, cx| {
                        let choice = i.checked_sub(1).and_then(|ix| values.get(ix)).map(|(key, _)| key.clone());
                        page.update(cx, |this, cx| {
                            if let Some(edit) = &mut this.editing {
                                set(&mut edit.draft, choice);
                            }
                            cx.notify();
                        })
                        .ok(); // closed with the window
                    },
                    w,
                    cx,
                );
            },
        ))
    }
}
