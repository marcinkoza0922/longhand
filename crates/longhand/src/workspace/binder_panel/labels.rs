//! Row icons, misplaced-section notes, research cover labels and finding
//! status labels shown alongside rows in the binder tree.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::super::{OpenNovelSettings, ToggleBinder, Workspace};
use crate::assets::type_icon;
use crate::binder::{self, BinderRef};
use crate::ui_state::BinderTab;

/// Shared across draws and tabs until `refresh_binder` replaces the tree.
/// Selection, drag state, theme colors and cover settings remain live.
pub(in crate::workspace) struct RowData {
    pub(super) manuscripts: HashSet<SharedString>,
    pub(super) excluded: HashSet<SharedString>,
    pub(super) direct_excluded: HashSet<SharedString>,
    pub(super) roles: HashMap<SharedString, SharedString>,
    pub(super) mistakes: HashMap<SharedString, SharedString>,
    pub(super) icons: HashMap<SharedString, SharedString>,
    pub(super) adding: super::adding::Adding,
}

impl RowData {
    pub(super) fn new(ws: &Workspace) -> Rc<Self> {
        let levels = ws.project.levels();
        let row_id = |item: &longhand_core::structure::Section| -> Option<SharedString> {
            if item.is_file(levels) {
                Some(BinderRef::Scene(item.scenes.first()?.clone()).id())
            } else {
                Some(BinderRef::Section(item.id.clone()).id())
            }
        };
        let manuscripts = ws.project.manuscripts().filter_map(row_id).collect();
        let mask = ws.project.structure.excluded_mask();
        let mut excluded = HashSet::new();
        let mut direct_excluded = HashSet::new();
        let mut roles = HashMap::new();
        for (item, &is_ex) in ws.project.structure.sections.iter().zip(&mask) {
            let Some(id) = row_id(item) else { continue };
            if is_ex {
                excluded.insert(id.clone());
            }
            if item.excluded {
                direct_excluded.insert(id.clone());
            }
            if let Some(hint) = item.hint {
                let name = hint.name();
                let redundant = item.title.split_whitespace().next().is_some_and(|s| s.eq_ignore_ascii_case(name));
                if !redundant {
                    roles.insert(id, SharedString::from(name));
                }
            }
        }
        Rc::new(Self {
            manuscripts,
            excluded,
            direct_excluded,
            roles,
            mistakes: ws.misplaced_sections(),
            icons: ws.binder_icons(),
            adding: ws.adding(),
        })
    }
}

impl Workspace {
    pub(super) fn editorial_row(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_kit::component::{v_flex, StyledExt as _};
        let count = self.story_doc.feedback.open_count();
        let active = self.is_open(&BinderRef::View(binder::StoryView::Issues));
        let theme = cx.theme();
        v_flex().flex_none().border_t_1().border_color(theme.sidebar_border).px_2().pt_1().pb_2().gap_1()
            .child(div().px_2().text_xs().font_semibold().text_color(theme.muted_foreground).child("Editorial"))
            .child(crate::choice_button::choice("binder-issues", "Issues", active, cx)
                .debug_selector(|| "binder-issues".into())
                .w_full().h_7().px_2().flex_none()
                .tooltip(crate::keys::tooltip("Open feedback across the project, including your own", &super::super::OpenIssues, cx))
                .child(h_flex().flex_1().justify_end().text_xs().children((count > 0).then(|| count.to_string())))
                .on_click(|_, window, cx| window.dispatch_action(super::super::OpenIssues.boxed_clone(), cx)))
    }

    /// The icons of the sections' rows, manuscripts and the entity types', by row id.
    pub(super) fn binder_icons(&self) -> HashMap<SharedString, SharedString> {
        let types = (self.project.entity_types()).map(|(id, _)| {
            (BinderRef::EntityType(id.clone()).id(), type_icon(self.project.entity_type_effective_icon(id)))
        });
        let sections = [
            (binder::MANUSCRIPT, LucideIcon::BookOpen),
            (binder::CODEX, LucideIcon::Library),
            (BinderRef::View(binder::StoryView::Timeline), LucideIcon::Clock),
            (BinderRef::View(binder::StoryView::Knowledge), LucideIcon::Eye),
            (binder::CALENDARS, LucideIcon::CalendarDays),
            (binder::NOTES, LucideIcon::Notebook),
            (binder::EDITORIAL, LucideIcon::Book),
            (BinderRef::View(binder::StoryView::Issues), LucideIcon::Flag),
            (binder::RESEARCH, LucideIcon::Folder),
        ];
        // So that an empty one doesn't look like a note.
        let folders = (self.project.note_folders().into_iter())
            .map(|folder| (BinderRef::NoteFolder(folder.clone()).id(), LucideIcon::Folder.path()));
        let research = self
            .project
            .research()
            .iter()
            .chain(self.project.note_files())
            .map(|(path, entry)| match entry {
                longhand_core::research::Entry::Folder =>
                    (BinderRef::ResearchFolder(path.clone()).id(), LucideIcon::Folder.path()),
                longhand_core::research::Entry::File { .. } =>
                    (BinderRef::Research(path.clone()).id(), file_icon(path).path()),
            });
        let pages = self.project.notes().map(|(path, note)| {
            let icon = if note.bookmark().is_some() { LucideIcon::Globe }
                else if note.meta().is_some() { LucideIcon::List }
                else { LucideIcon::FileText };
            (BinderRef::Note(path.clone()).id(), icon.path())
        });
        let levels = self.project.levels();
        let container_sections = self
            .project
            .structure
            .sections
            .iter()
            .filter(|s| !s.is_file(levels) && !s.is_manuscript(levels))
            .map(|s| (BinderRef::Section(s.id.clone()).id(), LucideIcon::Folder.path()));
        let manuscripts = self.project.manuscripts().map(|section| {
            let row = if section.is_file(levels)
                && let [scene_id] = section.scenes.as_slice()
            {
                BinderRef::Scene(scene_id.clone())
            } else {
                BinderRef::Section(section.id.clone())
            };
            (row.id(), LucideIcon::BookMarked.path())
        });
        types
            .chain(container_sections)
            .chain(manuscripts)
            .chain(research)
            .chain(pages)
            .chain(folders)
            .chain(sections.map(|(row, icon)| (row.id(), icon.path())))
            .collect()
    }

    /// The novel's title (click to rename inline), and the gear that opens
    /// Manuscript settings.
    pub(super) fn render_binder_title(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tooltip = crate::keys::tooltip("Manuscript settings", &OpenNovelSettings, cx);
        let title_el = if let Some(renaming) = self.renaming.as_ref().filter(|r| r.is_project()) {
            let input = renaming.input().clone();
            self.render_inline_rename_input(&input, "binder-title-input", cx).into_any_element()
        } else {
            div()
                .id("binder-title")
                .debug_selector(|| "binder-title".into())
                .min_w_0()
                .py_1()
                .truncate()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .cursor_pointer()
                .hover(|this| this.text_color(cx.theme().foreground))
                .child(self.project.title().to_uppercase())
                .tooltip(crate::keys::tip("Rename project"))
                .on_click(cx.listener(|this, _, window, cx| this.begin_rename_project(window, cx)))
                .into_any_element()
        };
        h_flex()
            .flex_none()
            .h(px(36.))
            .pl_3()
            .pr_1()
            .gap_1()
            .items_center()
            .child(title_el)
            // Right after the title, which gives way to it when it's long.
            .child(
                div().debug_selector(|| "binder-novel-settings".into()).flex_none().child(
                    Button::new("binder-novel-settings")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Settings)
                        .tooltip(tooltip)
                        .on_click(cx.listener(|this, _, window, cx| this.open_novel_settings(None, None, window, cx))),
                ),
            )
            .child(div().flex_1())
            .child(
                div().debug_selector(|| "binder-hide".into()).flex_none().child(
                    Button::new("binder-hide")
                        .ghost()
                        .xsmall()
                        .icon(IconName::PanelLeftClose)
                        .tooltip(crate::keys::tooltip("Hide binder", &ToggleBinder, cx))
                        .on_click(cx.listener(|this, _, window, cx| this.set_binder_shown(false, window, cx))),
                ),
            )
    }

    /// Underline tabs at the top of the binder: Manuscript, Codex, Notes.
    /// Matches the inspector and bottom panel tab bars.
    pub(super) fn render_binder_tabs(&self, explicit_manuscripts: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        h_flex()
            .flex_none()
            .h(px(30.))
            .px_1()
            .gap_0p5()
            .items_center()
            .border_b_1()
            .border_color(border)
            .children(BinderTab::ALL.into_iter().enumerate().map(|(ix, tab)| {
                let active = self.binder_tab == tab;
                let overview = active && tab == BinderTab::Manuscript && explicit_manuscripts;
                crate::choice_button::tab(("binder-tab", ix), tab.label(), active, cx)
                    .debug_selector(move || format!("binder-tab-{}", tab.key()))
                    .flex_1()
                    .px_1()
                    .when(overview, |s| s.tooltip("View all manuscripts"))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        if overview {
                            this.click_manuscript_row(window, cx);
                        } else {
                            this.set_binder_tab(tab, cx);
                            this.binder.update(cx, |tree, cx| tree.focus(window, cx));
                        }
                    }))
            }))
    }

    /// Why each section that the novel's levels don't allow where it is isn't
    /// allowed there, by row id.
    pub(in crate::workspace) fn misplaced_sections(&self) -> HashMap<SharedString, SharedString> {
        let order = &self.project.structure;
        let levels = self.project.levels();
        let mut issues = HashMap::new();
        for problem in order.mistakes(levels) {
            let row = order.section(&problem.section).filter(|s| s.is_file(levels))
                .and_then(|s| s.scenes.first()).cloned().map(BinderRef::Scene)
                .unwrap_or(BinderRef::Section(problem.section));
            issues.insert(row.id(), problem.message.into());
        }
        if self.project.manuscripts().next().is_some() {
            let mut inside = Vec::with_capacity(order.sections.len());
            for (item, parent) in order.sections.iter().zip(order.parents()) {
                let in_book = item.is_manuscript(levels) || parent.and_then(|ix| inside.get(ix).copied()).unwrap_or(false);
                inside.push(in_book);
                if !in_book {
                    for scene in &item.scenes {
                        issues.entry(BinderRef::Scene(scene.clone()).id())
                            .or_insert_with(|| "Outside all manuscripts. Move into a manuscript to include in export.".into());
                    }
                }
            }
        }
        issues
    }

    /// Resolve the project and book covers against the inventory. A
    /// missing file gets a warning on the section, never a phantom row.
    pub(in crate::workspace) fn research_labels(&self) -> HashMap<SharedString, SharedString> {
        let manifest = &self.project.manifest;
        let books = manifest.manuscript.books.values().filter_map(|book| book.cover.as_deref());
        let covers = manifest.export.cover.as_deref().into_iter().chain(books);
        let mut labels = HashMap::new();
        if let Ok(index) = longhand_core::items::records::Index::read(self.root()) {
            for (id, record) in index.iter() {
                if record.missing || record.storage.is_none() { continue; }
                let path = record.path.project_path();
                let linked = record.storage == Some(longhand_core::items::records::Storage::Linked);
                let available = if linked { longhand_core::items::links::resolve(self.root(), id).is_ok() }
                    else { longhand_core::items::file_path(self.root(), &path).is_ok() };
                let label = match (linked, available) {
                    (true, true) => "🔗 Linked",
                    (true, false) => "🔗 ⚠ Unavailable",
                    (false, false) => "⚠ Unavailable",
                    (false, true) => continue,
                };
                labels.insert(BinderRef::Research(path).id(), label.into());
            }
        }
        for cover in covers {
            let file = self.root().join(cover.trim());
            let Ok(relative) = file.strip_prefix(self.root()) else { continue };
            let Some(path) = relative.to_str().filter(|path| path.starts_with("research/")) else { continue };
            let item = BinderRef::Research(path.to_owned());
            if self.exists(&item) {
                labels.insert(item.id(), "cover".into());
            } else {
                labels.insert(binder::RESEARCH.id(), "missing cover".into());
            }
        }
        labels
    }
}

/// Which sidebar tab owns `item`, or `None` for items that live outside the
/// sidebar tree (Editorial, Findings, Progress, Manual, Settings).
pub(super) fn drop_folder(id: &str) -> Option<String> {
    if id == binder::NOTES.id().as_str() { return Some("notes".into()); }
    if id == binder::RESEARCH.id().as_str() { return Some("research".into()); }
    match BinderRef::parse(id)? {
        BinderRef::NoteFolder(path) => Some(path.to_project()),
        BinderRef::ResearchFolder(path) => Some(path),
        BinderRef::Note(path) => Some(path.parent().map_or_else(|| path.section().directory().to_owned(), |folder| folder.to_project())),
        BinderRef::Research(path) => path.rsplit_once('/').map(|(parent, _)| parent.to_owned()),
        BinderRef::Group(_) | BinderRef::Section(_) | BinderRef::Scene(_) | BinderRef::EntityType(_)
        | BinderRef::Entity(_) | BinderRef::View(_) | BinderRef::Manuscript(_) | BinderRef::Calendar(_)
        | BinderRef::Event(_) | BinderRef::Fact(_) | BinderRef::Thread(_) | BinderRef::Finding(_)
        | BinderRef::Manual | BinderRef::Settings | BinderRef::History | BinderRef::Import => None,
    }
}

pub(super) fn tab_for(item: &BinderRef) -> Option<BinderTab> {
    match item {
        BinderRef::Group("manuscript" | "unplaced")
        | BinderRef::Section(_)
        | BinderRef::Scene(_)
        | BinderRef::Manuscript(_) => Some(BinderTab::Manuscript),
        BinderRef::Group("codex" | "calendars")
        | BinderRef::EntityType(_)
        | BinderRef::Entity(_)
        | BinderRef::Calendar(_)
        | BinderRef::Event(_)
        | BinderRef::Fact(_)
        | BinderRef::Thread(_)
        | BinderRef::View(binder::StoryView::Timeline | binder::StoryView::Knowledge) => Some(BinderTab::Codex),
        BinderRef::Group("notes" | "research")
        | BinderRef::Note(_)
        | BinderRef::NoteFolder(_)
        | BinderRef::Research(_)
        | BinderRef::ResearchFolder(_) => Some(BinderTab::Notes),
        BinderRef::Group(_)
        | BinderRef::View(binder::StoryView::Issues | binder::StoryView::Progress)
        | BinderRef::Finding(_)
        | BinderRef::Manual
        | BinderRef::Settings
        | BinderRef::History
        | BinderRef::Import => None,
    }
}

fn file_icon(path: &str) -> LucideIcon {
    if longhand_core::research::is_image(std::path::Path::new(path)) {
        return LucideIcon::Image;
    }
    let ext = path.rsplit_once('.').map_or("", |(_, ext)| ext);
    match ext.to_ascii_lowercase().as_str() {
        "pdf" => LucideIcon::FileScan,
        "mp3" | "m4a" | "ogg" | "wav" | "flac" | "aac" => LucideIcon::Music,
        "mp4" | "webm" | "mov" | "mkv" | "avi" => LucideIcon::Film,
        "zip" | "gz" | "rar" | "7z" | "tar" => LucideIcon::FileArchive,
        "csv" | "xlsx" | "ods" => LucideIcon::FileSpreadsheet,
        "txt" | "md" | "docx" | "doc" | "odt" | "rtf" => LucideIcon::FileText,
        _ => LucideIcon::File,
    }
}
