//! Device-local grants. Project records contain only binder paths and IDs.

use super::ItemPath;
use super::records::{Index, Storage};
use crate::{Error, Result};
use std::fs;
pub mod repair;
use std::path::{Path, PathBuf};
use uuid::Uuid;

fn grant(root: &Path, id: Uuid) -> Result<PathBuf> {
    let state = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .filter(|path| path.is_absolute())
        .ok_or_else(|| Error::Invalid("No local state directory".into()))?;
    let root = root.canonicalize().map_err(|e| Error::io(root, e))?;
    let manifest = crate::fsutil::checked_path(&root, crate::manifest::MANIFEST_FILE)?;
    let text = crate::fsutil::read_to_string(&manifest)?;
    let project: crate::manifest::Manifest = toml::from_str(&text).map_err(|e| Error::parse(&manifest, e))?;
    let mut instance = blake3::Hasher::new();
    instance
        .update(project.id.as_bytes())
        .update(root.as_os_str().as_encoded_bytes());
    let key = instance.finalize().to_hex();
    let dir = state.join("longhand/links").join(key.as_str());
    if dir.starts_with(&root) {
        return Err(Error::Invalid("Keep device grants outside the project".into()));
    }
    Ok(dir.join(id.to_string()))
}

fn external(root: &Path, source: &Path) -> Result<PathBuf> {
    if !source.is_absolute() || !fs::symlink_metadata(source).is_ok_and(|meta| meta.is_file()) {
        return Err(Error::Invalid(format!("Choose a regular file at {}", source.display())));
    }
    let path = source.canonicalize().map_err(|e| Error::io(source, e))?;
    let project = root.canonicalize().map_err(|e| Error::io(root, e))?;
    if path.starts_with(project) || path != source {
        return Err(Error::Invalid(format!(
            "Choose a file outside the project without symbolic links at {}",
            source.display()
        )));
    }
    Ok(path)
}

/// Display a device grant without touching the linked drive. Never open this
/// path directly. Use `source` or `resolve` to check access first.
pub fn recorded_location(root: &Path, id: Uuid) -> Result<PathBuf> {
    let file = grant(root, id)?;
    crate::fsutil::read_to_string(&file).map(PathBuf::from)
}

pub fn resolve(root: &Path, id: Uuid) -> Result<PathBuf> {
    external(root, &recorded_location(root, id)?)
}

pub fn source(root: &Path, path: &str) -> Result<PathBuf> {
    let item = ItemPath::parse(path).ok_or_else(|| Error::Invalid(format!("Invalid file {path}")))?;
    let index = Index::read(root)?;
    index.check()?;
    if let Some(id) = index.find(&item)
        && index
            .record(id)
            .is_some_and(|record| record.storage == Some(Storage::Linked))
    {
        if root.join(path).exists() {
            return Err(Error::Invalid(format!("A local file conflicts with {path}")));
        }
        return resolve(root, id);
    }
    super::file_path(root, path)
}

pub fn locate(root: &Path, id: Uuid, source: &Path) -> Result<()> {
    let index = Index::read(root)?;
    index.check()?;
    if index
        .record(id)
        .is_none_or(|record| record.storage != Some(Storage::Linked) || record.missing)
    {
        return Err(Error::Invalid("Choose a linked file".into()));
    }
    let path = external(root, source)?;
    let text = path
        .to_str()
        .ok_or_else(|| Error::Invalid("Expected a UTF-8 path".into()))?;
    crate::fsutil::write_atomic(&grant(root, id)?, text.as_bytes())
}

pub fn link(root: &Path, folder: &str, source: &Path) -> Result<ItemPath> {
    let source = external(root, source)?;
    crate::fsutil::checked_path(root, folder)?;
    let name = source
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| Error::Invalid("Invalid filename".into()))?;
    let mut index = Index::read(root)?;
    let item = free_path(root, &index, folder, name)?;
    let id = index.identify(root, &item, Some(Storage::Linked))?;
    if let Err(error) = locate(root, id, &source) {
        index.remove_record(root, id)?;
        return Err(error);
    }
    Ok(item)
}

fn free_path(root: &Path, index: &Index, folder: &str, name: &str) -> Result<ItemPath> {
    let (stem, suffix) = name
        .rsplit_once('.')
        .map_or((name, String::new()), |(stem, ext)| (stem, format!(".{ext}")));
    for number in 1..=u32::MAX {
        let name = if number == 1 {
            name.to_owned()
        } else {
            format!("{stem} {number}{suffix}")
        };
        let item =
            ItemPath::parse(&format!("{folder}/{name}")).ok_or_else(|| Error::Invalid("Invalid file name".into()))?;
        if index.find(&item).is_none()
            && !root
                .join(item.project_path())
                .try_exists()
                .map_err(|e| Error::io(root, e))?
        {
            return Ok(item);
        }
    }
    Err(Error::Invalid("No available filename".into()))
}

pub fn copy_into_project(root: &Path, id: Uuid) -> Result<()> {
    let index = Index::read(root)?;
    let record = index
        .record(id)
        .filter(|record| record.storage == Some(Storage::Linked) && !record.missing)
        .ok_or_else(|| Error::Invalid("Choose a linked file".into()))?;
    let source = resolve(root, id)?;
    let path = record.path.project_path();
    let (folder, name) = path.rsplit_once('/').ok_or_else(|| Error::Invalid(path.clone()))?;
    let dir = crate::fsutil::checked_path(root, folder)?;
    let target = dir.join(name);
    let mut staged = tempfile::NamedTempFile::new_in(&dir).map_err(|e| Error::io(&dir, e))?;
    let mut input = fs::File::open(&source).map_err(|e| Error::io(&source, e))?;
    std::io::copy(&mut input, &mut staged).map_err(|e| Error::io(&source, e))?;
    staged.as_file().sync_all().map_err(|e| Error::io(&target, e))?;
    crate::vcs::ignore_reference(root, &path)?;
    super::records::recovery::localize(root,id,staged.path(),&target)?;
    staged.persist_noclobber(&target).map_err(|e| Error::io(&target,e.error))?;
    super::records::recovery::finish_localize(root)
}

pub fn move_external(root: &Path, folder: &str, source: &Path) -> Result<ItemPath> {
    let source = external(root, source)?;
    let before = fs::metadata(&source).map_err(|e| Error::io(&source, e))?;
    let name = source
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| Error::Invalid("Invalid filename".into()))?;
    let mut index = Index::read(root)?;
    let item = free_path(root, &index, folder, name)?;
    let dir = crate::fsutil::checked_path(root, folder)?;
    let target = dir.join(item.relative().rsplit('/').next().unwrap_or(name));
    let mut staged = tempfile::NamedTempFile::new_in(&dir).map_err(|e| Error::io(&dir, e))?;
    let mut input = fs::File::open(&source).map_err(|e| Error::io(&source, e))?;
    std::io::copy(&mut input, &mut staged).map_err(|e| Error::io(&source, e))?;
    staged.as_file().sync_all().map_err(|e| Error::io(&target, e))?;
    staged
        .persist_noclobber(&target)
        .map_err(|e| Error::io(&target, e.error))?;
    fs::File::open(&dir)
        .and_then(|dir| dir.sync_all())
        .map_err(|e| Error::io(&dir, e))?;
    crate::vcs::ignore_reference(root, &item.project_path())?;
    index.identify(root, &item, Some(Storage::Local))?;
    let records = root.join("item-links");
    fs::File::open(&records)
        .and_then(|dir| dir.sync_all())
        .map_err(|e| Error::io(&records, e))?;
    let after = fs::symlink_metadata(&source).map_err(|e| Error::io(&source, e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if !after.is_file()
            || before.dev() != after.dev()
            || before.ino() != after.ino()
            || before.modified().ok() != after.modified().ok()
            || before.len() != after.len()
            || digest(&source)? != digest(&target)?
        {
            return Err(Error::Invalid(format!(
                "Copied to {}. Kept the changed original at {}",
                target.display(),
                source.display()
            )));
        }
        fs::remove_file(&source).map_err(|e| Error::io(&source, e))?;
        Ok(item)
    }
    #[cfg(not(unix))]
    Err(Error::Invalid(
        "Copied the file and kept the original because its identity could not be verified".into(),
    ))
}

#[cfg(unix)]
fn digest(path: &Path) -> Result<blake3::Hash> {
    let mut file = fs::File::open(path).map_err(|e| Error::io(path, e))?;
    let mut hash = blake3::Hasher::new();
    use std::io::Read as _;
    let mut buffer = [0; 8192];
    loop {
        let n = file.read(&mut buffer).map_err(|e| Error::io(path, e))?;
        if n == 0 {
            break;
        }
        hash.update(buffer.get(..n).expect("read at most the buffer length"));
    }
    Ok(hash.finalize())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    #[test]
    fn moving_across_volumes_preserves_bytes_and_never_overwrites_a_collision() {
        let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        let source_dir = tempfile::tempdir_in("/tmp").unwrap();
        let mut project = crate::Project::create(dir.path().join("Novel"),"Novel").unwrap();
        let root = project.root().to_owned();
        project.enable_item_links().unwrap();
        let source = source_dir.path().join("audio.ogg");
        fs::write(&source,[0,1,2,255]).unwrap();
        fs::write(root.join("notes/audio.ogg"),"old").unwrap();
        let distinct = fs::metadata(&source).unwrap().dev() != fs::metadata(&root).unwrap().dev();
        let item = move_external(&root,"notes",&source).unwrap();
        assert!(!source.exists());
        assert_eq!(fs::read(root.join(item.project_path())).unwrap(),[0,1,2,255]);
        assert_eq!(fs::read_to_string(root.join("notes/audio.ogg")).unwrap(),"old");
        assert!(Index::read(&root).unwrap().find(&item).is_some());
        if distinct { eprintln!("Verified a cross-volume move"); }
    }
}
