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

pub(super) struct DraftChange {
    pub(super) before: String,
    pub(super) message: String,
    pub(super) split_at: Option<usize>,
}

actions!(workspace, [
    NewDraftPeer, DraftChoices, DraftScene, DraftChapter, DraftSection, DraftAct, DraftPart, DraftBook, DraftVolume,
    SplitInto, SplitIntoScenes, SplitIntoSections, RevealAfterTurn, AssignHints,
]);

pub(crate) fn label(hint: Option<Hint>) -> String {
    format!("New {}", hint.map_or("document", Hint::name).to_lowercase())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DraftPosition {
    Unavailable,
    New,
    End,
    Cut,
}

type Choices = Vec<(SharedString, Box<dyn Action>)>;

pub(crate) struct DraftChoicesMenu {
    pub new: Choices,
    pub split: SplitMenu,
    pub assign_hints: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SplitMenu {
    pub hint: Option<Hint>,
    pub enabled: bool,
    pub peer: bool,
}

impl SplitMenu {
    pub(super) fn for_document(project: &Project, id: &Slug, position: DraftPosition) -> Self {
        Self {
            hint: project.split_hint(id),
            enabled: position == DraftPosition::Cut && project.document(id).is_some(),
            peer: can_split_peer(project, id),
        }
    }

    pub(crate) fn label(self) -> String {
        if !self.peer {
            return "Split into…".to_owned();
        }
        self.hint.filter(|hint| Hint::STRUCTURE.contains(hint)).map_or_else(|| "Split file at cursor".to_owned(), |hint| {
            format!("Split into two {}s", hint.name().to_lowercase())
        })
    }

    pub(crate) fn choices(self) -> Choices {
        if !self.enabled {
            return Vec::new();
        }
        let mut menu: Choices = Vec::new();
        if self.peer {
            menu.push((self.label().into(), Box::new(SplitScene)));
            if self.hint == Some(Hint::Chapter) {
                menu.push(("Split into scenes".into(), Box::new(SplitIntoScenes)));
            }
            if matches!(self.hint, Some(Hint::Chapter | Hint::Scene)) {
                menu.push(("Split into sections".into(), Box::new(SplitIntoSections)));
            }
        }
        menu.push(("Split into…".into(), Box::new(SplitInto)));
        menu.push(("Reveal after page turn".into(), Box::new(RevealAfterTurn)));
        menu
    }

    pub(crate) fn menu(self) -> Menu {
        Menu::new("Split").items(menu_items(self.choices())).disabled(!self.enabled)
    }
}

pub(super) fn can_split_peer(project: &Project, id: &Slug) -> bool {
    // A manuscript stored as one document has no valid sibling. Older
    // grouped files and unplaced scenes still support the legacy split.
    project.document(id).is_some() && !project.structure.section_of(id).is_some_and(|item| {
        item.is_file(project.levels()) && item.scenes.len() == 1 && item.is_manuscript(project.levels())
    })
}

fn menu_items(choices: Choices) -> impl Iterator<Item = MenuItem> {
    choices.into_iter().map(|(name, action)| MenuItem::Action { name, action, os_action: None, checked: false, disabled: false })
}

fn choices(project: &Project, id: &Slug, position: DraftPosition) -> DraftChoicesMenu {
    let current = project.drafting_hint(id);
    let mut menu: Choices = vec![(label(current).into(), Box::new(NewDraftPeer))];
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
    if position == DraftPosition::End {
        menu.push(("Reveal after page turn".into(), Box::new(RevealAfterTurn)));
    }
    let split = SplitMenu::for_document(project, id, position);
    let assign_hints = project.structure.section_of(id).is_some_and(|s| s.effective_hint(project.levels()).is_none());
    DraftChoicesMenu { new: menu, split, assign_hints }
}

impl DraftChoicesMenu {
    pub(crate) fn context_menu(self) -> Menu {
        let new = Menu::new("New").items(menu_items(self.new));
        let mut items = vec![MenuItem::submenu(new), MenuItem::submenu(self.split.menu())];
        if self.assign_hints {
            items.push(MenuItem::action("Assign collation hints…", AssignHints));
        }
        Menu::new("").items(items)
    }
}

impl Workspace {
    pub(super) fn split_menu(&self, cx: &App) -> SplitMenu {
        if self.in_reading_mode() {
            return SplitMenu::default();
        }
        self.split_place(cx).map_or_else(SplitMenu::default, |(id, _)| {
            SplitMenu::for_document(&self.project, &id, DraftPosition::Cut)
        })
    }

    pub(super) fn draft_target(&self, cx: &App) -> Option<Slug> {
        if let Some(id) = self.open_document_id() {
            return Some(id.clone());
        }
        let ManuscriptDoc::Reading(view) = self.manuscript()? else { return None };
        view.read(cx).top_document().cloned()
    }

    pub(super) fn draft_choices(&self, id: &Slug, cx: &App) -> DraftChoicesMenu {
        let position = self.annotated_document(cx).filter(|(active, _)| active == id)
            .map_or(DraftPosition::New, |(_, editor)| editor.read(cx).draft_position(&editor.read(cx).selection(cx)));
        choices(&self.project, id, position)
    }

    pub(crate) fn context_draft_choices(
        &self, editor: EntityId, position: DraftPosition, cx: &App,
    ) -> Option<DraftChoicesMenu> {
        let (id, active) = self.annotated_document(cx)?;
        (active.entity_id() == editor).then(|| choices(&self.project, &id, position))
    }

    fn show_draft_choices(&mut self, _: &DraftChoices, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, editor)) = self.annotated_document(cx) else { return };
        if !editor.read(cx).can_draft() { return; }
        let position = editor.read(cx).caret_bounds(cx).map_or_else(|| window.mouse_position(), |b| b.bottom_left());
        let choices = self.draft_choices(&id, cx);
        let mut menu = choices.new.into_iter().fold(NativeMenu::new(), |menu, (label, action)| menu.menu(label, action));
        if choices.split.enabled {
            menu = choices.split.choices().into_iter().fold(menu.separator(), |menu, (label, action)| menu.menu(label, action));
        }
        if choices.assign_hints {
            menu = menu.separator().menu("Assign collation hints…", Box::new(AssignHints));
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
        let change = DraftChange { before, message, split_at: None };
        self.finish_drafting(id, change, result, window, cx);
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
        change: DraftChange,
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
            self.open_document(new.clone(), true, window, cx);
        }
        let DraftChange { before, message, split_at } = change;
        self.record_drafting(BinderRef::Document(id), before, message, split_at.map(|cursor| (new, cursor)), cx);
    }

    fn record_drafting(
        &mut self, item: BinderRef, before: String, message: String, split: Option<(Slug, usize)>, cx: &mut Context<Self>,
    ) {
        if self.commit_blocking(Some(message.clone()), cx) {
            match Edit::combination(self.project.root(), &before, None, None) {
                Ok(edit) => match split {
                    Some((new, cursor)) => self.record_split(item, message, edit, new, cursor, cx),
                    None => self.record_combination(item, message, edit, cx),
                },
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
