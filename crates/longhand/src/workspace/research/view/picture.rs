//! Full resolution tiles, source coordinates and image overlays.
use super::*;
use longhand_core::num::LossyFrom;
use std::sync::atomic::{AtomicBool, Ordering};

struct Tile {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    data: Arc<RenderImage>,
}
pub(super) struct Picture {
    pub digest: String,
    tiles: Arc<Vec<Tile>>,
    w: f32,
    h: f32,
}
impl Picture {
    fn load(
        root: PathBuf,
        path: String,
        turns: u8,
        cancel: &AtomicBool,
    ) -> longhand_core::Result<Self> {
        let check = || {
            if cancel.load(Ordering::Relaxed) {
                Err(longhand_core::Error::Invalid("Cancelled".into()))
            } else {
                Ok(())
            }
        };
        check()?;
        let (raw, digest) = visual::load(&root, &path)?;
        check()?;
        let image = match turns {
            1 => raw.rotate90(),
            2 => raw.rotate180(),
            3 => raw.rotate270(),
            _ => raw,
        };
        Self::tile(image, digest, cancel)
    }
    pub(super) fn tile(
        image: image::DynamicImage,
        digest: String,
        cancel: &AtomicBool,
    ) -> longhand_core::Result<Self> {
        let (w, h) = (image.width(), image.height());
        let mut tiles = Vec::new();
        for y in (0..h).step_by(1024) {
            for x in (0..w).step_by(1024) {
                if cancel.load(Ordering::Relaxed) {
                    return Err(longhand_core::Error::Invalid("Cancelled".into()));
                }
                let (tw, th) = ((w - x).min(1024), (h - y).min(1024));
                let mut rgba = image.crop_imm(x, y, tw, th).into_rgba8();
                for pixel in rgba.pixels_mut() {
                    pixel.0.swap(0, 2);
                }
                let data = Arc::new(RenderImage::new(vec![image::Frame::new(rgba)]));
                tiles.push(Tile {
                    x: f32::lossy_from(x),
                    y: f32::lossy_from(y),
                    w: f32::lossy_from(tw),
                    h: f32::lossy_from(th),
                    data,
                });
            }
        }
        Ok(Self {
            digest,
            w: f32::lossy_from(w),
            h: f32::lossy_from(h),
            tiles: Arc::new(tiles),
        })
    }
}

pub(super) fn turn(mut p: Spot, n: u8) -> Spot {
    for _ in 0..n {
        p = Spot {
            x: 1. - p.y,
            y: p.x,
        };
    }
    p
}

#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub scale: f32,
    pub turns: u8,
    origin: Point<Pixels>,
    w: f32,
    h: f32,
}

impl Frame {
    fn new(w: f32, h: f32, camera: Camera, b: Bounds<Pixels>) -> Self {
        let scale = if camera.scale == 0. {
            (f32::from(b.size.width) / w)
                .min(f32::from(b.size.height) / h)
                .clamp(0.0001, 32.)
        } else {
            camera.scale
        };
        let c = turn(camera.center, camera.turns);
        Self {
            scale,
            turns: camera.turns,
            origin: b.center() - point(px(c.x * w * scale), px(c.y * h * scale)),
            w: w * scale,
            h: h * scale,
        }
    }
    pub fn screen(self, p: Spot) -> Point<Pixels> {
        let p = turn(p, self.turns);
        self.origin + point(px(self.w * p.x), px(self.h * p.y))
    }
    pub fn source(self, p: Point<Pixels>) -> Spot {
        let d = p - self.origin;
        turn(
            Spot {
                x: (f32::from(d.x) / self.w).clamp(0., 1.),
                y: (f32::from(d.y) / self.h).clamp(0., 1.),
            },
            4 - self.turns,
        )
    }
    pub fn contains(self, p: Point<Pixels>) -> bool {
        Bounds::new(self.origin, size(px(self.w), px(self.h))).contains(&p)
    }
}

impl ResearchView {
    pub(super) fn release_picture(&mut self, cx: &mut App) {
        self.cancel.store(true, Ordering::Relaxed);
        if let Some(old) = self.image.take() {
            for tile in old.tiles.iter() {
                cx.drop_image(tile.data.clone(), None);
            }
        }
    }
    pub(super) fn load_picture(&mut self, cx: &mut Context<Self>) {
        self.release_picture(cx);
        self.cancel = Arc::default();
        let (root, path, turns, cancel) = (
            self.root.clone(),
            self.path.clone(),
            self.camera.turns,
            self.cancel.clone(),
        );
        let task = cx.background_spawn(async move { Picture::load(root, path, turns, &cancel) });
        self.preview = Some(cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |v, cx| {
                v.preview = None;
                match result {
                    Ok(p) => {
                        let (w, h) = if turns % 2 == 0 {
                            (p.w, p.h)
                        } else {
                            (p.h, p.w)
                        };
                        if !v.size.contains(" × ") {
                            v.size = format!("{w} × {h} px   ·   {}", v.size);
                        }
                        v.image = Some(p);
                        v.finish_related(cx);
                    }
                    Err(e) => v.size.push_str(&format!("   ·   {e}")),
                }
                cx.notify();
            })
            .ok();
        }));
    }
    pub(super) fn frame(&self) -> Option<Frame> {
        self.image
            .as_ref()
            .map(|p| Frame::new(p.w, p.h, self.camera, self.viewport.get()))
    }
    pub(super) fn marks(&self) -> impl Iterator<Item = &Detail> {
        self.album
            .iter()
            .flat_map(|a| a.details.iter())
            .filter(|d| !self.hidden && d.kind != Kind::View && self.matches(d))
    }
    pub(super) fn surface(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let picture = self.image.as_ref().expect("surface needs a loaded image");
        let (tiles, w, h, camera) = (picture.tiles.clone(), picture.w, picture.h, self.camera);
        let bounds = self.viewport.clone();
        let marks = self
            .marks()
            .map(|d| (d.kind, d.start, d.end, self.selected == Some(d.id)))
            .collect::<Vec<_>>();
        let start = self.start;
        let placing = self.tool.is_some();
        let color = cx.theme().primary;
        let contrast = cx.theme().primary_foreground;
        let highlight = cx.theme().warning;
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .bg(cx.theme().muted)
            .debug_selector(|| "research-image".into())
            .on_mouse_down(MouseButton::Left, cx.listener(Self::down))
            .on_mouse_move(cx.listener(Self::motion))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::up))
            .on_scroll(cx.listener(Self::wheel))
            .child(
                canvas(
                    move |b, _, _| bounds.set(b),
                    move |b, _, window, _| {
                        let f = Frame::new(w, h, camera, b);
                        for t in tiles.iter() {
                            let dest = Bounds::new(
                                f.origin + point(px(t.x * f.scale), px(t.y * f.scale)),
                                size(px(t.w * f.scale), px(t.h * f.scale)),
                            );
                            if dest.intersects(&b) {
                                // GPUI can lose its atlas during window shutdown.
                                window
                                    .paint_image(
                                        b,
                                        dest,
                                        Corners::default(),
                                        t.data.clone(),
                                        0,
                                        false,
                                    )
                                    .ok();
                            }
                        }
                        for (kind, a, z, active) in marks {
                            if kind == Kind::Highlight {
                                let (p, q) = (f.screen(a), f.screen(z));
                                let bounds = Bounds::from_corners(
                                    point(p.x.min(q.x), p.y.min(q.y)),
                                    point(p.x.max(q.x), p.y.max(q.y)),
                                );
                                window.paint_quad(fill(bounds, highlight.opacity(0.38)));
                                if !active {
                                    continue;
                                }
                            }
                            draw(
                                window,
                                kind,
                                f.screen(a),
                                f.screen(z),
                                if active { 4. } else { 2. },
                                color,
                                contrast,
                            );
                        }
                        if let Some(s) = start {
                            draw(
                                window,
                                Kind::Pin,
                                f.screen(s),
                                f.screen(s),
                                3.,
                                color,
                                contrast,
                            );
                        }
                        if placing {
                            draw(
                                window,
                                Kind::Pin,
                                b.center(),
                                b.center(),
                                1.,
                                color,
                                contrast,
                            );
                        }
                    },
                )
                .size_full(),
            )
    }
}

fn draw(
    window: &mut Window,
    kind: Kind,
    a: Point<Pixels>,
    z: Point<Pixels>,
    width: f32,
    color: Hsla,
    contrast: Hsla,
) {
    for (weight, tint) in [(width + 3., contrast), (width, color)] {
        let mut path = PathBuilder::stroke(px(weight));
        path.move_to(a);
        match kind {
            Kind::Rectangle | Kind::Highlight => {
                path.line_to(point(z.x, a.y));
                path.line_to(z);
                path.line_to(point(a.x, z.y));
                path.line_to(a);
            }
            Kind::Pin => {
                let x = point(px(8.), px(0.));
                let y = point(px(0.), px(8.));
                path.move_to(a - x);
                path.line_to(a + x);
                path.move_to(a - y);
                path.line_to(a + y);
            }
            Kind::Arrow => {
                path.line_to(z);
                let angle = f32::from(z.y - a.y).atan2(f32::from(z.x - a.x));
                for r in [angle - 0.55, angle + 0.55] {
                    path.move_to(z);
                    path.line_to(z - point(px(14. * r.cos()), px(14. * r.sin())));
                }
            }
            Kind::View => return,
        }
        if let Ok(shape) = path.build() {
            window.paint_path(shape, tint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Camera, Frame, Spot};
    use gpui::{Bounds, point, px, size};

    #[test]
    fn source_points_survive_pan_zoom_and_quarter_turns() {
        let viewport = Bounds::new(point(px(200.), px(60.)), size(px(512.), px(420.)));
        for turns in 0..4 {
            for scale in [0., 0.25, 1., 16.] {
                let center = Spot { x: 0.25, y: 0.75 };
                let camera = Camera {
                    center,
                    scale,
                    turns,
                };
                let frame = Frame::new(4096., 1320., camera, viewport);
                assert_eq!(frame.screen(center), viewport.center());
                for original in [center, Spot { x: 0., y: 1. }, Spot { x: 0.33, y: 0.4 }] {
                    let point = frame.source(frame.screen(original));
                    assert!((point.x - original.x).abs() < 0.00001);
                    assert!((point.y - original.y).abs() < 0.00001);
                }
            }
        }
    }
}
