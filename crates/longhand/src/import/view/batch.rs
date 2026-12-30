//! One ordered set of source files, shared by all three split choices.

use super::*;
use gpui_kit::prelude::FluentBuilder as _;

pub(crate) struct Source {
    pub name: String,
    pub result: Result<SourceDoc, String>,
}

struct File {
    id: usize,
    source: Source,
    title: Entity<InputState>,
    _subscription: Subscription,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Split {
    Together,
    Scenes,
    Chapters,
}

pub(super) struct Batch {
    files: Vec<File>,
    pub split: Split,
}

impl Batch {
    pub fn new(sources: Vec<Source>, split: Split, window: &mut Window, cx: &mut Context<ImportView>) -> Self {
        let files = sources
            .into_iter()
            .enumerate()
            .map(|(id, source)| {
                let stem =
                    std::path::Path::new(&source.name).file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let title = cx.new(|cx| InputState::new(window, cx).default_value(stem).placeholder("Untitled"));
                let subscription = cx.subscribe(&title, |this, _, event, cx| {
                    if matches!(event, InputEvent::Change) {
                        this.resplit(cx);
                    }
                });
                File { id, source, title, _subscription: subscription }
            })
            .collect();
        Self { files, split }
    }

    pub(super) fn title(&self) -> Option<&Entity<InputState>> {
        self.files.iter().find(|f| f.source.result.is_ok()).map(|f| &f.title)
    }

    pub(super) fn valid(&self) -> bool {
        self.files.iter().all(|f| f.source.result.is_ok())
    }

    pub fn plan(&self, rules: &SplitRules, cx: &App) -> ImportPlan {
        let mut plan = ImportPlan { flat: self.split != Split::Chapters, ..Default::default() };
        for file in &self.files {
            let Ok(doc) = &file.source.result else { continue };
            let title = file.title.read(cx).value();
            let title = crate::scene_title::stored(title.trim());
            let part = match self.split {
                Split::Together => split::documents(doc, title, None),
                Split::Scenes => split::documents(doc, title, Some(rules)),
                Split::Chapters => split::split(doc, rules),
            };
            let offset = plan.chapters.len();
            plan.sections.extend(part.sections.into_iter().map(|mut section| {
                section.chapters.start += offset;
                section.chapters.end += offset;
                section
            }));
            plan.chapters.extend(part.chapters);
            plan.warnings.extend(part.warnings.into_iter().map(|warning| {
                if self.files.len() > 1 { format!("{} — {warning}", file.source.name) } else { warning }
            }));
        }
        plan
    }
}

impl ImportView {
    pub(crate) fn ready(&self) -> bool {
        self.batch.valid() && self.plan.scene_count() > 0
    }

    pub(crate) fn source_name(&self) -> String {
        match self.batch.files.as_slice() {
            [one] => one.source.name.clone(),
            many => format!("{} files", many.len()),
        }
    }

    fn edit_files(&mut self, id: usize, step: Option<isize>, cx: &mut Context<Self>) {
        let files = &mut self.batch.files;
        let Some(ix) = files.iter().position(|f| f.id == id) else {
            return;
        };
        if let Some(step) = step {
            if let Some(dest) = ix.checked_add_signed(step).filter(|n| *n < files.len()) {
                files.swap(ix, dest);
            }
        } else {
            files.remove(ix);
        }
        self.name = self.source_name();
        self.resplit(cx);
    }

    pub(super) fn file_controls(&self, cx: &mut Context<Self>) -> Div {
        let files = &self.batch.files;
        let danger = cx.theme().danger;
        let mut list = v_flex().gap_3();
        for (ix, file) in files.iter().enumerate() {
            let id = file.id;
            let button = |key: &'static str, label: &'static str, step: Option<isize>, disabled: bool| {
                Button::new((key, id))
                    .xsmall()
                    .outline()
                    .debug_selector(move || format!("source-{key}-{id}"))
                    .label(label)
                    .disabled(disabled)
                    .on_click(cx.listener(move |this, _, _, cx| this.edit_files(id, step, cx)))
            };
            list = list.child(
                v_flex()
                    .gap_1()
                    .text_sm()
                    .when(files.len() > 1 || !self.batch.valid(), |row| {
                        row.child(div().child(file.source.name.clone())).child(
                            h_flex()
                                .gap_1()
                                .child(button("up", "Move up", Some(-1), ix == 0))
                                .child(button("down", "Move down", Some(1), ix + 1 == files.len()))
                                .child(button("remove", "Remove", None, false)),
                        )
                    })
                    .when_some(file.source.result.as_ref().err(), |row, error| {
                        row.child(div().text_color(danger).child(error.clone()))
                    })
                    .when(file.source.result.is_ok() && self.batch.split != Split::Chapters, |row| {
                        row.child(div().text_xs().child("Title")).child(Input::new(&file.title).small())
                    }),
            );
        }
        let modes = [Split::Together, Split::Scenes, Split::Chapters];
        list.child(
            RadioGroup::vertical("import-split")
                .selected_index(modes.iter().position(|m| *m == self.batch.split))
                .child(Radio::new("together").label("One document per file"))
                .child(Radio::new("scenes").label("Split into scenes"))
                .child(Radio::new("chapters").label("Split into chapters"))
                .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                    if let Some(mode) = modes.get(*ix) {
                        this.batch.split = *mode;
                        this.resplit(cx);
                    }
                })),
        )
    }
}
