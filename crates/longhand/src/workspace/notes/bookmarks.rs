//! Source details stay outside the editable observations.
use super::super::prompt::PromptBox;
use super::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    button::{Button, ButtonVariants as _},
    StyledExt as _, h_flex,
    input::{InputState, TextareaState},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use longhand_core::note::bookmark::{Bookmark, Moment, Video, browser_url};
use std::rc::Rc;

impl Workspace {
    pub(super) fn on_add_web_page(&mut self, _: &AddWebPage, window: &mut Window, cx: &mut Context<Self>) {
        use crate::workspace::import::{Destination, Scope};
        self.focused_location(Scope::Files, window, cx, |ws, target, window, cx| {
            if let Destination::Files(folder) = target {
                ws.source_dialog(None, Bookmark::default(), folder, window, cx);
            }
        });
    }

    fn source_dialog(
        &mut self,
        path: Option<NotePath>,
        source: Bookmark,
        dir: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folder = NotePath::page_path(&dir);
        let research = dir.split('/').next() == Some("research");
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
            "Edit source".to_owned()
        } else {
            format!("Add web bookmark to {}", crate::workspace::import::folder_label(&dir))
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
                    ..source.clone()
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
        let source = Rc::new(source.clone());
        let address = source.address.clone();
        let copy = address.clone();
        let title = path.name().to_owned();
        let details = [
            ("Address", &source.address),
            ("Author", &source.author),
            ("Publication", &source.publication),
            ("Accessed", &source.accessed),
        ];
        let id = editor.entity_id();
        let video = source.video();
        let online = self.online_controls(path.clone(), source.clone(), video.as_ref(), id, cx);
        let card = crate::page::source_card(cx)
            .child(
                v_flex()
                    .id(("source-fields", id))
                    .w_full()
                    .flex_shrink_0()
                    .max_h(relative(0.6))
                    .overflow_y_scrollbar()
                    .px_6()
                    .py_4()
                    .gap_2()
                    .text_sm()
                    .child(crate::page::source_title(IconName::Globe, title, cx))
                    .child(
                        h_flex()
                            .flex_wrap()
                            .child(
                                Button::new(("open-web", id))
                                    .primary()
                                    .icon(IconName::ExternalLink)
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
                                                original.as_ref().clone(),
                                                path.to_project(),
                                                window,
                                                cx,
                                            )
                                        }
                                    })),
                            )
                            .children(online),
                    )
                    .children(details.into_iter().filter(|(_, value)| !value.is_empty()).map(|(label, value)| {
                        crate::page::source_field(label, value.clone())
                    }))
                    .children(video.filter(|_| !source.moments.is_empty()).map(|video| {
                        v_flex()
                            .max_h(px(140.))
                            .overflow_y_scrollbar()
                            .id(("youtube", id))
                            .children(source.moments.iter().map(|moment| {
                                let seconds = moment.seconds;
                                let url = video.destination(seconds);
                                h_flex()
                                    .flex_shrink_0()
                                    .gap_2()
                                    .child(
                                        Button::new(("moment", seconds))
                                            .debug_selector(move || format!("moment-{seconds}"))
                                            .ghost()
                                            .label(Moment::time(seconds))
                                            .on_click(move |_, _, cx| cx.open_url(&url)),
                                    )
                                    .child(div().min_w_0().truncate().child(moment.label.clone()))
                            }))
                    }))
                    .children((!source.excerpt.is_empty()).then(|| {
                        v_flex().gap_1().child("Saved excerpt").child(
                            div()
                                .id(("excerpt", id))
                                .max_h(px(140.))
                                .overflow_y_scrollbar()
                                .child(source.excerpt.clone()),
                        )
                    })),
            )
            .child(div().flex_shrink_0().px_6().pt_2().font_semibold().child("Notes"))
            .child(editor.clone());
        crate::page::source_desk(cx)
            .key_context(NOTE_CONTEXT)
            .child(card)
            .into_any_element()
    }
}

impl Workspace {
    fn online_controls(
        &self,
        path: NotePath,
        source: Rc<Bookmark>,
        video: Option<&Video>,
        id: EntityId,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if let Some(video) = video {
            let start = video
                .start
                .map(|s| format!("Source starts at {}", Moment::time(s)));
            return Some(
                h_flex()
                    .flex_wrap()
                    .child(
                        Button::new(("moments", id))
                            .debug_selector(|| "edit-moments".into())
                            .ghost()
                            .label("Edit moments…")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.edit_online(path.clone(), source.as_ref().clone(), window, cx);
                            })),
                    )
                    .children(start)
                    .into_any_element(),
            );
        }
        let article = source.article()?;
        let pinned = !source.revision.is_empty();
        let can_edit = pinned || article.revision.is_none();
        Some(
            h_flex()
                .flex_wrap()
                .children(article.revision.map(|id| format!("Revision {id}")))
                .when(pinned, |row| {
                    row.child(
                        Button::new(("open-revision", id))
                            .ghost()
                            .label("Open revision")
                            .on_click(move |_, _, cx| cx.open_url(article.destination.as_str())),
                    )
                })
                .when(can_edit, |row| {
                    row.child(
                        Button::new(("revision", id))
                            .debug_selector(|| "set-revision".into())
                            .ghost()
                            .label("Set revision…")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.edit_online(path.clone(), source.as_ref().clone(), window, cx);
                            })),
                    )
                })
                .into_any_element(),
        )
    }

    fn edit_online(
        &mut self,
        path: NotePath,
        source: Bookmark,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let video = source.video();
        let (input, title, detail, hint) = if video.is_some() {
            let text = source
                .moments
                .iter()
                .map(Moment::line)
                .collect::<Vec<_>>()
                .join("\n");
            (
                PromptBox::Text(cx.new(|cx| {
                    TextareaState::new(window, cx)
                        .auto_grow(4, 10)
                        .default_value(text)
                })),
                "Edit moments",
                "Enter a time or timed YouTube link per line. Add a label after a space.",
                "For example, 1:20 Harbour bell. Save replaces the list. Clear it to remove all moments.",
            )
        } else {
            (
                PromptBox::Line(
                    cx.new(|cx| InputState::new(window, cx).default_value(source.revision.clone())),
                ),
                "Set revision",
                "Paste the Wikipedia permanent link for this article.",
                "Use a link with the title and oldid. Leave blank to remove the saved revision.",
            )
        };
        self.ask_with(
            input,
            title.into(),
            detail.into(),
            "Save",
            Rc::new(move |this, text, _, cx| {
                let mut next = source.clone();
                if let Some(video) = &video {
                    next.moments = video.moments(&text)?;
                } else {
                    next.revision = text.trim().into();
                }
                if next != source {
                    this.save_source(&path, &source, next, cx)?;
                }
                Ok(())
            }),
            Some(Rc::new(move |_| {
                div().text_sm().child(hint).into_any_element()
            })),
            window,
            cx,
        );
    }
}
