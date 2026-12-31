//! Loading and parsing scene HTML files from `manuscript/scenes/`.

use std::path::Path;

use super::super::{Problem, files_with_extension, loader_pool, map_batch};
use crate::fsutil::read_to_string;
use crate::scene::{SCENES_DIR, SceneFile, SceneMeta};
use crate::{Project, Result, Slug};

impl Project {
    /// The Codex and scene files are independent until links are indexed.
    pub(in crate::project) fn load_scenes_and_codex(&mut self, problems: &mut Vec<Problem>) {
        let files = files_with_extension(&self.root.join(SCENES_DIR), "html", problems);
        let pool = loader_pool(files.len());
        let styles = crate::draft::effective_styles(&self.manifest.styles);
        let read_scenes = || map_batch(files, |(id, path)| {
            match read_to_string(&path).and_then(|text| parse_scene(&id, &path, text, &styles)) {
                Ok((scene, wrong_id)) => {
                    let words = crate::text::word_count(scene.prose());
                    Ok((id, scene, words, wrong_id))
                }
                Err(e) => Err(Problem { path, message: e.to_string() }),
            }
        });
        let mut codex_problems = Vec::new();
        let mut read_codex = || self.load_codex(&mut codex_problems);
        let scenes = if let Some(pool) = pool {
            pool.install(|| rayon::join(read_scenes, read_codex)).0
        } else {
            let scenes = read_scenes();
            read_codex();
            scenes
        };
        for result in scenes {
            match result {
                Ok((id, scene, words, wrong_id)) => {
                    problems.extend(wrong_id);
                    self.words.insert(id.clone(), words);
                    self.scenes.insert(id, scene);
                }
                Err(problem) => problems.push(problem),
            }
        }
        problems.extend(codex_problems);
    }
}

/// Parse the scene file of `id`. The file name decides the id: later code
/// finds the scene's file by the one in its metadata, so another id in the
/// metadata is corrected there, and reported as the problem returned.
/// The file keeps it until the scene's details are next written.
pub(in crate::project) fn parse_scene(id: &Slug, path: &Path, text: String, styles: &crate::draft::Styles) -> Result<(SceneFile, Option<Problem>)> {
    let mut scene = SceneFile::parse_owned(path, text, || SceneMeta::new(id.clone(), id.to_string()))?;
    scene.validate_styles(path, styles)?;
    if &scene.meta().id == id {
        return Ok((scene, None));
    }
    let message = format!("metadata id {} doesn't match the file name; using {id}", scene.meta().id);
    scene.correct_meta(|meta| meta.id = id.clone());
    Ok((scene, Some(Problem { path: path.to_path_buf(), message })))
}
