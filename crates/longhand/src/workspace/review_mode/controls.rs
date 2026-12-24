//! Appearance pickers for Review mode: Font (with live typeface preview),
//! Size, Margins, and independent reading Theme.

use gpui_kit::*;

use super::{MARGINS, SIZES, Workspace};
use crate::picker::{Picker, PickerItem};

impl Workspace {
    pub(super) fn review_pick_font(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = &self.review_mode.open else { return };
        let current = session.settings.font.clone();
        let bundled = crate::assets::BOOK_FONT;
        let mut choices: Vec<(Option<String>, PickerItem)> = vec![(
            None,
            PickerItem::new(bundled)
                .detail(if current.is_none() { "Current · Bundled" } else { "Bundled book serif" })
                .font_family(bundled),
        )];
        for fam in ["system-serif", "system-sans-serif"] {
            let detail = if current.as_deref() == Some(fam) {
                "Current · System"
            } else {
                "System default"
            };
            choices.push((
                Some(fam.to_owned()),
                PickerItem::new(fam).detail(detail).font_family(fam),
            ));
        }
        let installed = crate::settings::view::choices::font_names(cx);
        for name in installed.iter() {
            if name == bundled {
                continue;
            }
            let detail = if current.as_deref() == Some(name.as_str()) {
                "Current"
            } else {
                ""
            };
            let mut item = PickerItem::new(name.clone()).font_family(name.clone());
            if !detail.is_empty() {
                item = item.detail(detail);
            }
            choices.push((Some(name.clone()), item));
        }
        let (values, items): (Vec<_>, Vec<_>) = choices.into_iter().unzip();
        let this = cx.entity().downgrade();
        Picker::open(
            "Font",
            items,
            move |index, window, cx| {
                this.update(cx, |ws, cx| {
                    if let Some(session) = &mut ws.review_mode.open
                        && let Some(font) = values.get(index)
                    {
                        session.settings.font = font.clone();
                        session.focus.focus(window, cx);
                        ws.persist_review_settings(cx);
                        cx.notify();
                    }
                })
                .ok();
            },
            window,
            cx,
        );
    }

    pub(super) fn review_pick_size(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = &self.review_mode.open else { return };
        let current = session.settings.size;
        let items: Vec<PickerItem> = SIZES
            .iter()
            .map(|&size| {
                let mut item = PickerItem::new(format!("{size} px"));
                if size == current {
                    item = item.detail("Current");
                }
                item
            })
            .collect();
        let this = cx.entity().downgrade();
        Picker::open(
            "Font size",
            items,
            move |index, window, cx| {
                this.update(cx, |ws, cx| {
                    if let Some(session) = &mut ws.review_mode.open
                        && let Some(&size) = SIZES.get(index)
                    {
                        session.settings.size = size;
                        session.focus.focus(window, cx);
                        ws.persist_review_settings(cx);
                        cx.notify();
                    }
                })
                .ok();
            },
            window,
            cx,
        );
    }

    pub(super) fn review_pick_margins(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = &self.review_mode.open else { return };
        let current = usize::from(session.settings.margins);
        let items: Vec<PickerItem> = MARGINS
            .iter()
            .enumerate()
            .map(|(i, &(label, ems))| {
                let detail = if i == current {
                    format!("Current · {ems:.0} characters")
                } else {
                    format!("~{ems:.0} characters wide")
                };
                PickerItem::new(label).detail(detail)
            })
            .collect();
        let this = cx.entity().downgrade();
        Picker::open(
            "Margins",
            items,
            move |index, window, cx| {
                this.update(cx, |ws, cx| {
                    if let Some(session) = &mut ws.review_mode.open
                        && let Ok(idx) = u8::try_from(index)
                        && index < MARGINS.len()
                    {
                        session.settings.margins = idx;
                        session.focus.focus(window, cx);
                        ws.persist_review_settings(cx);
                        cx.notify();
                    }
                })
                .ok();
            },
            window,
            cx,
        );
    }

    pub(super) fn review_pick_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = &self.review_mode.open else { return };
        let current = session.settings.theme.clone();
        let mut choices: Vec<(Option<String>, PickerItem)> = vec![(
            None,
            PickerItem::new("App theme").detail(if current.is_none() {
                "Current · Follows app"
            } else {
                "Follows app theme"
            }),
        )];
        for listed in crate::theme::list(cx) {
            let name = listed.name.to_string();
            let detail = if current.as_deref() == Some(name.as_str()) {
                format!("Current · {}", listed.detail())
            } else {
                listed.detail()
            };
            choices.push((Some(name.clone()), PickerItem::new(name).detail(detail)));
        }
        let (values, items): (Vec<_>, Vec<_>) = choices.into_iter().unzip();
        let this = cx.entity().downgrade();
        Picker::open(
            "Reading theme",
            items,
            move |index, window, cx| {
                this.update(cx, |ws, cx| {
                    if let Some(session) = &mut ws.review_mode.open
                        && let Some(theme) = values.get(index)
                    {
                        session.settings.theme = theme.clone();
                        session.focus.focus(window, cx);
                        ws.persist_review_settings(cx);
                        cx.notify();
                    }
                })
                .ok();
            },
            window,
            cx,
        );
    }
}
