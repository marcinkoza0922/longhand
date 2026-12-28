//! Virtualized excerpt previews.

use super::*;

impl Workspace {
    pub(super) fn excerpt_rows(
        &mut self,
        range: std::ops::Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some((page, entries)) = self.quotations(cx) else {
            return Vec::new();
        };
        let focused = self.panels.excerpts.focus.is_focused(window);
        let theme = cx.theme();
        #[cfg(test)]
        {
            self.panels.excerpts.rows += range.len();
        }
        entries
            .get(range)
            .unwrap_or_default()
            .iter()
            .map(|entry| {
                let id = entry.id.clone();
                let selected = id == self.panels.excerpts.selected;
                let label = preview(&entry.text);
                let host = WebAddress::parse(&entry.source.url)
                    .map_or_else(|_| String::new(), |url| url.ascii_host().to_owned());
                let hover = theme.list_hover;
                v_flex()
                    .id(SharedString::from(id.clone()))
                    .debug_selector(|| format!("excerpt-{id}"))
                    .accessibility_id(id.clone())
                    .aria_label(format!("{label} {host}"))
                    .aria_selected(selected)
                    .w_full()
                    .p_2()
                    .border_1()
                    .border_color(transparent_black())
                    .rounded(theme.radius)
                    .cursor_pointer()
                    .when(selected, |row| row.bg(theme.list_active))
                    .when(selected && focused, |row| {
                        row.border_color(theme.list_active_border)
                    })
                    .when(!selected, |row| row.hover(|row| row.bg(hover)))
                    .child(div().truncate().child(label))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .truncate()
                            .child(host),
                    )
                    .on_click(cx.listener(move |ws, _, window, cx| {
                        ws.select_excerpt(page, &id, true, window, cx)
                    }))
                    .into_any_element()
            })
            .collect()
    }

}
