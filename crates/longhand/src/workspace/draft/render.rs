//! A searchable list of live samples and a compact formatting form.
use gpui_kit::component::popover::Popover;
use gpui_kit::component::scroll::ScrollableElement as _;

use super::*;

impl Panel {
    fn preview(&self, p: &Properties, title: &str, cx: &App) -> Div {
        let (font, missing) = draft::face(p, cx);
        let screen = Screen::current(cx);
        let hs = draft::highlight(p, cx);
        let mut sample = title.to_owned();
        if p.on("caps") {
            sample = sample.to_uppercase();
        }
        let mut hints = Vec::new();
        if missing {
            hints.push(format!("Missing {} · showing {font}", p.get("font").unwrap_or_default()));
        }
        if screen.theme && (p.ink("color").is_some() || p.ink("highlight").is_some()) {
            hints.push("Showing theme colors".into());
        }
        v_flex()
            .min_w_0()
            .flex_1()
            .gap_1()
            .child(
                div()
                    .overflow_hidden()
                    .font_family(font)
                    .text_size(px((p.number("size").unwrap_or(13.) * draft::point(cx)).clamp(10., 38.)))
                    .when(p.on("bold"), |d| d.font_weight(FontWeight::BOLD))
                    .when(p.on("italic"), |d| d.italic())
                    .when(p.on("underline"), |d| d.underline())
                    .when(p.on("strike"), |d| d.line_through())
                    .when_some(hs.color, |d, c| d.text_color(c))
                    .when_some(hs.background_color, |d, c| d.bg(c))
                    .when(p.get("align") == Some("center"), |d| d.text_center())
                    .when(p.get("align") == Some("right"), |d| d.text_right())
                    .child(sample),
            )
            .children(hints.into_iter().map(|hint| div().text_xs().text_color(cx.theme().warning).child(hint)))
    }

    fn picker(&self, cx: &mut Context<Self>) -> Div {
        let q = self.value("name", cx).to_lowercase();
        let mut rows = v_flex().gap_2().child(self.field("name", "Find style"));
        for (id, style) in self.styles.iter().filter(|(_, s)| s.name.to_lowercase().contains(&q)) {
            let (apply, edit) = (id.clone(), id.clone());
            let selector = format!("edit-style-{id}");
            let paragraph = style.paragraph;
            let kind = if paragraph { "Paragraph" } else { "Character" };
            let uses = self.counts.get(id).copied().unwrap_or_default();
            rows = rows.child(
                h_flex()
                    .gap_2()
                    .child(
                        div().flex_1().min_w_0().child(
                            Button::new(SharedString::from(format!("use-{id}")))
                                .w_full()
                                .label(style.name.clone())
                                .on_click(cx.listener(move |this, _, w, cx| this.choose(&apply, paragraph, w, cx))),
                        ),
                    )
                    .child(
                        div().w_32().flex_none().text_xs().text_color(cx.theme().muted_foreground).child(format!("{kind} · {uses} uses")),
                    )
                    .child(self.preview(&style.properties, "Dear Mara,", cx))
                    .child(
                        div().flex_none().debug_selector(move || selector.clone()).child(
                            Button::new(SharedString::from(format!("edit-{id}")))
                                .ghost()
                                .label("Edit…")
                                .on_click(cx.listener(move |this, _, w, cx| this.edit_style(&edit, w, cx))),
                        ),
                    ),
            );
        }
        rows.child(Button::new("new-style").small().label("Create from current formatting…").on_click(cx.listener(
            |this, _, w, cx| {
                this.mode = "name";
                this.put("name", "", w, cx);
                this.focus("name", w, cx);
                cx.notify();
            },
        )))
    }

    fn colors(&self, key: &'static str, label: &'static str, cx: &mut Context<Self>) -> Div {
        let panel = cx.entity().downgrade();
        let colors = draft::palette_colors(cx);
        let palette = Popover::new(SharedString::from(format!("colors-{key}")))
            .trigger(Button::new(key).label("Colors"))
            .content(move |_,_,cx| {
                let popup = cx.entity().downgrade();
                h_flex().w_80().flex_wrap().gap_1().children(colors.iter().map(|(name,hex)| {
                    let panel = panel.clone();
                    let popup = popup.clone();
                    let value = hex.clone();
                    Button::new(SharedString::from(hex.clone())).label(name.clone())
                        .tooltip(format!("{name} · {hex}"))
                        .child(div().size_3().rounded_sm().bg(draft::color(hex).unwrap_or(cx.theme().background)))
                        .on_click(move |_,w,cx|{
                            popup.update(cx,|p,cx|p.dismiss(w,cx)).ok();
                            panel.update(cx,|p,cx|p.put(key,&value,w,cx)).ok();
                        })
                }))
            });
        h_flex().items_end().gap_2().child(self.field(key,label)).child(palette)
            .child(self.choice(key,"auto","Automatic",cx))
    }

    fn fonts(&self, cx: &mut Context<Self>) -> Div {
        let query = self.value("font", cx).to_lowercase();
        let mut fonts = Screen::current(cx).fonts;
        fonts.push(crate::assets::BOOK_FONT.into());
        fonts.extend(cx.text_system().all_font_names());
        let mut seen = std::collections::BTreeSet::new();
        let mut matches = h_flex().flex_wrap().gap_1();
        for font in fonts
            .iter()
            .filter(|f| {
                (query == "mixed" || f.to_lowercase().contains(&query))
                    && longhand_core::draft::valid("font", f)
                    && seen.insert(*f)
            })
            .take(5)
        {
            matches = matches.child(self.choice("font", font, font, cx));
        }
        v_flex().gap_1().child(h_flex().child(self.field("font", "Font family"))).child(matches)
    }

    fn paragraph(&self, cx: &mut Context<Self>) -> Div {
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .gap_1()
                    .child(div().text_xs().child("Alignment"))
                    .children(["left", "center", "right", "justify"].map(|v| self.choice("align", v, v, cx))),
            )
            .child(div().text_xs().child("Indents in points · use a negative first line for a hanging indent"))
            .child(
                h_flex()
                    .gap_2()
                    .child(self.field("left", "Left"))
                    .child(self.field("right", "Right"))
                    .child(self.field("first", "First line")),
            )
            .child(div().text_xs().child("Spacing"))
            .child(
                h_flex()
                    .gap_2()
                    .child(self.field("line", "Lines (1–4)"))
                    .child(self.field("above", "Above (pt)"))
                    .child(self.field("below", "Below (pt)")),
            )
    }

    fn tabs(&self, cx: &mut Context<Self>) -> Div {
        let paragraph = self.editing.as_ref().and_then(|id| self.styles.get(id)).is_some_and(|s| s.paragraph);
        let mut tabs = h_flex().gap_1();
        for tab in ["Font", "Colors", "Paragraph"] {
            if tab == "Paragraph" && !paragraph {
                continue;
            }
            tabs = tabs.child(
                Button::new(tab).small().ghost().label(tab).when(self.tab == tab, |b| b.primary()).on_click(
                    cx.listener(move |this, _, w, cx| {
                        this.tab = tab;
                        this.focus(
                            match tab {
                                "Colors" => "color",
                                "Paragraph" => "first",
                                _ => "font",
                            },
                            w,
                            cx,
                        );
                        cx.notify();
                    }),
                ),
            );
        }
        let rows = v_flex().gap_3().child(tabs);
        match self.tab {
            "Colors" => rows.child(self.colors("color", "Text", cx)).child(self.colors("highlight", "Text background", cx)),
            "Paragraph" => rows.child(self.paragraph(cx)),
            _ => rows.child(self.fonts(cx)).child(h_flex().gap_2().child(self.field("size", "Size (pt)"))).child(
                h_flex().flex_wrap().gap_1().children(
                    [
                        ("bold", "Bold"),
                        ("italic", "Italic"),
                        ("underline", "Underline"),
                        ("strike", "Strike"),
                        ("caps", "Small caps"),
                    ]
                    .map(|(key, label)| self.choice(key, "yes", label, cx)),
                ),
            ),
        }
    }

    fn fields(&self, cx: &mut Context<Self>) -> Div {
        let mut rows = v_flex().gap_3();
        if let Some(id) = &self.editing {
            let count = self.counts.get(id).copied().unwrap_or_default();
            rows = rows.child(div().text_sm().child(format!("Saving changes all {count} uses. Empty fields inherit.")));
        }
        if self.editing.is_some() || self.mode == "name" {
            rows = rows.child(h_flex().child(self.field("name", "Style name")));
        }
        rows = match self.mode {
            "name" => rows,
            "character" | "edit" => rows.child(self.tabs(cx)),
            "font" => rows.child(self.fonts(cx)),
            "size" => rows.child(h_flex().child(self.field("size", "Points (6–144)"))),
            "color" => rows.child(self.colors("color", "Text", cx)),
            "highlight" => rows.child(self.colors("highlight", "Text background", cx)),
            _ => rows.child(self.paragraph(cx)),
        };
        if let Ok((mut p, para)) = self.read(false, cx) {
            p.overlay(&para);
            rows = rows.child(div().bg(cx.theme().background).rounded_md().p_2().child(self.preview(
                &p,
                if self.sample.is_empty() { "Dear Mara, the ship came in on the evening tide." } else { &self.sample },
                cx,
            )));
        }
        let mut footer = h_flex().justify_end().gap_2();
        if self.mode == "name" {
            for (paragraph, label) in [(false, "Save character style"), (true, "Save paragraph style")] {
                footer = footer.child(
                    div().debug_selector(move || label.to_string()).child(
                        Button::new(label)
                            .small()
                            .label(label)
                            .when(paragraph, |b| b.primary())
                            .on_click(cx.listener(move |this, _, w, cx| this.save(paragraph, w, cx))),
                    ),
                );
            }
        } else {
            footer = footer.child(
                Button::new("apply-format")
                    .primary()
                    .small()
                    .label(if self.editing.is_some() { "Save changes" } else { "Apply" })
                    .on_click(cx.listener(|this, _, w, cx| this.submit(w, cx))),
            );
        }
        rows.child(footer)
    }
}

impl Render for Panel {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = v_flex()
            .gap_3()
            .text_sm()
            .when(self.editing.is_none(), |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("Current · {}", self.current)),
                )
            })
            .child(if self.mode == "style" { self.picker(cx) } else { self.fields(cx) });
        if !self.error.is_empty() {
            root = root.child(div().text_color(cx.theme().warning).child(self.error.clone()));
        }
        root.child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("Draft formatting requires project format 6. Older Longhand versions cannot open it."),
        )
        .max_h((w.viewport_size().height - px(180.)).max(px(140.)))
        .pr_3()
        .overflow_y_scrollbar()
        .id("draft-format")
    }
}
