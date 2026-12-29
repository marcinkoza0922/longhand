//! Source details stay outside the editable observations.
use super::super::prompt::PromptBox;
use super::*;
use gpui_kit::component::{
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{InputState, TextareaState},
    scroll::ScrollableElement as _,
    v_flex,
};
use longhand_core::note::bookmark::{Bookmark, browser_url};
use std::rc::Rc;

impl Workspace {
    pub(super) fn on_add_web_page(
        &mut self,
        _: &AddWebPage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.source_dialog(None, Bookmark::default(), window, cx);
    }

    fn source_dialog(
        &mut self,
        path: Option<NotePath>,
        source: Bookmark,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folder = self.new_note_place(cx);
        let research = self.research_place(cx);
        let mut line = |value: String| {
            PromptBox::Line(cx.new(|cx| InputState::new(window, cx).default_value(value)))
        };
        let address = line(source.address.clone());
        let title = path.is_none().then(|| line(String::new()));
        let author = line(source.author.clone());
        let publication = line(source.publication.clone());
        let accessed = line(source.accessed.clone());
        let excerpt = PromptBox::Text(cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 6)
                .default_value(source.excerpt.clone())
        }));
        let fields = title
            .clone()
            .map(|t| ("Title *", t))
            .into_iter()
            .chain([
                ("Author", author.clone()),
                ("Publication", publication.clone()),
                ("Date accessed", accessed.clone()),
                ("Saved excerpt", excerpt.clone()),
            ])
            .collect::<Vec<_>>();
        let heading = if path.is_some() {
            "Edit source"
        } else {
            "Add web page"
        };
        self.ask_with(
            address,
            heading.into(),
            "Web address *".into(),
            "Save",
            Rc::new(move |this, address, window, cx| {
                if browser_url(&address).is_none() {
                    return Err("Enter an HTTP or HTTPS address up to 8,192 bytes.".into());
                }
                let data = Bookmark {
                    address,
                    author: author.value(cx),
                    publication: publication.value(cx),
                    accessed: accessed.value(cx),
                    excerpt: excerpt.value(cx),
                };
                if let Some(path) = &path {
                    if data != source {
                        this.save_source(path, &source, data, cx)?;
                    }
                } else if let Some(title) = &title {
                    let name = title.value(cx);
                    if name.trim().is_empty() {
                        return Err("Enter a title.".into());
                    }
                    let path = this
                        .project
                        .create_bookmark(folder.as_ref(), name.trim(), research, data)
                        .map_err(|e| e.to_string())?;
                    this.notes_changed(cx);
                    this.open_note(path, false, window, cx);
                    this.focus_open_after_dialog(window, cx);
                }
                Ok(())
            }),
            Some(Rc::new(move |_| {
                fields
                    .iter()
                    .fold(v_flex().gap_2(), |form, (label, input)| {
                        form.child(div().text_sm().child(*label))
                            .child(input.element())
                    })
                    .into_any_element()
            })),
            window,
            cx,
        );
    }

    pub(in crate::workspace) fn save_source(
        &mut self,
        path: &NotePath,
        original: &Bookmark,
        data: Bookmark,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        if !self.save_to_delete(&BinderRef::Note(path.clone()), cx)
            || self.project.note(path).and_then(|n| n.bookmark()) != Some(original)
        {
            return Err("Check the page for unsaved or external changes and try again.".into());
        }
        if self.vcs.is_none()
            || !self.commit_first("Source unchanged", cx)
            || !self.source_in_history(path)
        {
            return Err("Couldn’t save the previous source in History. Check version control and try again.".into());
        }
        self.project
            .update_bookmark(path, data)
            .map_err(|e| e.to_string())?;
        self.schedule_commit(cx);
        cx.notify();
        Ok(())
    }

    // A successful project commit can still omit an ignored or oversized page.
    fn source_in_history(&self, path: &NotePath) -> bool {
        use longhand_core::vcs::history;
        let root = self.project.root();
        let Some(head) = history::head_id(root) else {
            return false;
        };
        let Ok(Some(bytes)) = history::file_at(root, &head, &path.to_project()) else {
            return false;
        };
        self.project
            .note(path)
            .is_some_and(|note| note.to_text().as_bytes() == bytes)
    }

    pub(in crate::workspace) fn bookmark_view(
        &self,
        path: &NotePath,
        source: &Bookmark,
        editor: &Entity<SceneEditor>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let path = path.clone();
        let source = source.clone();
        let address = source.address.clone();
        let copy = address.clone();
        let details = [&source.author, &source.publication]
            .into_iter()
            .filter(|s| !s.is_empty())
            .cloned()
            .chain((!source.accessed.is_empty()).then(|| format!("Accessed {}", source.accessed)))
            .collect::<Vec<_>>()
            .join(" · ");
        let id = editor.entity_id();
        v_flex()
            .size_full()
            .key_context(NOTE_CONTEXT)
            .child(
                v_flex()
                    .px_4()
                    .py_2()
                    .gap_1()
                    .text_sm()
                    .child(
                        h_flex()
                            .flex_wrap()
                            .child(
                                Button::new(("open-web", id))
                                    .ghost()
                                    .label("Open in browser")
                                    .on_click(move |_, _, cx| {
                                        if let Some(url) = browser_url(&address) {
                                            cx.open_url(url.as_str());
                                        }
                                    }),
                            )
                            .child(
                                Button::new(("copy-web", id))
                                    .ghost()
                                    .label("Copy address")
                                    .on_click(move |_, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            copy.clone(),
                                        ))
                                    }),
                            )
                            .child(
                                Button::new(("edit-web", id))
                                    .ghost()
                                    .label("Edit source…")
                                    .on_click(cx.listener({
                                        let original = source.clone();
                                        move |this, _, window, cx| {
                                            this.source_dialog(
                                                Some(path.clone()),
                                                original.clone(),
                                                window,
                                                cx,
                                            )
                                        }
                                    })),
                            ),
                    )
                    .child(div().truncate().child(source.address))
                    .children((!details.is_empty()).then(|| div().truncate().child(details)))
                    .children((!source.excerpt.is_empty()).then(|| {
                        v_flex().gap_1().child("Saved excerpt").child(
                            div()
                                .id(("excerpt", id))
                                .max_h(px(140.))
                                .overflow_y_scrollbar()
                                .child(source.excerpt),
                        )
                    }))
                    .child("Observations"),
            )
            .child(div().flex_1().min_h_0().child(editor.clone()))
            .into_any_element()
    }
}
