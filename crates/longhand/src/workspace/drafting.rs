//! Contextual writing actions for standalone prose and the active child of Draft.

use gpui_kit::component::native_menu::NativeMenu;
use gpui_kit::*;
use longhand_core::project::drafting::Split;
use longhand_core::structure::CollationHint as Hint;
use longhand_core::vcs::{binder::Edit, history};
use longhand_core::{Project, Slug};

use super::{Workspace, SplitScene};
use crate::binder::BinderRef;
use crate::manuscript::ManuscriptDoc;

mod review;

actions!(workspace, [
    NewDraftPeer, DraftChoices, DraftScene, DraftChapter, DraftSection, DraftAct, DraftPart, DraftBook, DraftVolume,
    SplitInto, SplitIntoScenes, SplitIntoSections, RevealAfterTurn, AssignHints,
]);

pub(crate) fn label(hint: Option<Hint>) -> String {
    format!("New {}", hint.map_or("document", Hint::name).to_lowercase())
}

pub(in crate::workspace) fn starts_group(action: &dyn Action, can_cut: bool) -> bool {
    matches!(action.name(), "workspace::SplitScene" | "workspace::AssignHints")
        || (!can_cut && action.name() == "workspace::RevealAfterTurn")
}

pub(crate) fn choices(
    project: &Project,
    id: &Slug,
    can_cut: bool,
    can_reveal: bool,
) -> Vec<(SharedString, Box<dyn Action>)> {
    let current = project.drafting_hint(id);
    let mut menu: Vec<(SharedString, Box<dyn Action>)> = vec![(label(current).into(), Box::new(NewDraftPeer))];
    let levels = project.drafting_levels(id);
    let has = |hint| match &levels {
        Ok(path) => path.contains(&hint),
        Err(_) => project.structure.section_of(id).is_some_and(|item| {
            project.structure.ancestors(&item.id).iter().rev()
                .take_while(|parent| !parent.is_manuscript(project.levels()))
                .any(|parent| parent.effective_hint(project.levels()) == Some(hint))
        }),
    };
    if current != Some(Hint::Scene) && (current == Some(Hint::Chapter) || has(Hint::Scene)) {
        menu.push(("New scene".into(), Box::new(DraftScene)));
    }
    if matches!(current, Some(Hint::Scene | Hint::Chapter)) {
        menu.push(("New section".into(), Box::new(DraftSection)));
    }
    if current != Some(Hint::Chapter) && has(Hint::Chapter) {
        menu.push(("New chapter".into(), Box::new(DraftChapter)));
    }
    if current != Some(Hint::Act) && has(Hint::Act) {
        menu.push(("New act".into(), Box::new(DraftAct)));
    }
    if current != Some(Hint::Part) && has(Hint::Part) {
        menu.push(("New part".into(), Box::new(DraftPart)));
    }
    if current != Some(Hint::Book) && has(Hint::Book) {
        menu.push(("New book".into(), Box::new(DraftBook)));
    }
    if current != Some(Hint::Volume) && has(Hint::Volume) {
        menu.push(("New volume".into(), Box::new(DraftVolume)));
    }
    if can_cut {
        let split = if current == Some(Hint::Scene) { "Split into two scenes" } else { "Split file at cursor" };
        menu.push((split.into(), Box::new(SplitScene)));
        if current == Some(Hint::Chapter) {
            menu.push(("Split into scenes".into(), Box::new(SplitIntoScenes)));
        }
        if matches!(current, Some(Hint::Chapter | Hint::Scene)) {
            menu.push(("Split into sections".into(), Box::new(SplitIntoSections)));
        }
        menu.push(("Split into…".into(), Box::new(SplitInto)));
    }
    if can_reveal {
        menu.push(("Reveal after page turn".into(), Box::new(RevealAfterTurn)));
    }
    if project.structure.section_of(id).is_some_and(|s| s.effective_hint(project.levels()).is_none()) {
        menu.push(("Assign collation hints…".into(), Box::new(AssignHints)));
    }
    menu
}

impl Workspace {
    pub(super) fn draft_target(&self, cx: &App) -> Option<Slug> {
        if let Some(id) = self.open_document_id() {
            return Some(id.clone());
        }
        let ManuscriptDoc::Reading(view) = self.manuscript()? else { return None };
        view.read(cx).top_document().cloned()
    }

    pub(super) fn draft_choices(&self, id: &Slug, cx: &App) -> Vec<(SharedString, Box<dyn Action>)> {
        let editor = self.annotated_document(cx).filter(|(active, _)| active == id).map(|(_, editor)| editor);
        let can_cut = self.split_place(cx).is_some_and(|(active, _)| active == *id);
        let end = editor.is_some_and(|e| e.read(cx).can_draft() && e.read(cx).selection(cx).is_empty()
            && e.read(cx).cursor(cx) == e.read(cx).text_str().len());
        choices(&self.project, id, can_cut, end || can_cut)
    }

    fn show_draft_choices(&mut self, _: &DraftChoices, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, editor)) = self.annotated_document(cx) else { return };
        if !editor.read(cx).can_draft() { return; }
        let position = editor.read(cx).caret_bounds(cx).map_or_else(|| window.mouse_position(), |b| b.bottom_left());
        let mut menu = NativeMenu::new();
        let can_cut = self.split_place(cx).is_some();
        for (label, action) in self.draft_choices(&id, cx) {
            if starts_group(action.as_ref(), can_cut) {
                menu = menu.separator();
            }
            menu = menu.menu(label, action);
        }
        menu.show(position, window, cx);
    }

    pub(super) fn new_draft_peer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.draft_target(cx) else { return };
        self.new_draft_item(self.project.drafting_hint(&id), window, cx);
    }

    fn new_draft_item(&mut self, hint: Option<Hint>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.draft_target(cx) else { return };
        if self.annotated_editor(cx).is_some_and(|editor| !editor.read(cx).can_draft()) { return; }
        let current = self.project.drafting_hint(&id);
        let subdivide = matches!((current, hint),
            (Some(Hint::Chapter), Some(Hint::Scene | Hint::Section)) | (Some(Hint::Scene), Some(Hint::Section)));
        if !subdivide && current != hint {
            match self.project.drafting_levels(&id) {
                Err(error) => return self.report_error(error, cx),
                Ok(levels) if !hint.is_some_and(|h| levels.contains(&h)) => {
                    return self.report("Check the collation hints in the binder before adding this item.".into(), cx);
                }
                Ok(_) => {}
            }
        }
        let message = label(hint);
        let Some(before) = self.draft_checkpoint(cx) else { return };
        let result = if subdivide {
            let title = self.next_title(&self.document_title(&id));
            self.project.split_draft(&id, None, &title, Split::Children(hint))
        } else {
            self.project.start_draft_peer(&id, hint)
        };
        self.finish_drafting(id, before, message, result, window, cx);
    }

    pub(super) fn draft_checkpoint(&mut self, cx: &mut Context<Self>) -> Option<String> {
        // A failed save in the other pane must never redirect this action.
        if !self.save_to_leave(cx) || self.in_other_pane(cx, Self::save_to_leave) == Some(false) {
            self.report("Save both panes before changing the draft.".into(), cx);
            return None;
        }
        if !self.commit_first("Couldn't change the draft", cx) {
            return None;
        }
        let before = history::head_id(self.project.root());
        if before.is_none() {
            self.report("Save a revision in History before changing the draft.".into(), cx);
        }
        before
    }

    pub(super) fn finish_drafting(
        &mut self,
        id: Slug,
        before: String,
        message: String,
        result: longhand_core::Result<Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let standalone = self.open_document_id() == Some(&id);
        if standalone && (result.is_ok() || self.annotated_editor(cx).is_some_and(|editor| {
            self.project.document(&id).is_none_or(|file| file.prose() != editor.read(cx).text_str())
        })) {
            self.leave_place(cx);
            self.close_open(cx);
        }
        self.structure_changed(cx);
        let new = match result {
            Ok(new) => new,
            Err(error) => {
                if standalone && self.open_document_id().is_none() {
                    self.open_document(id, true, window, cx);
                }
                self.report_error(error, cx);
                return;
            }
        };
        if let Some(ManuscriptDoc::Reading(view)) = self.manuscript().cloned()
            && view.read(cx).contains_document(&new)
        {
            self.mount_inline_editor(&view, &new, Some(0), window, cx);
            self.mount_reading_editors(&view, window, cx);
        } else {
            self.open_document(new, true, window, cx);
        }
        self.record_drafting(BinderRef::Document(id), before, message, cx);
    }

    fn record_drafting(&mut self, item: BinderRef, before: String, message: String, cx: &mut Context<Self>) {
        if self.commit_blocking(Some(message.clone()), cx) {
            match Edit::combination(self.project.root(), &before, None, None) {
                Ok(edit) => self.record_combination(item, message, edit, cx),
                Err(error) => self.report_error(error, cx),
            }
        }
    }

    fn split_as(&mut self, hint: Hint, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.draft_target(cx) else { return };
        let current = self.project.drafting_hint(&id);
        let available = current == Some(Hint::Chapter) || current == Some(Hint::Scene) && hint == Hint::Section;
        if !available {
            return self.report("Choose Split into… to set a different child hint.".into(), cx);
        }
        self.split_drafting(Split::Children(Some(hint)), window, cx);
    }

    pub(super) fn draft_actions(root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|ws, _: &NewDraftPeer, window, cx| ws.new_draft_peer(window, cx)))
            .on_action(cx.listener(Self::show_draft_choices))
            .on_action(cx.listener(|ws, _: &DraftScene, w, cx| ws.new_draft_item(Some(Hint::Scene), w, cx)))
            .on_action(cx.listener(|ws, _: &DraftChapter, w, cx| ws.new_draft_item(Some(Hint::Chapter), w, cx)))
            .on_action(cx.listener(|ws, _: &DraftSection, w, cx| ws.new_draft_item(Some(Hint::Section), w, cx)))
            .on_action(cx.listener(|ws, _: &DraftAct, w, cx| ws.new_draft_item(Some(Hint::Act), w, cx)))
            .on_action(cx.listener(|ws, _: &DraftPart, w, cx| ws.new_draft_item(Some(Hint::Part), w, cx)))
            .on_action(cx.listener(|ws, _: &DraftBook, w, cx| ws.new_draft_item(Some(Hint::Book), w, cx)))
            .on_action(cx.listener(|ws, _: &DraftVolume, w, cx| ws.new_draft_item(Some(Hint::Volume), w, cx)))
            .on_action(cx.listener(|ws, _: &SplitIntoScenes, w, cx| ws.split_as(Hint::Scene, w, cx)))
            .on_action(cx.listener(|ws, _: &SplitIntoSections, w, cx| ws.split_as(Hint::Section, w, cx)))
            .on_action(cx.listener(|ws, _: &RevealAfterTurn, w, cx| ws.split_drafting(Split::Reveal, w, cx)))
            .on_action(cx.listener(Self::choose_split))
            .on_action(cx.listener(Self::assign_hints))
    }
}
