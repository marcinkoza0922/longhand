//! Split the open file or preview a combination with a neighbouring file.

use gpui_kit::*;
use longhand_core::{Slug, scene::can_split};
use longhand_core::vcs::{binder::Edit, history};

use super::Workspace;
use crate::binder::BinderRef;

actions!(
    workspace,
    [
        /// Put the text after the cursor in a new scene, right after this one.
        SplitScene,
        /// Combine the selected file with the next file.
        MergeWithNextScene,
        /// Combine the selected file with the previous file.
        MergeWithPreviousFile,
    ]
);

/// What splitting needs, as an ending to "It works …".
pub(super) const SPLIT_NEEDS: &str = "in a scene, with text before and after the cursor";
pub(super) const MERGE_NEEDS: &str = "on a file with a neighbouring file in the same folder";

impl Workspace {
    /// The open scene and the cursor in it, if it can be split there.
    pub(super) fn split_place(&self, cx: &App) -> Option<(Slug, usize)> {
        let id = self.open_document_id()?.clone();
        let editor = self.prose_editor(cx)?;
        let (text, at) = (editor.read(cx).text(cx), editor.read(cx).cursor(cx));
        can_split(&text, at).then_some((id, at))
    }

    pub(super) fn merge_pair(&self, previous: bool, cx: &App) -> Option<(BinderRef, BinderRef)> {
        let Some(BinderRef::Document(id)) = self.target(cx) else { return None };
        let order = &self.project.structure;
        let section = order.section_of(&id)?;
        let levels = self.project.levels();
        let neighbour = |pos: usize| if previous { pos.checked_sub(1) } else { pos.checked_add(1) };
        let other = if section.is_file(levels) && section.scenes.len() == 1 {
            let siblings = order.direct_children(section.parent.as_ref());
            let index = order.section_index(&section.id)?;
            let pos = siblings.iter().position(|i| *i == index)?;
            let adjacent = order.sections.get(*siblings.get(neighbour(pos)?)?)?;
            for file in [section, adjacent] {
                if !file.is_file(levels) || file.prints_heading(levels) || file.is_manuscript(levels) {
                    return None;
                }
            }
            adjacent.scenes.first()?
        } else {
            let pos = section.scenes.iter().position(|scene| scene == &id)?;
            section.scenes.get(neighbour(pos)?)?
        };
        self.project.document(&id)?;
        self.project.document(other)?;
        Some((BinderRef::Document(id), BinderRef::Document(other.clone())))
    }

    fn on_merge_with_next(&mut self, _: &MergeWithNextScene, window: &mut Window, cx: &mut Context<Self>) {
        self.preview_neighbour(false, window, cx);
    }

    fn on_merge_with_previous(&mut self, _: &MergeWithPreviousFile, window: &mut Window, cx: &mut Context<Self>) {
        self.preview_neighbour(true, window, cx);
    }

    fn preview_neighbour(&mut self, previous: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((target, other)) = self.merge_pair(previous, cx) else {
            return self.report(format!("Merge works {MERGE_NEEDS}.").into(), cx);
        };
        self.combine_drop(&target, &other, window, cx);
    }

    fn on_split_document(&mut self, _: &SplitScene, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, at)) = self.split_place(cx) else {
            return self.report(format!("Split file works {SPLIT_NEEDS}.").into(), cx);
        };
        let name = self.document_title(&id);
        if !self.commit_before_rearranging(&[&id], &format!("“{name}” wasn't split"), cx) {
            return;
        }
        let title = self.next_title(&name);
        let Some(before) = history::head_id(self.project.root()) else {
            return self.report("Save a revision in History before splitting a file.".into(), cx);
        };
        self.leave_place(cx);
        let split = self.project.split_document(&id, at, &title);
        // The editor has the text as it was, which mustn't be saved again.
        self.close_open(cx);
        self.structure_changed(cx);
        match split {
            Ok(new) => {
                self.open_document(new, true, window, cx);
                let message = format!("Split “{name}”: the rest is “{title}”");
                if self.commit_blocking(Some(message.clone()), cx) {
                    match Edit::combination(self.project.root(), &before, None, None) {
                        Ok(edit) => self.record_combination(BinderRef::Document(id), message, edit, cx),
                        Err(error) => self.report_error(error, cx),
                    }
                }
            }
            Err(e) => {
                self.open_document(id, true, window, cx);
                self.report_error(e, cx);
            }
        }
    }

    /// Save `scenes` and commit the project as it is, before their text is
    /// moved about. `false`, saying so (`not_done`), if one has edits that
    /// can't be saved or the commit fails.
    fn commit_before_rearranging(&mut self, scenes: &[&Slug], not_done: &str, cx: &mut Context<Self>) -> bool {
        for scene in scenes {
            if !self.save_to_delete(&BinderRef::Document((*scene).clone()), cx) {
                let name = self.document_title(scene);
                self.report(format!("{not_done}: “{name}” has edits that can't be saved.").into(), cx);
                return false;
            }
        }
        self.commit_first(not_done, cx)
    }

    /// A title for what is split from the scene `title`: "Arrival 2", or the
    /// next number no scene has.
    pub(super) fn next_title(&self, title: &str) -> String {
        let taken = |title: &str| self.project.documents().any(|(_, scene)| scene.meta().title == title);
        // "Arrival 2" is followed by "Arrival 3" if there is an "Arrival"; a
        // title like "Berlin 1945" just ends with a number.
        let numbered = title.rsplit_once(' ').filter(|(base, n)| n.parse::<u32>().is_ok() && taken(base));
        let base = numbered.map_or(title, |(base, _)| base);
        let mut titles = (2u32..).map(|n| format!("{base} {n}"));
        titles.find(|title| !taken(title)).unwrap_or_else(|| title.to_owned())
    }

    pub(super) fn split_merge_actions(div: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        div.on_action(cx.listener(Self::on_split_document)).on_action(cx.listener(Self::on_merge_with_next))
            .on_action(cx.listener(Self::on_merge_with_previous))
    }
}
