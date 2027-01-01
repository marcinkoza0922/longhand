//! Modal form (`TemplateEditor`) to create or edit one shared template, with
//! a live preview using a chapter and short passage from the selected book.

use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::templates::{Heading, Kind, NumberStyle, Template};
use longhand_core::{Project, Slug};

use super::marker_label;
use crate::editor::draft;
use crate::picker::{Picker, PickerItem};
use crate::sheet::tab_moves_focus;
use crate::workspace::Workspace;

pub(super) struct TemplateEditor {
    workspace: WeakEntity<Workspace>,
    book: Option<Slug>,
    pub(super) kind: Kind,
    pub(super) original: Option<Template>,
    pub(super) dialog: Option<DialogId>,
    draft: Template,
    pub(super) use_marker: bool,
    name: Entity<InputState>,
    custom: Entity<InputState>,
    marker: Entity<InputState>,
    error: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl TemplateEditor {
    pub(super) fn new(
        workspace: WeakEntity<Workspace>,
        book: Option<Slug>,
        kind: Kind,
        original: Option<Template>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let draft = original.clone().unwrap_or_default();
        let mut subscriptions = Vec::new();
        let mut field = |text: &str, placeholder| {
            let input =
                cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(text.to_owned()));
            subscriptions.push(cx.subscribe(&input, |this: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.error = None;
                    cx.notify();
                }
            }));
            input
        };
        let name = field(original.as_ref().map_or("", |t| &t.name), "Template name");
        let custom = field(&draft.custom, "Chapter {number} · {title}");
        let marker = field(draft.marker.as_deref().unwrap_or_default(), "Marker, e.g. ◆ ◆ ◆");
        let use_marker = draft.marker.as_ref().is_some_and(|s| !s.is_empty());
        Self {
            workspace,
            book,
            kind,
            original,
            dialog: None,
            draft,
            use_marker,
            name,
            custom,
            marker,
            error: None,
            _subscriptions: subscriptions,
        }
    }

    pub(super) fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.name.update(cx, |name, cx| name.focus(window, cx));
    }

    pub(super) fn set_error(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        self.error = error;
        cx.notify();
    }

    pub(super) fn value(&self, cx: &App) -> Template {
        let mut t = self.draft.clone();
        t.name = self.name.read(cx).value().trim().to_owned();
        t.custom = self.custom.read(cx).value().to_string();
        if self.use_marker {
            t.marker = Some(self.marker.read(cx).value().trim().to_owned());
        }
        t
    }

    fn preview(&self, t: &Template, p: &Project, cx: &App) -> Div {
        let chapter = example_chapter(&self.workspace, self.book.as_ref(), p, cx);
        let sample = chapter
            .into_iter()
            .flat_map(|s| &s.scenes)
            .filter_map(|id| p.document(id))
            .find(|s| !s.prose().trim().is_empty())
            .map_or_else(|| "The letter came at dusk.".to_owned(), |s| crate::scene_title::display("", s.prose()));
        let title = template_heading(t, &self.workspace, self.book.as_ref(), p, cx);
        let styles = longhand_core::draft::effective_styles(&p.manifest.styles);
        let props = t.style.as_ref().and_then(|id| styles.get(id)).map(|s| s.properties.clone()).unwrap_or_default();
        let text = StyledText::new(title.clone()).with_highlights([(0..title.len(), draft::highlight(&props, cx))]);
        let size = px((props.number("size").unwrap_or(14.) * draft::point(cx)).clamp(10., 38.));
        let heading = div()
            .text_center()
            .font_family(draft::face(&props, cx).0)
            .text_size(size)
            .when(props.get("align") == Some("left"), |v| v.text_left())
            .when(props.get("align") == Some("right"), |v| v.text_right())
            .child(text);
        let mark = template_marker(t, self.kind, &self.workspace, self.book.as_ref(), p, cx).to_owned();
        v_flex()
            .px_3()
            .py_2()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .gap_1()
            .bg(crate::theme::document::theme(cx).background)
            .text_color(crate::theme::document::theme(cx).foreground)
            .when(self.kind == Kind::Chapter && !title.is_empty(), |v| v.child(heading))
            .child(div().text_sm().truncate().child(sample))
            .child(div().text_center().min_h_5().child(mark))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(template_summary(t, self.kind, &self.workspace, self.book.as_ref(), p, cx)),
            )
    }

    fn number_style(&self, t: &Template, p: &Project, cx: &Context<Self>) -> Div {
        let choices = [(NumberStyle::Decimal, "Decimal (1, 2, 3)"), (NumberStyle::Roman, "Roman (I, II, III)")];
        let example = t.chapter_title(&p.levels().chapter_level().name, 4);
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
                        this.draft.number_style = style;
                        this.error = None;
                        cx.notify();
                    }))
            }))
            .child(div().text_xs().text_color(cx.theme().muted_foreground).child(format!("New titles like “{example}”")))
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
                let editor = cx.entity().downgrade();
                let mut items = vec![PickerItem::new(empty)];
                items.extend(choices.iter().map(|(id, name)| PickerItem::new(name.clone()).detail(id.to_string())));
                let values = choices.clone();
                Picker::open(
                    label,
                    items,
                    move |i, _, cx| {
                        let choice = i.checked_sub(1).and_then(|ix| values.get(ix)).map(|(key, _)| key.clone());
                        editor
                            .update(cx, |this, cx| {
                                set(&mut this.draft, choice);
                                this.error = None;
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

impl Render for TemplateEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(ws) = self.workspace.upgrade() else {
            return div().id("template-editor");
        };
        let p = &ws.read(cx).project;
        let kind = self.kind;
        let t = self.value(cx);
        let mut form = v_flex().w_full().gap_2().child(Input::new(&self.name).small());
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
                        this.draft.heading = option;
                        this.error = None;
                        cx.notify();
                    }))
            })));
            form = form.child(self.number_style(&t, p, cx));
            if t.heading == Heading::Custom {
                form = form.child(Input::new(&self.custom).small()).child(h_flex().gap_1().child("Insert").children(
                    ["{number}", "{title}", "{pov}"].into_iter().map(|key| {
                        Button::new(key).outline().xsmall().label(key).on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.custom.update(cx, |input, cx| input.insert(key, window, cx));
                                this.custom.focus_handle(cx).focus(window, cx);
                                this.error = None;
                                cx.notify();
                            },
                        ))
                    }),
                ));
            }
            let styles = longhand_core::draft::effective_styles(&p.manifest.styles)
                .into_iter()
                .map(|(id, s)| (id, s.name))
                .collect();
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
            let character = Slug::new("character").ok();
            let mut people: Vec<_> = p
                .entities()
                .filter(|(_, e)| {
                    character.as_ref().is_some_and(|ch| p.entity_type_is_or_subtype_of(&e.meta().kind, ch))
                })
                .map(|(id, e)| (id.clone(), e.meta().name.clone()))
                .collect();
            if longhand_core::scene::should_include_narrator(
                people.iter().map(|(id, name)| (id.as_str(), name.as_str())),
            ) {
                people.push((longhand_core::scene::narrator_slug(), longhand_core::scene::NARRATOR_NAME.to_owned()));
            }
            people.sort_by_cached_key(|(_, name)| name.to_lowercase());
            form = form.child(self.choose("Initial POV", "None", t.pov.as_ref(), people, |t, v| t.pov = v, cx));
        }
        let from = if kind == Kind::Chapter { "Project break" } else { "Chapter break" };
        let chosen = if self.use_marker { 2 } else { usize::from(t.marker.is_some()) };
        form = form.child(h_flex().gap_1().flex_wrap().children(
            [from, "Blank space", "Marker"].into_iter().enumerate().map(|(index, label)| {
                Button::new(label).outline().xsmall().label(label).selected(index == chosen).on_click(cx.listener(
                    move |this, _, w, cx| {
                        this.use_marker = index == 2;
                        this.draft.marker = (index == 1).then(String::new);
                        if this.use_marker {
                            this.marker.focus_handle(cx).focus(w, cx);
                        }
                        this.error = None;
                        cx.notify();
                    },
                ))
            }),
        ));
        if self.use_marker {
            form = form.child(Input::new(&self.marker).small());
        }
        let error = self.error.clone().map(|msg| {
            div()
                .mt_1()
                .px_3()
                .py_2()
                .rounded_md()
                .border_1()
                .border_color(cx.theme().danger)
                .text_sm()
                .text_color(cx.theme().danger)
                .child(msg)
        });
        let form = form.child(self.preview(&t, p, cx)).children(error);
        tab_moves_focus(div().id("template-editor").child(form))
    }
}

fn example_chapter<'a>(
    workspace: &WeakEntity<Workspace>,
    book: Option<&Slug>,
    project: &'a Project,
    cx: &App,
) -> Option<&'a longhand_core::structure::Section> {
    let book = book.cloned().or_else(|| workspace.upgrade()?.read(cx).active_book(cx));
    let matches = |s: &&longhand_core::structure::Section| {
        book.as_ref().is_none_or(|id| project.manuscript_of(&s.id).is_some_and(|b| &b.id == id))
    };
    let mut chapters = project.chapters().filter(matches);
    let first = chapters.next()?;
    Some(
        std::iter::once(first)
            .chain(chapters)
            .find(|s| s.scenes.iter().any(|id| project.document(id).is_some_and(|s| !s.prose().trim().is_empty())))
            .unwrap_or(first),
    )
}

fn template_heading(
    t: &Template,
    workspace: &WeakEntity<Workspace>,
    book: Option<&Slug>,
    p: &Project,
    cx: &App,
) -> String {
    let chapter = example_chapter(workspace, book, p, cx);
    let number = chapter.map_or(1, |s| p.chapter_number(s));
    let title = chapter.map_or("The letter", |s| s.title.as_str());
    let first = chapter
        .into_iter()
        .flat_map(|s| &s.scenes)
        .filter_map(|id| p.document(id))
        .find(|s| !s.prose().trim().is_empty());
    let default = p.template(Kind::Scene, book, t.first_scene.as_ref());
    let pov = first.map_or(default.pov.as_ref(), |s| s.meta().pov.as_ref());
    t.heading_text(number, title, p.pov_name(pov))
}

fn template_marker<'a>(
    t: &'a Template,
    kind: Kind,
    workspace: &WeakEntity<Workspace>,
    book: Option<&Slug>,
    p: &'a Project,
    cx: &App,
) -> &'a str {
    t.marker
        .as_deref()
        .or_else(|| match kind {
            Kind::Chapter => None,
            Kind::Scene => example_chapter(workspace, book, p, cx).and_then(|s| p.chapter_template(s).marker.as_deref()),
        })
        .unwrap_or_else(|| p.project_marker())
}

pub(super) fn template_summary(
    t: &Template,
    kind: Kind,
    workspace: &WeakEntity<Workspace>,
    book: Option<&Slug>,
    p: &Project,
    cx: &App,
) -> String {
    let mark = marker_label(template_marker(t, kind, workspace, book, p, cx));
    match kind {
        Kind::Chapter => {
            let heading = template_heading(t, workspace, book, p, cx).replace('\n', " / ");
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
