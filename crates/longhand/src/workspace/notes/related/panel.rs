//! The inspector and the keyboard list always resolve the same connections.
use super::*;
use gpui_kit::component::{
    Sizable as _,
    button::{Button, ButtonVariants as _},
    v_flex,
};

impl Workspace {
    pub(in crate::workspace) fn related_material(
        &self,
        subject: &crate::inspector::Subject,
    ) -> Vec<crate::inspector::related::Material> {
        use crate::inspector::{Subject, related::Material};
        let target = match subject {
            Subject::Document(info) => BinderRef::Document(info.meta.id.clone()),
            Subject::Entity(info) => BinderRef::Entity(info.id.clone()),
            Subject::None | Subject::Section(_) | Subject::Record(_) | Subject::Issue(_) => return Vec::new(),
        };
        self.rows_for(&target).map(|row| Material {
            relation: row.relation.clone(),
            path: row.label.clone(),
            detail: row.detail.clone(),
        }).collect()
    }

    fn rows_for(&self, target: &BinderRef) -> impl Iterator<Item = &Row> + use<'_> {
        self.related.by_document.get(&target.id()).into_iter().flatten()
            .filter_map(|i| self.related.rows.get(*i))
    }

    fn related_rows(&self) -> impl Iterator<Item = &Row> + use<'_> {
        self.inspected().into_iter().flat_map(|target| self.rows_for(&target))
    }
    pub(in crate::workspace) fn has_related(&self) -> bool {
        self.related_rows().next().is_some()
    }
    pub(in crate::workspace) fn inspector_with_related(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let attachments = self.attachments_panel(cx);
        let count = self.related_rows().count();
        if count == 0 || self.inspected().as_ref().and_then(owner).is_some() {
            return attachments.unwrap_or_else(|| self.inspector.clone().into_any_element());
        }
        let file_only = attachments.is_none() && self.inspected().as_ref().and_then(file).is_some();
        let collapsed = self.related.collapsed;
        let arrow = if collapsed { "▸" } else { "▾" };
        let mut group = v_flex().flex_none().p_2().gap_1().child(
            Button::new("related-heading")
                .debug_selector(|| "related-heading".into())
                .small()
                .ghost()
                .label(format!("{arrow} Related ({count})"))
                .on_click(cx.listener(|ws, _, _, cx| {
                    ws.related.collapsed = !ws.related.collapsed;
                    cx.notify()
                })),
        );
        if !collapsed {
            for row in self.related_rows().take(4) {
                let label = row.label(self, false);
                let row = row.clone();
                group = group.child(
                    Button::new(SharedString::from(format!("relation-{:?}", row.relation)))
                        .xsmall()
                        .ghost()
                        .label(label.clone())
                        .tooltip(label)
                        .on_click(
                            cx.listener(move |ws, _, w, cx| ws.open_related(&row.relation, false, w, cx)),
                        ),
                );
            }
            group = group.child(
                Button::new("all-related")
                    .xsmall()
                    .ghost()
                    .label("Related notes or research…")
                    .on_click(
                        cx.listener(|ws, _, w, cx| ws.on_related_items(&RelatedItems, w, cx)),
                    ),
            );
        }
        if file_only {
            return v_flex()
                .size_full()
                .child(crate::inspector::item_header(cx))
                .child(group)
                .into_any_element();
        }
        let base = attachments.unwrap_or_else(|| self.inspector.clone().into_any_element());
        v_flex()
            .size_full()
            .child(div().flex_1().min_h_0().child(base))
            .child(group)
            .into_any_element()
    }
    pub(in crate::workspace::notes) fn on_related_items(
        &mut self,
        _: &RelatedItems,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reload_related(cx);
        if let Some(error) = self.related.error.clone() {
            return self.report(error.into(), cx);
        }
        let forward = self.inspected().as_ref().and_then(owner).is_some();
        let mut options = vec![];
        for row in self.related_rows() {
            let label = row.label(self, forward);
            options.push((
                PickerItem::new(label.clone()).detail(self.split_label()),
                (row.clone(), false),
            ));
            options.push((
                PickerItem::new(format!("Remove link · {label}")).detail("Keep both items"),
                (row.clone(), true),
            ));
        }
        if options.is_empty() {
            return self.on_relate(&Relate, w, cx);
        }
        choose(
            "Related items",
            options,
            w,
            cx,
            move |ws, (row, remove), w, cx| {
                if !remove {
                    return ws.open_related(&row.relation, forward, w, cx);
                }
                ws.remove_related(&row.relation, cx);
            },
        );
    }
    pub(in crate::workspace) fn remove_related(&mut self, link: &Relation, cx: &mut Context<Self>) {
        if !self.prepare_related(cx) {
            return;
        }
        match Relations::read(self.root()).and_then(|data| data.remove(self.root(), link)) {
            Ok(()) => {
                self.reload_related(cx);
                self.schedule_commit(cx);
                self.report("Link removed.".into(), cx)
            }
            Err(e) => self.report_error(e, cx),
        }
    }

    pub(in crate::workspace) fn open_material(&mut self, link: &Relation, w: &mut Window, cx: &mut Context<Self>) {
        self.open_related(link, true, w, cx);
    }

    fn open_related(&mut self, link: &Relation, forward: bool, w: &mut Window, cx: &mut Context<Self>) {
        self.reload_related(cx);
        let Some(current) = self
            .related
            .rows
            .iter()
            .find(|r| &r.relation == link)
        else {
            return self.report(
                "This link changed. Open Related notes or research… again.".into(),
                cx,
            );
        };
        let target = if forward {
            current.file.clone()
        } else {
            Some(current.owner())
        };
        let Some(target) = target.filter(|t| {
            if let BinderRef::Research(p) = t {
                self.project.reference_files().any(|f| f == p)
            } else {
                self.title_of(t).is_some()
            }
        }) else {
            return self.report(
                "Missing item. Restore it or remove the link in Related notes or research…".into(),
                cx,
            );
        };
        if let Err(e) = self.save_both(cx) {
            return self.report(e.into(), cx);
        }
        if !forward
            && self
                .beside
                .as_deref()
                .and_then(|p| endpoint(p, cx))
                .is_some_and(|(other, _)| other == target)
        {
            self.switch_pane(w, cx);
            self.focus_open(w, cx);
            return;
        }
        self.open_to_side(target.clone(), w, cx);
        if forward
            && self.is_open(&target)
            && let Some(id) = link.detail
            && let Some(Doc::Research(view)) = self.pane.open.as_ref().map(|o| &o.doc)
            && !view.update(cx, |v, cx| v.show_related(link.item, id, cx))
        {
            self.report(
                "The saved detail is missing. Choose Link Note or Research… to add a replacement.".into(),
                cx,
            )
        }
    }
}
