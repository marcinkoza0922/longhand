//! The same cover chooser for Export and Project settings.

use std::path::{Path, PathBuf};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::research;

pub(crate) fn control(
    cover: Option<(&str, &Path)>,
    disabled: bool,
    choose: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    remove: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let mut row = h_flex().w(px(280.)).gap_2();
    let mut column = v_flex().flex_1().min_w_0().gap_1();
    if let Some((name, path)) = cover {
        let exists = path.is_file();
        if exists {
            row = row.child(img(path.to_owned()).object_fit(ObjectFit::Contain).w(px(54.)).h(px(80.)).flex_none());
        }
        let label = if exists { name.to_owned() } else { format!("Missing · {name}") };
        let color = if exists { cx.theme().muted_foreground } else { cx.theme().warning };
        column = column.child(div().text_xs().text_color(color).truncate().child(label));
    } else {
        column = column.child(div().text_sm().text_color(cx.theme().muted_foreground).child("No cover"));
    }
    let buttons = h_flex()
        .gap_1()
        .child(Button::new("choose-cover").small().label("Choose…").disabled(disabled).on_click(choose))
        .when(cover.is_some(), |buttons| {
            buttons.child(
                Button::new("remove-cover")
                    .ghost()
                    .small()
                    .label("Remove")
                    .disabled(disabled)
                    .tooltip("Keep the picture in the project")
                    .on_click(remove),
            )
        });
    row.child(column.child(buttons)).into_any_element()
}

/// Probe and copy on a worker. Cancelling changes nothing.
pub(crate) fn choose<T: 'static>(
    root: PathBuf,
    cx: &mut Context<T>,
    then: impl FnOnce(&mut T, Result<String, String>, &mut Context<T>) + 'static,
) {
    let paths = cx.prompt_for_paths(PathPromptOptions {
        directory: None,
        files: true,
        directories: false,
        multiple: false,
        prompt: Some("Choose cover".into()),
    });
    cx.spawn(async move |this, cx| {
        let result = match paths.await {
            Ok(Ok(Some(paths))) => {
                let Some(path) = paths.into_iter().next() else { return };
                cx.background_spawn(async move { prepare(&root, &path) }).await
            }
            Ok(Err(e)) => Err(e.to_string()),
            Ok(Ok(None)) | Err(_) => return,
        };
        this.update(cx, |this, cx| then(this, result, cx)).ok(); // the dialog may have closed
    })
    .detach();
}

fn prepare(root: &Path, path: &Path) -> Result<String, String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    if !path.is_file() || super::media_type(&path).is_none() {
        return Err("Choose a JPEG, PNG, WebP or GIF picture.".into());
    }
    research::probe(&path).map_err(|e| e.to_string())?;
    if let Ok(relative) = path.strip_prefix(&root) {
        return relative.to_str().map(str::to_owned).ok_or("The file name isn't UTF-8.".into());
    }
    if root.join(research::RESEARCH_DIR).is_symlink() {
        return Err("Can't copy a cover into a linked research folder.".into());
    }
    research::add_to_research(&root, &path, None).map_err(|e| e.to_string())
}
