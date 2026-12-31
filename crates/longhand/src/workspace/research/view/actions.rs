//! File actions recheck the current project copy or linked location on click.
use super::*;
use gpui_kit::component::Disableable as _;
use std::path::Path;

impl ResearchView {
    pub(super) fn file_actions(&self, preview: bool, name: String, cx: &Context<Self>) -> Div {
        let (workspace, remove_path) = (self.workspace.clone(), self.path.clone());
        h_flex()
            .gap_2()
            .flex_wrap()
            .when(preview, |row| {
                row.child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .when(self.compact_header(), |title| title.flex_basis(rems(12.)))
                        .font_semibold()
                        .truncate()
                        .text_lg()
                        .child(name),
                )
            })
            .when(self.compact_header(), |row| {
                row.children(self.notes.as_deref().ok().map(|text| self.notes_button(text, cx)))
            })
            .when(!preview || self.epub.is_some() || super::super::documents::rich(Path::new(&self.path)), |row| {
                row.child(
                    Button::new("open-file")
                        .debug_selector(|| "open-file".into())
                        .primary()
                        .small()
                        .icon(assets::IconName::ExternalLink)
                        .label("Open file")
                        .disabled(self.location.is_none())
                        .on_click(
                            cx.listener(|view, _, _, cx| view.with_file(App::open_with_system, cx)),
                        ),
                )
            })
            .child(
                Button::new("remove-research")
                    .small()
                    .ghost()
                    .label(if self.linked.is_some() {
                        "Remove link…"
                    } else {
                        "Delete file…"
                    })
                    .on_click(move |_, window, cx| {
                        workspace
                            .update(cx, |ws, cx| {
                                ws.ask_to_remove_research(remove_path.clone(), false, window, cx)
                            })
                            .ok();
                    }),
            )
            .child(
                Button::new("show-in-folder")
                    .small()
                    .label("Show in folder")
                    .on_click(cx.listener(|view, _, _, cx| view.with_file(App::reveal_path, cx))),
            )
    }

    fn with_file(&self, action: fn(&App, &Path), cx: &mut Context<Self>) {
        let (root, path) = (self.root.clone(), self.path.clone());
        let workspace = self.workspace.clone();
        let task =
            cx.background_spawn(async move { longhand_core::items::links::source(&root, &path) });
        cx.spawn(async move |_, cx| {
            match task.await {
                Ok(file) => cx.update(|cx| action(cx, &file)),
                Err(error) => {
                    // The workspace may have closed during the lookup.
                    workspace
                        .update(cx, |ws, cx| ws.report_error(error, cx))
                        .ok();
                }
            }
        })
        .detach();
    }
}
