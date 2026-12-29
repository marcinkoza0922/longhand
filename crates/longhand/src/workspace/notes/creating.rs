//! Page and folder creation in either binder section.

use super::*;

impl Workspace {
    pub(super) fn on_new_page(&mut self, _: &NewPage, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_note_name("New page", None, true, window, cx);
    }

    pub(super) fn on_new_research_page(&mut self, _: &NewResearchPage, window: &mut Window, cx: &mut Context<Self>) {
        self.prompt(
            "New research page",
            NAME_DETAIL,
            String::new(),
            "Create",
            |this, name, window, cx| {
                let path = this.project.create_research_page(None, &name, None).map_err(|e| e.to_string())?;
                this.notes_changed(cx);
                this.open_note(path, false, window, cx);
                this.focus_open_after_dialog(window, cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    pub(super) fn on_new_note(&mut self, _: &NewNote, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_note_name("New note", None, false, window, cx);
    }

    pub(super) fn on_new_note_from_template(
        &mut self,
        _: &NewNoteFromTemplate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pick_type(
            "New note with the fields of…",
            super::super::create::Choices::Entities,
            window,
            cx,
            |this, kind, window, cx| {
                let name = this.project.entity_type(&kind).map_or_else(String::new, |ty| ty.name.to_lowercase());
                this.ask_note_name(&format!("New note with {name} fields"), Some(kind), true, window, cx);
            },
        );
    }

    fn ask_note_name(
        &mut self,
        title: &str,
        template: Option<Slug>,
        contextual: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folder = contextual.then(|| self.new_note_place(cx)).flatten();
        let research = contextual && self.research_place(cx);
        self.prompt_page(in_folder(title, folder.as_ref()), folder, research, template, window, cx);
    }

    pub(in crate::workspace) fn new_page_item(
        &mut self,
        dir: &str,
        file: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folder = NotePath::page_path(dir);
        let place = crate::workspace::import::folder_label(dir);
        let research = dir.split('/').next() == Some("research");
        if file {
            self.prompt_page(format!("New document in {place}"), folder, research, None, window, cx);
        } else {
            self.prompt_folder(format!("New folder in {place}"), folder, research, window, cx);
        }
    }

    fn prompt_page(
        &mut self,
        title: String,
        folder: Option<NotePath>,
        research: bool,
        template: Option<Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prompt(
            title,
            NAME_DETAIL,
            String::new(),
            "Create",
            move |this, name, window, cx| {
                let made = if research {
                    this.project.create_research_page(folder.as_ref(), &name, template.as_ref())
                } else {
                    this.project.create_note(folder.as_ref(), &name, template.as_ref())
                };
                let path = made.map_err(|e| e.to_string())?;
                this.notes_changed(cx);
                this.open_note(path, false, window, cx);
                this.focus_open_after_dialog(window, cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    pub(super) fn research_place(&self, cx: &App) -> bool {
        if self.command_row(cx).is_some_and(|id| id == crate::binder::RESEARCH.id()) {
            return true;
        }
        match self.target(cx) {
            Some(BinderRef::Research(path) | BinderRef::ResearchFolder(path)) => path.starts_with("research/"),
            Some(BinderRef::Note(path)) => path.section() == longhand_core::items::Section::Research,
            Some(item) => item == crate::binder::RESEARCH,
            None => false,
        }
    }

    pub(super) fn on_new_note_folder(&mut self, _: &NewNoteFolder, window: &mut Window, cx: &mut Context<Self>) {
        let parent = self.new_note_place(cx);
        let research = self.research_place(cx);
        self.prompt_folder(in_folder("New folder", parent.as_ref()), parent, research, window, cx);
    }

    fn prompt_folder(
        &mut self,
        title: String,
        parent: Option<NotePath>,
        research: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prompt(
            title,
            NAME_DETAIL,
            String::new(),
            "Create",
            move |this, name, _, cx| {
                let path = if research {
                    this.project.create_research_folder(parent.as_ref(), &name)
                } else {
                    this.project.create_note_folder(parent.as_ref(), &name)
                }
                .map_err(|e| e.to_string())?;
                this.notes_changed(cx);
                this.select_in_binder(&BinderRef::folder(path), cx);
                Ok(())
            },
            window,
            cx,
        );
    }

    /// Give the keyboard to what is open once the dialog that led to it has
    /// closed and put it back where it was.
    pub(super) fn focus_open_after_dialog(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            // Gone with its window.
            this.update_in(cx, |this, window, cx| this.on_focus_editor(&FocusEditor, window, cx)).ok();
        })
        .detach();
    }
}
