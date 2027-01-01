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
fn owner_item(relation: &Relation) -> BinderRef {
    match relation.kind {
        Kind::Scene => BinderRef::Document(relation.owner.clone()),
        Kind::Entry => BinderRef::Entity(relation.owner.clone()),
    }
}

impl Row {
    fn owner(&self) -> BinderRef {
        owner_item(&self.relation)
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
    if let BinderRef::Document(id) = target {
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

fn promote<T: PartialEq>(options: &mut [(PickerItem, T)], target: &T, hint: &str) {
    if let Some(i) = options.iter().position(|(_, value)| value == target)
        && let Some(prefix) = options.get_mut(..=i)
    {
        prefix.rotate_right(1);
        if let Some((item, _)) = prefix.first_mut() {
            item.label = format!("{hint} · {}", item.label).into();
        }
    }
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
    /// Read the on-disk links at both prompt and confirmation. A detail can
    /// change without changing either the total or the visible owner name.
    pub(in crate::workspace) fn relations_at(
        &self,
        item: &NotePath,
        index: &Index,
    ) -> longhand_core::Result<Vec<Relation>> {
        let data = Relations::read(self.root())?;
        Ok(data.rows().iter().filter(|row| {
            index.record(row.item)
                .filter(|record| !record.missing)
                .and_then(|record| record.path.note_path())
                .is_some_and(|p| p == *item || p.is_in(item))
        }).cloned().collect())
    }

    pub(in crate::workspace) fn related_warning(&self, links: &[Relation]) -> String {
        if links.is_empty() {
            return String::new();
        }
        let names = links.iter().map(|link| {
            self.title_of(&owner_item(link))
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| link.owner.to_string())
        }).collect::<std::collections::BTreeSet<_>>();
        let mut owners = names.iter().take(4).map(|name| format!("“{name}”")).collect::<Vec<_>>().join(", ");
        if names.len() > 4 {
            owners.push_str(&format!(" and {} more", names.len() - 4));
        }
        match links.len() {
            1 => format!("\n1 related link will break in {owners}."),
            n => format!("\n{n} related links will break in {owners}."),
        }
    }

    pub(in crate::workspace) fn reload_related(&mut self, cx: &mut Context<Self>) {
        let mut cache = Cache::load(self.root());
        cache.collapsed = self.related.collapsed;
        self.related = cache;
        let rows = self.related_material(self.inspector.read(cx).subject());
        self.inspector.update(cx, |inspector, cx| inspector.set_related(rows, cx));
        cx.notify();
    }
    pub(super) fn on_relate(&mut self, _: &Relate, w: &mut Window, cx: &mut Context<Self>) {
        let Some((target, selected)) = endpoint(&self.pane, cx) else {
            return;
        };
        let beside = self.beside.as_deref().and_then(|p| endpoint(p, cx));
        if let Some(source) = owner(&target) {
            let mut options: Vec<_> = self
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
            let other = beside.and_then(|(item, detail)| file(&item).map(|p| (p, detail)));
            if let Some((path, _)) = &other {
                promote(&mut options, path, "Other pane");
            }
            choose(
                "Link to a page or file in Notes or Research",
                options,
                w,
                cx,
                move |ws, path, w, cx| {
                    let selected = other.filter(|(p, _)| p == &path).and_then(|(_, id)| id);
                    ws.choose_scope(source, path, selected, w, cx);
                },
            );
        } else if let Some(path) = file(&target) {
            let other = beside.and_then(|(item, _)| owner(&item));
            self.choose_owner(path, selected, other, w, cx);
        } else {
            self.report("Open a scene, Codex entry, page or file first.".into(), cx)
        }
    }
    fn choose_scope(
        &mut self,
        source: Owner,
        path: ItemPath,
        selected: Option<Uuid>,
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
            ws.add_related(source, path, detail, w, cx)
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
        if selected.is_some() {
            promote(&mut options, &selected, "Selected");
        }
        choose("Whole item or saved detail", options, w, cx, next);
    }
    fn choose_owner(
        &mut self,
        path: ItemPath,
        selected: Option<Uuid>,
        other: Option<Owner>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let scenes = self.project.documents().map(|(id, _)| {
            let book = self
                .project
                .document_manuscript(id)
                .map_or("Scene", |s| s.title.as_str());
            (
                PickerItem::new(self.document_label(id)).detail(format!("{book} · {id}")),
                (Kind::Scene, id.clone()),
            )
        });
        let entries = self.project.entities().map(|(id, e)| {
            (
                PickerItem::new(e.meta().name.clone()).detail(format!("{} · {id}", e.meta().kind)),
                (Kind::Entry, id.clone()),
            )
        });
        let mut options: Vec<_> = scenes.chain(entries).collect();
        if let Some(other) = other {
            promote(&mut options, &other, "Other pane");
        }
        if options.is_empty() {
            return self.report("Create a scene or Codex entry first.".into(), cx);
        }
        choose(
            "Link to a scene or Codex entry",
            options,
            w,
            cx,
            move |ws, source, w, cx| ws.choose_scope(source, path, selected, w, cx),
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
                        PickerItem::new("Upgrade and link")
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
                self.report(format!("Linked {id} to {label}").into(), cx)
            }
            Ok(false) => self.report("Already linked.".into(), cx),
            Err(e) => self.report(e.to_string().into(), cx),
        }
    }
}
