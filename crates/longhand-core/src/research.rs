//! Adding files to a project's `research/` folder, converting images on the
//! way (`docs/design/version-control/milestone-9.md#adding-images`).
//!
//! Files are always copied, never moved. Images can be converted to WebP or
//! JPEG and scaled down first ([`probe`], [`convert()`]). [`replace_in_place`]
//! shrinks an image already in the project.

mod browse;
pub use browse::{Entry, file_path, is_symlink, remove, valid_path};
mod convert;
pub mod epub;
pub mod visual;
pub mod media;
mod settings;
#[cfg(test)]
mod tests;

use std::fs;
use std::path::{Component, Path, PathBuf};

pub use convert::{Choice, Converted, Format, ImageInfo, convert, preview, probe};
pub use settings::{Convert, DEFAULT_QUALITY, Downscale, ImageOverrides, ImageSettings};

use crate::fsutil::{copy_atomic, write_atomic};
use crate::{Error, Result};

/// The folder, relative to the project root, that research files go into.
pub const RESEARCH_DIR: &str = "research";

/// File extensions treated as images, lowercase. SVG and PDF aren't: they
/// are copied as they are.
pub const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"];

/// Whether `path` names an image Longhand can convert, by its extension.
pub fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| IMAGE_EXTENSIONS.iter().any(|known| known.eq_ignore_ascii_case(ext)))
}

/// Copy `source` into `root/research/`, or write `converted` there under
/// `source`'s name with the converted extension. A name already taken gets
/// `-2`, `-3`… before its extension. `source` is never changed. Returns the
/// new file's path relative to `root`, with `/` separators.
pub fn add_to_research(root: &Path, source: &Path, converted: Option<&Converted>) -> Result<String> {
    add_in(root, RESEARCH_DIR, source, converted)
}

/// Add to an existing folder selected in the binder. Only the top level
/// can be created here. A moved folder must be selected again.
pub fn add_in(root: &Path, folder: &str, source: &Path, converted: Option<&Converted>) -> Result<String> {
    copy_in(root, folder, source, converted.map(|c| (c.extension.as_str(), c.bytes.as_slice())), false)
}

/// Copy after the writer has enabled item links. Even Markdown and plain text
/// imported as attachments must stay out of page discovery and agent search.
pub fn copy_reference(root: &Path, folder: &str, source: &Path, converted: Option<&Converted>) -> Result<String> {
    copy_in(root, folder, source, converted.map(|c| (c.extension.as_str(), c.bytes.as_slice())), true)
}

/// Publish the bytes used for a document preview, numbering collisions in
/// the same namespace as copies, linked files and converted images.
pub fn add_page(root: &Path, folder: &str, source: &Path, text: &str) -> Result<String> {
    let extension = source
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| e.eq_ignore_ascii_case("txt") || e.eq_ignore_ascii_case("md"))
        .unwrap_or("md");
    if text.contains('\0') {
        return Err(Error::Invalid("A page cannot contain NUL characters.".into()));
    }
    copy_in(root, folder, source, Some((extension, text.as_bytes())), false)
}

/// Keep exactly the rich document used to create the editable page.
pub fn add_original(root: &Path, folder: &str, source: &Path, bytes: &[u8]) -> Result<String> {
    let extension = source
        .extension()
        .and_then(|e| e.to_str())
        .ok_or_else(|| Error::Invalid("Missing document extension.".into()))?;
    copy_in(root, folder, source, Some((extension, bytes)), true)
}

fn copy_in(
    root: &Path,
    folder: &str,
    source: &Path,
    converted: Option<(&str, &[u8])>,
    reference: bool,
) -> Result<String> {
    use crate::items::{
        ItemPath,
        records::{Index, Storage},
    };
    let name = source
        .file_name()
        .and_then(|n| n.to_str()).map(str::to_owned)
        .ok_or_else(|| Error::Invalid(format!("{} isn't a file", source.display())))?;
    if ItemPath::parse(&format!("{folder}/{name}")).is_none() {
        return Err(Error::Invalid(format!("Invalid research file name {name:?}")));
    }
    let (stem, extension) = split_name(&name);
    let extension = converted.map_or(extension, |(extension, _)| Some(extension));
    if matches!(folder, RESEARCH_DIR | "notes") {
        fs::create_dir_all(root).map_err(|e| Error::io(root, e))?;
        let dir = root.join(folder);
        if let Err(e) = fs::create_dir(&dir) && e.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(Error::io(&dir, e));
        }
    } else if ItemPath::parse(folder).is_none() {
        return Err(Error::Invalid(format!("Invalid research folder {folder}")));
    }
    let dir = crate::fsutil::checked_path(root, folder)?;
    let mut index = Index::read(root)?;
    let target = reserve_name(root, folder, &dir, stem, extension)?;
    let path = dir.join(&target);
    let mut identity = None;
    let written = (|| {
        if reference {
            let item = ItemPath::parse(&format!("{folder}/{target}"))
                .ok_or_else(|| Error::Invalid(format!("Invalid reference name {target}")))?;
            crate::vcs::ignore_reference(root, &item.project_path())?;
            identity = Some(index.identify(root, &item, Some(Storage::Local))?);
        }
        match converted {
            Some((_, bytes)) => write_atomic(&path, bytes),
            None => copy_atomic(source, &path),
        }
    })();
    if let Err(e) = written {
        // Give the reserved name back; the write's error is the one to report.
        fs::remove_file(&path).ok();
        if let Some(id) = identity {
            index.remove_record(root, id)?;
        }
        return Err(e);
    }
    Ok(format!("{folder}/{target}"))
}

/// Replace the image at `rel_path` (relative to `root`, `/` separators) with
/// `converted`, for shrinking a file already in the project. If the
/// extension changes, the new file gets a name of its own (unique as in
/// [`add_to_research`]) and the old one is removed. Returns the new path
/// relative to `root`.
pub fn replace_in_place(root: &Path, rel_path: &str, converted: &Converted) -> Result<String> {
    let rel = Path::new(rel_path);
    let inside = rel.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
    if !inside || rel_path.is_empty() {
        return Err(Error::Invalid(format!("{rel_path} isn't a path inside the project")));
    }
    let path = crate::fsutil::checked_path(root, rel_path)?;
    let (dir_rel, name) = rel_path.rsplit_once('/').map_or(("", rel_path), |(dir, name)| (dir, name));
    let (stem, extension) = split_name(name);
    if extension == Some(converted.extension.as_str()) {
        write_atomic(&path, &converted.bytes)?;
        return Ok(rel_path.to_owned());
    }
    let dir = path.parent().map_or_else(|| root.to_path_buf(), Path::to_path_buf);
    let target = reserve_name(root, dir_rel, &dir, stem, Some(&converted.extension))?;
    if let Err(e) = write_atomic(&dir.join(&target), &converted.bytes) {
        fs::remove_file(dir.join(&target)).ok();
        return Err(e);
    }
    fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
    Ok(if dir_rel.is_empty() { target } else { format!("{dir_rel}/{target}") })
}

/// `name` split into its stem and extension: `map.png` → `("map", Some("png"))`.
/// A leading dot doesn't start an extension (`.notes` has none).
fn split_name(name: &str) -> (&str, Option<&str>) {
    match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, Some(extension)),
        Some(_) | None => (name, None),
    }
}

/// The first of `stem.ext`, `stem-2.ext`, `stem-3.ext`… not taken in `dir`,
/// reserved by creating it empty (`create_new`), so two adds running at once
/// never pick the same name. The caller writes over it.
fn reserve_name(root: &Path, folder: &str, dir: &Path, stem: &str, extension: Option<&str>) -> Result<String> {
    let index = crate::items::records::Index::read(root)?;
    index.check()?;
    let name = |suffix: Option<u32>| {
        let stem = suffix.map_or_else(|| stem.to_owned(), |n| format!("{stem}-{n}"));
        extension.map_or_else(|| stem.clone(), |ext| format!("{stem}.{ext}"))
    };
    for candidate in std::iter::once(None).chain((2..).map(Some)).map(name) {
        if crate::items::ItemPath::parse(&format!("{folder}/{candidate}")).is_some_and(|path| index.find(&path).is_some()) {
            continue;
        }
        let path: PathBuf = dir.join(&candidate);
        match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return Ok(candidate),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(Error::io(&path, e)),
        }
    }
    Err(Error::Invalid(format!("no free name for {stem} in {}", dir.display())))
}
