//! Preview local documents and choose between editable pages and references.
//! Keep the reviewed bytes so an attached original always matches its page.

use super::*;
use crate::import::{ManuscriptKind, file_name, parse_document};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, StyledExt as _,
    checkbox::Checkbox,
    radio::{Radio, RadioGroup},
    scroll::ScrollableElement as _,
    v_flex,
};
use longhand_core::import::split;
use longhand_core::items::links;

mod publish;

pub(super) fn rich(path: &Path) -> bool {
    matches!(ManuscriptKind::of(path), Some(ManuscriptKind::Docx | ManuscriptKind::Odt | ManuscriptKind::Rtf))
}

#[derive(Clone)]
pub(super) struct Page {
    pub text: SharedString,
    pub warnings: Vec<String>,
    original: Option<Arc<[u8]>>,
}

pub(super) fn read(path: &Path, file: &Path) -> Result<Page, String> {
    let kind = ManuscriptKind::of(path).ok_or("Unsupported document format.")?;
    if !file.symlink_metadata().is_ok_and(|meta| meta.is_file()) {
        return Err("Choose a regular file.".into());
    }
    let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
    if !rich(path) {
        let text = String::from_utf8(bytes).map_err(|_| "Save this page as UTF-8 before copying it.")?;
        if text.contains('\0') {
            return Err("This file contains binary data.".into());
        }
        return Ok(Page { text: text.into(), warnings: Vec::new(), original: None });
    }
    let doc = parse_document(kind, &bytes)?;
    let plan = split::documents(&doc, "", None);
    let text =
        plan.chapters.into_iter().flat_map(|c| c.scenes).next().ok_or("No readable text in this document.")?.prose;
    Ok(Page { text: text.into(), warnings: plan.warnings, original: Some(bytes.into()) })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Copy,
    Link,
    Convert,
}

#[derive(Clone)]
struct File {
    path: PathBuf,
    page: Option<Result<Page, String>>,
    action: Action,
    attach: bool,
}

impl File {
    fn load(path: PathBuf, notes: bool, link: bool) -> Self {
        let action = if notes && rich(&path) {
            Action::Convert
        } else if link {
            Action::Link
        } else {
            Action::Copy
        };
        let page = ManuscriptKind::of(&path).map(|_| read(&path, &path));
        Self { path, page, action, attach: true }
    }

    fn writes_page(&self) -> bool {
        self.action == Action::Convert || (self.action == Action::Copy && self.page.is_some() && !rich(&self.path))
    }
}

struct Preview {
    folder: String,
    files: Vec<File>,
    existing: bool,
    upgrade: Option<usize>,
    large: bool,
}

impl Preview {
    fn valid(&self) -> bool {
        !self.files.iter().any(|f| f.writes_page() && matches!(f.page, Some(Err(_))))
    }
}

impl Render for Preview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let danger = cx.theme().danger;
        let mut list = v_flex().gap_4().text_sm();
        if let Some(n) = self.upgrade {
            list = list.child(div().child(format!(
                "Adding files upgrades this project to track {n} reference files by identity. \
                 Future snapshots and pushes omit their contents. Back up other checkouts before updating them."
            )));
        }
        if self.large {
            list = list.child(div().child("At least one file exceeds the project's single-file limit."));
        }
        for (ix, file) in self.files.iter().enumerate() {
            let path = &file.path;
            let mut row = v_flex().gap_2().child(div().font_semibold().child(file_name(path)));
            if !self.existing {
                let actions = [Action::Copy, Action::Link, Action::Convert];
                let select = cx.listener(move |this, index: &usize, window, cx| {
                    if let (Some(file), Some(action)) = (this.files.get_mut(ix), actions.get(*index)) {
                        file.action = *action;
                        // The dialog footer also depends on this choice.
                        window.refresh();
                        cx.notify();
                    }
                });
                row = if rich(path) {
                    row.child(RadioGroup::vertical(("storage", ix))
                        .selected_index(actions.iter().position(|a| *a == file.action))
                        .child(Radio::new(("copy", ix)).label("Copy"))
                        .child(Radio::new(("link", ix)).label("Link"))
                        .child(Radio::new(("convert", ix)).label("Convert to editable page"))
                        .on_click(select))
                } else {
                    row.child(crate::choice_button::toggle(
                        ("storage", ix), "Copy", "Link", file.action == Action::Link,
                        move |link, window, cx| select(&usize::from(*link), window, cx),
                    ))
                };
            }
            if file.writes_page() {
                match &file.page {
                    Some(Err(error)) => row = row.child(div().text_color(danger).child(error.clone())),
                    Some(Ok(page)) if file.action == Action::Convert => {
                        let name = file_name(&path.with_extension("md"));
                        row = row
                            .child(div().child(format!("Create {}/{name}. Taken names get a number.", self.folder)))
                            .child(
                                div()
                                    .text_color(muted)
                                    .child("Formatting may change. Layout, images and comments can be omitted."),
                            )
                            .children(page.warnings.iter().map(|warning| div().child(warning.clone())))
                            .child(
                                div()
                                    .id(("page-preview", ix))
                                    .max_h(rems(12.))
                                    .overflow_y_scrollbar()
                                    .child(div().child(page.text.clone())),
                            )
                            .child(
                                Checkbox::new(("attach", ix))
                                    .debug_selector(move || format!("attach-original-{ix}"))
                                    .label("Attach original file")
                                    .checked(file.attach)
                                    .on_click(cx.listener(move |this, on: &bool, _, cx| {
                                        if let Some(file) = this.files.get_mut(ix) {
                                            file.attach = *on;
                                            cx.notify();
                                        }
                                    })),
                            );
                        if file.attach {
                            let detail = if self.existing {
                                "Use the existing reference.".to_owned()
                            } else {
                                format!(
                                    "Keep a separate copy in {}. Snapshots and pushes omit the original file.",
                                    self.folder
                                )
                            };
                            row = row.child(div().text_xs().text_color(muted).child(detail));
                        }
                    }
                    Some(Ok(_)) => row = row.child("Edit the project copy in Longhand."),
                    None => {}
                }
            } else {
                let detail = match file.action {
                    Action::Link => {
                        "Open the original on this computer. Editing in Longhand requires a project copy or conversion."
                    }
                    Action::Copy => "Keep the original and add an independent reference file.",
                    Action::Convert => "Create a Markdown page.",
                };
                row = row.child(div().text_color(muted).child(detail));
            }
            list = list.child(row);
        }
        div()
            .id("add-documents")
            .debug_selector({
                let folder = self.folder.clone();
                move || format!("add-documents-{folder}")
            })
            .max_h(window.viewport_size().height * 0.58)
            .overflow_y_scrollbar()
            .child(list.pr_3())
    }
}

impl Workspace {
    pub(super) fn preview_pages(
        &mut self,
        folder: String,
        paths: Vec<PathBuf>,
        large: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let notes = folder.split('/').next() == Some("notes");
        let link = cx.global::<Config>().files.preferred == crate::config::ImportPreference::Link;
        let task =
            cx.background_spawn(async move { paths.into_iter().map(|path| File::load(path, notes, link)).collect() });
        self.report_info("Reading documents…".into(), None, cx);
        cx.spawn_in(window, async move |this, cx| {
            let files = task.await;
            this.update_in(cx, |ws, window, cx| {
                ws.info = None;
                ws.page_dialog(folder, files, false, large, window, cx);
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn convert_reference(&self, path: String, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        let Some((folder, _)) = path.rsplit_once('/') else {
            return;
        };
        let file = File { path: PathBuf::from(&path), page: Some(Ok(page)), action: Action::Convert, attach: true };
        self.page_dialog(folder.into(), vec![file], true, false, window, cx);
    }

    fn page_dialog(
        &self,
        folder: String,
        files: Vec<File>,
        existing: bool,
        large: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let upgrade = (self.project.manifest.format < longhand_core::manifest::ITEM_LINKS_FORMAT)
            .then(|| self.project.reference_files().count());
        let preview = cx.new(|_| Preview { folder: folder.clone(), files, existing, large, upgrade });
        let ws = cx.entity().downgrade();
        window.open_dialog(cx, move |d, window, cx| {
            let (owner, content) = (ws.clone(), preview.clone());
            let mut footer = DialogFooter::new().child(DialogClose::new().trigger(|b| b.label("Cancel")));
            if !existing {
                let (owner, content) = (ws.clone(), preview.clone());
                footer = footer.child(Button::new("move-originals").outline().label("Move unchanged files…").on_click(
                    move |_, window, cx| {
                        let plan = content.read(cx);
                        let paths = plan.files.iter().map(|f| f.path.clone()).collect();
                        let folder = plan.folder.clone();
                        window.close_dialog(cx);
                        owner.update(cx, |ws, cx| ws.confirm_import(folder, paths, None, 2, window, cx)).ok();
                    },
                ));
            }
            let action = if upgrade.is_some() {
                "Upgrade and add"
            } else if existing {
                "Create page"
            } else {
                "Add"
            };
            let submit = Button::new("add-pages").primary().label(action).disabled(!content.read(cx).valid());
            d.title(format!("Add to {}", crate::workspace::import::folder_label(&folder)))
                .w(window.rem_size() * 36.)
                .child(preview.clone())
                .footer(footer.child(DialogAction::new().child(submit)))
                .on_ok(move |_, window, cx| {
                    let plan = content.read(cx);
                    if !plan.valid() {
                        return false;
                    }
                    let (folder, files) = (plan.folder.clone(), plan.files.clone());
                    window.close_dialog(cx);
                    owner.update(cx, |ws, cx| ws.prepare_pages(folder, files, existing, window, cx)).ok();
                    false
                })
        });
    }
}
