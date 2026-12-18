//! A scrollable table with independent pages for the sources of a calculation.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::dataset::{Query, Scope, Table};
use serde_json::Value;

use super::{Browser, controls::op_label};

fn display(v: &Value) -> String {
    match v {
        Value::Null => "Missing".into(),
        Value::Bool(b) => if *b { "Yes" } else { "No" }.into(),
        Value::Array(items) => items.iter().map(display).collect::<Vec<_>>().join(", "),
        Value::String(s) => s.clone(),
        Value::Object(_) if v.get("at").is_some() => longhand_core::fields::Field::input(v),
        Value::Number(_) | Value::Object(_) => v.to_string(),
    }
}

fn cell(text: String) -> Div {
    div().flex_none().w(px(152.)).px_2().py_1().truncate().child(text)
}

impl Browser {
    fn toolbar(&self, cx: &mut Context<Self>) -> Div {
        let q = &self.query;
        let source = self.choices.sources.iter()
            .find(|(_, s, id)| *s == q.source && id.as_ref() == q.entry_type.as_ref().or(q.level.as_ref()))
            .map_or("Choose dataset", |(name, _, _)| name.as_str());
        let scope = self.choices.scopes.iter().find(|(_, s, id)| *s == q.scope && id == &q.book)
            .map_or("Choose scope", |(name, _, _)| name.as_str());
        let scope = if q.scope == Scope::CurrentBook && q.book.is_none() && self.custom.is_some() {
            "Current book"
        } else { scope };
        h_flex().gap_1().flex_wrap()
            .child(Button::new("dataset-source").small().primary().label(source.to_owned())
                .debug_selector(|| "dataset-source".into())
                .on_click(cx.listener(|view, _, w, cx| view.source(w, cx))))
            .child(Button::new("dataset-scope").small().outline().label(scope.to_owned())
                .on_click(cx.listener(|view, _, w, cx| view.scope(w, cx))))
            .child(self.columns_button(cx))
            .child(Button::new("dataset-filter").small().outline().label("Add filter")
                .on_click(cx.listener(|view, _, w, cx| view.filter(w, cx))))
            .child(Button::new("dataset-group").small().outline().label("Group by")
                .debug_selector(|| "dataset-group".into())
                .on_click(cx.listener(|view, _, w, cx| view.group(w, cx))))
            .child(Button::new("dataset-calculate").small().outline().label("Calculate")
                .on_click(cx.listener(|view, _, w, cx| view.measure(w, cx))))
            .child(Button::new("dataset-sort").small().outline().label("Order")
                .on_click(cx.listener(|view, _, w, cx| view.order(w, cx))))
            .when(self.choices.columns.iter().any(|c| c.list), |bar| {
                bar.child(Button::new("dataset-expand").small().outline().label("Expand list")
                    .on_click(cx.listener(|view, _, w, cx| view.expand(w, cx))))
            })
            .child(Button::new("dataset-reset").small().ghost().label("Reset")
                .on_click(cx.listener(|view, _, _, cx| {
                    view.query = Query {
                        scope: view.query.scope, book: view.query.book.clone(),
                        level: view.query.level.clone(), entry_type: view.query.entry_type.clone(), ..super::initial(view.query.source)
                    };
                    view.changed(cx);
                })))
    }

    fn conditions(&self, cx: &mut Context<Self>) -> Div {
        let q = &self.query;
        let mut description = vec![q.source.row().to_owned()];
        if let Some(key) = &q.expand {
            description.push(format!("Expanded by {key}"));
        }
        if !q.group_by.is_empty() {
            description.push(format!("Grouped by {}", q.group_by.join(", ")));
        }
        if let Some(m) = &q.measure {
            description.push(m.clone());
        }
        if let Some(n) = q.window { description.push(format!("{n} rows")); }
        if let Some(key) = &q.order { description.push(format!("Order by {key}")); }
        let mut bar = h_flex().gap_1().flex_wrap();
        for (ix, condition) in q.filter.iter().enumerate() {
            let val = if condition.value.is_null() { String::new() } else { display(&condition.value) };
            let name = format!("{} {} {val}", condition.field, op_label(condition.op));
            if self.custom.as_ref().is_some_and(|d| d.review.is_some()) {
                bar = bar.child(div().px_2().child(name));
                continue;
            }
            let name = format!("{name}  ×");
            bar = bar.child(Button::new(("dataset-remove", ix)).small().ghost().label(name)
                .on_click(cx.listener(move |view, _, _, cx| {
                    if ix < view.query.filter.len() {
                        view.query.filter.remove(ix);
                        view.changed(cx);
                    }
                })));
        }
        v_flex().gap_1().text_xs().text_color(cx.theme().muted_foreground)
            .child(description.join("   ·   ")).when(!q.filter.is_empty(), |v| v.child(bar))
    }

    fn rows(&self, table: &Table, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let border = cx.theme().border;
        let width = 128. + 152. * f32::from(u16::try_from(table.columns.len()).unwrap_or(u16::MAX));
        let mut header = h_flex().text_color(cx.theme().muted_foreground).font_semibold()
            .border_b_1().border_color(border).child(div().w(px(128.)).pl_2().child("Source"));
        for col in &table.columns {
            header = header.child(cell(col.label.clone()));
        }
        let mut content = v_flex().w(px(width)).child(header);
        for (ix, row) in table.rows.iter().enumerate() {
            let n = row.source_count;
            let label = if n == 1 {
                if self.custom.is_some() && self.query.measure.is_some() { "1 source".into() } else { "Open".into() }
            } else { format!("{n} sources") };
            let open = Button::new(("dataset-open", ix)).small().ghost().label(label).disabled(n == 0)
                .debug_selector(move || format!("dataset-open-{ix}"))
                .on_click(cx.listener(move |view, _, window, cx| view.inspect(ix, window, cx)));
            let mut line = h_flex().border_b_1().border_color(border)
                .when(self.custom.as_ref().is_some_and(|d| d.selected == Some(self.page.offset+ix)), |line| line.bg(cx.theme().list_active))
                .child(div().flex_none().w(px(128.)).child(open));
            for col in &table.columns {
                line = line.child(cell(row.values.get(&col.key).map(display).unwrap_or_default()));
            }
            content = content.child(line);
        }
        v_flex()
            .debug_selector(|| "dataset-rows".into())
            .flex_1()
            .min_h_0()
            .child(content)
            .when(table.total_rows == 0, |v| {
                v.child(div().p_3().child("No matches. Try another scope or clear a filter."))
            })
            .overflow_scrollbar()
            .id("dataset-rows")
    }

    pub(super) fn inspect(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Ok(table)) = &self.result else { return };
        let Some(row) = table.rows.get(ix) else { return };
        if let Some(d) = &mut self.custom {
            d.selected = Some(ix + self.page.offset);
            self.persist_chart(cx);
        }
        let aggregate = self.custom.is_some() && self.query.measure.is_some();
        if !aggregate && row.source_count == 1 && let Some(link) = row.sources.first() {
            return self.follow(link, window, cx);
        }
        self.detail = Some(ix);
        self.page.source_offset = 0;
        cx.notify();
    }

    fn table(&self, table: &Table, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let mut body = v_flex().flex_1().min_h_0().gap_2()
            .children(table.warnings.iter().take(3).map(|s| div().text_xs().child(s.clone())));
        let (start, limit, total, shown) = if let Some(ix) = self.detail.and_then(|ix| table.rows.get(ix)) {
            let links = ix.sources.iter().enumerate().map(|(n, link)| {
                let link = link.clone();
                Button::new(("dataset-link", n)).small().outline().label(link.id.clone())
                    .on_click(cx.listener(move |view, _, window, cx| view.follow(&link, window, cx)))
            });
            if self.custom.is_some() {
                let values = table.columns.iter().filter_map(|c| Some(format!("{} · {}",c.label,display(ix.values.get(&c.key)?))))
                    .collect::<Vec<_>>().join("   ");
                body = body.child(
                    div()
                        .max_h(px(68.))
                        .pr_3()
                        .text_xs()
                        .child(values)
                        .overflow_y_scrollbar()
                        .id("view-values"),
                );
            }
            body = body.child(h_flex().gap_2().flex_wrap()
                .child(Button::new("dataset-return").small().ghost().label("Back to results")
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.detail = None;
                        view.page.source_offset = 0;
                        if let Some(d) = &mut view.custom { d.endpoint = None; view.show_page(); cx.notify(); }
                        else { view.run(cx); }
                    })))
                .child(format!("{} contributing rows", ix.source_count))
                .when(self.custom.is_some() && ix.sources.iter().any(|l| l.scene.is_some()), |bar| bar.child(
                    Button::new("view-highlight").small().outline().label("Highlight in outline")
                        .on_click(cx.listener(|b,_,w,cx| b.highlight(w,cx)))))
                .when_some(self.custom.as_ref().and_then(|d| d.endpoint.clone()),|bar,id| bar.child(
                    Button::new("view-end").small().outline().label(format!("Open end · {id}"))
                        .on_click(cx.listener(|b,_,w,cx| b.open_endpoint(w,cx))))))
                .child(
                    v_flex()
                        .flex_1()
                        .min_h_0()
                        .gap_1()
                        .pr_3()
                        .children(links)
                        .overflow_y_scrollbar()
                        .id("dataset-links"),
                );
            (self.page.source_offset, self.page.source_limit, ix.source_count, ix.sources.len())
        } else {
            body = body.child(self.rows(table, cx));
            (self.page.offset, self.page.limit, table.total_rows, table.rows.len())
        };
        let range = if shown == 0 { "0".into() } else { format!("{}–{}", start + 1, start + shown) };
        let revision = table.revision.get(..8).unwrap_or_default();
        body.child(h_flex().gap_2().text_xs().text_color(muted)
            .child(format!("{} matches   ·   {range} of {total}   ·   Saved revision {revision}", table.matched))
            .child(div().flex_1())
            .child(Button::new("dataset-prev").small().outline().label("Previous").disabled(start == 0)
                .on_click(cx.listener(move |view, _, _, cx| view.turn(start.saturating_sub(limit), cx))))
            .child(Button::new("dataset-next").small().outline().label("Next").disabled(start + shown >= total)
                .on_click(cx.listener(move |view, _, _, cx| view.turn(start + limit, cx)))))
    }

    fn turn(&mut self, offset: usize, cx: &mut Context<Self>) {
        if self.detail.is_some() { self.page.source_offset = offset; } else { self.page.offset = offset; }
        if self.custom.is_some() { self.show_page(); cx.notify(); }
        else { self.run(cx); }
    }
}

impl Render for Browser {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = self.toolbar(cx);
        let conditions = self.conditions(cx);
        let mut body = v_flex().track_focus(&self.focus).size_full().gap_2().text_sm();
        if let Some(d) = &self.custom {
            body = body.child(self.design_bar(cx));
            if d.review.is_none() && d.raw.is_none() { body = body.child(controls); }
            if let Some(p) = &d.preview {
                let book = p.tables.get(&d.source).and_then(|t| t.book.as_ref());
                let scope = match self.query.scope {
                    Scope::CurrentBook => "Current book",
                    Scope::Project => "Whole project",
                    Scope::Unplaced => "Unplaced scenes",
                };
                let label = book.map_or_else(|| scope.to_owned(), |id| format!("Book · {id}"));
                let mut messages = vec![label];
                messages.extend(p.warnings.iter().cloned());
                body = body.child(
                    div()
                        .max_h(px(58.))
                        .pr_3()
                        .text_xs()
                        .child(messages.join("   ·   "))
                        .overflow_y_scrollbar()
                        .id("view-warnings"),
                );
            }
            if !d.message.is_empty() && d.raw.is_none() { body = body.child(div().text_xs().child(d.message.clone())); }
        } else { body = body.child(controls); }
        body = body.child(conditions);
        match &self.result {
            None => body = body.child(div().flex_1().child("Updating from the saved draft…")),
            Some(Err(message)) => {
                body = body.child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .pr_3()
                        .text_color(cx.theme().danger)
                        .child(message.clone())
                        .overflow_y_scrollbar()
                        .id("view-error"),
                );
            }
            Some(Ok(table)) => body = body.child(self.graphic(window,self.table(table,cx),cx)),
        }
        body.child(h_flex().gap_2().justify_end()
            .child(Button::new("dataset-refresh").small().ghost().label("Refresh")
                .on_click(cx.listener(|view, _, _, cx| view.changed(cx))))
            .when(self.custom.is_some() && self.result.is_none(), |bar| bar.child(
                Button::new("view-cancel").small().outline().label("Cancel")
                    .on_click(cx.listener(|b,_,_,cx| b.cancel(cx)))))
            .child(Button::new("dataset-close").small().outline().label("Close")
                .debug_selector(|| "dataset-close".into())
                .on_click(|_, w, cx| w.close_dialog(cx))))
    }
}
