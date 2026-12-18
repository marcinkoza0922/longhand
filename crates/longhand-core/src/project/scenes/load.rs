//! Loading and parsing scene HTML files from `manuscript/scenes/`.

use std::path::Path;

use super::super::{Problem, files_with_extension};
use crate::fsutil::read_to_string;
use crate::scene::{SCENES_DIR, SceneFile, SceneMeta};
use crate::{Project, Result, Slug};

impl Project {
    pub(in crate::project) fn load_scenes(&mut self, problems: &mut Vec<Problem>) {
        let dir = self.root.join(SCENES_DIR);
        let files = files_with_extension(&dir, "html", problems);
        let threads = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get).min(8);
        if files.len() < 16 || threads <= 1 {
            for (id, path) in files {
                match read_to_string(&path).and_then(|text| parse_scene(&id, &path, &text)) {
                    Ok((scene, wrong_id)) => {
                        problems.extend(wrong_id);
                        self.words.insert(id.clone(), crate::text::word_count(scene.prose()));
                        self.scenes.insert(id, scene);
                    }
                    Err(e) => problems.push(Problem { path, message: e.to_string() }),
                }
            }
            return;
        }
        let chunk_size = files.len().div_ceil(threads);
        let chunks: Vec<_> = std::thread::scope(|scope| {
            let handles: Vec<_> = files
                .chunks(chunk_size)
                .map(|chunk| {
                    scope.spawn(move || {
                        let mut loaded = Vec::with_capacity(chunk.len());
                        let mut chunk_problems = Vec::new();
                        for (id, path) in chunk {
                            match read_to_string(path).and_then(|text| parse_scene(id, path, &text)) {
                                Ok((scene, wrong_id)) => {
                                    chunk_problems.extend(wrong_id);
                                    let words = crate::text::word_count(scene.prose());
                                    loaded.push((id.clone(), scene, words));
                                }
                                Err(e) => chunk_problems.push(Problem { path: path.clone(), message: e.to_string() }),
                            }
                        }
                        (loaded, chunk_problems)
                    })
                })
                .collect();
            handles.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        for (loaded, chunk_problems) in chunks {
            problems.extend(chunk_problems);
            for (id, scene, words) in loaded {
                self.words.insert(id.clone(), words);
                self.scenes.insert(id, scene);
            }
        }
    }
}

/// Parse the scene file of `id`. The file name decides the id: later code
/// finds the scene's file by the one in its metadata, so another id in the
/// metadata is corrected there, and reported as the problem returned.
/// The file keeps it until the scene's details are next written.
pub(in crate::project) fn parse_scene(id: &Slug, path: &Path, text: &str) -> Result<(SceneFile, Option<Problem>)> {
    let mut scene = SceneFile::parse(path, text, || SceneMeta::new(id.clone(), id.to_string()))?;
    if &scene.meta().id == id {
        return Ok((scene, None));
    }
    let message = format!("metadata id {} doesn't match the file name; using {id}", scene.meta().id);
    scene.correct_meta(|meta| meta.id = id.clone());
    Ok((scene, Some(Problem { path: path.to_path_buf(), message })))
}
