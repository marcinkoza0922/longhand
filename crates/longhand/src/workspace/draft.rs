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
use crate::color_picker::{Choice, Picker, Sample, Target};
use crate::editor::{
    SceneEditor,
    draft::{self, Screen},
};

impl Workspace {
    pub(super) fn project_palette(project: &longhand_core::Project, cx: &mut Context<Self>) -> Entity<crate::color_picker::Palette> {
        let owner = cx.weak_entity();
        cx.new(|_| crate::color_picker::Palette {
            colors: project.manifest.color_palette.clone(),
            workspace: owner,
        })
    }

    pub(crate) fn refresh_palette(&mut self, cx: &mut Context<Self>) {
        let palette = &self.project.manifest.color_palette;
        if &self.palette.read(cx).colors != palette {
            self.palette.update(cx, |current, cx| {
                current.colors = palette.clone();
                cx.notify();
            });
            self.review_changed(cx);
        }
    }

    pub(super) fn refresh_styles(&mut self, cx: &mut Context<Self>) {
        let styles = longhand_core::draft::effective_styles(&self.project.manifest.styles);
        for pane in self.panes() {
            let Some(open) = &pane.open else { continue };
            if let super::Doc::Scene(editor) = &open.doc {
                editor.update(cx, |e, cx| e.set_styles(&styles, cx));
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
            self.report(msg.into(), cx);
            return;
        }
        let draft::Current { values: initial, style: current, .. } = editor.read(cx).current_format(cx);
        let sample = editor.read(cx).formatting_sample(cx);
        if matches!(key,"color"|"highlight") {
            self.pick_color(editor,key,&initial,sample,window,cx);
            return;
        }
        let styles = longhand_core::draft::effective_styles(&self.project.manifest.styles);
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
        let upgrade = self.project.manifest.format < longhand_core::manifest::DRAFT_FORMAT;
        let panel = cx.new(|cx: &mut Context<Panel>| {
            cx.observe(&self.palette, |_, _, cx| cx.notify()).detach();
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
                palette: self.palette.clone(),
                color_focus: ["color", "highlight"].map(|key| (key, cx.focus_handle().tab_stop(true))).into(),
                quick: None,
                picking: None,
                upgrade,
                owner,
                editor,
                styles,
                counts,
                fields,
                initial,
                current,
                sample,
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
                _ => ("Paragraph", 500.),
            };
            let cancel = panel.clone();
            dialog.title(title).w(px(width)).child(panel.clone()).on_cancel(move |_, w, cx| {
                cancel.update(cx, |p, cx| !p.return_from_color(w, cx))
            }).on_ok(move |_, w, cx| {
                content.update(cx, |p, cx| p.submit(w, cx));
                false
            })
        });
    }
}

struct Panel {
    color_focus: BTreeMap<&'static str, FocusHandle>,
    palette: Entity<crate::color_picker::Palette>,
    quick: Option<(&'static str, Entity<Picker>)>,
    picking: Option<(&'static str, Entity<Picker>)>,
    upgrade: bool,
    owner: WeakEntity<Workspace>,
    editor: Entity<SceneEditor>,
    styles: Styles,
    counts: BTreeMap<String, usize>,
    fields: BTreeMap<&'static str, Entity<InputState>>,
    initial: BTreeMap<&'static str, String>,
    current: String,
    sample: String,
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
        if let Some(focus) = self.color_focus.get(key) {
            focus.focus(w, cx);
            return;
        }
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
        if let Some((_, picker)) = &self.picking {
            picker.update(cx, |p, cx| p.apply(w, cx));
            return;
        }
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
                if run.is_empty() && para.is_empty() {
                    w.close_dialog(cx);
                    return;
                }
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
        let mut chosen = properties.clone();
        if let Some(old) = self.editing.as_ref().and_then(|id| self.styles.get(id)) {
            for key in ["font", "color", "highlight"] {
                if old.properties.get(key) == chosen.get(key) { chosen.remove(key); }
            }
        }
        if paragraph {
            properties.overlay(&para);
        }
        let style = Style { name, paragraph, properties };
        let result = self.owner.update(cx, |owner, cx| {
            let before = owner.project.manifest.styles.get(&id).cloned();
            owner.project.set_style(&id, style.clone())?;
            Screen::remember(&chosen, cx);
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
        v_flex()
            .gap_1()
            .flex_1()
            .min_w_0()
            .child(div().text_xs().child(label))
            .children(self.fields.get(key).map(Input::new))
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
mod colors;

impl Workspace {
    fn pick_color(
        &self,
        editor: Entity<SceneEditor>,
        key: &'static str,
        initial: &BTreeMap<&'static str, String>,
        words: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let theme = longhand_theme::derive::Resolved::new(crate::theme::active(cx));
        let (ink, paper) = editor.read(cx).first_colors(cx);
        let text = key == "color";
        let sample = Sample {
            words,
            ink: ink.unwrap_or(theme.foreground),
            paper: paper.unwrap_or(theme.page),
            target: if text { Target::Text } else { Target::Background },
        };
        let palette = self.palette.clone();
        let value = initial.get(key).map_or("", String::as_str);
        let upgrade = self.project.manifest.format < longhand_core::manifest::DRAFT_FORMAT;
        let picker = cx.new(|cx| Picker::draft(key, value, sample, &palette, w, cx).upgrade(upgrade));
        let before = editor.read(cx).text(cx);
        let range = editor.read(cx).selection(cx);
        cx.subscribe_in(&picker, w, move |owner, _, choice: &Choice, w, cx| {
            w.close_dialog(cx);
            if !owner.has_color_target(&editor, cx) || editor.read(cx).text(cx) != before || editor.read(cx).selection(cx) != range {
                owner.report("The passage changed. Choose the color again.".into(), cx);
                return;
            }
            let mut properties = Properties::default();
            if let Some(value) = choice.property() && properties.set(key, &value) {
                editor.update(cx, |e, cx| {
                    e.format_draft(&Change::Character(properties.clone()), w, cx);
                    e.focus(w, cx);
                });
            }
        })
        .detach();
        let first = Cell::new(true);
        w.open_dialog(cx, move |dialog, w, cx| {
            if first.replace(false) {
                picker.update(cx, |p, cx| p.focus(w, cx));
            }
            let content = picker.clone();
            let cancel = picker.clone();
            dialog
                .title(if text { "Text color" } else { "Text background" })
                .w(px(520.))
                .child(picker.clone())
                .on_cancel(move |_, w, cx| !cancel.update(cx, |p, cx| p.back(w, cx)))
                .on_ok(move |_, w, cx| {
                    content.update(cx, |p, cx| p.apply(w, cx));
                    false
                })
        });
    }

    fn has_color_target(&self, editor: &Entity<SceneEditor>, cx: &App) -> bool {
        self.panes().any(|pane| match pane.open.as_ref().map(|open| &open.doc) {
            Some(super::Doc::Scene(scene)) => scene == editor,
            Some(super::Doc::Manuscript(crate::manuscript::ManuscriptDoc::Reading(view))) =>
                view.read(cx).mounted_editors().any(|(_, scene)| scene == editor),
            _ => false,
        })
    }
}
