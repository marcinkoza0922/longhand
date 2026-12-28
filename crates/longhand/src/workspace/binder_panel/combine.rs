//! Preview and apply a binder combination as one reversible operation.

use std::rc::Rc;

use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::{DialogClose, DialogFooter};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, v_flex};
use gpui_kit::*;
use longhand_core::manuscript::visible;
use longhand_core::note::NotePath;
use longhand_core::scene::SceneStatus;
use longhand_core::vcs::{binder::Edit, history};
use longhand_core::{Project, Result, Slug};

use super::super::Workspace;
use crate::binder::BinderRef;
use crate::picker::{Picker, PickerItem};

actions!(workspace, [ConsolidateFolder]);

#[derive(Clone)]
enum Files {
    Documents(Vec<Slug>, Option<Slug>),
    Notes(Vec<NotePath>, Option<NotePath>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Choice {
    Prepend,
    Append,
    Group,
    Consolidate,
}

struct Preview {
    files: Files,
    item: BinderRef,
    title: String,
    text: Vec<String>,
    details: String,
    statuses: Vec<SceneStatus>,
    conflict: Option<String>,
    originals: Vec<String>,
}

impl Files {
    fn folder(project: &Project, item: &BinderRef) -> Option<Self> {
        if let BinderRef::Section(id) = item {
            return Some(Self::Documents(project.flat_documents(id)?, Some(id.clone())));
        }
        let path = folder_path(item)?;
        Some(Self::Notes(project.flat_notes(&path)?, Some(path)))
    }

    fn originals(&self, project: &Project) -> Option<Vec<String>> {
        match self {
            Self::Documents(ids, _) => ids.iter().map(|id| project.scene(id).map(|s| s.to_text())).collect(),
            Self::Notes(paths, _) => paths.iter().map(|p| project.note(p).map(|n| n.to_text())).collect(),
        }
    }

    fn apply(&self, project: &mut Project, choice: Choice, status: SceneStatus) -> Result<BinderRef> {
        let prepend = choice == Choice::Prepend;
        match self {
            Self::Documents(ids, folder) => {
                if choice == Choice::Group && let [target, dragged] = ids.as_slice() {
                    return project.group_documents(target, Some(dragged)).map(BinderRef::Section);
                }
                project.combine_documents(ids, folder.as_ref(), prepend, status).map(BinderRef::Scene)
            }
            Self::Notes(paths, folder) => {
                if choice == Choice::Group && let [target, dragged] = paths.as_slice() {
                    return project.group_notes(target, dragged).map(BinderRef::folder);
                }
                project.combine_notes(paths, folder.as_ref(), prepend).map(BinderRef::Note)
            }
        }
    }
}

impl Workspace {
    fn blocked_combination(&self, files: &Files, cx: &App) -> bool {
        matches!(files, Files::Notes(paths, _) if paths.iter().any(|path| self.blocks_flatten(path, cx)))
    }

    pub(in crate::workspace) fn folder_combination(&self, cx: &App) -> bool {
        let Some(item) = self.target(cx) else { return false };
        matches!(item, BinderRef::Section(_)) && matches!(self.consolidation(&item, cx), Some(Ok(())))
    }

    pub(in crate::workspace) fn consolidation(&self, item: &BinderRef, cx: &App) -> Option<Result<()>> {
        let files = Files::folder(&self.project, item)?;
        if self.blocked_combination(&files, cx) {
            return Some(Err(longhand_core::Error::Invalid(longhand_core::note::web::COPY_OBSERVATIONS.into())));
        }
        Some(match files {
            Files::Documents(ids, _) => self.project.combined_meta(&ids).map(|_| ()),
            Files::Notes(..) => Ok(()),
        })
    }

    pub(in crate::workspace) fn on_consolidate_folder(&mut self, _: &ConsolidateFolder, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.target(cx) else { return };
        let Some(files) = Files::folder(&self.project, &item) else {
            return self.report("Choose a folder containing only documents or only notes.".into(), cx);
        };
        self.preview_combination(item, files, window, cx);
    }

    pub(in crate::workspace) fn combine_drop(&mut self, target: &BinderRef, dragged: &BinderRef, window: &mut Window, cx: &mut Context<Self>) {
        let files = if let (BinderRef::Scene(a), BinderRef::Scene(b)) = (target, dragged) {
            Files::Documents(vec![a.clone(), b.clone()], None)
        } else if let (BinderRef::Note(a), BinderRef::Note(b)) = (target, dragged) {
            Files::Notes(vec![a.clone(), b.clone()], None)
        } else {
            return;
        };
        self.preview_combination(target.clone(), files, window, cx);
    }

    fn preview_combination(&mut self, item: BinderRef, files: Files, window: &mut Window, cx: &mut Context<Self>) {
        let blocked = self.blocked_combination(&files, cx);
        if blocked && matches!(files, Files::Notes(_, Some(_))) {
            return self.report(longhand_core::note::web::COPY_OBSERVATIONS.into(), cx);
        }
        if !blocked && !self.save_all_to_leave(cx) {
            return self.report("Save your edits before combining files.".into(), cx);
        }
        let project = &self.project;
        let Some(originals) = files.originals(project) else { return };
        let mut statuses = Vec::new();
        let mut details = Vec::new();
        let mut conflict = blocked.then(|| longhand_core::note::web::COPY_OBSERVATIONS.to_owned());
        let text = match &files {
            Files::Documents(ids, _) => {
                for id in ids {
                    if let Some(scene) = project.scene(id) && !statuses.contains(&scene.meta().status) {
                        statuses.push(scene.meta().status);
                    }
                }
                match project.combined_meta(ids) {
                    Ok(meta) => {
                        for (label, id) in [("POV", meta.pov), ("Location", meta.location)] {
                            if let Some(id) = id {
                                let name = self.title_of(&BinderRef::Entity(id.clone())).unwrap_or_else(|| id.to_string());
                                details.push(format!("{label} · {name}"));
                            }
                        }
                        if let Some(time) = meta.time {
                            let time = crate::story::time_text::format(&time, |id| ids.iter().any(|s| s.as_str() == id));
                            details.push(time);
                        }
                        if let [status] = statuses.as_slice() {
                            details.push(status.label().to_string());
                        }
                    }
                    Err(error) => conflict = Some(error.to_string()),
                }
                ids.iter().filter_map(|id| project.scene(id)).map(|scene| {
                    visible::paragraphs(scene.prose()).into_iter().map(|p| p.text).collect::<Vec<_>>().join("\n\n")
                }).collect()
            }
            Files::Notes(..) => originals.clone(),
        };
        let title = self.title_of(&item).unwrap_or_else(|| item.id().to_string());
        let preview = Rc::new(Preview { files, item, title, text, details: details.join("  ·  "), statuses, conflict, originals });
        let this = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, cx| {
            let folder = matches!(preview.item, BinderRef::Section(_) | BinderRef::NoteFolder(_) | BinderRef::ResearchFolder(_));
            let mut body = v_flex().gap_3().text_sm();
            if let Some(reason) = &preview.conflict {
                body = body.child(reason.clone());
            } else {
                let mut choices = div().flex().gap_3();
                if folder {
                    choices = choices.child(preview.card("Consolidate", Choice::Consolidate, &this, cx));
                } else {
                    choices = choices.child(preview.card("Prepend", Choice::Prepend, &this, cx))
                        .child(preview.card("Append", Choice::Append, &this, cx));
                }
                body = body.children((!preview.details.is_empty()).then(|| preview.details.clone())).child(choices);
            }
            let mut footer = DialogFooter::new().child(DialogClose::new().trigger(|button| button.label("Cancel")));
            if !folder {
                footer = footer.child(preview.button("Create folder", Choice::Group, &this));
            }
            dialog.title(format!("{} “{}”", if folder { "Consolidate" } else { "Combine with" }, preview.title))
                .w(px(640.)).child(body).footer(footer)
        });
    }

    fn apply_combination(&mut self, preview: &Preview, choice: Choice, status: SceneStatus, window: &mut Window, cx: &mut Context<Self>) {
        if choice != Choice::Group && self.blocked_combination(&preview.files, cx) {
            return self.report(longhand_core::note::web::COPY_OBSERVATIONS.into(), cx);
        }
        let grouping = choice == Choice::Group && preview.conflict.is_some();
        if preview.files.originals(&self.project).as_ref() != Some(&preview.originals)
            || !self.save_all_to_leave(cx)
            || !grouping && preview.files.originals(&self.project).as_ref() != Some(&preview.originals)
        {
            return self.report("The files changed. Open the preview again.".into(), cx);
        }
        if !self.commit_first("Couldn't combine the files", cx) {
            return;
        }
        let root = self.project.root();
        let Some(before) = history::head_id(root) else {
            return self.report("Save a revision in History before combining files.".into(), cx);
        };
        let sources = match &preview.files {
            Files::Documents(ids, _) => ids.iter().map(|id| format!("manuscript/scenes/{id}.html")).collect(),
            Files::Notes(paths, _) => paths.iter().map(NotePath::to_project).collect(),
        };
        if let Err(error) = Edit::deleting(root, sources, Vec::new()) {
            return self.report_error(error, cx);
        }
        let original = preview.item.clone();
        let result = match preview.files.apply(&mut self.project, choice, status) {
            Ok(item) => item,
            Err(error) => return self.report_error(error, cx),
        };
        let removed = folder_path(&original).map(|path| path.to_project());
        let created = folder_path(&result);
        if let Files::Notes(paths, _) = &preview.files
            && let [target, other] = paths.as_slice()
            && let Some(folder) = &created
        {
            let [first, second] = Project::grouped_paths(folder, target, other);
            self.note_moved(target, &first, cx);
            self.note_moved(other, &second, cx);
        }
        let planning = self.is_manuscript_selection(&original) && choice != Choice::Group;
        if let (Files::Documents(ids, _), BinderRef::Scene(_)) = (&preview.files, &result) {
            self.documents_moved(|item| {
                let BinderRef::Scene(id) = item else { return None };
                (ids.contains(id) && item != &result).then(|| result.clone())
            });
        }
        self.beside_dirty = true;
        if self.pane.target().is_some_and(|item| item == &original || !self.exists(item)) {
            self.close_open(cx);
        }
        if self.is_beside(&result) && self.pane.open.is_none() {
            self.sync_panes(window, cx);
        } else {
            self.refresh_beside(window, cx);
        }
        self.structure_changed(cx);
        self.notes_changed(cx);
        if planning && let BinderRef::Scene(id) = &result {
            self.reveal_created_scene(id, cx);
            self.pane.story_selection = self.view_selection(cx);
            self.select_open_in_binder(cx);
        } else {
            self.open_item(result, false, window, cx);
            self.on_focus_binder(&super::super::FocusBinder, window, cx);
        }
        let message = format!("{} “{}”", match choice {
            Choice::Prepend | Choice::Append => "Combined files in",
            Choice::Group => "Grouped files in",
            Choice::Consolidate => "Consolidated",
        }, preview.title);
        if self.commit_blocking(Some(message.clone()), cx) {
            match Edit::combination(self.project.root(), &before, removed, created.map(|path| path.to_project())) {
                Ok(edit) => self.record_combination(original, message, edit, cx),
                Err(error) => self.report_error(error, cx),
            }
        }
    }
}

fn folder_path(item: &BinderRef) -> Option<NotePath> {
    if let BinderRef::NoteFolder(path) = item {
        return Some(path.clone());
    }
    if let BinderRef::ResearchFolder(path) = item {
        return NotePath::page_path(path);
    }
    None
}

impl Preview {
    fn card(self: &Rc<Self>, label: &'static str, choice: Choice, this: &WeakEntity<Workspace>, cx: &App) -> Div {
        let mut text = self.text.clone();
        if choice == Choice::Prepend {
            text.reverse();
        }
        v_flex().flex_1().min_w_0().gap_2()
            .child(v_flex().id(label).h(px(220.)).p_3().rounded(cx.theme().radius)
                .bg(cx.theme().background).border_1().border_color(cx.theme().border)
                .overflow_y_scrollbar().gap_3().children(text.into_iter().map(|s| div().child(s))))
            .child(self.button(label, choice, this))
    }

    fn button(self: &Rc<Self>, label: &'static str, choice: Choice, this: &WeakEntity<Workspace>) -> Button {
        let preview = self.clone();
        let this = this.clone();
        Button::new(label).label(label).debug_selector(move || format!("combine-{label}")).on_click(move |_, window, cx| {
            window.close_dialog(cx);
            let preview = preview.clone();
            let this = this.clone();
            if choice != Choice::Group && preview.statuses.len() > 1 {
                let options = preview.statuses.iter().map(|s| PickerItem::new(s.label())).collect();
                Picker::open("Status for the combined document", options, move |ix, window, cx| {
                    if let Some(status) = preview.statuses.get(ix) {
                        this.update(cx, |ws, cx| ws.apply_combination(&preview, choice, *status, window, cx))
                            .ok(); // The window may have closed.
                    }
                }, window, cx);
            } else {
                let status = preview.statuses.first().copied().unwrap_or_default();
                this.update(cx, |ws, cx| ws.apply_combination(&preview, choice, status, window, cx))
                    .ok(); // The window may have closed.
            }
        })
    }
}
