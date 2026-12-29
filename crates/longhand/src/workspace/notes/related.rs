//! Both ends of a private relation share the picker and inspector rows.
use super::*;
use crate::workspace::pane::Pane;
use longhand_core::{
    items::{ItemPath, records::Index},
    related::{self, Kind, Relation, Relations},
};
use std::path::Path;
use uuid::Uuid;
mod panel;

#[derive(Default)]
pub(in crate::workspace) struct Cache {
    rows: Vec<Row>,
    by_document: std::collections::HashMap<SharedString, Vec<usize>>,
    error: Option<String>,
    collapsed: bool,
}
#[derive(Clone)]
struct Row {
    relation: Relation,
    file: Option<BinderRef>,
    label: String,
    detail: Option<String>,
}
impl Cache {
    pub(in crate::workspace) fn load(root: &Path) -> Self {
        Self::read(root).unwrap_or_else(|e| Self {
            error: Some(e.to_string()),
            ..Default::default()
        })
    }
    fn read(root: &Path) -> longhand_core::Result<Self> {
        let data = Relations::read(root)?;
        let mut cache = Self::default();
        if data.rows().is_empty() {
            return Ok(cache);
        }
        let index = Index::read(root)?;
        index.check()?;
        let mut labels = std::collections::HashMap::new();
        for r in data.rows() {
            let rec = index.record(r.item).filter(|v| !v.missing);
            let file = rec.and_then(|v| {
                if v.storage.is_some() {
                    Some(BinderRef::Research(v.path.project_path()))
                } else {
                    v.path.note_path().map(BinderRef::Note)
                }
            });
            let label = rec.map_or_else(
                || format!("Missing item · {}", r.item),
                |v| v.path.project_path(),
            );
            let detail = r.detail.map(|id| {
                let items = labels
                    .entry(r.item)
                    .or_insert_with(|| related::details(&index, r.item).unwrap_or_default());
                items.iter().find(|(k, _)| *k == id).map_or_else(
                    || format!("Missing detail · {id}"),
                    |(_, text)| text.chars().take(120).collect(),
                )
            });
            let row = Row {
                relation: r.clone(),
                file,
                label,
                detail,
            };
            let position = cache.rows.len();
            for key in [Some(row.owner()), row.file.clone()].into_iter().flatten() {
                cache
                    .by_document
                    .entry(key.id())
                    .or_default()
                    .push(position);
            }
            cache.rows.push(row);
        }
        Ok(cache)
    }
}
impl Row {
    fn owner(&self) -> BinderRef {
        let id = self.relation.owner.clone();
        match self.relation.kind {
            Kind::Scene => BinderRef::Scene(id),
            Kind::Entry => BinderRef::Entity(id),
        }
    }
    fn label(&self, ws: &Workspace, forward: bool) -> String {
        let mut name = if forward {
            self.label.clone()
        } else {
            ws.title_of(&self.owner()).map_or_else(
                || format!("Missing · {}", self.relation.owner),
                |t| format!("{t} · {}", self.relation.owner),
            )
        };
        if let Some(detail) = &self.detail {
            name.push_str(" · ");
            name.push_str(detail)
        }
        name.replace('\n', " ")
    }
}

type Owner = (Kind, Slug);
fn owner(target: &BinderRef) -> Option<Owner> {
    if let BinderRef::Scene(id) = target {
        Some((Kind::Scene, id.clone()))
    } else if let BinderRef::Entity(id) = target {
        Some((Kind::Entry, id.clone()))
    } else {
        None
    }
}
fn file(target: &BinderRef) -> Option<ItemPath> {
    if let BinderRef::Note(p) = target {
        ItemPath::from_note(p)
    } else if let BinderRef::Research(path) = target {
        ItemPath::parse(path)
    } else {
        None
    }
}
fn endpoint(pane: &Pane, cx: &App) -> Option<(BinderRef, Option<Uuid>)> {
    let open = pane.open.as_ref()?;
    if let Doc::Manuscript(doc) = &open.doc {
        return Some((doc.selected(cx)?, None));
    }
    let detail = if let Doc::Research(view) = &open.doc {
        view.read(cx).related_selection()
    } else {
        None
    };
    Some((open.target.clone(), detail))
}

fn choose<T: 'static>(
    title: &str,
    options: Vec<(PickerItem, T)>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
    pick: impl FnOnce(&mut Workspace, T, &mut Window, &mut Context<Workspace>) + 'static,
) {
    let (items, values): (Vec<_>, Vec<_>) = options.into_iter().unzip();
    let ws = cx.entity().downgrade();
    Picker::open(
        title,
        items,
        move |i, w, cx| {
            if let Some(value) = values.into_iter().nth(i) {
                ws.update(cx, |ws, cx| pick(ws, value, w, cx)).ok(); // Workspace closed.
            }
        },
        window,
        cx,
    );
}

impl Workspace {
    pub(in crate::workspace) fn reload_related(&mut self, cx: &mut Context<Self>) {
        let mut cache = Cache::load(self.root());
        cache.collapsed = self.related.collapsed;
        self.related = cache;
        cx.notify();
    }
    pub(super) fn on_relate_beside(
        &mut self,
        _: &RelateBeside,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pair =
            endpoint(&self.pane, cx).zip(self.beside.as_deref().and_then(|p| endpoint(p, cx)));
        if let Some((a, b)) = pair {
            for ((from, _), (to, detail)) in [(&a, &b), (&b, &a)] {
                if let Some((source, path)) = owner(from).zip(file(to)) {
                    return self.add_related(source, path, *detail, w, cx);
                }
            }
        }
        self.report(
            "Open a scene or Codex entry beside a page or file.".into(),
            cx,
        );
    }
    pub(super) fn on_relate(&mut self, _: &Relate, w: &mut Window, cx: &mut Context<Self>) {
        let Some((target, _)) = endpoint(&self.pane, cx) else {
            return;
        };
        if let Some(source) = owner(&target) {
            let options: Vec<_> = self
                .project
                .pages()
                .filter_map(|(p, _)| ItemPath::from_note(p))
                .chain(
                    self.project
                        .reference_files()
                        .filter_map(|p| ItemPath::parse(p)),
                )
                .map(|p| (PickerItem::new(p.project_path()), p))
                .collect();
            if options.is_empty() {
                return self.report("Add a page or file to Notes or Research first.".into(), cx);
            }
            choose(
                "Relate to a page or file",
                options,
                w,
                cx,
                move |ws, path, w, cx| ws.choose_scope(Some(source), path, w, cx),
            );
        } else if let Some(path) = file(&target) {
            self.choose_scope(None, path, w, cx);
        } else {
            self.report("Open a scene, Codex entry, page or file first.".into(), cx)
        }
    }
    fn choose_scope(
        &mut self,
        source: Option<Owner>,
        path: ItemPath,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let details = Index::read(self.root()).and_then(|index| {
            let Some(id) = index
                .find(&path)
                .filter(|id| index.record(*id).is_some_and(|r| r.storage.is_some()))
            else {
                return Ok(vec![]);
            };
            related::details(&index, id)
        });
        let details = match details {
            Ok(d) => d,
            Err(e) => return self.report(e.to_string().into(), cx),
        };
        let next = move |ws: &mut Self, detail, w: &mut Window, cx: &mut Context<Self>| {
            if let Some(source) = source {
                ws.add_related(source, path, detail, w, cx)
            } else {
                ws.choose_owner(path, detail, w, cx)
            }
        };
        if details.is_empty() {
            return next(self, None, w, cx);
        }
        let mut options = vec![(PickerItem::new("Whole item"), None)];
        options.extend(
            details
                .into_iter()
                .map(|(id, text)| (PickerItem::new(text.replace('\n', " ")), Some(id))),
        );
        choose("Whole item or saved detail", options, w, cx, next);
    }
    fn choose_owner(
        &mut self,
        path: ItemPath,
        detail: Option<Uuid>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let scenes = self.project.scenes().map(|(id, _)| {
            let book = self
                .project
                .scene_manuscript(id)
                .map_or("Scene", |s| s.title.as_str());
            (
                PickerItem::new(self.scene_label(id)).detail(format!("{book} · {id}")),
                (Kind::Scene, id.clone()),
            )
        });
        let entries = self.project.entities().map(|(id, e)| {
            (
                PickerItem::new(e.meta().name.clone()).detail(format!("{} · {id}", e.meta().kind)),
                (Kind::Entry, id.clone()),
            )
        });
        let options: Vec<_> = scenes.chain(entries).collect();
        if options.is_empty() {
            return self.report("Create a scene or Codex entry first.".into(), cx);
        }
        choose(
            "Relate to a scene or Codex entry",
            options,
            w,
            cx,
            move |ws, source, w, cx| ws.add_related(source, path, detail, w, cx),
        );
    }
    fn add_related(
        &mut self,
        source: Owner,
        path: ItemPath,
        detail: Option<Uuid>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.project.manifest.format < longhand_core::manifest::RELATED_FORMAT {
            choose(
                "Related items require project format 16",
                vec![
                    (
                        PickerItem::new("Upgrade and relate")
                            .detail("Older versions can’t open it. Back up reference files separately before upgrading."),
                        true,
                    ),
                    (PickerItem::new("Cancel"), false),
                ],
                w,
                cx,
                move |ws, ok, _, cx| {
                    if ok {
                        ws.write_related(source, path, detail, cx)
                    }
                },
            );
        } else {
            self.write_related(source, path, detail, cx)
        }
    }
    fn prepare_related(&mut self, cx: &mut Context<Self>) -> bool {
        if let Err(e) = self.save_both(cx) {
            self.report(e.into(), cx);
            return false;
        }
        if self.vcs.is_none() {
            self.report(
                "Restore access to History before changing related items.".into(),
                cx,
            );
            return false;
        }
        if !self.commit_first("Couldn’t change related items", cx) {
            return false;
        }
        if let Err(e) = Relations::check_history(self.root()) {
            self.report_error(e, cx);
            return false;
        }
        true
    }
    fn write_related(
        &mut self,
        (kind, id): Owner,
        path: ItemPath,
        detail: Option<Uuid>,
        cx: &mut Context<Self>,
    ) {
        if !self.prepare_related(cx) {
            return;
        }
        match self.project.relate(kind, id.clone(), &path, detail) {
            Ok(true) => {
                self.reload_related(cx);
                self.schedule_commit(cx);
                let label = self
                    .related
                    .rows
                    .iter()
                    .find(|r| {
                        r.relation.owner == id
                            && r.relation.detail == detail
                            && r.label == path.project_path()
                    })
                    .map(|r| r.label(self, true))
                    .unwrap_or_else(|| path.project_path());
                self.report(format!("Related {id} to {label}").into(), cx)
            }
            Ok(false) => self.report("Already related.".into(), cx),
            Err(e) => self.report(e.to_string().into(), cx),
        }
    }
}
