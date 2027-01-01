//! Split the open file or preview a combination with a neighbouring file.

use gpui_kit::*;
use longhand_core::Slug;
use super::drafting::DraftPosition;
use longhand_core::project::drafting::Split;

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
pub(super) const SPLIT_NEEDS: &str = "in a document, with text before and after the cursor";
pub(super) const MERGE_NEEDS: &str = "on a file with a neighbouring file in the same folder";

impl Workspace {
    /// The open scene and the cursor in it, if it can be split there.
    pub(in crate::workspace) fn split_place(&self, cx: &App) -> Option<(Slug, usize)> {
        let (id, editor) = self.annotated_document(cx)?;
        let editor = editor.read(cx);
        (editor.draft_position(&editor.selection(cx)) == DraftPosition::Cut && self.project.document(&id).is_some())
            .then(|| (id, editor.cursor(cx)))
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
        self.split_drafting(Split::Peer, window, cx);
    }

    pub(super) fn split_drafting(&mut self, mode: Split, window: &mut Window, cx: &mut Context<Self>) {
        let place = self.split_place(cx).map(|(id, at)| (id, Some(at))).or_else(|| {
            if !matches!(mode, Split::Reveal) { return None; }
            let (id, editor) = self.annotated_document(cx)?;
            let editor = editor.read(cx);
            (editor.draft_position(&editor.selection(cx)) == DraftPosition::End).then_some((id, None))
        });
        let Some((id, at)) = place else {
            return self.report(format!("Split file works {SPLIT_NEEDS}.").into(), cx);
        };
        if matches!(mode, Split::Peer) && !super::drafting::can_split_peer(&self.project, &id) {
            return self.report("Choose Split into… to divide this manuscript into documents.".into(), cx);
        }
        let name = self.document_title(&id);
        let Some(before) = self.draft_checkpoint(cx) else { return };
        let title = self.next_title(&name);
        let result = self.project.split_draft(&id, at, &title, mode);
        let message = if at.is_none() { "Reveal after page turn".to_owned() } else {
            format!("Split “{name}”: the rest is “{title}”")
        };
        let change = super::drafting::DraftChange { before, message, split_at: at };
        self.finish_drafting(id, change, result, window, cx);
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
