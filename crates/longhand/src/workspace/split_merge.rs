//! Splitting the open scene at the cursor, and merging a scene with the one
//! after it (`docs/design/editor/split-and-merge.md`). What happens to the
//! files is the project's ([`longhand_core::Project::split_scene`]). Each is
//! a commit of its own, after one of the project as it was.

use gpui_kit::*;
use longhand_core::fields::{Field, Values};
use longhand_core::{Slug, scene::can_split};

use super::Workspace;
use crate::binder::BinderRef;
use crate::picker::{Picker, PickerItem};

actions!(
    workspace,
    [
        /// Put the text after the cursor in a new scene, right after this one.
        SplitScene,
        /// Join the scene and the one after it in its chapter.
        MergeWithNextScene,
    ]
);

/// What splitting needs, as an ending to "It works …".
pub(super) const SPLIT_NEEDS: &str = "in a scene, with text before and after the cursor";
pub(super) const MERGE_NEEDS: &str = "on a scene with another after it in its chapter";

impl Workspace {
    /// The open scene and the cursor in it, if it can be split there.
    pub(super) fn split_place(&self, cx: &App) -> Option<(Slug, usize)> {
        let id = self.open_scene_id()?.clone();
        let editor = self.prose_editor(cx)?;
        let (text, at) = (editor.read(cx).text(cx), editor.read(cx).cursor(cx));
        can_split(&text, at).then_some((id, at))
    }

    /// The scene to merge and the next one in its chapter.
    pub(super) fn merge_pair(&self, cx: &App) -> Option<(Slug, Slug)> {
        let Some(BinderRef::Scene(first)) = self.target(cx) else { return None };
        let section = self.project.structure.section_of(&first)?;
        let second = if section.is_file(self.project.levels()) && section.scenes.len() == 1 {
            let siblings = self.project.structure.direct_children(section.parent.as_ref());
            let ix = self.project.structure.section_index(&section.id)?;
            let pos = siblings.iter().position(|c| *c == ix)?;
            let next_ix = *siblings.get(pos + 1)?;
            let next = self.project.structure.sections.get(next_ix)?;
            let levels = self.project.levels();
            (next.is_file(levels) && !section.prints_heading(levels) && !next.prints_heading(levels)
                && !section.is_manuscript(levels) && !next.is_manuscript(levels))
                .then(|| next.scenes.first().cloned())
                .flatten()?
        } else {
            section.scenes.iter().skip_while(|id| *id != &first).nth(1)?.clone()
        };
        // One whose file is gone has nothing to merge.
        (self.project.scene(&first).is_some() && self.project.scene(&second).is_some()).then_some((first, second))
    }

    fn on_split_scene(&mut self, _: &SplitScene, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, at)) = self.split_place(cx) else {
            return self.report(format!("Split scene here works {SPLIT_NEEDS}.").into(), cx);
        };
        let name = self.scene_title(&id);
        if !self.commit_before_rearranging(&[&id], &format!("“{name}” wasn't split"), cx) {
            return;
        }
        let title = self.next_title(&name);
        self.leave_place(cx);
        let split = self.project.split_scene(&id, at, &title);
        // The editor has the text as it was, which mustn't be saved again.
        self.close_open(cx);
        self.structure_changed(cx);
        match split {
            Ok(new) => {
                self.open_scene(new, true, window, cx);
                self.commit(Some(format!("Split “{name}”: the rest is “{title}”")), cx);
                self.report(format!("The text after the cursor is a new scene, “{title}”.").into(), cx);
            }
            Err(e) => {
                self.open_scene(id, true, window, cx);
                self.report_error(e, cx);
            }
        }
    }

    /// Ask whether to put a scene break between the scenes, then merge them.
    fn on_merge_with_next(&mut self, _: &MergeWithNextScene, window: &mut Window, cx: &mut Context<Self>) {
        let Some((first, second)) = self.merge_pair(cx) else {
            return self.report(format!("Merge with next scene works {MERGE_NEEDS}.").into(), cx);
        };
        let title = format!("Merge “{}” with “{}”", self.scene_title(&first), self.scene_title(&second));
        let items = vec![
            PickerItem::new("With a scene break between them"),
            PickerItem::new("Without a break").detail("the second starts a new paragraph"),
        ];
        let this = cx.entity().downgrade();
        Picker::open(
            title,
            items,
            move |ix, window, cx| {
                let merged = this.update(cx, |ws, cx| ws.merge_scenes(&first, &second, ix == 0, window, cx));
                merged.ok(); // gone with its window
            },
            window,
            cx,
        );
    }

    pub(super) fn merge_scenes(
        &mut self,
        first: &Slug,
        second: &Slug,
        scene_break: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(e) = self.save_both(cx) {
            return self.report(e.into(), cx);
        }
        self.merge_fields(first, second, scene_break, Values::new(), window, cx);
    }

    fn merge_fields(
        &mut self, first: &Slug, second: &Slug, scene_break: bool, mut keep: Values,
        window: &mut Window, cx: &mut Context<Self>,
    ) {
        let conflicts = match self.project.merge_field_conflicts(first, second) {
            Ok(keys) => keys,
            Err(e) => return self.report_error(e, cx),
        };
        if let Some(key) = conflicts.into_iter().find(|k| !keep.contains_key(k)) {
            let leaf = self.project.scene_level(first).map(|l| &l.id);
        let field = self.project.manifest.manuscript.fields.iter().find(|f| f.matches_leaf(leaf) && f.key == key);
            let title = format!("Which “{}” should the merged scene keep?", field.map_or(&key, |f| &f.name));
            let mut choices = Vec::new();
            let mut items = Vec::new();
            for id in [first, second] {
                let Some(value) = self.project.scene(id).and_then(|s| s.meta().custom.get(&key)) else { return };
                let label = field.map_or_else(|| Field::input(value), |f| f.display(&self.project, value));
                items.push(PickerItem::new(label).detail(self.scene_title(id)));
                choices.push(value.clone());
            }
            let (first, second) = (first.clone(), second.clone());
            let this = cx.entity().downgrade();
            Picker::open(title, items, move |ix, window, cx| {
                let Some(value) = choices.get(ix) else { return };
                keep.insert(key, value.clone());
                this.update(cx, |this, cx| {
                    this.merge_fields(&first, &second, scene_break, keep, window, cx);
                }).ok(); // window closed
            }, window, cx);
            return;
        }
        let (name, other) = (self.scene_title(first), self.scene_title(second));
        if !self.commit_before_rearranging(&[first, second], &format!("“{name}” wasn't merged"), cx) {
            return;
        }
        let merged = self.project.merge_scenes_with_fields(first, second, scene_break, &keep);
        // Editors have the text as it was, which mustn't be saved again.
        if self.open_scene_id().is_some_and(|id| id == first || id == second) {
            self.close_open(cx);
        }
        self.beside_dirty = true;
        if self.pane.open.is_none() && self.is_beside(&BinderRef::Scene(first.clone())) {
            // The pane the second scene was in goes.
            self.sync_panes(window, cx);
        } else {
            self.refresh_beside(window, cx);
        }
        let at = match merged {
            Ok(at) => at,
            Err(e) => {
                self.structure_changed(cx);
                self.open_scene(first.clone(), true, window, cx);
                return self.report_error(e, cx);
            }
        };
        let gone = BinderRef::Scene(second.clone());
        self.documents_moved(|item| (item == &gone).then(|| BinderRef::Scene(first.clone())));
        self.structure_changed(cx);
        // On the corkboard and in the outline the writer stays there.
        if !self.manuscript().is_some_and(|doc| doc.has_scenes()) {
            self.open_scene_at(first, at, window, cx);
        }
        self.commit(Some(format!("Merge “{other}” into “{name}”")), cx);
        self.report(format!("“{other}” is part of “{name}” now.").into(), cx);
    }

    /// Save `scenes` and commit the project as it is, before their text is
    /// moved about. `false`, saying so (`not_done`), if one has edits that
    /// can't be saved or the commit fails.
    fn commit_before_rearranging(&mut self, scenes: &[&Slug], not_done: &str, cx: &mut Context<Self>) -> bool {
        for scene in scenes {
            if !self.save_to_delete(&BinderRef::Scene((*scene).clone()), cx) {
                let name = self.scene_title(scene);
                self.report(format!("{not_done}: “{name}” has edits that can't be saved.").into(), cx);
                return false;
            }
        }
        self.commit_first(not_done, cx)
    }

    /// A title for what is split from the scene `title`: "Arrival 2", or the
    /// next number no scene has.
    pub(super) fn next_title(&self, title: &str) -> String {
        let taken = |title: &str| self.project.scenes().any(|(_, scene)| scene.meta().title == title);
        // "Arrival 2" is followed by "Arrival 3" if there is an "Arrival"; a
        // title like "Berlin 1945" just ends with a number.
        let numbered = title.rsplit_once(' ').filter(|(base, n)| n.parse::<u32>().is_ok() && taken(base));
        let base = numbered.map_or(title, |(base, _)| base);
        let mut titles = (2u32..).map(|n| format!("{base} {n}"));
        titles.find(|title| !taken(title)).unwrap_or_else(|| title.to_owned())
    }

    pub(super) fn split_merge_actions(div: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        div.on_action(cx.listener(Self::on_split_scene)).on_action(cx.listener(Self::on_merge_with_next))
    }
}
