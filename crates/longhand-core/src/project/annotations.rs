//! Each scene's annotations (`annotations/<scene>.jsonl`): loading them,
//! attaching them to the prose, and saving them, merging changes made on
//! disk by someone else.

use std::fs;
use std::path::PathBuf;

use super::{Problem, check_file_unchanged, files_with_extension, no_scene, read_if_exists, remove_file_if_exists};
use crate::annotation::{ANNOTATIONS_DIR, SceneAnnotations};
use crate::fsutil::write_atomic;
use crate::{Project, Result, Slug};

impl Project {
    /// A preview must not recreate a missing scene or overwrite unseen
    /// annotation changes (including another import of the same return).
    pub fn check_review_target(&self, id: &Slug) -> Result<()> {
        let scene = self.scene_path(id);
        if !scene.is_file() {
            return Err(crate::Error::ChangedOnDisk(scene));
        }
        self.check_unchanged_on_disk(id)?;
        let path = self.annotations_path(id);
        if read_if_exists(&path)?.as_deref().unwrap_or_default()
            != self.annotation_files.get(id).map_or("", String::as_str)
        {
            return Err(crate::Error::ChangedOnDisk(path));
        }
        Ok(())
    }

    pub fn annotations_path(&self, scene: &Slug) -> PathBuf {
        self.root.join(ANNOTATIONS_DIR).join(format!("{scene}.jsonl"))
    }

    /// A scene's annotations, attached to its prose as last loaded or saved.
    pub fn annotations(&self, scene: &Slug) -> SceneAnnotations {
        self.annotations.get(scene).cloned().unwrap_or_default()
    }

    /// Whether `other` equals the scene's annotations as last loaded or saved,
    /// without cloning.
    pub fn annotations_match(&self, scene: &Slug, other: &SceneAnnotations) -> bool {
        match self.annotations.get(scene) {
            Some(saved) => saved == other,
            None => other.is_empty(),
        }
    }

    /// Replace a scene's annotations and write them. Their ranges must
    /// refer to the scene's prose as last saved (save the prose first). The
    /// file is written only if its content changes; the anchors are
    /// rewritten from the prose, in memory too.
    ///
    /// If someone else changed the file since Longhand last read or wrote
    /// it (an agent, through the MCP server), their version is merged in
    /// first ([`SceneAnnotations::merge`]: base is what was last read), so
    /// nothing they wrote is lost; [`Self::annotations`] then returns the
    /// merged set, which callers holding their own copy (the editor) should
    /// take in. When the merge adds nothing of ours to their file, it is
    /// left as they wrote it.
    ///
    /// An empty set removes the file. A file that can't be read as text is
    /// never overwritten: that fails instead.
    pub fn set_annotations(&mut self, scene: &Slug, mut annotations: SceneAnnotations) -> Result<()> {
        let prose = self.scenes.get(scene).ok_or_else(|| no_scene(scene))?.prose();
        let path = self.annotations_path(scene);
        let on_disk = read_if_exists(&path)?;
        let last_read = self.annotation_files.get(scene).map_or("", String::as_str);
        let mut theirs_text = None;
        if let Some(disk) = on_disk.as_deref().filter(|disk| *disk != last_read) {
            let attached = |text: &str| {
                let mut set = SceneAnnotations::parse(text).0;
                set.attach(prose);
                set
            };
            let theirs = attached(disk);
            annotations.merge(&attached(last_read), &theirs, prose);
            if annotations.to_jsonl(prose) == theirs.to_jsonl(prose) {
                theirs_text = Some(disk.to_owned());
            }
        }
        if let Some(text) = theirs_text {
            // Nothing of ours to add: keep their file as it is.
            if annotations.is_empty() {
                self.annotations.remove(scene);
            } else {
                self.annotations.insert(scene.clone(), annotations);
            }
            self.annotation_files.insert(scene.clone(), text);
        } else if annotations.is_empty() {
            remove_file_if_exists(&path)?;
            self.annotations.remove(scene);
            self.annotation_files.remove(scene);
        } else {
            annotations.reanchor(prose);
            let text = annotations.to_jsonl(prose);
            if on_disk.as_deref() != Some(text.as_str()) {
                write_atomic(&path, text.as_bytes())?;
            }
            self.annotations.insert(scene.clone(), annotations);
            self.annotation_files.insert(scene.clone(), text);
        }
        self.update_scene_mentions(scene);
        Ok(())
    }

    /// Fail if a scene's annotations file no longer holds what Longhand
    /// last read or wrote. A missing file is not a conflict.
    pub(super) fn check_annotations_unchanged_on_disk(&self, scene: &Slug) -> Result<()> {
        let expected = self.annotation_files.get(scene).map_or("", String::as_str);
        check_file_unchanged(&self.annotations_path(scene), expected)
    }

    /// Load every scene's annotations file and attach it to the prose. A
    /// file for a scene that doesn't exist is reported, and left alone.
    pub(super) fn load_annotations(&mut self, problems: &mut Vec<Problem>) {
        let ids: Vec<Slug> = self.scenes.keys().cloned().collect();
        for id in &ids {
            self.load_scene_annotations(id, problems);
        }
        for (id, path) in files_with_extension(&self.root.join(ANNOTATIONS_DIR), "jsonl", problems) {
            if !self.scenes.contains_key(&id) {
                problems.push(Problem {
                    path,
                    message: format!("annotations for scene {id}, which doesn't exist (or didn't load); not loaded"),
                });
            }
        }
    }

    /// Read one scene's annotations file (if any) and attach it to the
    /// scene's prose in memory, replacing what was loaded before. Lines
    /// that don't parse are reported, and kept.
    pub(super) fn load_scene_annotations(&mut self, id: &Slug, problems: &mut Vec<Problem>) {
        self.annotations.remove(id);
        self.annotation_files.remove(id);
        let Some(scene) = self.scenes.get(id) else { return };
        let path = self.annotations_path(id);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) => {
                problems.push(Problem { path, message: format!("can't read annotations: {e}") });
                return;
            }
        };
        let (mut annotations, bad) = SceneAnnotations::parse(&text);
        for b in bad {
            problems.push(Problem { path: path.clone(), message: format!("line {}: {}", b.line, b.message) });
        }
        annotations.attach(scene.prose());
        if !annotations.is_empty() {
            self.annotations.insert(id.clone(), annotations);
            self.annotation_files.insert(id.clone(), text);
        }
    }
}
