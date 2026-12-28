//! Shared destination picker for pages, files and folders.

use super::*;
use longhand_core::items::Section;

impl Workspace {
    pub(super) fn pick_item_destination(&mut self, moving: NotePath, window: &mut Window, cx: &mut Context<Self>) {
        let mut places = Vec::new();
        let mut items = Vec::new();
        for section in [Section::Notes, Section::Research] {
            let label = match section {
                Section::Notes => "Notes",
                Section::Research => "Research",
            };
            if moving.parent().is_some() || moving.section() != section {
                items.push(PickerItem::new(label).detail(if section == Section::Notes {
                    "In no folder"
                } else {
                    "Research root"
                }));
                places.push((section, None));
            }
            for folder in self.project.page_folders().filter(|p| p.section() == section) {
                if *folder == moving || folder.is_in(&moving) || moving.parent().as_ref() == Some(folder) {
                    continue;
                }
                items.push(PickerItem::new(folder.file_name().to_owned()).detail(format!("{label} / {folder}")));
                places.push((section, Some(folder.clone())));
            }
        }
        let workspace = cx.entity().downgrade();
        Picker::open_or_create(
            format!("Move “{}” to…", moving.file_name()),
            items,
            "New folder",
            move |picked, _, cx| {
                workspace
                    .update(cx, |ws, cx| {
                        let place = match picked {
                            Picked::Item(ix) => places.get(ix).cloned(),
                            Picked::New(name) => {
                                let folder = match moving.section() {
                                    Section::Notes => ws.project.create_note_folder(None, &name),
                                    Section::Research => ws.project.create_research_folder(None, &name),
                                };
                                match folder {
                                    Ok(folder) => Some((moving.section(), Some(folder))),
                                    Err(error) => return ws.report_error(error, cx),
                                }
                            }
                        };
                        if let Some((section, folder)) = place {
                            ws.move_to_item_folder(&moving, folder.as_ref(), section, cx);
                        }
                    })
                    .ok(); // Window closed.
            },
            window,
            cx,
        );
    }

    pub(in crate::workspace) fn move_to_item_folder(
        &mut self,
        moving: &NotePath,
        folder: Option<&NotePath>,
        section: Section,
        cx: &mut Context<Self>,
    ) {
        if let Err(error) = self.before_rename(cx) {
            return self.report_error(error, cx);
        }
        match self.project.move_item(moving, folder, section) {
            Ok(new) => {
                self.note_moved(moving, &new, cx);
                self.record_note_move(moving, &new, cx);
                self.commit_move(&moving.to_project(), &new.to_project(), cx);
                if section == Section::Notes && moving.section() == Section::Research {
                    self.report_info(
                        "Pages moved into Notes are available to agent search.".into(),
                        Some(new.to_project().into()),
                        cx,
                    );
                }
            }
            Err(error) => self.report_error(error, cx),
        }
    }
}
