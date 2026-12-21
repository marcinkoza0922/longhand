//! Compatible chart choices and layer editing share the TOML definition.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, Sizable as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::dataset::Column;
use longhand_core::views::{Binding, Chart, Kind, Mark};

use super::{Browser, controls::choose};

#[derive(Clone, Copy)]
enum Edit {
    Add,
    Up,
    Down,
    Toggle,
    Mark,
    Remove,
    Toml,
}

impl Browser {
    fn output_columns(&self) -> Vec<Column> {
        self.result
            .as_ref()
            .and_then(|t| t.as_ref().ok())
            .map_or_else(|| self.choices.columns.clone(), |t| t.columns.clone())
    }

    fn chart(&self, w: &mut Window, cx: &mut Context<Self>) {
        let columns = self.output_columns();
        let options = Kind::ALL
            .into_iter()
            .map(|k| {
                let available = [true, false].into_iter().all(|x| columns.iter().any(|c| k.compatible(c, x)));
                let label = if available { format!("{k:?}") } else { format!("{k:?} · {}", k.needs()) };
                (label, k)
            })
            .collect();
        choose("Chart type", options, w, cx, |b, kind, w, cx| {
            if kind == Kind::Table {
                if let Some(d) = &mut b.custom {
                    d.view.chart = None;
                }
                b.changed(cx);
                return;
            }
            let columns = b.output_columns();
            let options = |x| {
                columns
                    .iter()
                    .filter(|c| kind.compatible(c, x))
                    .map(|c| (format!("{} · {}", c.label, c.key), c.key.clone()))
                    .collect::<Vec<_>>()
            };
            let (xs, ys) = (options(true), options(false));
            if xs.is_empty() || ys.is_empty() {
                if let Some(d) = &mut b.custom {
                    d.message = kind.needs().into();
                }
                cx.notify();
                return;
            }
            choose("Horizontal axis", xs, w, cx, move |b, x, w, cx| {
                if kind == Kind::Distribution {
                    return b.set_chart(Chart::new(kind, x, "value".into()), cx);
                }
                choose("Vertical axis", ys, w, cx, move |b, y, _, cx| b.set_chart(Chart::new(kind, x, y), cx));
            });
        });
    }

    fn set_chart(&mut self, chart: Chart, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.custom {
            chart.group_counts(&mut self.query);
            d.view.chart = Some(chart);
            d.table = false;
            d.message.clear();
        }
        self.changed(cx);
    }

    fn style(&self, color: bool, w: &mut Window, cx: &mut Context<Self>) {
        let mut options = vec![("None".into(), None)];
        options.extend(self.output_columns().into_iter().filter(|c| !c.list).map(|c| (c.label, Some(c.key))));
        choose(if color { "Color by" } else { "Label by" }, options, w, cx, move |b, field, _, cx| {
            if let Some(chart) = b.custom.as_mut().and_then(|d| d.view.chart.as_mut()) {
                if color {
                    chart.point_color = field;
                } else {
                    chart.label = field;
                }
            }
            b.changed(cx);
        });
    }

    fn layers(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let columns = self.output_columns();
        let Some(d) = &mut self.custom else { return };
        if d.view.layers.is_empty() {
            if let Err(e) = d.view.expose(&columns) {
                d.message = e;
                cx.notify();
                return;
            }
            d.source = "data".into();
            self.query = d.active_query();
            self.changed(cx);
            return;
        }
        let mut options = Vec::new();
        for (i, layer) in d.view.layers.iter().enumerate() {
            for (op, label) in [
                (Edit::Toggle, if layer.hidden { "Show" } else { "Hide" }),
                (Edit::Mark, "Change mark"),
                (Edit::Add, "Add a copy"),
                (Edit::Up, "Move up"),
                (Edit::Down, "Move down"),
                (Edit::Toml, "Edit bindings in TOML"),
                (Edit::Remove, "Remove"),
            ] {
                options.push((format!("{} · {} · {:?} · {label}", i + 1, layer.source, layer.mark), (i, op)));
            }
        }
        choose("Edit layers", options, w, cx, |b, (i, op), w, cx| {
            let Some(d) = &mut b.custom else { return };
            let layers = &mut d.view.layers;
            let count = layers.len();
            let Some(layer) = layers.get_mut(i) else { return };
            match op {
                Edit::Toggle => layer.hidden = !layer.hidden,
                Edit::Up => layers.swap(i, i.saturating_sub(1)),
                Edit::Down => layers.swap(i, (i + 1).min(count - 1)),
                Edit::Remove => {
                    if count > 1 {
                        layers.remove(i);
                    } else {
                        d.message = "Keep one layer or start another view.".into();
                    }
                }
                Edit::Toml => return b.edit_toml(w, cx),
                Edit::Add | Edit::Mark => {
                    let choices = [
                        Mark::Point,
                        Mark::Line,
                        Mark::Rectangle,
                        Mark::Text,
                        Mark::Arrow,
                        Mark::Path,
                        Mark::Bar,
                        Mark::Network,
                    ]
                    .into_iter()
                    .map(|m| (format!("{m:?}"), m))
                    .collect();
                    return choose("Mark", choices, w, cx, move |b, mark, _, cx| {
                        let Some(d) = &mut b.custom else { return };
                        let layers = &mut d.view.layers;
                        let Some(layer) = layers.get_mut(i) else { return };
                        let mut new = layer.clone();
                        new.mark = mark;
                        new.hidden = false;
                        if mark == Mark::Text && new.label.is_none() {
                            new.label = new.y.field.as_ref().map(|s| Binding::column(s, None));
                        }
                        if matches!(op, Edit::Add) {
                            layers.insert(i + 1, new);
                        } else {
                            *layer = new;
                        }
                        b.changed(cx);
                    });
                }
            }
            b.changed(cx);
        });
    }

    pub(super) fn design_bar(&self, cx: &mut Context<Self>) -> Div {
        let mut bar = h_flex().gap_1().flex_wrap();
        let Some(d) = &self.custom else { return bar };
        let layered = !d.view.layers.is_empty();
        let ready = self.result.as_ref().is_some_and(Result::is_ok) && d.raw.is_none();
        bar = bar.child(div().max_w(px(230.)).truncate().font_semibold().child(d.view.name.clone()));
        if d.review.is_none() {
            bar = bar
                .when(!layered, |v| {
                    v.child(
                        Button::new("view-chart")
                            .small()
                            .outline()
                            .label(d.view.chart.as_ref().map_or("Chart…".into(), |c| format!("{:?}…", c.kind)))
                            .debug_selector(|| "view-chart".into())
                            .on_click(cx.listener(|b, _, w, cx| b.chart(w, cx))),
                    )
                })
                .when(d.view.chart.is_some(), |v| {
                    v.child(
                        Button::new("view-label")
                            .small()
                            .ghost()
                            .label("Labels")
                            .on_click(cx.listener(|b, _, w, cx| b.style(false, w, cx))),
                    )
                    .child(
                        Button::new("view-color")
                            .small()
                            .ghost()
                            .label("Color")
                            .on_click(cx.listener(|b, _, w, cx| b.style(true, w, cx))),
                    )
                })
                .when(layered || d.view.chart.is_some(), |v| {
                    v.child(
                        Button::new("view-layers")
                            .small()
                            .ghost()
                            .label(if layered { "Layers…" } else { "Expose layers" })
                            .on_click(cx.listener(|b, _, w, cx| b.layers(w, cx))),
                    )
                })
                .child(
                    Button::new("view-toml")
                        .small()
                        .outline()
                        .label("Edit TOML")
                        .debug_selector(|| "view-toml".into())
                        .on_click(cx.listener(|b, _, w, cx| b.edit_toml(w, cx))),
                )
                .child(
                    Button::new("view-save")
                        .small()
                        .primary()
                        .label("Save…")
                        .disabled(!ready)
                        .debug_selector(|| "view-save".into())
                        .on_click(cx.listener(|b, _, w, cx| b.save(false, w, cx))),
                )
                .when(d.before.is_some(), |v| {
                    v.child(
                        Button::new("view-copy")
                            .small()
                            .ghost()
                            .label("Duplicate")
                            .disabled(!ready)
                            .on_click(cx.listener(|b, _, w, cx| b.save(true, w, cx))),
                    )
                    .child(
                        Button::new("view-delete")
                            .small()
                            .ghost()
                            .label("Delete")
                            .disabled(d.raw.is_some())
                            .on_click(cx.listener(|b, _, w, cx| b.delete(w, cx))),
                    )
                });
        } else {
            bar = bar.child("Proposal preview · decide in Project review");
        }
        if layered {
            bar = bar.child(
                Button::new("view-source").small().outline().label(format!("Table · {}", d.source)).on_click(
                    cx.listener(|b, _, w, cx| {
                        let Some(d) = &b.custom else { return };
                        let choices = d.view.sources.keys().map(|s| (s.clone(), s.clone())).collect();
                        choose("Source table", choices, w, cx, |b, key, _, cx| b.switch_source(key, cx));
                    }),
                ),
            );
        }
        bar
    }
}
