//! Template pickers for the binder, planning views, keys and menus.
//! Nothing is created until the requested item's picker succeeds.

use gpui_kit::*;
use longhand_core::templates::{Kind, Template};
use longhand_core::{Project, Slug, structure::Section};

use super::{ChangeTemplate, Workspace};
use crate::binder::BinderRef;
use crate::picker::{Picker, PickerItem};

impl Workspace {
    pub(super) fn template_target(&self, cx: &App) -> Option<(Kind, Slug)> {
        let target = self.target(cx)?;
        if let BinderRef::Document(id) = target {
            if let Some(section) = self.project.structure.section_of(&id)
                && section.is_chapter(self.project.levels()) {
                return Some((Kind::Chapter, section.id.clone()));
            }
            return Some((Kind::Scene, id));
        }
        let BinderRef::Section(id) = target else { return None };
        self.project.structure.section(&id)?.is_chapter(self.project.levels()).then_some((Kind::Chapter, id))
    }

    pub(super) fn pick_new_template(
        &mut self,
        kind: Kind,
        near: Option<&Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Option<Slug>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let p = &self.project;
        let manuscript = near.and_then(|id| p.manuscript_of(id));
        let book = manuscript.map(|s| &s.id);
        let choices = p.templates(kind, book);
        if choices.len() == 1 {
            return then(self, None, window, cx);
        }
        let sections = &p.structure.sections;
        let mut range = near.and_then(|id| p.structure.subtree(id)).unwrap_or(0..sections.len());
        // A scene stays within the selected part. For a new chapter,
        // count previous chapters even when the selected part is empty.
        if kind == Kind::Chapter {
            range.start = book.and_then(|id| p.structure.section_index(id)).unwrap_or_default();
        }
        let chapter = sections.get(range).and_then(|ss| ss.iter().rfind(|s| s.is_chapter(p.levels())));
        let number = p.chapters().filter(|s| p.manuscript_of(&s.id) == manuscript).count() + 1;
        let example = Example { project: p, book, chapter, new_number: Some(number) };
        let (ids, items): (Vec<_>, Vec<_>) = choices
            .into_iter()
            .enumerate()
            .map(|(i, t)| {
                let item = PickerItem::new(t.name.clone()).detail(example.describe(kind, t));
                (t.id.clone(), item.keys((i == 0).then(|| "Default".into())))
            })
            .unzip();
        let this = cx.entity().downgrade();
        Picker::open(
            format!("New {} · Choose template", kind.label()),
            items,
            move |index, window, cx| {
                let Some(id) = ids.get(index) else { return };
                this.update(cx, |ws, cx| {
                    if ws.project.manifest.templates.find(kind, id).is_some() {
                        then(ws, Some(id.clone()), window, cx);
                    } else {
                        ws.report("That template no longer exists.".into(), cx);
                    }
                })
                .ok(); // closed with the window
            },
            window,
            cx,
        );
    }

    pub(super) fn on_change_template(&mut self, _: &ChangeTemplate, window: &mut Window, cx: &mut Context<Self>) {
        let Some((kind, id)) = self.template_target(cx) else {
            return self.report("Select a chapter or scene.".into(), cx);
        };
        if let Err(error) = self.save_both(cx) {
            return self.report(error.into(), cx);
        }
        let p = &self.project;
        let (chapter, current) = match kind {
            Kind::Scene => (p.structure.section_of(&id), p.document(&id).and_then(|s| s.meta().template.as_ref())),
            Kind::Chapter => {
                let section = p.structure.section(&id);
                (section, section.and_then(|s| s.template.as_ref()))
            }
        };
        let book = chapter.and_then(|s| p.manuscript_of(&s.id)).map(|b| &b.id);
        let example = Example { project: p, book, chapter, new_number: None };
        let default = p.template(kind, book, None);
        let mut choices = p.templates(kind, book);
        if let Some(t) = current.and_then(|key| p.manifest.templates.find(kind, key))
            && !choices.contains(&t)
        {
            choices.push(t);
        }
        let from = if book.is_some() && !p.template_offer(kind, book).is_empty() { "Manuscript" } else { "Project" };
        let (ids, items): (Vec<_>, Vec<_>) = std::iter::once(None)
            .chain(choices.into_iter().map(Some))
            .map(|t| {
                let label = t.map_or_else(|| format!("{from} default · {}", default.name), |t| t.name.clone());
                let key = t.map(|t| t.id.clone());
                let item = PickerItem::new(label)
                    .detail(example.describe(kind, t.unwrap_or(default)))
                    .keys((key.as_ref() == current).then(|| "Current".into()));
                (key, item)
            })
            .unzip();
        let prompt = match current.filter(|key| p.manifest.templates.find(kind, key).is_none()) {
            Some(key) => format!("Unknown template “{key}” · Using {}", default.name),
            None => format!("Change {} template", kind.label()),
        };
        let this = cx.entity().downgrade();
        Picker::open(
            prompt,
            items,
            move |index, _, cx| {
                let Some(choice) = ids.get(index) else { return };
                this.update(cx, |ws, cx| match ws.project.assign_template(kind, &id, choice.clone()) {
                    Ok(()) => ws.structure_changed(cx),
                    Err(e) => ws.report_error(e, cx),
                })
                .ok(); // closed with the window
            },
            window,
            cx,
        );
    }
}

struct Example<'a> {
    project: &'a Project,
    book: Option<&'a Slug>,
    chapter: Option<&'a Section>,
    /// The number in a suggested title may differ from the printed position.
    new_number: Option<usize>,
}

impl Example<'_> {
    fn describe(&self, kind: Kind, template: &Template) -> String {
        let p = self.project;
        let (chapter, scene) = match kind {
            Kind::Chapter => (template, p.template(Kind::Scene, self.book, template.first_scene.as_ref())),
            Kind::Scene => (
                self.chapter.map_or_else(|| p.template(Kind::Chapter, self.book, None), |s| p.chapter_template(s)),
                template,
            ),
        };
        let marker = match template.marker.as_deref() {
            Some(mark) => marker_label(mark).to_owned(),
            None if kind == Kind::Scene
                && let Some(mark) = &chapter.marker =>
            {
                format!("{} from {}", marker_label(mark), chapter.name)
            }
            None => format!("{} from Project", marker_label(p.project_marker())),
        };
        if kind == Kind::Scene {
            let name = p.pov_name(scene.pov.as_ref());
            return if self.new_number.is_some() && !name.is_empty() { format!("{name} · {marker}") } else { marker };
        }
        let number = self.chapter.map_or(1, |s| p.chapter_number(s) + usize::from(self.new_number.is_some()));
        let new_title = self.new_number.map(|n| chapter.chapter_title(&p.levels().chapter_level().name, n));
        let (title, pov) = if new_title.is_none()
            && let Some(s) = self.chapter
        {
            let first = s.scenes.iter().filter_map(|id| p.document(id)).find(|file| !file.prose().trim().is_empty());
            (s.title.as_str(), first.and_then(|file| file.meta().pov.as_ref()))
        } else {
            (new_title.as_deref().unwrap_or_default(), scene.pov.as_ref())
        };
        let text = chapter.heading_text(number, title, p.pov_name(pov)).replace('\n', " / ");
        let heading = if text.is_empty() { "No heading" } else { &text };
        format!("{heading} · {marker}")
    }
}

pub(super) fn marker_label(mark: &str) -> &str {
    if mark.is_empty() { "Blank space" } else { mark }
}
