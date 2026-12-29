//! Check the complete folder again after saving, before removing reference bytes.

use super::*;
use crate::binder::BinderRef;
use longhand_core::items::records::{Index, Storage};
use longhand_core::note::NotePath;
use longhand_core::{Error, Result};

#[derive(Default, PartialEq)]
struct Removal {
    checkpoints: Vec<(uuid::Uuid, Option<String>)>,
    observations: usize,
    visual_details: usize,
    transcripts: usize,
    files: Vec<String>,
    local: Vec<String>,
    links: Vec<String>,
    uses: usize,
}

impl Workspace {
    fn removal(&self, item: &NotePath) -> Result<Removal> {
        let index = Index::read(self.root())?;
        index.check()?;
        let inside = |p: &NotePath| p == item || p.is_in(item);
        let mut plan = Removal {
            files: self.project.files_at_note(item)?,
            ..Removal::default()
        };
        for (id, record) in index.iter() {
            if record.missing || !record.path.note_path().as_ref().is_some_and(inside) {
                continue;
            }
            match record.storage {
                Some(Storage::Linked) => plan.links.push(record.path.project_path()),
                Some(Storage::Local) => plan.local.push(record.path.project_path()),
                None => continue,
            }
            let uses = index
                .uses(id)
                .iter()
                .filter(|owner| {
                    index
                        .record(**owner)
                        .and_then(|r| r.path.note_path())
                        .as_ref()
                        .is_some_and(|p| !inside(p))
                })
                .count();
            plan.uses += uses;
            // Surviving attachments keep the missing record and all its text.
            if uses == 0 {
                let album = research::visual::Album::read(&index, id)?;
                let marks = research::media::Marks::read(&index, id)?;
                let editions = research::media::transcript::editions(self.root(), id)?;
                plan.visual_details += album.details.len();
                plan.observations += marks.observations.len();
                plan.transcripts += editions.len();
                if !album.details.is_empty() || album.origin.is_some()
                    || !marks.observations.is_empty() || !editions.is_empty()
                {
                    plan.checkpoints.push((id, None));
                    plan.checkpoints
                        .extend(editions.into_iter().map(|hash| (id, Some(hash))));
                }
            }
        }
        let vcs = self
            .vcs
            .as_ref()
            .ok_or_else(|| Error::Invalid("History is unavailable.".into()))?;
        let vcs = vcs.lock().unwrap_or_else(|e| e.into_inner());
        let mut omitted = vcs.left_out(&plan.files, self.versioning())?;
        omitted.retain(|path| !plan.local.contains(path));
        if !omitted.is_empty() {
            return Err(Error::Invalid(format!(
                "Move these files out first. History cannot recover them.\n{}",
                omitted.join("\n")
            )));
        }
        Ok(plan)
    }

    pub(in crate::workspace) fn ask_to_remove_research(
        &mut self,
        path: String,
        is_folder: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = NotePath::page_path(&path) else {
            return;
        };
        let plan = match self.removal(&item) {
            Ok(plan) => plan,
            Err(error) => return self.report_error(error, cx),
        };
        let link = !is_folder && !plan.links.is_empty();
        let action = if link { "Remove link" } else { "Delete" };
        let title = format!("{action} “{}”?", item.file_name());
        let mut description = if is_folder {
            format!(
                "Delete this folder and its {} files, including hidden files.",
                plan.files.len()
            )
        } else {
            path.clone()
        };
        if plan.visual_details > 0 {
            description.push_str(&format!(
                "\nThis also removes {} saved image or PDF details. Recover them through History.",
                plan.visual_details
            ));
        }
        if plan.observations + plan.transcripts > 0 {
            description.push_str(&format!(
                "\nAffected observations: {}. Transcripts: {}. Recover saved text through History.",
                plan.observations, plan.transcripts
            ));
        }
        if !plan.local.is_empty() {
            description.push_str(&format!(
                "\nHistory cannot recover these {} files.\n{}",
                plan.local.len(),
                plan.local.join("\n")
            ));
        }
        if !plan.links.is_empty() {
            description.push_str(&format!(
                "\nRemove {} links and keep their originals.",
                plan.links.len()
            ));
        }
        if plan.uses > 0 {
            description.push_str(&format!(
                "\n{} attachments will show missing files on surviving pages.",
                plan.uses
            ));
        }
        let this = cx.entity().downgrade();
        let plan = std::rc::Rc::new(plan);
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (this, item, plan) = (this.clone(), item.clone(), plan.clone());
            alert
                .confirm()
                .title(title.clone())
                .description(description.clone())
                .ok_text(action)
                .ok_variant(component::button::ButtonVariant::Danger)
                .on_ok(move |_, window, cx| {
                    window.close_dialog(cx);
                    this.update(cx, |ws, cx| ws.remove_reference(&item, &plan, cx))
                        .ok();
                    false
                })
        });
    }

    fn remove_reference(&mut self, item: &NotePath, plan: &Removal, cx: &mut Context<Self>) {
        let result = self.before_rename(cx).and_then(|()| {
            if self.removal(item)? != *plan {
                return Err(Error::Invalid(
                    "The folder or its attachments changed. Review the deletion again.".into(),
                ));
            }
            for (id, edition) in &plan.checkpoints {
                research::media::require_checkpoint(self.root(), *id, edition.as_deref())?;
            }
            self.project.delete_note(item)
        });
        if let Err(error) = result {
            return self.report_error(error, cx);
        }
        let close = |ws: &mut Self, cx: &mut Context<Self>| {
            let path = match ws.pane.target() {
                Some(BinderRef::Note(p)) => Some(p.clone()),
                Some(BinderRef::Research(p)) => NotePath::page_path(p),
                _ => None,
            };
            if path.is_some_and(|p| p == *item || p.is_in(item)) {
                ws.close_open(cx);
            }
        };
        close(self, cx);
        self.in_other_pane(cx, close);
        self.refresh_binder(cx);
        self.commit(Some(format!("Removed {}", item.to_project())), cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{Index, NotePath, research};
    use gpui::TestAppContext;

    #[gpui::test]
    fn ignored_visual_details_block_folder_deletion(cx: &mut TestAppContext) {
        use longhand_core::items::ItemPath;
        use research::visual::{Album, Camera, Detail, Kind, Spot};
        let (_dir, root, ws, cx) = crate::workspace::tests::setup_with_root(cx);
        let item = NotePath::page_path("notes/Charts").unwrap();
        let path = "notes/Charts/map.pdf";
        std::fs::create_dir(root.join(item.to_project())).unwrap();
        std::fs::write(root.join(path), "map").unwrap();
        ws.update_in(cx, |ws, window, cx| {
            ws.project.enable_item_links().unwrap();
            ws.refresh_from_disk(window, cx);
            let index = Index::read(&root).unwrap();
            let id = index.find(&ItemPath::parse(path).unwrap()).unwrap();
            let point = Spot { x: 0.5, y: 0.5 };
            let album = Album {
                origin: None,
                details: vec![Detail {
                    id: uuid::Uuid::new_v4(),
                    digest: "a".repeat(64),
                    kind: Kind::Pin,
                    page: Some(1),
                    start: point,
                    end: point,
                    text: "Ford".into(),
                    camera: Camera::default(),
                }],
            };
            album.save(&root, id, &Album::default()).unwrap();
            std::fs::write(root.join(".gitignore"), "/item-links/\n").unwrap();
            let plan = ws.removal(&item).unwrap();
            assert_eq!(plan.visual_details, 1);
            ws.remove_reference(&item, &plan, cx);
            assert!(root.join(path).exists());
            assert_eq!(Album::read(&Index::read(&root).unwrap(), id).unwrap(), album);
        });
    }
    #[gpui::test]
    fn ignored_transcript_blocks_recording_deletion(cx: &mut TestAppContext) {
        use longhand_core::items::ItemPath;
        use research::media::transcript::{self, Transcript};

        let (_dir, root, ws, cx) = crate::workspace::tests::setup_with_root(cx);
        let path = "research/interview.wav";
        let item = NotePath::page_path(path).unwrap();
        std::fs::write(root.join(path), "recording").unwrap();
        ws.update_in(cx, |ws, window, cx| {
            ws.project.enable_transcripts().unwrap();
            ws.refresh_from_disk(window, cx);
            let index = Index::read(&root).unwrap();
            let id = index.find(&ItemPath::parse(path).unwrap()).unwrap();
            let hash = "a".repeat(64);
            let text = "00:00:00,000 --> 00:00:01,000\nOnly copy";
            let t = Transcript::parse(text, false, "Interview", &hash, 1000).unwrap();
            std::fs::write(root.join(".gitignore"), "/transcripts/\n").unwrap();
            transcript::change(&root, id, &hash, None, Some(&t)).unwrap();
            let plan = ws.removal(&item).unwrap();
            ws.remove_reference(&item, &plan, cx);
            assert!(root.join(path).exists());
            assert_eq!(
                transcript::read(&root, id, &hash)
                    .unwrap()
                    .unwrap()
                    .transcript,
                t
            );

            std::fs::write(root.join(".gitignore"), "").unwrap();
            ws.remove_reference(&item, &plan, cx);
            assert!(!root.join(path).exists());
            assert!(transcript::read(&root, id, &hash).unwrap().is_none());
        });
    }
}
