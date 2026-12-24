//! Render the same bounded graphic for the desktop and MCP without a display server.
//! Only escaped labels and internal numeric attributes enter the SVG.

use super::Mark;
use super::layout::{Graphic, HEIGHT, Hit, LEFT, TOP, WIDTH};
use crate::num::LossyFrom as _;
use resvg::{tiny_skia, usvg};
use std::fmt::Write as _;

#[derive(Clone, PartialEq, Eq)]
pub struct Palette {
    pub ink: u32,
    pub paper: u32,
    pub colors: [u32; 6],
}

impl Default for Palette {
    fn default() -> Self {
        Self { ink: 0x243444, paper: 0xfafafa, colors: [0x176d83, 0xbb5737, 0x407745, 0x7250a4, 0xa13e77, 0x987120] }
    }
}

fn text(out: &mut String, x: f64, y: f64, anchor: &str, label: &str, limit: usize) {
    let mut s: String = label.chars().filter(|c| !c.is_control()).take(limit).collect();
    if label.chars().count() > limit {
        s.push('…');
    }
    let s = s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    write!(out, r#"<text x="{x}" y="{y}" text-anchor="{anchor}" paint-order="stroke fill">{s}</text>"#)
        .expect("string");
}

fn point(out: &mut String, x: f64, y: f64, r: f64, color: &str, index: usize) {
    if index % 3 == 1 {
        write!(out, r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{color}"/>"#, x - r, y - r, 2. * r, 2. * r)
            .expect("string");
    } else if index % 3 == 2 {
        write!(out, r#"<path d="M {x} {} L {} {} L {} {} Z" fill="{color}"/>"#, y - r, x + r, y + r, x - r, y + r)
            .expect("string");
    } else {
        write!(out, r#"<circle cx="{x}" cy="{y}" r="{r}" fill="{color}"/>"#).expect("string");
    }
}

fn segment(out: &mut String, (x, y): (f64, f64), (u, v): (f64, f64), color: &str, width: f64) {
    write!(out, r#"<path d="M {x} {y} L {u} {v}" stroke="{color}" stroke-width="{width}" fill="none"/>"#)
        .expect("string");
}

/// A conservative text box at the actual baseline, shared across layers.
/// A grid alone misses neighboring labels on opposite sides of a cell edge.
#[derive(Default)]
pub(super) struct Labels(Vec<(f64, f64, f64)>);

impl Labels {
    pub(super) fn reserve(&mut self, hit: &Hit) -> bool {
        let length = hit.label.chars().count();
        let half = 6.5 * f64::lossy_from(length) + 5.;
        let (x, y) = (hit.x, hit.label_y());
        if length > 18
            || x < half
            || x + half > 1000.
            || self.0.iter().any(|(u, v, w)| (x - u).abs() < half + w && (y - v).abs() < 24.)
        {
            return false;
        }
        self.0.push((x, y, half));
        true
    }
}

impl Hit {
    pub fn contains(&self, x: f64, y: f64) -> bool {
        let (u, v) = self.other.unwrap_or((self.x, self.y));
        if let Some((w, h)) = self.cell {
            return (x - self.x).abs() <= w && (y - self.y).abs() <= h;
        }
        let r = self.size.max(8.);
        match self.mark {
            Mark::Bar => {
                (x - self.x).abs() <= self.size / 2. && (v.min(self.y) - 3.0..=v.max(self.y) + 3.0).contains(&y)
            }
            Mark::Rectangle => {
                (u.min(self.x) - r..=u.max(self.x) + r).contains(&x)
                    && (v.min(self.y) - r..=v.max(self.y) + r).contains(&y)
            }
            Mark::Arrow | Mark::Network | Mark::Line | Mark::Path => {
                let (dx, dy) = (u - self.x, v - self.y);
                let t = (((x - self.x) * dx + (y - self.y) * dy) / (dx * dx + dy * dy).max(0.01)).clamp(0., 1.);
                (x - self.x - dx * t).hypot(y - self.y - dy * t) <= r
            }
            Mark::Point | Mark::Text => (x - self.x).hypot(y - self.y) <= r,
        }
    }

    fn draw(&self, out: &mut String, palette: &Palette) {
        let (x, y, r) = (self.x, self.y, self.size);
        let color = format!("#{:06x}", palette.colors.get(self.color % 6).expect("six colors"));
        let link = self.other;
        match self.mark {
            Mark::Rectangle | Mark::Bar => {
                let (a, b, w, h) = if self.mark == Mark::Bar {
                    let base = link.map_or(y, |(_, v)| v);
                    (x - r / 2., y.min(base), r, (y - base).abs().max(1.))
                } else if let Some((w, h)) = self.cell {
                    (x - w, y - h, 2. * w, 2. * h)
                } else if let Some((u, v)) = link {
                    (x.min(u), y.min(v), (x - u).abs().max(1.), (y - v).abs().max(1.))
                } else {
                    (x - r * 2., y - r, 4. * r, 2. * r)
                };
                let alpha = self.intensity.unwrap_or(0.8);
                write!(out, r#"<rect x="{a}" y="{b}" width="{w}" height="{h}" fill="{color}" opacity="{alpha}"/>"#)
                    .expect("string");
            }
            Mark::Point => point(out, x, y, r, &color, self.color),
            Mark::Text => {}
            Mark::Line | Mark::Path | Mark::Arrow | Mark::Network => {
                if let Some((u, v)) = link {
                    let stroke = if self.mark == Mark::Line { format!("#{:06x}", palette.ink) } else { color.clone() };
                    segment(out, (x, y), (u, v), &stroke, (r * 0.4).max(1.));
                    if self.mark == Mark::Arrow {
                        let angle = (v - y).atan2(u - x);
                        for sign in [-0.48, 0.48] {
                            let end = (u - 11. * (angle + sign).cos(), v - 11. * (angle + sign).sin());
                            segment(out, (u, v), end, &color, 2.);
                        }
                    }
                }
                if self.points || self.mark == Mark::Network {
                    point(out, x, y, r, &color, self.color);
                }
            }
        }
    }

    fn label_y(&self) -> f64 {
        // Keep topmost labels below the chapter band.
        let dy = if self.mark == Mark::Text || self.cell.is_some() {
            6.
        } else if self.y < TOP + 20. {
            25.
        } else {
            -12.
        };
        self.y + dy
    }

    fn draw_label(&self, out: &mut String) {
        if !self.label.is_empty() {
            text(out, self.x, self.label_y(), "middle", &self.label, 18);
        }
    }
}

impl Graphic {
    pub fn svg(&self, palette: &Palette) -> String {
        let ink = format!("#{:06x}", palette.ink);
        let mut out = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="520" font-family="'Source Serif 4'" font-size="20" fill="{ink}"><rect width="1000" height="520" fill="#{:06x}"/>"##,
            palette.paper
        );
        for (h, n, label) in &self.ticks {
            if *h {
                text(&mut out, *n, 466., "middle", label, 12);
            } else {
                text(&mut out, LEFT - 12., n + 5., "end", label, 15);
                out.push_str(r#"<g opacity="0.14">"#);
                segment(&mut out, (LEFT, *n), (LEFT + WIDTH, *n), &ink, 1.);
                out.push_str("</g>");
            }
        }
        for (i, (x, label)) in self.markers.iter().take(6).enumerate() {
            out.push_str(r#"<g stroke-dasharray="4 6" opacity="0.5">"#);
            segment(&mut out, (*x, TOP), (*x, TOP + HEIGHT), &ink, 1.);
            out.push_str("</g>");
            text(&mut out, *x, TOP - 23. - f64::lossy_from(i % 2) * 22., "middle", label, 15);
        }
        if self.nodes.is_empty() {
            segment(&mut out, (LEFT, TOP), (LEFT, TOP + HEIGHT), &ink, 1.);
            segment(&mut out, (LEFT, TOP + HEIGHT), (LEFT + WIDTH, TOP + HEIGHT), &ink, 1.);
        }
        let axis =
            |h| self.titles.iter().filter(|(a, _)| *a == h).map(|(_, s)| s.as_str()).collect::<Vec<_>>().join(" / ");
        text(&mut out, 515., 501., "middle", &axis(true), 75);
        text(&mut out, 12., 21., "start", &axis(false), 24);
        if let Some(key) = &self.heat_key {
            text(&mut out, 900., 21., "end", key, 30);
        }
        for (i, label) in self.legend.iter().take(6).enumerate() {
            let x = 228. + 128. * f64::lossy_from(i);
            point(&mut out, x, 16., 5., &format!("#{:06x}", palette.colors.get(i).expect("six colors")), i);
            text(&mut out, x + 10., 21., "start", label, 13);
        }
        for hit in &self.hits {
            hit.draw(&mut out, palette);
        }
        write!(out, r##"<g stroke="#{:06x}" stroke-width="3" paint-order="stroke fill">"##, palette.paper)
            .expect("string");
        for hit in &self.hits {
            hit.draw_label(&mut out);
        }
        out.push_str("</g>");
        for ((x, y), label) in self.nodes.iter().take(18) {
            point(&mut out, *x, *y, 5., &ink, 0);
            text(&mut out, *x, *y - 11., "middle", label, 16);
        }
        out.push_str("</svg>");
        out
    }

    pub fn png(&self, palette: &Palette) -> Result<Vec<u8>, String> {
        let font_resolver = usvg::FontdbResolver::new(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_font_data(include_bytes!("../../../longhand/fonts/SourceSerif4-Regular.ttf").to_vec());
            db
        });
        let options = usvg::Options::default();
        let resolvers = usvg::Resolvers {
            font: &font_resolver,
            ..usvg::Resolvers::default()
        };
        let tree = usvg::Tree::from_str(&self.svg(palette), &options, &resolvers).map_err(|e| e.to_string())?;
        let mut pixmap = tiny_skia::Pixmap::new(1500, 780).ok_or("Cannot allocate the chart preview.")?;
        resvg::render(&tree, tiny_skia::Transform::from_scale(1.5, 1.5), &mut pixmap.as_mut());
        pixmap.encode_png().map_err(|e| e.to_string())
    }
}
