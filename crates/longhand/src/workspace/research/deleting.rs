//! Check the complete folder again after saving, before removing reference bytes.

use super::*;
use crate::binder::BinderRef;
use longhand_core::items::records::{Index, Storage};
use longhand_core::note::NotePath;
use longhand_core::related::Relation;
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
    attachments: Vec<(uuid::Uuid, uuid::Uuid, NotePath)>,
    related: Vec<Relation>,
}

impl Workspace {
    fn removal(&self, item: &NotePath) -> Result<Removal> {
        let index = Index::read(self.root())?;
        index.check()?;
        let inside = |p: &NotePath| p == item || p.is_in(item);
        let mut plan = Removal {
            files: self.project.files_at_note(item)?,
            related: self.relations_at(item, &index)?,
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
            let previous = plan.attachments.len();
            for &owner in index.uses(id) {
                if let Some(page) = index.record(owner).and_then(|r| r.path.note_path())
                    && !inside(&page)
                {
                    plan.attachments.push((id, owner, page));
                }
            }
            // Surviving attachments keep the missing record and all its text.
            if previous == plan.attachments.len() {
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
        let action = if link { "Remove link" } else if is_folder { "Delete folder" } else { "Delete file" };
        let title = format!("{action} “{}”?", item.file_name());
        let description = self.removal_warning(&path, is_folder, &plan);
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

    fn removal_warning(&self, path: &str, is_folder: bool, plan: &Removal) -> String {
        let mut description = if is_folder {
            format!("This deletes the folder and its contents ({} including hidden files).", count(plan.files.len(), "file"))
        } else {
            path.to_owned()
        };
        if plan.visual_details > 0 {
            description.push_str(&format!(
                "\nThis also removes {}. Recover saved details through History.",
                count(plan.visual_details, "image or PDF detail")
            ));
        }
        if plan.observations + plan.transcripts > 0 {
            let text = match (plan.observations, plan.transcripts) {
                (n, 0) => count(n, "observation"),
                (0, n) => count(n, "transcript"),
                (a, b) => format!("{} and {}", count(a, "observation"), count(b, "transcript")),
            };
            description.push_str(&format!("\nThis also removes {text}. Recover saved text through History."));
        }
        if !is_folder && !plan.local.is_empty() {
            description.push_str("\nHistory cannot recover this file.");
        } else if !plan.local.is_empty() {
            description.push_str(&format!(
                "\nHistory cannot recover the following {}.\n{}",
                count(plan.local.len(), "file"),
                plan.local.join("\n")
            ));
        }
        match plan.links.len() {
            0 => {}
            1 => description.push_str("\nRemoving the link leaves the original file in place."),
            n => description.push_str(&format!("\nRemoving {n} links leaves the original files in place.")),
        }
        match plan.attachments.as_slice() {
            [] => {}
            [(_, _, page)] => description.push_str(&format!("\n1 attachment on “{}” will show a missing file.", page.name())),
            many => description.push_str(&format!("\n{} attachments on other pages will show missing files.", many.len())),
        }
        description.push_str(&self.related_warning(&plan.related));
        description
    }

    fn remove_reference(&mut self, item: &NotePath, plan: &Removal, cx: &mut Context<Self>) {
        let result = self.before_rename(cx).and_then(|()| {
            if self.removal(item)? != *plan {
                return Err(Error::Invalid(
                    "The item, its attachments or its related links changed. Review the deletion again.".into(),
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

fn count(n: usize, noun: &str) -> String {
    if n == 1 { format!("1 {noun}") } else { format!("{n} {noun}s") }
}

#[cfg(test)]
mod tests {
    use super::{Index, NotePath, research};
    use gpui::TestAppContext;

    #[gpui::test]
    fn removal_names_surviving_uses_and_rechecks_the_related_items(cx: &mut TestAppContext) {
        use longhand_core::{Slug, items::ItemPath, related::{Kind, Relations}};

        let (_dir, root, ws, cx) = crate::workspace::tests::setup_with_root(cx);
        let folder = NotePath::page_path("research/Sounds").unwrap();
        let file = "research/Sounds/Bells.mp3";
        std::fs::create_dir(root.join(folder.to_project())).unwrap();
        std::fs::write(root.join(file), "recording").unwrap();
        let path = ItemPath::parse(file).unwrap();
        let item = path.note_path().unwrap();
        ws.update_in(cx, |ws, window, cx| {
            ws.project.enable_item_links().unwrap();
            ws.refresh_from_disk(window, cx);
            let page = ws.project.create_note(None, "Ideas", None).unwrap();
            ws.project.attach_files(&page, std::slice::from_ref(&path)).unwrap();
            let character = Slug::new("character").unwrap();
            let mara = ws.project.create_entity(&character, "Mara Voss").unwrap();
            let scene = Slug::new("untitled-scene").unwrap();
            ws.project.relate(Kind::Scene, scene, &path, None).unwrap();
            let before = ws.removal(&item).unwrap();
            ws.project.relate(Kind::Entry, mara, &path, None).unwrap();
            ws.remove_reference(&item, &before, cx);
            assert!(root.join(file).is_file(), "a new link needs a fresh confirmation");

            let plan = ws.removal(&item).unwrap();
            let message = ws.removal_warning(file, false, &plan);
            assert!(message.contains("History cannot recover this file."), "{message}");
            assert!(message.contains("1 attachment on “Ideas”"), "{message}");
            assert!(message.contains("2 related links") && message.contains("Mara Voss"), "{message}");
            let folder_plan = ws.removal(&folder).unwrap();
            assert_eq!(folder_plan.related, plan.related);
            assert_eq!(folder_plan.attachments, plan.attachments);

            // Even a change that preserves the total must invalidate the prompt.
            let data = Relations::read(&root).unwrap();
            let removed = data.rows()[1].clone();
            data.remove(&root, &removed).unwrap();
            let tobin = ws.project.create_entity(&character, "Tobin").unwrap();
            ws.project.relate(Kind::Entry, tobin, &path, None).unwrap();
            ws.remove_reference(&folder, &folder_plan, cx);
            assert!(root.join(file).is_file());
        });
    }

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
