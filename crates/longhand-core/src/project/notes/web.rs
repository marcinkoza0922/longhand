//! Publish a complete web page without replacing another item or following links.

use crate::items::{ItemPath, Section, records::Index};
use crate::note::{
    Note, NotePath,
    web::{Bookmark, Source},
};
use crate::{Error, Project, Result};
use rustix::fs::{self, Mode, OFlags};
use std::fs::File;
use std::io::Write;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Write,
    Sync,
    Validate,
    Publish,
}

impl Project {
    /// Check the live role and complete file, including the original header.
    pub fn check_bookmark(&self, path: &NotePath, expected: &str) -> Result<()> {
        let file = self.note_file(path);
        let item = ItemPath::from_note(path).ok_or_else(|| Error::ChangedOnDisk(file.clone()))?;
        let index = Index::read(self.root())?;
        index.check()?;
        if index.find(&item).and_then(|id| index.record(id)).is_some_and(|r| r.storage.is_some())
            || self.note(path).is_none_or(|n| n.bookmark().is_none() || n.to_text() != expected)
            || item.read_page(self.root())? != expected
        {
            return Err(Error::ChangedOnDisk(file));
        }
        if std::fs::metadata(&file).map_err(|e| Error::io(&file, e))?.permissions().readonly() {
            return Err(Error::io(&file, std::io::ErrorKind::PermissionDenied.into()));
        }
        Ok(())
    }

    /// Publish only the revised header, retaining the checked observations.
    pub fn write_bookmark(&mut self, path: &NotePath, expected: &str, header: &Bookmark) -> Result<()> {
        self.check_bookmark(path, expected)?;
        let old = self.note(path).ok_or_else(|| Error::ChangedOnDisk(self.note_file(path)))?;
        let text = format!("{}{}", header.header(), old.prose());
        self.write_page_edit(path, expected, Note::parse(path, &text))
    }

    /// Create a local page with empty observations. The title is its filename stem.
    pub fn create_bookmark(
        &mut self,
        section: Section,
        folder: Option<&NotePath>,
        title: &str,
        source: &Source,
    ) -> Result<NotePath> {
        self.publish_bookmark(section, folder, title, source, |_| Ok(()))
    }

    fn publish_bookmark(
        &mut self,
        section: Section,
        folder: Option<&NotePath>,
        title: &str,
        source: &Source,
        mut before: impl FnMut(Step) -> Result<()>,
    ) -> Result<NotePath> {
        let stem = bookmark_stem(title)?;
        let name = format!("{stem}.md");
        let relative = folder.map_or_else(|| name.clone(), |p| format!("{}/{name}", p.as_str()));
        let path = ItemPath::new(section, &relative)
            .and_then(|item| item.note_path())
            .ok_or_else(|| Error::Invalid("Invalid page path".into()))?;
        let bookmark = Bookmark::new(source)?;
        let note = Note::parse(&path, bookmark.header());
        let parent = folder.map_or_else(|| section.directory().to_owned(), NotePath::to_project);
        let dir = self.root().join(&parent);
        self.validate_bookmark(&path, folder)?;
        if folder.is_none()
            && let Err(error) = std::fs::create_dir(&dir)
            && error.kind() != std::io::ErrorKind::AlreadyExists
        {
            return Err(Error::io(&dir, error));
        }
        let directory = open_folder(self.root(), &parent)?;
        // Serialize case-insensitive name checks between concurrent publishers.
        fs::flock(&directory, fs::FlockOperation::LockExclusive)
            .map_err(|e| Error::io(&dir, e.into()))?;
        check_name(&directory, &dir, &name)?;
        let staged = Stage::new(&directory, &dir)?;
        let mut file = &staged.file;
        before(Step::Write)?;
        file.write_all(bookmark.header().as_bytes())
            .map_err(|e| Error::io(&dir, e))?;
        before(Step::Sync)?;
        file.sync_all().map_err(|e| Error::io(&dir, e))?;
        before(Step::Validate)?;
        self.validate_bookmark(&path, folder)?;
        let current = open_folder(self.root(), &parent)?;
        if !same_file(&directory, &current, &dir)? {
            return Err(Error::ChangedOnDisk(dir));
        }
        check_name(&directory, &dir, &name)?;
        before(Step::Publish)?;
        staged.publish(&name, &self.note_file(&path))?;
        self.notes.notes.insert(path.clone(), note);
        if section == Section::Research {
            self.refresh_research();
        }
        Ok(path)
    }

    fn validate_bookmark(&self, path: &NotePath, folder: Option<&NotePath>) -> Result<()> {
        self.check_folder(folder)?;
        if path.parent().as_ref() != folder
            || ItemPath::from_note(path).is_none()
            || path.extension() != ".md"
            || path.name().to_lowercase().ends_with(".md")
            || crate::filename::check_name(path.name())? != path.name()
            || self.note(path).is_some()
            || self.has_note_folder(path)
            || self.notes.files.contains_key(&path.to_project())
        {
            return Err(Error::Invalid("Choose another title or folder".into()));
        }
        let index = Index::read(self.root())?;
        index.check()?;
        let target = path.to_project().to_lowercase();
        for (_, record) in index.iter().filter(|(_, record)| !record.missing) {
            let reserved = record.path.project_path().to_lowercase();
            if reserved == target
                || reserved
                    .strip_prefix(&target)
                    .is_some_and(|tail| tail.starts_with('/'))
                || target
                    .strip_prefix(&reserved)
                    .is_some_and(|tail| tail.starts_with('/'))
            {
                return Err(Error::Invalid("Choose another title or folder".into()));
            }
        }
        Ok(())
    }
}

pub fn bookmark_stem(title: &str) -> Result<&str> {
    let title = title.trim();
    let stem = title
        .rsplit_once('.')
        .filter(|(_, suffix)| suffix.eq_ignore_ascii_case("md"))
        .map_or(title, |(stem, _)| stem);
    crate::filename::check_name(stem)
}

fn open_folder(root: &Path, relative: &str) -> Result<File> {
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let mut directory =
        fs::open(root, flags, Mode::empty()).map_err(|e| Error::io(root, e.into()))?;
    for part in relative.split('/') {
        directory = fs::openat(&directory, part, flags, Mode::empty())
            .map_err(|e| Error::io(root.join(relative), e.into()))?;
    }
    Ok(directory.into())
}

fn same_file(first: &File, second: &File, path: &Path) -> Result<bool> {
    let first = fs::fstat(first).map_err(|e| Error::io(path, e.into()))?;
    let second = fs::fstat(second).map_err(|e| Error::io(path, e.into()))?;
    Ok(first.st_dev == second.st_dev && first.st_ino == second.st_ino)
}

fn check_name(directory: &File, dir: &Path, name: &str) -> Result<()> {
    let entries = fs::Dir::read_from(directory).map_err(|e| Error::io(dir, e.into()))?;
    let target = name.to_lowercase();
    for entry in entries {
        let entry = entry.map_err(|e| Error::io(dir, e.into()))?;
        if entry.file_name().to_string_lossy().to_lowercase() == target {
            return Err(Error::Invalid("Choose another title or folder".into()));
        }
    }
    Ok(())
}

// Keep cleanup relative to the original directory even if it was renamed.
struct Stage<'a> {
    directory: &'a File,
    name: String,
    file: File,
}

impl<'a> Stage<'a> {
    fn new(directory: &'a File, dir: &Path) -> Result<Self> {
        let name = format!(".{}", uuid::Uuid::new_v4());
        let flags = OFlags::CREATE | OFlags::EXCL | OFlags::WRONLY | OFlags::CLOEXEC;
        let file = fs::openat(directory, &name, flags, Mode::RUSR | Mode::WUSR)
            .map_err(|e| Error::io(dir, e.into()))?;
        Ok(Self {
            directory,
            name,
            file: file.into(),
        })
    }

    fn still_owned(&self, path: &Path) -> Result<bool> {
        let original = fs::fstat(&self.file).map_err(|e| Error::io(path, e.into()))?;
        let current = fs::statat(self.directory, &self.name, fs::AtFlags::SYMLINK_NOFOLLOW)
            .map_err(|e| Error::io(path, e.into()))?;
        Ok(original.st_dev == current.st_dev && original.st_ino == current.st_ino)
    }

    fn publish(self, name: &str, path: &Path) -> Result<()> {
        if !self.still_owned(path)? {
            return Err(Error::ChangedOnDisk(path.to_owned()));
        }
        fs::renameat_with(
            self.directory,
            &self.name,
            self.directory,
            name,
            fs::RenameFlags::NOREPLACE,
        )
        .map_err(|e| Error::io(path, e.into()))
    }
}

impl Drop for Stage<'_> {
    fn drop(&mut self) {
        // Best effort on failure. After publication the temporary name is gone.
        if self
            .still_owned(Path::new(&self.name))
            .is_ok_and(|owned| owned)
        {
            fs::unlinkat(self.directory, &self.name, fs::AtFlags::empty()).ok();
        }
    }
}

#[cfg(test)]
mod tests;
