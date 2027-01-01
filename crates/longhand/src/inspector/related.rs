//! Linked notes and research in the document and Codex inspectors.
use super::{Colors, Inspector, InspectorEvent, Section};
use gpui_kit::component::{menu::{ContextMenuExt as _, PopupMenuItem}, v_flex};
use gpui_kit::*;
use longhand_core::related::Relation;

pub(crate) struct Material {
    pub relation: Relation,
    pub path: String,
    pub detail: Option<String>,
}

impl Inspector {
    pub(crate) fn set_related(&mut self, rows: Vec<Material>, cx: &mut Context<Self>) {
        self.related = rows;
        cx.notify();
    }

    pub(super) fn related_material(&mut self, c: Colors, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.related.is_empty() {
            self.disclosure = Default::default();
            return None;
        }
        let count = self.related.len().to_string();
        Some(self.section(Section::RelatedMaterial, Some(count), c, cx, |this, cx| {
            let mut list = v_flex();
            for index in 0..this.related.len() {
                let handle = this.next_stop(cx);
                let Some(row) = this.related.get(index) else { break };
                let (folder, name) = row.path.rsplit_once('/').unwrap_or(("", &row.path));
                let detail = row.detail.as_deref().unwrap_or(folder);
                let open = row.relation.clone();
                let remove = open.clone();
                let weak = cx.entity().downgrade();
                let id = SharedString::from(format!("related-{:?}", row.relation));
                list = list.child(
                    v_flex()
                        .id(id)
                        .track_focus(&handle)
                        .px_1()
                        .py_0p5()
                        .rounded_sm()
                        .border_1()
                        .border_color(transparent_black())
                        .text_sm()
                        .cursor_pointer()
                        .hover(|s| s.bg(c.hover))
                        .focus(|s| s.border_color(c.ring))
                        .tooltip(crate::keys::tip(row.path.clone()))
                        .child(name.to_owned())
                        .children((!detail.is_empty()).then(|| {
                            div().text_xs().text_color(c.muted).child(detail.to_owned())
                        }))
                        .on_click(cx.listener(move |_, _, _, cx| cx.emit(InspectorEvent::OpenRelated(open.clone()))))
                        .context_menu(move |menu, _, _| {
                            let weak = weak.clone();
                            let remove = remove.clone();
                            menu.item(PopupMenuItem::new("Remove link").on_click(move |_, _, cx| {
                                // The inspector may have closed while the menu was open.
                                weak.update(cx, |_, cx| cx.emit(InspectorEvent::RemoveRelated(remove.clone()))).ok();
                            }))
                        }),
                );
            }
            list.into_any_element()
        }))
    }
}
