//! Creating Codex subtypes from the command palette or Schemas page.

use gpui_kit::*;
use longhand_core::Slug;

use super::{NewEntityType, Workspace};
use crate::picker::{Picker, PickerItem};

impl Workspace {
    pub(in crate::workspace) fn on_new_entity_type(&mut self, _: &NewEntityType, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_parent_for_subtype(window, cx);
    }

    fn pick_parent_for_subtype(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut types: Vec<(Slug, String, String)> = self
            .project
            .entity_types()
            .map(|(id, ty)| {
                let detail = if ty.parent.is_some() {
                    format!("Subtype · {id}")
                } else {
                    format!("Built-in · {id}")
                };
                (id.clone(), ty.name.clone(), detail)
            })
            .collect();
        types.sort_by_cached_key(|(_, name, _)| name.to_lowercase());
        let rows = types
            .iter()
            .map(|(_, name, detail)| PickerItem::new(name.clone()).detail(detail.clone()))
            .collect();
        let ids: Vec<Slug> = types.into_iter().map(|(id, _, _)| id).collect();
        let this = cx.entity().downgrade();
        Picker::open(
            "Parent type for new subtype…",
            rows,
            move |ix, window, cx| {
                let Some(parent) = ids.get(ix).cloned() else { return };
                this.update(cx, |this, cx| this.new_schema_subtype(Some(parent), window, cx)).ok();
            },
            window,
            cx,
        );
    }

    pub(in crate::workspace) fn new_schema_subtype(
        &mut self,
        parent: Option<Slug>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (title, detail) = match parent.as_ref().and_then(|p| self.project.entity_type(p)) {
            Some(parent_ty) => (
                format!("New subtype of {}", parent_ty.name),
                "Name, singular (inherits parent fields by default)".to_owned(),
            ),
            None => (
                "New type".to_owned(),
                "Name, singular (for example “Ship” or “Spell”)".to_owned(),
            ),
        };
        self.prompt(
            title,
            detail,
            String::new(),
            "Create",
            move |this, name, window, cx| {
                let parent_id = parent.clone().unwrap_or_else(|| Slug::new("concept").expect("valid built-in slug"));
                let id = match this.project.create_entity_subtype(&parent_id, name.trim()) {
                    Ok(id) => id,
                    Err(e) => {
                        let msg = e.to_string();
                        if let Some(settings) = &this.novel_settings {
                            let fields = settings.fields.clone();
                            let err = msg.clone();
                            cx.defer(move |cx| {
                                fields.update(cx, |page, cx| page.set_error(Some(err), cx));
                            });
                        }
                        return Err(msg);
                    }
                };
                this.codex_changed(cx);
                this.schedule_commit(cx);
                let ws = cx.entity().downgrade();
                window.defer(cx, move |w, cx| {
                    ws.update(cx, |ws, cx| ws.open_entity_type(id, false, w, cx)).ok(); // closed with the window
                });
                Ok(())
            },
            window,
            cx,
        );
    }
}
