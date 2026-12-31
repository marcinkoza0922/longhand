//! Deleting notes and folders of them. A folder may hold files the binder
//! doesn't list, and files that version control doesn't have.

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use longhand_core::items::records::Index;
use longhand_core::note::NotePath;
use longhand_core::related::Relation;

use super::Workspace;
use crate::binder::BinderRef;

/// How many files a dialog names.
const NAMED_FILES: usize = 8;

impl Workspace {
    /// Ask whether to delete a note, or a folder with everything in it. Not
    /// what version control doesn't have: the dialog then says so instead.
    pub(in crate::workspace) fn ask_to_delete_note(&mut self, path: NotePath, window: &mut Window, cx: &mut Context<Self>) {
        if self.project.manifest.format >= longhand_core::manifest::ITEM_LINKS_FORMAT
            && self.project.has_note_folder(&path) && self.project.reference_files().any(|name| {
            NotePath::page_path(name).is_some_and(|p| p.is_in(&path))
        }) {
            return self.ask_to_remove_research(path.to_project(), true, window, cx);
        }
        let (files, left_out) = match self.files_to_delete(&path) {
            Ok(files) => files,
            Err(e) => return self.report_error(e, cx),
        };
        let folder = self.project.has_note_folder(&path);
        let what = if folder { "folder" } else { "note" };
        let name = path.name().to_owned();
        if !left_out.is_empty() {
            let title = format!("The {what} “{name}” can't be deleted here");
            let description = not_versioned(&left_out);
            window.open_alert_dialog(cx, move |alert, _, _| {
                alert.title(title.clone()).description(description.clone())
            });
            return;
        }
        let kept = "Longhand saves a snapshot in project history first.";
        let mut description = if folder {
            let notes = self.project.notes().filter(|(note, _)| note.is_in(&path)).count();
            match files.len() {
                0 => "The folder has no files in it.".to_owned(),
                _ => format!("{} {kept}", folder_contents(notes, files.len().saturating_sub(notes))),
            }
        } else {
            format!("Its file is removed from the project folder. {kept}")
        };
        let title = format!("Delete the {what} “{name}”?");
        let links = match self.note_links(&path) {
            Ok(links) => links,
            Err(e) => return self.report_error(e, cx),
        };
        description.push_str(&self.related_warning(&links));
        Self::confirm_delete(title, &description, window, cx, move |ws, _, cx| ws.delete_checked(&path, &links, cx));
    }

    fn note_links(&self, path: &NotePath) -> longhand_core::Result<Vec<Relation>> {
        if self.project.manifest.format < longhand_core::manifest::RELATED_FORMAT {
            return Ok(Vec::new());
        }
        let index = Index::read(self.root())?;
        index.check()?;
        self.relations_at(path, &index)
    }

    /// The files that deleting `path` takes away, and those of them that
    /// version control leaves out.
    fn files_to_delete(&self, path: &NotePath) -> longhand_core::Result<(Vec<String>, Vec<String>)> {
        let files = self.project.files_at_note(path)?;
        let Some(vcs) = &self.vcs else { return Ok((files, Vec::new())) };
        let vcs = vcs.lock().unwrap_or_else(|e| e.into_inner());
        let left_out = vcs.left_out(&files, &self.project.manifest.versioning)?;
        Ok((files, left_out))
    }

    #[cfg(test)]
    pub(in crate::workspace) fn delete_note(&mut self, path: &NotePath, cx: &mut Context<Self>) {
        let links = self.note_links(path).unwrap();
        self.delete_checked(path, &links, cx);
    }

    fn delete_checked(&mut self, path: &NotePath, links: &[Relation], cx: &mut Context<Self>) {
        let folder = self.project.has_note_folder(path);
        let item = if folder { BinderRef::NoteFolder(path.clone()) } else { BinderRef::Note(path.clone()) };
        let Some(change) = self.commit_before_deleting(&item, cx) else { return };
        match self.note_links(path) {
            Ok(current) if current == links => {}
            Ok(_) => return self.report("Related links changed. Review the deletion again.".into(), cx),
            Err(e) => return self.report_error(e, cx),
        }
        // Again: a file may have come since the dialog opened.
        match self.files_to_delete(path) {
            Ok((_, left_out)) if left_out.is_empty() => {}
            Ok((_, left_out)) => return self.report(not_versioned(&left_out).into(), cx),
            Err(e) => return self.report_error(e, cx),
        }
        if self.is_open_in(&item) {
            self.close_open(cx);
        }
        let deleted = self.project.delete_note(path);
        self.notes_changed(cx);
        if let Err(e) = deleted {
            // Perhaps half of a folder is gone: show what is left.
            self.project.refresh();
            self.refresh_binder(cx);
            self.report_error(e, cx);
        } else {
            self.record_change(change, cx);
        }
    }

    /// Whether `item` is open, or is a folder of Notes that the open note is
    /// somewhere in.
    pub(in crate::workspace) fn is_open_in(&self, item: &BinderRef) -> bool {
        let open = self.pane.open.as_ref().and_then(|open| open.note_path());
        let inside = |folder: &NotePath| open.is_some_and(|note| note.is_in(folder));
        self.is_open(item) || matches!(item, BinderRef::NoteFolder(folder) if inside(folder))
    }
}

/// What a folder holds, the files the binder doesn't list included.
fn folder_contents(notes: usize, others: usize) -> String {
    let count = |n: usize, one: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") };
    match (notes, others) {
        (notes, 0) => format!("It holds {}.", count(notes, "note")),
        (0, others) => format!("It holds {} that the binder doesn't list.", count(others, "file")),
        (notes, others) => {
            format!("It holds {}, and {} that the binder doesn't list.", count(notes, "note"), count(others, "other file"))
        }
    }
}

/// Why files can't be deleted from the app.
fn not_versioned(files: &[String]) -> String {
    let named = files.iter().take(NAMED_FILES).map(String::as_str).collect::<Vec<_>>().join(", ");
    let more = match files.len().saturating_sub(NAMED_FILES) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    format!(
        "Not in version control, because it is too large or ignored: {named}{more}. The history couldn't bring it back, \
         so delete it in your file manager if you mean to."
    )
}
