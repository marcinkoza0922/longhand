//! The raster preview and hit regions come from the same layout. The mark
//! picker and source table provide keyboard access even to overlapping marks.

use std::{cell::Cell, rc::Rc};

use super::{Browser, controls::choose, first_page};
use crate::binder::BinderRef;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::views::{Palette, Select};

pub(super) fn palette(cx: &App) -> Palette {
    let rgb = |c: Hsla| u32::from(c.to_rgb()) >> 8;
    Palette {
        ink: rgb(cx.theme().foreground),
        paper: rgb(cx.theme().background),
        colors: std::array::from_fn(|i| rgb(crate::theme::semantic_color_at(i, cx))),
    }
}

impl Browser {
    fn zoom(&mut self, delta: f32, cx: &mut Context<Self>) {
        let Some(d) = &mut self.custom else { return };
        d.zoom = (d.zoom + delta).clamp(0.6, 3.);
        self.persist_chart(cx);
        cx.notify();
    }

    pub(super) fn persist_chart(&self, cx: &mut Context<Self>) {
        let Some(d) = self.custom.as_ref().filter(|d| d.before.is_some()) else { return };
        self.workspace
            .update(cx, |ws, cx| {
                let mut t = toml::Table::new();
                t.insert("zoom".into(), toml::Value::Float(f64::from(d.zoom)));
                if let Some(link) =
                    d.selected.and_then(|i| d.preview.as_ref()?.tables.get(&d.source)?.rows.get(i)?.sources.first())
                {
                    t.insert("source".into(), d.source.clone().into());
                    t.insert("link".into(), link.id.clone().into());
                }
                ws.view_states.insert(format!("custom-{}", d.view.id), t);
                ws.persist_ui_state(cx);
            })
            .ok(); // Closed.
    }

    fn mark(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Some(d) = &mut self.custom else { return };
        let Some(hit) = d.preview.as_ref().and_then(|p| p.graphic.hits.get(index)) else { return };
        let row = hit.row;
        let inspect = hit.select == Some(Select::Inspect);
        d.selected = Some(row);
        d.source.clone_from(&hit.source);
        d.endpoint.clone_from(&hit.end);
        self.query = d.active_query();
        self.page = first_page();
        self.page.offset = row / self.page.limit * self.page.limit;
        let ix = row - self.page.offset;
        self.detail = None;
        self.show_page();
        if self.custom.as_ref().is_some_and(|d| d.endpoint.is_some()) || inspect {
            self.detail = Some(ix);
            self.persist_chart(cx);
        } else {
            self.inspect(ix, w, cx);
        }
        cx.notify();
    }

    pub(super) fn open_endpoint(&self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.custom.as_ref().and_then(|d| d.endpoint.clone()) else { return };
        let browser = cx.entity();
        w.close_dialog(cx);
        self.workspace
            .update(cx, |ws, cx| {
                if ws.project.document(&id).is_some() {
                    ws.leave_place(cx);
                    ws.open_item(BinderRef::Document(id), true, w, cx);
                    ws.remember_browser(browser);
                }
            })
            .ok(); // Closed.
    }

    fn marks(&self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.custom.as_ref().and_then(|d| d.preview.as_ref()) else { return };
        let items = p
            .graphic
            .hits
            .iter()
            .enumerate()
            .filter_map(|(ix, h)| {
                let row = p.tables.get(&h.source)?.rows.get(h.row)?;
                let label = row.sources.first().map_or("Total", |l| l.id.as_str());
                let end = h.end.as_ref().map_or(String::new(), |id| format!(" → {id}"));
                Some((format!("{} · {} · {label}{end}", ix + 1, h.source), ix))
            })
            .collect();
        choose("Inspect mark", items, w, cx, |b, ix, w, cx| b.mark(ix, w, cx));
    }

    pub(super) fn graphic(&self, w: &Window, table: Div, cx: &mut Context<Self>) -> Div {
        let Some(d) = &self.custom else { return table };
        let Some(image) = &d.image else { return table };
        if self.detail.is_some() {
            return table;
        }
        let wide = w.viewport_size().width >= px(1150.);
        let fit = if wide { px(540.) } else { (w.viewport_size().width - px(144.)).min(px(1000.)).max(px(340.)) };
        let width = fit * d.zoom;
        let height = width * 0.52;
        let origin = Rc::new(Cell::new(Point::default()));
        let read = origin.clone();
        let chart = div()
            .id("custom-chart")
            .debug_selector(|| "custom-chart".into())
            .relative()
            .flex_none()
            .w(width)
            .h(height)
            .cursor_pointer()
            .child(img(image.clone()).w(width).h(height))
            .child(
                canvas(move |bounds, _, _| origin.set(bounds.origin), |_, (), _, _| ())
                    .absolute()
                    .left_0()
                    .top_0()
                    .size_full(),
            )
            .on_click(cx.listener(move |b, event: &ClickEvent, w, cx| {
                let point = event.position() - read.get();
                let scale = f64::from(f32::from(width)) / 1000.;
                let (x, y) = (f64::from(f32::from(point.x)) / scale, f64::from(f32::from(point.y)) / scale);
                if let Some(p) = b.custom.as_ref().and_then(|d| d.preview.as_ref())
                    && let Some(i) = p.graphic.hits.iter().rposition(|h| h.contains(x, y))
                {
                    b.mark(i, w, cx);
                }
            }));
        let controls = h_flex()
            .gap_2()
            .child(
                Button::new("view-toggle")
                    .small()
                    .outline()
                    .label(if d.table { "Chart" } else { "Table" })
                    .debug_selector(|| "view-toggle".into())
                    .on_click(cx.listener(|b, _, _, cx| {
                        if let Some(d) = &mut b.custom {
                            d.table = !d.table;
                        }
                        cx.notify();
                    })),
            )
            .child(
                Button::new("view-marks")
                    .small()
                    .outline()
                    .label("Inspect mark…")
                    .debug_selector(|| "view-marks".into())
                    .on_click(cx.listener(|b, _, w, cx| b.marks(w, cx))),
            )
            .child(
                Button::new("view-minus")
                    .small()
                    .ghost()
                    .label("−")
                    .on_click(cx.listener(|b, _, _, cx| b.zoom(-0.2, cx))),
            )
            .child(format!("{:.0}%", d.zoom * 100.))
            .child(
                Button::new("view-plus")
                    .small()
                    .ghost()
                    .label("+")
                    .on_click(cx.listener(|b, _, _, cx| b.zoom(0.2, cx))),
            );
        let mut body = v_flex().gap_1().flex_1().min_h_0().child(controls);
        if d.table {
            body = body.child(table);
        } else {
            let chart = div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .h_full()
                .child(chart)
                .overflow_scrollbar()
                .id("chart-scroll");
            if wide {
                body = body.child(
                    h_flex()
                        .gap_2()
                        .flex_1()
                        .min_h_0()
                        .items_stretch()
                        .child(chart)
                        .child(div().w(px(485.)).min_h_0().h_full().flex().flex_col().child(table)),
                );
            } else {
                body = body.child(chart);
            }
        }
        body
    }
}
