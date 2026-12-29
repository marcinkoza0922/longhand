//! File-wide notes stay with the item when its contents or location change.
use super::*;

impl ResearchView {
    pub(super) fn notes_section(&self, cx: &Context<Self>) -> Option<Div> {
        let section = v_flex().gap_2().text_sm();
        let text = match &self.notes {
            Ok(text) => text,
            Err(error) => return Some(section.child(error.clone())),
        };
        // Pictures and recordings put the edit button beside the filename.
        if self.compact_header() {
            return (!text.is_empty()).then(|| section.child(text.clone()));
        }
        let section = section.child(
            h_flex()
                .gap_2()
                .child(div().font_semibold().child("Notes"))
                .child(self.notes_button(text, cx)),
        );
        Some(section.when(!text.is_empty(), |section| {
            section.child(div().child(text.clone()))
        }))
    }

    pub(super) fn notes_button(&self, text: &str, cx: &Context<Self>) -> Button {
        Button::new("edit-file-notes")
            .debug_selector(|| "edit-file-notes".into())
            .small()
            .label(if text.is_empty() { "Add notes…" } else { "Edit notes…" })
            .on_click(cx.listener(|view, _, window, cx| view.edit_notes(window, cx)))
    }

    fn edit_notes(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(previous) = self.notes.clone() else {
            return;
        };
        let view = cx.entity().downgrade();
        let path = self.path.clone();
        let original = self.identity;
        self.workspace.update(cx, |ws, cx| {
            let upgrade = ws.project.manifest.format < longhand_core::manifest::ITEM_LINKS_FORMAT;
            let (label, button) = if upgrade {
                ("Notes\nSaving upgrades the project to format 14. Future snapshots and pushes omit reference files. Back up other checkouts first.", "Upgrade and save")
            } else {
                ("Notes", "Save")
            };
            ws.prompt_text("File notes", label.to_owned(), previous.clone(), button,
                move |ws, text, _, cx| {
                    let view = view.upgrade().ok_or("Reopen the file before editing.")?;
                    if original.is_none() {
                        ws.before_rename(cx).and_then(|()| ws.project.enable_item_links())
                            .map_err(|e| e.to_string())?;
                    }
                    let index = Index::read(ws.root()).map_err(|e| e.to_string())?;
                    let id = ItemPath::parse(&path).and_then(|p| index.find(&p))
                        .filter(|id| original.is_none_or(|old| old == *id))
                        .ok_or("Reopen the file before editing.")?;
                    index.save_file_notes(ws.root(), id, &previous, &text)
                        .map_err(|e| e.to_string())?;
                    view.update(cx, |view, cx| {
                        view.identity = Some(id);
                        view.notes = Ok(text);
                        cx.notify();
                    });
                    ws.commit(Some(format!("Updated notes for {path}")), cx);
                    Ok(())
                }, window, cx);
        }).ok();
    }
}
