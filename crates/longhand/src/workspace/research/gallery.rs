//! Paged thumbnails for the immediate children of a binder folder.
use super::*;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Selectable as _, Sizable as _, h_flex, v_flex,
};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

const PAGE: usize = 9;
struct Gallery {
    workspace: WeakEntity<Workspace>,
    root: PathBuf,
    paths: Vec<String>,
    focus: FocusHandle,
    selected: usize,
    thumbnails: BTreeMap<String, Option<Arc<Image>>>,
    loading: Option<Task<()>>,
    cancel: Arc<AtomicBool>,
}

impl Workspace {
    pub(in crate::workspace) fn on_browse_images(
        &mut self,
        _: &BrowseImages,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.gallery(self.file_destination(cx), window, cx);
    }
    pub(super) fn gallery(&mut self, folder: String, window: &mut Window, cx: &mut Context<Self>) {
        let paths: Vec<_> = self
            .project
            .reference_files()
            .filter(|path| {
                path.rsplit_once('/')
                    .is_some_and(|(dir, name)| dir == folder && research::is_image(Path::new(name)))
            })
            .cloned()
            .collect();
        if paths.is_empty() {
            return self.report_info(
                format!("No images in {folder}. Use Add files… to add one.").into(),
                None,
                cx,
            );
        }
        let workspace = cx.entity().downgrade();
        let gallery = cx.new(|cx| {
            let mut g = Gallery {
                workspace,
                root: self.root().to_owned(),
                paths,
                focus: cx.focus_handle(),
                selected: 0,
                thumbnails: BTreeMap::new(),
                loading: None,
                cancel: Arc::default(),
            };
            g.load(cx);
            g
        });
        let first = Cell::new(true);
        window.open_dialog(cx, move |d, window, cx| {
            if first.replace(false) {
                window.focus(&gallery.read(cx).focus.clone(), cx);
            }
            let content = gallery.clone();
            d.title(format!("Images in {folder}"))
                .w(px(560.))
                .child(gallery.clone())
                .on_ok(move |_, window, cx| {
                    content.update(cx, |g, cx| g.open(g.selected, window, cx));
                    false
                })
        });
    }
}

impl Drop for Gallery {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Gallery {
    fn load(&mut self, cx: &mut Context<Self>) {
        self.cancel.store(true, Ordering::Relaxed);
        self.cancel = Arc::default();
        self.thumbnails.clear();
        let cancel = self.cancel.clone();
        let paths = self
            .paths
            .iter()
            .skip(self.selected / PAGE * PAGE)
            .take(PAGE)
            .cloned()
            .collect::<Vec<_>>();
        let root = self.root.clone();
        self.loading = Some(cx.spawn(async move |this, cx| {
            for path in paths {
                let (root, name, stop) = (root.clone(), path.clone(), cancel.clone());
                let data = cx
                    .background_spawn(async move {
                        if stop.load(Ordering::Relaxed) {
                            return None;
                        }
                        let (image, _) = research::visual::load(&root, &name).ok()?;
                        if stop.load(Ordering::Relaxed) {
                            return None;
                        }
                        let mut bytes = std::io::Cursor::new(Vec::new());
                        image
                            .thumbnail(240, 144)
                            .write_to(&mut bytes, image::ImageFormat::Png)
                            .ok()?;
                        Some(Arc::new(Image::from_bytes(
                            ImageFormat::Png,
                            bytes.into_inner(),
                        )))
                    })
                    .await;
                if cancel.load(Ordering::Relaxed)
                    || this
                        .update(cx, |g, cx| {
                            g.thumbnails.insert(path, data);
                            cx.notify();
                        })
                        .is_err()
                {
                    break;
                }
            }
        }));
    }

    fn open(&self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.paths.get(i) {
            window.close_dialog(cx);
            self.workspace
                .update(cx, |ws, cx| {
                    ws.open_research(path.clone(), true, window, cx)
                })
                .ok();
        }
    }
    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let next = self
            .selected
            .saturating_add_signed(delta)
            .min(self.paths.len() - 1);
        let changed = next / PAGE != self.selected / PAGE;
        self.selected = next;
        if changed {
            self.load(cx);
        }
        cx.notify();
    }
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "left" => self.step(-1, cx),
            "right" => self.step(1, cx),
            "up" => self.step(-3, cx),
            "down" => self.step(3, cx),
            "pageup" => self.step(-9, cx),
            "pagedown" => self.step(9, cx),
            "enter" => self.open(self.selected, window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.selected / PAGE;
        let count = self.paths.len().div_ceil(PAGE);
        let mut grid = v_flex()
            .debug_selector(|| "image-gallery".into())
            .gap_2()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key));
        for row in 0..3 {
            let mut strip = h_flex().gap_2();
            for col in 0..3 {
                let i = page * PAGE + row * 3 + col;
                let Some(path) = self.paths.get(i) else {
                    continue;
                };
                let name = path.rsplit('/').next().unwrap_or(path).to_owned();
                let preview = match self.thumbnails.get(path) {
                    Some(Some(image)) => img(image.clone())
                        .size_full()
                        .object_fit(ObjectFit::Contain)
                        .into_any_element(),
                    Some(None) => div().text_sm().child("Unavailable").into_any_element(),
                    None => div().text_sm().child("Loading…").into_any_element(),
                };
                let tile = v_flex()
                    .w_full()
                    .gap_1()
                    .child(div().h(px(72.)).w_full().child(preview))
                    .child(div().truncate().text_sm().child(name));
                strip = strip.child(
                    Button::new(SharedString::from(path.clone()))
                        .ghost()
                        .w(px(154.))
                        .h(px(110.))
                        .child(tile)
                        .selected(i == self.selected)
                        .on_click(cx.listener(move |g, _, window, cx| g.open(i, window, cx))),
                );
            }
            grid = grid.child(strip);
        }
        grid.child(
            h_flex()
                .gap_2()
                .child(
                    Button::new("previous-images")
                        .small()
                        .label("Previous")
                        .disabled(page == 0)
                        .on_click(cx.listener(|g, _, _, cx| g.step(-9, cx))),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("{} of {count}", page + 1)),
                )
                .child(
                    Button::new("next-images")
                        .small()
                        .label("Next")
                        .disabled(page + 1 == count)
                        .on_click(cx.listener(|g, _, _, cx| g.step(9, cx))),
                ),
        )
    }
}
