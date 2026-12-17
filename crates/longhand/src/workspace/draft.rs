//! Custom formatting values and project styles. The editor owns the selection and undo,
//! the workspace owns style definitions and updates both visible panes.

use std::cell::Cell;
use std::collections::BTreeMap;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::draft::{PARAGRAPH, Properties, Style, Styles, edit::Change};

use super::Workspace;
use crate::editor::{
    SceneEditor,
    draft::{self, Screen},
};

impl Workspace {
    pub(super) fn refresh_styles(&mut self, cx: &mut Context<Self>) {
        for pane in self.panes() {
            let Some(open) = &pane.open else { continue };
            if let super::Doc::Scene(editor) = &open.doc {
                editor.update(cx, |e, cx| e.set_styles(&self.project.manifest.styles, cx));
            }
            if let super::Doc::Manuscript(doc) = &open.doc {
                doc.project_changed(&self.project, &self.pending_meta, &self.planning, &open.target, cx);
            }
        }
    }

    pub(super) fn draft_dialog(
        &mut self,
        editor: Entity<SceneEditor>,
        key: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if key == "theme" {
            let mut screen = Screen::current(cx);
            screen.theme = !screen.theme;
            let msg =
                if screen.theme { "Showing theme colors. Draft colors are saved." } else { "Showing draft colors." };
            cx.set_global(screen);
            self.refresh_styles(cx);
            self.report(msg.into(), cx);
            return;
        }
        let draft::Current { values: initial, style: current, .. } = editor.read(cx).current_format(cx);
        let mut styles = self.project.manifest.styles.clone();
        styles.entry("body".into()).or_insert_with(|| Style {
            name: "Body".into(),
            paragraph: true,
            properties: Properties::default(),
        });
        // Include unsaved work in the affected counts for both panes.
        let counts = styles
            .keys()
            .filter(|_| key == "style")
            .map(|id| {
                let mut uses = self.project.style_uses(id);
                for pane in self.panes() {
                    if let Some(open) = &pane.open
                        && let (crate::binder::BinderRef::Scene(scene), super::Doc::Scene(editor)) =
                            (&open.target, &open.doc)
                        && let Some(file) = self.project.scene(scene)
                    {
                        uses = uses.saturating_sub(longhand_core::draft::uses(file.prose(), id))
                            + longhand_core::draft::uses(&editor.read(cx).text(cx), id);
                    }
                }
                (id.clone(), uses)
            })
            .collect();
        let owner = cx.entity().downgrade();
        let panel = cx.new(|cx: &mut Context<Panel>| {
            let fields = initial
                .iter()
                .map(|(&k, v)| (k, v.as_str()))
                .chain([("name", "")])
                .map(|(k, v)| {
                    let input = cx.new(|cx| InputState::new(window, cx).default_value(v.to_string()));
                    cx.subscribe(&input, |_, _, event: &InputEvent, cx| {
                        if matches!(event, InputEvent::Change) {
                            cx.notify();
                        }
                    })
                    .detach();
                    (k, input)
                })
                .collect();
            Panel {
                owner,
                editor,
                styles,
                counts,
                fields,
                initial,
                current,
                editing: None,
                error: String::new(),
                tab: "Font",
                mode: key,
            }
        });
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                panel.update(cx, |p, cx| {
                    p.focus(
                        match key {
                            "style" => "name",
                            "character" => "font",
                            _ => key,
                        },
                        window,
                        cx,
                    )
                });
            }
            let content = panel.clone();
            let (title, width) = match key {
                "style" => ("Styles", 590.),
                "name" => ("Create style from selection", 490.),
                "character" => ("Character formatting", 520.),
                "font" => ("Font family", 430.),
                "size" => ("Font size", 350.),
                "color" => ("Text color", 430.),
                "highlight" => ("Highlight color", 430.),
                _ => ("Paragraph", 500.),
            };
            dialog.title(title).w(px(width)).child(panel.clone()).on_ok(move |_, w, cx| {
                content.update(cx, |p, cx| p.submit(w, cx));
                false
            })
        });
    }
}

struct Panel {
    owner: WeakEntity<Workspace>,
    editor: Entity<SceneEditor>,
    styles: Styles,
    counts: BTreeMap<String, usize>,
    fields: BTreeMap<&'static str, Entity<InputState>>,
    initial: BTreeMap<&'static str, String>,
    current: String,
    editing: Option<String>,
    error: String,
    tab: &'static str,
    mode: &'static str,
}

impl Panel {
    fn value(&self, key: &str, cx: &App) -> String {
        self.fields.get(key).map(|i| i.read(cx).value().trim().to_owned()).unwrap_or_default()
    }

    fn focus(&self, key: &str, w: &mut Window, cx: &mut App) {
        if let Some(i) = self.fields.get(key) {
            i.update(cx, |i, cx| {
                i.focus(w, cx);
                i.select_all(w, cx);
            });
        }
    }

    fn put(&self, key: &str, value: &str, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(i) = self.fields.get(key) {
            i.update(cx, |i, cx| i.set_value(value.to_string(), w, cx));
        }
    }

    fn read(&self, changed: bool, cx: &App) -> Result<(Properties, Properties), String> {
        let (mut run, mut para) = (Properties::default(), Properties::default());
        for (&key, initial) in &self.initial {
            let v = self.value(key, cx);
            if v.is_empty() || v == "Mixed" || changed && &v == initial {
                continue;
            }
            let p = if PARAGRAPH.contains(&key) { &mut para } else { &mut run };
            if !p.set(key, &v) {
                return Err(format!("Check {key} ({v}). Use points, line spacing 1–4 or colors like #2357AC."));
            }
        }
        Ok((run, para))
    }

    fn apply(&mut self, change: Change, w: &mut Window, cx: &mut Context<Self>) {
        w.close_dialog(cx);
        self.editor.update(cx, |e, cx| {
            e.format_draft(&change, w, cx);
            e.focus(w, cx);
        });
    }

    fn submit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.editing.clone() {
            let paragraph = self.styles.get(&id).is_some_and(|s| s.paragraph);
            self.save(paragraph, w, cx);
            return;
        }
        if self.mode == "style" {
            let q = self.value("name", cx).to_lowercase();
            if let Some((id, s)) = self.styles.iter().find(|(_, s)| s.name.to_lowercase().contains(&q)) {
                self.choose(&id.clone(), s.paragraph, w, cx);
            }
            return;
        }
        if self.mode == "name" {
            self.save(true, w, cx);
            return;
        }
        match self.read(true, cx) {
            Err(e) => {
                self.error = e;
                cx.notify();
            }
            Ok((run, para)) => {
                Screen::remember(&run, cx);
                let change = if run.is_empty() {
                    Change::Paragraph(para)
                } else if para.is_empty() {
                    Change::Character(run)
                } else {
                    Change::Both(run, para)
                };
                self.apply(change, w, cx);
            }
        }
    }

    fn choose(&mut self, id: &str, paragraph: bool, w: &mut Window, cx: &mut Context<Self>) {
        self.apply(draft::style_change(id, paragraph), w, cx);
    }

    fn edit_style(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        let Some(style) = self.styles.get(id) else { return };
        self.editing = Some(id.into());
        self.mode = "edit";
        self.put("name", &style.name, w, cx);
        for key in self.initial.keys() {
            self.put(key, style.properties.get(key).unwrap_or(""), w, cx);
        }
        self.focus("name", w, cx);
        cx.notify();
    }

    fn save(&mut self, paragraph: bool, w: &mut Window, cx: &mut Context<Self>) {
        let name = self.value("name", cx);
        let Some(base) = Slug::from_title(&name) else {
            self.error = "Give the style a name.".into();
            cx.notify();
            return;
        };
        let id = self
            .editing
            .clone()
            .unwrap_or_else(|| Slug::unique(base, |s| self.styles.contains_key(s.as_str())).to_string());
        if self.styles.iter().any(|(k, s)| k != &id && s.name.eq_ignore_ascii_case(&name)) {
            self.error = "That style already exists. Choose Edit to change it.".into();
            cx.notify();
            return;
        }
        let (mut properties, para) = match self.read(false, cx) {
            Ok(p) => p,
            Err(e) => {
                self.error = e;
                cx.notify();
                return;
            }
        };
        Screen::remember(&properties, cx);
        if paragraph {
            properties.overlay(&para);
        }
        let style = Style { name, paragraph, properties };
        let result = self.owner.update(cx, |owner, cx| {
            let before = owner.project.manifest.styles.get(&id).cloned();
            owner.project.set_style(&id, style.clone())?;
            if self.editing.is_some() && before.as_ref() != Some(&style) {
                self.editor.update(cx, |e, cx| {
                    e.record_style_edit(draft::StyleEdit { id: id.clone(), before, after: Some(style.clone()) }, cx)
                });
            }
            owner.refresh_styles(cx);
            owner.schedule_save(w, cx);
            Ok::<_, longhand_core::Error>(())
        });
        match result {
            Ok(Ok(())) if self.editing.is_none() => self.apply(Change::Create { id, style }, w, cx),
            Ok(Ok(())) => {
                w.close_dialog(cx);
                self.editor.update(cx, |e, cx| e.focus(w, cx));
            }
            Ok(Err(e)) => {
                self.error = e.to_string();
                cx.notify();
            }
            Err(_) => {
                w.close_dialog(cx);
            }
        }
    }

    fn field(&self, key: &'static str, label: &'static str) -> impl IntoElement + use<> {
        h_flex()
            .gap_1()
            .flex_1()
            .min_w_0()
            .child(div().text_xs().child(label))
            .children(self.fields.get(key).map(|i| div().flex_1().min_w_0().child(Input::new(i).small())))
    }

    fn choice(&self, key: &'static str, value: &str, title: &str, cx: &mut Context<Self>) -> Button {
        let v = value.to_owned();
        let current = self.value(key, cx);
        let chosen = current == value;
        let label = if current == "Mixed" && value == "yes" { format!("± {title}") } else { title.to_owned() };
        Button::new(SharedString::from(format!("{key}-{v}")))
            .small()
            .ghost()
            .label(label)
            .when(chosen, |b| b.primary())
            .on_click(cx.listener(move |this, _, w, cx| {
                let value = if chosen && v == "yes" { "no" } else { &v };
                this.put(key, value, w, cx);
                cx.notify();
            }))
    }
}

mod render;
