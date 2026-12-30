//! Publish the reviewed pages and originals before attaching their identities.

use super::*;
use longhand_core::{Error, items::ItemPath, note::NotePath};

struct Added {
    path: String,
    original: Option<ItemPath>,
}

impl File {
    fn publish(
        &self,
        root: &Path,
        folder: &str,
        existing: bool,
        images: Option<&ImageChoice>,
    ) -> longhand_core::Result<Added> {
        let mut original = None;
        let path = if self.writes_page() {
            let page = self
                .page
                .as_ref()
                .and_then(|p| p.as_ref().ok())
                .ok_or_else(|| Error::Invalid("No preview available.".into()))?;
            if self.attach
                && let Some(bytes) = &page.original
            {
                let rel = if existing {
                    let rel = self.path.to_string_lossy().into_owned();
                    let source = links::source(root, &rel)?;
                    let current =
                        std::fs::read(&source).map_err(|e| Error::Invalid(format!("Could not read {rel}. {e}")))?;
                    if current.as_slice() != bytes.as_ref() {
                        return Err(Error::ChangedOnDisk(source));
                    }
                    rel
                } else {
                    research::add_original(root, folder, &self.path, bytes)?
                };
                original = ItemPath::parse(&rel);
            }
            research::add_page(root, folder, &self.path, &page.text)?
        } else if self.action == Action::Link {
            links::link(root, folder, &self.path)?.project_path()
        } else {
            let mut converted = None;
            if let Some(images) = images
                && let Some((_, made)) = images.images.iter().find(|(p, _)| p == &self.path)
            {
                converted = converted_for(&self.path, made.as_ref(), &images.choice, images.quality)?;
            }
            research::copy_reference(root, folder, &self.path, converted.as_deref())?
        };
        Ok(Added { path, original })
    }
}

impl Workspace {
    pub(super) fn prepare_pages(
        &mut self,
        folder: String,
        files: Vec<File>,
        existing: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let images: Vec<_> = files
            .iter()
            .filter(|file| file.action == Action::Copy && research::is_image(&file.path))
            .map(|file| file.path.clone())
            .collect();
        let settings = self.image_settings(cx);
        if !images.is_empty() && settings.asks() {
            return self.open_image_dialog(images, &settings, None, window, cx, move |ws, answer, window, cx| {
                ws.publish_pages(folder.clone(), files.clone(), existing, Some(answer), window, cx);
            });
        }
        let answer = (!images.is_empty()).then(|| ImageChoice {
            choice: Choice {
                format: settings.convert.answer().unwrap_or(Format::Keep),
                max_edge: settings.downscale.answer().flatten(),
            },
            quality: settings.quality,
            images: images.into_iter().map(|path| (path, None)).collect(),
            remember_format: false,
            remember_size: false,
        });
        self.publish_pages(folder, files, existing, answer, window, cx);
    }

    fn publish_pages(
        &mut self,
        folder: String,
        files: Vec<File>,
        existing: bool,
        images: Option<ImageChoice>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(e) = self.before_rename(cx).and_then(|()| self.project.enable_item_links()) {
            return self.report_error(e, cx);
        }
        let Some(cancel) = self.begin_file_import(cx) else {
            return;
        };
        let root = self.root().to_owned();
        let task = cx.background_spawn(async move {
            let mut added = Vec::new();
            let mut errors = Vec::new();
            if matches!(folder.as_str(), "notes" | "research")
                && let Err(error) = std::fs::create_dir_all(root.join(&folder))
            {
                return (added, vec![error.to_string()]);
            }
            for file in files {
                if cancel.load(std::sync::atomic::Ordering::Acquire) {
                    break;
                }
                match file.publish(&root, &folder, existing, images.as_ref()) {
                    Ok(item) => added.push(item),
                    Err(e) => errors.push(format!("{} — {e}", file.path.display())),
                }
            }
            (added, errors)
        });
        cx.spawn_in(window, async move |this, cx| {
            let (added, mut errors) = task.await;
            this.update_in(cx, |ws, window, cx| {
                let cancelled = ws.end_file_import(added.len(), cx);
                ws.project.refresh();
                let mut first = None;
                for item in &added {
                    if let Some(page) = NotePath::page_path(&item.path).filter(|p| ws.project.note(p).is_some()) {
                        if let Some(original) = &item.original
                            && let Err(e) = ws.project.attach_files(&page, std::slice::from_ref(original))
                        {
                            errors.push(format!(
                                "Couldn't attach {} to {}. {e}",
                                original.project_path(),
                                item.path
                            ));
                        }
                        first.get_or_insert(page);
                    }
                }
                ws.refresh_binder(cx);
                if !added.is_empty() {
                    ws.commit(Some(format!("Added {}", super::super::files(added.len()))), cx);
                    if !cancelled && let Some(page) = first {
                        ws.open_note(page, true, window, cx);
                    }
                }
                if !errors.is_empty() {
                    ws.report(errors.join("\n").into(), cx);
                }
            })
            .ok();
        })
        .detach();
    }
}
