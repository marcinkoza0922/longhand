//! Portable archives include each approved linked source at its binder path.

use super::*;

pub(super) fn linked_files(
    root: &Path,
    include: bool,
) -> Result<std::collections::BTreeMap<String, (String, PathBuf)>> {
    use crate::items::records::{Index, Storage};
    let mut files = std::collections::BTreeMap::new();
    if !include {
        return Ok(files);
    }
    let index = Index::read(root)?;
    index.check()?;
    for (id, record) in index.iter() {
        if record.storage != Some(Storage::Linked) || record.missing {
            continue;
        }
        let path = record.path.project_path();
        if root.join(&path).try_exists().map_err(|e| Error::io(root, e))? {
            return Err(Error::Invalid(format!("A local file occupies {path}")));
        }
        let source = crate::items::links::resolve(root, id)?;
        let mut doc = record
            .original
            .parse::<toml_edit::DocumentMut>()
            .map_err(|e| Error::Invalid(e.to_string()))?;
        doc.insert("storage", toml_edit::value("local"));
        files.insert(format!("item-links/{id}.toml"), (doc.to_string(), source));
    }
    Ok(files)
}

impl Walk {
    pub(super) fn package_links<W: io::Write + Seek>(&mut self, zip: &mut ZipWriter<W>, top: &str) -> Result<()> {
        for (record, (text, source)) in &self.linked {
            let fields: toml::Table = toml::from_str(text).map_err(|e| Error::parse(source, e))?;
            let path = fields
                .get("path")
                .and_then(toml::Value::as_str)
                .ok_or_else(|| Error::Invalid(record.clone()))?;
            let meta = fs::symlink_metadata(source).map_err(|e| Error::io(source, e))?;
            if !meta.is_file() {
                return Err(Error::ChangedOnDisk(source.clone()));
            }
            let options = entry_options(&meta)?
                .compression_method(CompressionMethod::Deflated)
                .large_file(meta.len() >= u64::from(u32::MAX));
            zip.start_file(format!("{top}/{path}"), options)
                .map_err(|e| zip_error(source, e))?;
            let mut file = fs::File::open(source).map_err(|e| Error::io(source, e))?;
            let bytes = io::copy(&mut file, zip).map_err(|e| Error::io(source, e))?;
            let after = fs::symlink_metadata(source).map_err(|e| Error::io(source, e))?;
            if bytes != meta.len() || meta.modified().ok() != after.modified().ok() || !after.is_file() {
                return Err(Error::ChangedOnDisk(source.clone()));
            }
            zip.start_file(format!("{top}/{record}"), SimpleFileOptions::default())
                .map_err(|e| zip_error(source, e))?;
            io::Write::write_all(zip, text.as_bytes()).map_err(|e| Error::io(source, e))?;
            self.summary.files += 2;
        }
        Ok(())
    }
}

pub(super) fn missing_references(root: &Path, include: bool) -> Result<Vec<String>> {
    use crate::items::records::{Index, Storage};
    let index = Index::read(root)?;
    index.check()?;
    let mut omitted = Vec::new();
    for (_, record) in index.iter() {
        let Some(storage) = record.storage else { continue };
        let path = record.path.project_path();
        if record.missing
            || (storage == Storage::Linked && !include)
            || (storage == Storage::Local && crate::items::file_path(root, &path).is_err())
        {
            omitted.push(path);
        }
    }
    Ok(omitted)
}
