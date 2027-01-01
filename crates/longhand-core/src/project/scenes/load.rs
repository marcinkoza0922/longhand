//! Loading manuscript documents from `manuscript/scenes/`.

use std::path::Path;

use super::super::{Problem, files_with_extension, loader_pool, map_batch};
use crate::fsutil::read_to_string;
use crate::scene::{SCENES_DIR, DocumentFile, DocumentMeta};
use crate::{Project, Result, Slug};

impl Project {
    /// The Codex and document files are independent until links are indexed.
    pub(in crate::project) fn load_documents_and_codex(&mut self, problems: &mut Vec<Problem>) {
        let files = files_with_extension(&self.root.join(SCENES_DIR), "html", problems);
        let pool = loader_pool(files.len());
        let styles = crate::draft::effective_styles(&self.manifest.styles);
        let read_documents = || map_batch(files, |(id, path)| {
            match read_to_string(&path).and_then(|text| parse_document(&id, &path, text, &styles)) {
                Ok((document, wrong_id)) => {
                    let words = crate::text::word_count(document.prose());
                    Ok((id, document, words, wrong_id))
                }
                Err(e) => Err(Problem { path, message: e.to_string() }),
            }
        });
        let mut codex_problems = Vec::new();
        let mut read_codex = || self.load_codex(&mut codex_problems);
        let documents = if let Some(pool) = pool {
            pool.install(|| rayon::join(read_documents, read_codex)).0
        } else {
            let documents = read_documents();
            read_codex();
            documents
        };
        for result in documents {
            match result {
                Ok((id, document, words, wrong_id)) => {
                    problems.extend(wrong_id);
                    self.words.insert(id.clone(), words);
                    self.documents.insert(id, document);
                }
                Err(problem) => problems.push(problem),
            }
        }
        problems.extend(codex_problems);
    }
}

/// The filename determines the ID. Trusting a different ID in the metadata
/// could send a later save to another document. Correct it in memory and
/// report the mismatch, leaving the original file untouched until the next
/// metadata write (docs/spec/project.md#project-007).
pub(in crate::project) fn parse_document(id: &Slug, path: &Path, text: String, styles: &crate::draft::Styles) -> Result<(DocumentFile, Option<Problem>)> {
    let mut document = DocumentFile::parse_owned(path, text, || DocumentMeta::new(id.clone(), id.to_string()))?;
    document.validate_styles(path, styles)?;
    if &document.meta().id == id {
        return Ok((document, None));
    }
    let message = format!("metadata id {} doesn't match the file name; using {id}", document.meta().id);
    document.correct_meta(|meta| meta.id = id.clone());
    Ok((document, Some(Problem { path: path.to_path_buf(), message })))
}
