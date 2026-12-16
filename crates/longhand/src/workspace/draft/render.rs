//! A searchable list of live samples and a compact formatting form.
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
                        Button::new(SharedString::from(format!("use-{id}")))
                            .small()
                            .label(style.name.clone())
                            .on_click(cx.listener(move |this, _, w, cx| this.choose(&apply, paragraph, w, cx))),
                    )
                    .child(
                        div().text_xs().text_color(cx.theme().muted_foreground).child(format!("{kind} · {uses} uses")),
                    )
                    .child(self.preview(&style.properties, "Dear Mara,", cx))
                    .child(
                        div().debug_selector(move || selector.clone()).child(
                            Button::new(SharedString::from(format!("edit-{id}")))
                                .ghost()
                                .small()
                                .label("Edit…")
                                .on_click(cx.listener(move |this, _, w, cx| this.edit_style(&edit, w, cx))),
                        ),
                    ),
            );
        }
        rows.child(Button::new("new-style").small().label("Create from current formatting…").on_click(cx.listener(
            |this, _, w, cx| {
                this.picker = false;
                this.put("name", "", w, cx);
                this.focus("name", w, cx);
                cx.notify();
            },
        )))
    }

    fn colors(&self, key: &'static str, label: &'static str, cx: &mut Context<Self>) -> Div {
        let mut row = h_flex().gap_1().child(self.field(key, label)).child(self.choice(key, "auto", "Automatic", cx));
        for (name, hex) in [("Ink", "#244989"), ("Wine", "#933354"), ("Gold", "#FFDF75"), ("Mint", "#86D9B2")] {
            row = row.child(
                h_flex()
                    .gap_1()
                    .child(div().size(px(12.)).rounded_sm().bg(draft::color(hex).expect("swatch")))
                    .child(self.choice(key, hex, name, cx)),
            );
        }
        row
    }

    fn fields(&self, cx: &mut Context<Self>) -> Div {
        let screen = Screen::current(cx);
        let mut rows = v_flex().gap_2();
        if let Some(id) = &self.editing {
            let count = self.counts.get(id).copied().unwrap_or_default();
            rows = rows.child(div().text_sm().child(format!("Saving changes all {count} uses. Empty fields inherit.")));
        }
        let mut run = h_flex().gap_1().child(self.field("font", "Font")).child(self.field("size", "Size (pt)"));
        for (key, label) in [
            ("bold", "Bold"),
            ("italic", "Italic"),
            ("underline", "Underline"),
            ("strike", "Strike"),
            ("caps", "Small caps"),
        ] {
            run = run.child(self.choice(key, "yes", label, cx));
        }
        rows = rows.child(run);
        let query = self.value("font", cx).to_lowercase();
        let mut fonts = screen.fonts;
        fonts.push(crate::assets::BOOK_FONT.into());
        fonts.extend(cx.text_system().all_font_names().into_iter().map(|s| s.to_string()));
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
        rows = rows.child(matches).child(self.colors("color", "Text", cx)).child(self.colors(
            "highlight",
            "Highlight",
            cx,
        ));
        if !screen.colors.is_empty() {
            let key = if self.mode == "highlight" { "highlight" } else { "color" };
            rows = rows.child(
                h_flex()
                    .gap_1()
                    .child(div().text_xs().child(format!("Recent {key}")))
                    .children(screen.colors.iter().map(|v| self.choice(key, v, v, cx))),
            );
        }
        if !self.editing.as_ref().and_then(|id| self.styles.get(id)).is_some_and(|s| !s.paragraph) {
            rows = rows
                .child(
                    h_flex()
                        .gap_2()
                        .child(self.field("align", "Alignment"))
                        .children(["left", "center", "right", "justify"].map(|v| self.choice("align", v, v, cx)))
                        .child(self.field("line", "Line spacing")),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(self.field("left", "Left (pt)"))
                        .child(self.field("right", "Right"))
                        .child(self.field("first", "First (±)"))
                        .child(self.field("above", "Above"))
                        .child(self.field("below", "Below")),
                );
        }
        if let Ok((mut p, para)) = self.read(false, cx) {
            p.overlay(&para);
            rows = rows.child(div().bg(cx.theme().background).rounded_md().p_2().child(self.preview(
                &p,
                "Dear Mara, the ship came in on the evening tide.",
                cx,
            )));
        }
        let mut footer = h_flex().gap_2().child(self.field("name", "Style name"));
        if self.editing.is_none() {
            for (paragraph, label) in [(false, "Save character style"), (true, "Save paragraph style")] {
                footer = footer.child(
                    div().debug_selector(move || label.to_string()).child(
                        Button::new(label)
                            .small()
                            .label(label)
                            .on_click(cx.listener(move |this, _, w, cx| this.save(paragraph, w, cx))),
                    ),
                );
            }
        }
        rows.child(
            footer.child(
                Button::new("apply-format")
                    .primary()
                    .small()
                    .label(if self.editing.is_some() { "Save changes" } else { "Apply" })
                    .on_click(cx.listener(|this, _, w, cx| this.submit(w, cx))),
            ),
        )
    }
}

impl Render for Panel {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut root = v_flex().gap_3().text_sm().child(
            h_flex().justify_between().child(format!("Current · {}", self.current)).child(
                Button::new("format-tab")
                    .ghost()
                    .small()
                    .label(if self.picker { "Format…" } else { "Styles…" })
                    .on_click(cx.listener(|this, _, w, cx| {
                        this.picker = !this.picker;
                        this.editing = None;
                        this.put("name", "", w, cx);
                        cx.notify();
                    })),
            ),
        );
        root = root.child(if self.picker { self.picker(cx) } else { self.fields(cx) });
        if !self.error.is_empty() {
            root = root.child(div().text_color(cx.theme().warning).child(self.error.clone()));
        }
        root.child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child("Draft formatting requires project format 6. Older Longhand versions cannot open it."),
        )
        .id("draft-format")
        .max_h((w.viewport_size().height - px(180.)).max(px(140.)))
        .overflow_y_scroll()
    }
}
