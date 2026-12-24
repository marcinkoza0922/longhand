//! Editor state scoped to one manuscript and one saved edition. Form
//! edits are local until Save edition, including ordered front/back matter.
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, v_flex};
use gpui_kit::*;
use longhand_core::export::Format;
use longhand_core::project::edition::{Edition, Matter, PrintStyle};
use longhand_core::{Project, Slug, draft::Styles};

use super::{ExportDialog, PdfLayout, Preset, Trim, render::heading};

mod controls;
mod matter;

type Field = Entity<InputState>;
type Cx<'a> = Context<'a, ExportDialog>;

fn field(value: impl ToString, hint: &'static str, window: &mut Window, cx: &mut Cx) -> Field {
    let input = cx.new(|cx| InputState::new(window, cx).placeholder(hint).default_value(value.to_string()));
    cx.observe(&input, |_, _, cx| cx.notify()).detach();
    input
}

fn value(input: &Field, cx: &App) -> String {
    input.read(cx).value().trim().to_owned()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Paper,
    Text,
    Pages,
    Matter,
    Styles,
}

struct Mapping {
    id: String,
    name: String,
    reset: bool,
    font: Field,
    size: Field,
}

struct MediaFields {
    path: Field,
    alt: Field,
    caption: Field,
}

struct Leaf {
    kind: Matter,
    text: Option<(Field, Entity<TextareaState>)>,
    media: Option<MediaFields>,
}

pub(super) struct Designer {
    book: Option<Slug>,
    original: Option<(Slug, Edition)>,
    tab: Tab,
    switches: Edition,
    name: Field,
    width: Field,
    height: Field,
    inside: Field,
    outside: Field,
    top: Field,
    bottom: Field,
    gutter: Field,
    bleed: Field,
    font: Field,
    points: Field,
    leading: Field,
    sink: Field,
    verso: Field,
    recto: Field,
    styles: Vec<Mapping>,
    front: Vec<Leaf>,
    back: Vec<Leaf>,
}

impl Designer {
    fn new(book: Option<Slug>, id: Option<Slug>, e: Edition, draft: &Styles, window: &mut Window, cx: &mut Cx) -> Self {
        let mut styles = vec![];
        // A deleted draft definition may come back. Retain its mapping.
        let ids = draft.keys().chain(e.styles.keys().filter(|id| !draft.contains_key(*id)));
        for id in ids {
            let mapping = e.styles.get(id).cloned().unwrap_or_default();
            styles.push(Mapping {
                id: id.clone(),
                name: draft.get(id).map_or_else(|| format!("{id} (missing)"), |s| s.name.clone()),
                reset: mapping.reset,
                font: field(mapping.font, "Font family", window, cx),
                size: field(mapping.size, "pt", window, cx),
            });
        }
        Self {
            book,
            original: id.map(|id| (id, e.clone())),
            tab: Tab::Paper,
            name: field(&e.name, "Edition name", window, cx),
            width: field(e.width, "Width", window, cx),
            height: field(e.height, "Height", window, cx),
            inside: field(e.inside, "Inside", window, cx),
            outside: field(e.outside, "Outside", window, cx),
            top: field(e.top, "Top", window, cx),
            bottom: field(e.bottom, "Bottom", window, cx),
            gutter: field(e.gutter, "Gutter", window, cx),
            bleed: field(e.bleed, "0", window, cx),
            font: field(&e.font, "Font family", window, cx),
            points: field(e.points, "Size", window, cx),
            leading: field(e.leading, "Leading", window, cx),
            sink: field(e.sink, "Space above title", window, cx),
            verso: field(&e.verso_head, "No head", window, cx),
            recto: field(&e.recto_head, "No head", window, cx),
            styles,
            front: e.front.iter().map(|item| Leaf::new(item.clone(), window, cx)).collect(),
            back: e.back.iter().map(|item| Leaf::new(item.clone(), window, cx)).collect(),
            switches: e,
        }
    }

    pub(super) fn read(&self, cx: &App) -> Result<Edition, String> {
        let number = |input, what| value(input, cx).parse::<f64>().map_err(|_| format!("Enter a number for {what}."));
        let styles = self
            .styles
            .iter()
            .filter_map(|s| {
                let mapping = PrintStyle { reset: s.reset, font: value(&s.font, cx), size: value(&s.size, cx) };
                (mapping != PrintStyle::default()).then(|| (s.id.clone(), mapping))
            })
            .collect();
        let e = Edition {
            name: value(&self.name, cx),
            width: number(&self.width, "trim width")?,
            height: number(&self.height, "trim height")?,
            inside: number(&self.inside, "inside margin")?,
            outside: number(&self.outside, "outside margin")?,
            top: number(&self.top, "top margin")?,
            bottom: number(&self.bottom, "bottom margin")?,
            gutter: number(&self.gutter, "gutter")?,
            bleed: number(&self.bleed, "bleed")?,
            font: value(&self.font, cx),
            points: number(&self.points, "body size")?,
            leading: number(&self.leading, "leading")?,
            sink: number(&self.sink, "space above titles")?,
            verso_head: value(&self.verso, cx),
            recto_head: value(&self.recto, cx),
            styles,
            front: self.front.iter().map(|leaf| leaf.read(cx)).collect(),
            back: self.back.iter().map(|leaf| leaf.read(cx)).collect(),
            ..self.switches.clone()
        };
        e.validate().map_err(|e| e.to_string())?;
        Ok(e)
    }

    fn changed(&self, cx: &App) -> bool {
        self.original.as_ref().map(|(_, e)| e).is_none_or(|e| self.read(cx).as_ref() != Ok(e))
    }
}

impl ExportDialog {
    pub(super) fn designer(&self, cx: &App) -> Option<&Designer> {
        self.designer.as_ref().filter(|d| {
            self.preset == Preset::General
                && self.format == Format::Pdf
                && self.pdf_layout == PdfLayout::Book
                && self.book_id(cx) == d.book
        })
    }

    pub(super) fn edition_list(&self, cx: &mut Cx) -> Div {
        let mut list = v_flex().gap_2().child(heading("Print editions", cx));
        if self.preset != Preset::General {
            return list.child(div().text_xs().child("Choose Manuscript above to design a print edition."));
        }
        let Some(ws) = self.workspace.upgrade() else { return list };
        match ws.read(cx).project().editions(self.book_id(cx).as_ref()) {
            Ok(entries) => {
                for (id, e) in entries {
                    list = list.child(
                        Button::new(SharedString::from(format!("edition-{id}")))
                            .small()
                            .outline()
                            .label(e.name.clone())
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.edit_edition(Some(id.clone()), e.clone(), w, cx);
                            })),
                    );
                }
            }
            Err(e) => return list.child(div().text_xs().text_color(cx.theme().danger).child(e.to_string())),
        }
        list.child(div().debug_selector(|| "new-edition".into()).child(
            Button::new("new-edition").small().outline().label("New print edition…").on_click(cx.listener(
                |this, _, window, cx| {
                    let mut e = Edition::default();
                    if this.trim == Trim::A5 {
                        e.width = 148. / 25.4;
                        e.height = 210. / 25.4;
                    }
                    this.edit_edition(None, e, window, cx);
                },
            )),
        ))
    }

    pub(crate) fn edit_edition(&mut self, id: Option<Slug>, e: Edition, window: &mut Window, cx: &mut Cx) {
        let Some(ws) = self.workspace.upgrade() else { return };
        let styles = longhand_core::draft::effective_styles(&ws.read(cx).project().manifest.styles);
        self.designer = Some(Designer::new(self.book_id(cx), id, e, &styles, window, cx));
        self.message = None;
        cx.notify();
    }

    pub(crate) fn save_edition(&mut self, project: &mut Project, cx: &mut Cx) -> bool {
        let Some(d) = self.designer.as_mut() else { return false };
        let result = d.read(cx).and_then(|edition| {
            let old = d.original.as_ref().map(|(k, e)| (k, e));
            let id = project.save_edition(d.book.as_ref(), old, &edition).map_err(|e| e.to_string())?;
            d.original = Some((id, edition));
            Ok(())
        });
        self.message = result.as_ref().err().cloned();
        cx.notify();
        result.is_ok()
    }

    pub(crate) fn edition_changed(&self, project: &Project, cx: &App) -> bool {
        self.designer(cx).is_some_and(|d| {
            d.original.as_ref().is_some_and(|(key, old)| {
                !project.editions(d.book.as_ref()).is_ok_and(|saved| saved.get(key) == Some(old))
            })
        })
    }

    pub(crate) fn refresh_edition(&mut self, project: &Project, window: &mut Window, cx: &mut Cx) {
        if !self.edition_changed(project, cx) {
            return;
        }
        let Some(d) = self.designer.as_mut() else { return };
        if d.changed(cx) {
            // Keep unsaved edits, but don't let Save replace a changed original.
            d.original = None;
            return;
        }
        let book = d.book.clone();
        let current = d
            .original
            .as_ref()
            .and_then(|(id, _)| project.editions(book.as_ref()).ok()?.remove(id).map(|e| (id.clone(), e)));
        let styles = longhand_core::draft::effective_styles(&project.manifest.styles);
        self.designer = current.map(|(id, e)| Designer::new(book, Some(id), e, &styles, window, cx));
    }
}
