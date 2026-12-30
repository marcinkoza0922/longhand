//! Import in the app (`docs/design/import-export/import.md`): what both
//! imports share, the Scrivener preview ([`ScrivenerPreview`]) and the split
//! view for a manuscript ([`view::ImportView`]). The app runs the Scrivener
//! import and manuscripts for new novels. The workspace adds manuscripts
//! to open projects (`workspace/import.rs`).
//!
//! Both read their source off the UI thread into a plan
//! (`longhand_core::import`), show it, and only write it when the writer
//! says Import; the import is then one commit, with the summary's message
//! ("Imported 42 scenes from Harbour.scriv").

pub mod view;

use std::path::{Path, PathBuf};

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::import::split::{self, SourceDoc};
use longhand_core::import::{ImportPlan, PlannedChapter, docx, odt};
use longhand_core::levels::Levels;

use crate::workspace::format_count;

actions!(
    workspace,
    [
        /// Split a Word, OpenDocument, Rich Text or Markdown manuscript into a new or open project.
        ImportManuscript,
    ]
);

/// The Scrivener preview's key context.
pub const SCRIVENER_CONTEXT: &str = "ScrivenerPreview";
/// The manual's section about importing a Scrivener project, for F1.
pub const SCRIVENER_HELP: &str = "export.md#importing-a-scrivener-project";

/// The kinds of manuscript Import document… reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManuscriptKind {
    Docx,
    Odt,
    Rtf,
    Markdown,
    /// Plain text read as Markdown.
    Text,
}

impl ManuscriptKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Docx => "Word (.docx)",
            Self::Odt => "OpenDocument (.odt)",
            Self::Rtf => "Rich Text (.rtf)",
            Self::Markdown => "Markdown (.md, .markdown)",
            Self::Text => "Plain text (.txt)",
        }
    }

    /// By the file's extension: `.docx`, `.odt`, `.rtf`, or `.md`, `.markdown`, `.txt`.
    pub fn of(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        match extension.as_str() {
            "docx" => Some(Self::Docx),
            "odt" => Some(Self::Odt),
            "rtf" => Some(Self::Rtf),
            "md" | "markdown" => Some(Self::Markdown),
            "txt" => Some(Self::Text),
            _ => None,
        }
    }
}

/// The same file prompt on the welcome screen and inside a project.
pub fn choose_manuscript(
    kind: Option<ManuscriptKind>,
    cx: &mut App,
) -> impl Future<Output = Result<Option<PathBuf>, String>> + use<> {
    let paths = cx.prompt_for_paths(PathPromptOptions {
        directory: None,
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(kind.map_or("Import document", ManuscriptKind::label).into()),
    });
    async move {
        match paths.await {
            Ok(Ok(Some(paths))) => {
                let path = paths.into_iter().next();
                if let (Some(kind), Some(file)) = (kind, &path)
                    && ManuscriptKind::of(file) != Some(kind)
                {
                    return Err(format!("Choose a file in {} format instead of {}.", kind.label(), file_name(file)));
                }
                Ok(path)
            }
            Ok(Err(e)) => Err(format!("Couldn't ask for the manuscript: {e}")),
            Ok(Ok(None)) | Err(_) => Ok(None),
        }
    }
}

/// Read a manuscript into blocks to split. Off the UI thread: a novel's
/// DOCX is a few megabytes of XML.
pub fn read_manuscript(path: &Path) -> Result<SourceDoc, String> {
    let kind = ManuscriptKind::of(path)
        .ok_or_else(|| format!("{} isn't a Word (.docx), OpenDocument (.odt), Rich Text (.rtf), Markdown (.md) or text (.txt) file", file_name(path)))?;
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    parse_document(kind, &bytes)
}

pub(crate) fn parse_document(kind: ManuscriptKind, bytes: &[u8]) -> Result<SourceDoc, String> {
    match kind {
        ManuscriptKind::Docx => docx::read(bytes).map_err(|e| e.to_string()),
        ManuscriptKind::Odt => odt::read(bytes).map_err(|e| e.to_string()),
        ManuscriptKind::Rtf => {
            if !longhand_core::import::rtf::is_rtf(bytes) {
                return Err("this isn't an RTF document".into());
            }
            let converted = longhand_core::import::rtf::to_markdown(bytes);
            let mut doc = split::read_markdown(&converted.markdown);
            doc.warnings.extend(converted.warnings);
            Ok(doc)
        }
        ManuscriptKind::Markdown | ManuscriptKind::Text => {
            if bytes.contains(&0) {
                return Err("This file contains binary data.".into());
            }
            Ok(split::read_markdown(&longhand_core::import::rtf::decode_text(bytes)))
        }
    }
}

/// A path's last part, as the writer reads it.
pub fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{} {}", format_count(n), if n == 1 { one } else { many })
}

/// "2 parts, 14 chapters, 52 scenes, 84,210 words", the sections
/// under the names of the project's `levels`, with the parts before them if
/// the plan has any.
pub fn totals(plan: &ImportPlan, levels: &Levels) -> String {
    if plan.flat {
        return format!(
            "{}, {}",
            plural(plan.scene_count(), "document", "documents"),
            plural(plan.word_count(), "word", "words")
        );
    }
    let divisions = levels.divisions();
    let parts = divisions.iter().rev().enumerate().rev().filter_map(|(ix, level)| {
        let count = plan.sections.iter().filter(|s| s.up == ix + 1).count();
        (count > 0).then(|| format!("{}, ", level.count(count)))
    });
    format!(
        "{}{}, {}, {}",
        parts.collect::<String>(),
        levels.chapter_level().count(plan.chapters.len()),
        plural(plan.scene_count(), "scene", "scenes"),
        plural(plan.word_count(), "word", "words")
    )
}

/// The notes an import writes: the plan's, and the scenes' own.
pub fn note_count(plan: &ImportPlan) -> usize {
    let scene_notes = plan
        .chapters
        .iter()
        .flat_map(|c| &c.scenes)
        .filter(|s| s.notes.as_deref().is_some_and(|n| !n.trim().is_empty()))
        .count();
    plan.notes.len() + scene_notes
}

/// A chapter's words.
pub fn chapter_words(chapter: &PlannedChapter) -> usize {
    chapter.scenes.iter().map(|s| longhand_core::text::word_count(&s.prose)).sum()
}

// ---- The Scrivener preview -------------------------------------------------

/// What a Scrivener project would become, in the dialog shown before
/// importing it: the title, the counts, the chapters and the warnings.
pub struct ScrivenerPreview {
    /// The `.scriv` folder's name, "Harbour.scriv".
    pub source: String,
    /// The new project's title.
    pub title: String,
    pub plan: ImportPlan,
    /// Whether a project is open, so F1 can open the manual (the welcome
    /// screen has no manual).
    in_project: bool,
    focus: FocusHandle,
    scroll: ScrollHandle,
}

impl ScrivenerPreview {
    pub fn new(source: String, title: String, plan: ImportPlan, in_project: bool, cx: &mut Context<Self>) -> Self {
        Self { source, title, plan, in_project, focus: cx.focus_handle(), scroll: ScrollHandle::new() }
    }

    /// "12 notes, 3 research files", or `None` with neither.
    pub fn extras(&self) -> Option<String> {
        let notes = note_count(&self.plan);
        let research = self.plan.research.len();
        let mut parts = Vec::new();
        if notes > 0 {
            parts.push(plural(notes, "note", "notes"));
        }
        if research > 0 {
            parts.push(plural(research, "research file", "research files"));
        }
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    fn on_help(&mut self, _: &crate::workspace::Help, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_project {
            crate::export::help(SCRIVENER_HELP, window, cx);
        } else {
            cx.propagate();
        }
    }
}

impl Focusable for ScrivenerPreview {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ScrivenerPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (fg, muted, border) = (theme.foreground, theme.muted_foreground, theme.border);
        let chapters = self.plan.chapters.iter().enumerate().map(|(ix, chapter)| {
            let row = h_flex()
                .gap_3()
                .py_1()
                .border_b_1()
                .border_color(border)
                .text_sm()
                .child(div().w(px(28.)).flex_none().text_right().text_color(muted).child(format!("{}", ix + 1)))
                .child(div().flex_1().min_w_0().truncate().text_color(fg).child(chapter.title.clone()))
                .child(div().w(px(90.)).flex_none().text_right().text_color(muted).child(plural(
                    chapter.scenes.len(),
                    "scene",
                    "scenes",
                )))
                .child(div().w(px(100.)).flex_none().text_right().text_color(muted).child(plural(
                    chapter_words(chapter),
                    "word",
                    "words",
                )));
            // The new project's levels are the usual ones.
            v_flex().children(part_rows(&self.plan, ix, &Levels::default(), cx)).child(row)
        });
        let empty = self.plan.chapters.is_empty().then(|| {
            div().text_sm().text_color(muted).child("The project's Draft folder is empty: there is nothing to import.")
        });
        v_flex()
            .id("scrivener-preview")
            .key_context(SCRIVENER_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_help))
            .gap_3()
            .child(
                v_flex()
                    .gap_0p5()
                    .child(div().text_lg().font_semibold().text_color(fg).child(self.title.clone()))
                    .child(div().text_sm().text_color(muted).child(format!("From {}", self.source))),
            )
            .child(
                v_flex()
                    .gap_0p5()
                    .child(div().debug_selector(|| "scrivener-totals".into()).text_sm().child(totals(&self.plan, &Levels::default())))
                    .children(self.extras().map(|e| div().text_sm().text_color(muted).child(e))),
            )
            .child(
                div()
                    .id("scrivener-preview-scroll")
                    // Framed, so a list that runs on reads as scrolling.
                    .max_h(px(460.))
                    .py_2()
                    .border_y_1()
                    .border_color(cx.theme().border)
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(
                        v_flex()
                            .gap_4()
                            .pr_3()
                            .child(v_flex().child(heading("Chapters", cx)).children(chapters).children(empty))
                            .when(!self.plan.warnings.is_empty(), |this| {
                                this.child(
                                    v_flex()
                                        .gap_1()
                                        .child(heading(&format!("Warnings ({})", self.plan.warnings.len()), cx))
                                        .children(warning_list(&self.plan, cx)),
                                )
                            }),
                    )
                    .vertical_scrollbar(&self.scroll),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child("Import asks where to create the new project. Your Scrivener project isn't changed."),
            )
    }
}

/// A plan's warnings, one row each, marked in the theme's warning color.
pub(crate) fn warning_list(plan: &ImportPlan, cx: &App) -> Vec<Div> {
    let warning = cx.theme().warning;
    let row = |w: &String| {
        h_flex()
            .items_start()
            .gap_2()
            .text_sm()
            .child(div().flex_none().text_color(warning).child("●"))
            .child(div().flex_1().min_w_0().child(w.clone()))
    };
    plan.warnings.iter().map(row).collect()
}

/// A small heading in capitals, as in the Export dialog.
/// The parts that begin with chapter `index`, as rows above it: what each
/// is, and its title.
pub(crate) fn part_rows(plan: &ImportPlan, index: usize, levels: &Levels, cx: &App) -> Vec<Div> {
    let (fg, muted) = (cx.theme().foreground, cx.theme().muted_foreground);
    let divisions = levels.divisions();
    let level = |up: usize| divisions.iter().rev().nth(up.checked_sub(1)?);
    (plan.sections_at(index))
        // What there is no level for isn't imported.
        .filter_map(|section| Some((level(section.up)?, section)))
        .map(|(level, section)| {
            h_flex()
                .gap_2()
                .pt_3()
                .pb_1()
                .child(div().flex_none().text_xs().text_color(muted).child(level.name.to_uppercase()))
                .child(div().flex_1().min_w_0().truncate().font_semibold().text_color(fg).child(section.title.clone()))
        })
        .collect()
}

pub(crate) fn heading(text: &str, cx: &App) -> Div {
    div().pb_1().text_xs().font_semibold().text_color(cx.theme().muted_foreground).child(text.to_uppercase())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use longhand_core::import::{ImportPlan, PlannedChapter, PlannedScene, PlannedSection};
    use longhand_core::levels::Levels;

    use super::{ManuscriptKind, totals};

    #[test]
    fn standalone_rtf_preserves_emphasis() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("draft.RTF");
        std::fs::write(&path, br"{\rtf1 A \i story\i0 .}").unwrap();
        let doc = super::read_manuscript(&path).unwrap();
        assert_eq!(doc.blocks[0].text, "A *story*.");
    }

    #[test]
    fn manuscripts_are_known_by_extension() {
        assert_eq!(ManuscriptKind::of(Path::new("Draft.docx")), Some(ManuscriptKind::Docx));
        assert_eq!(ManuscriptKind::of(Path::new("Draft.DOCX")), Some(ManuscriptKind::Docx));
        assert_eq!(ManuscriptKind::of(Path::new("draft.md")), Some(ManuscriptKind::Markdown));
        assert_eq!(ManuscriptKind::of(Path::new("draft.markdown")), Some(ManuscriptKind::Markdown));
        assert_eq!(ManuscriptKind::of(Path::new("draft.txt")), Some(ManuscriptKind::Text));
        assert_eq!(ManuscriptKind::of(Path::new("draft.ODT")), Some(ManuscriptKind::Odt));
        assert_eq!(ManuscriptKind::of(Path::new("draft")), None);
    }

    #[test]
    fn totals_count_and_pluralize() {
        let scene = |prose: &str| PlannedScene { prose: prose.into(), ..Default::default() };
        let plan = ImportPlan {
            chapters: vec![PlannedChapter { title: "One".into(), scenes: vec![scene("One two."), scene("Three.")] }],
            ..Default::default()
        };
        assert_eq!(totals(&plan, &Levels::default()), "1 chapter, 2 scenes, 3 words");
        assert_eq!(totals(&ImportPlan::default(), &Levels::default()), "0 chapters, 0 scenes, 0 words");
        let part = PlannedSection { title: "Part One".into(), up: 1, chapters: 0..1 };
        let plan = ImportPlan { sections: vec![part], ..plan };
        assert_eq!(totals(&plan, &Levels::default()), "1 part, 1 chapter, 2 scenes, 3 words");
    }
}
