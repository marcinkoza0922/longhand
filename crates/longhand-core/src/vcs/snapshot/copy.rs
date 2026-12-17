//! Recover a named revision without checking it out over the writer's work.
//! Git objects, including those from an archive, are untrusted input.

use std::fs;
use std::io::Write as _;
use std::path::Path;

use gix::objs::tree::EntryKind;
use uuid::Uuid;

use super::{CATALOGUE, Snapshot};
use crate::fsutil::{read_to_string, write_atomic};
use crate::manifest::{MANIFEST_FILE, set_key};
use crate::structure::STRUCTURE_FILE;
use crate::vcs::{Vcs, history, tree::relative_slash_path, vcs};
use crate::{Error, Project, Result};

/// The parent must exist. Only a directory created by this call is ever
/// written to or cleaned up, including on a failed validation or full disk.
pub fn open_copy(root: &Path, snapshot: &Snapshot, dest: &Path) -> Result<Project> {
    open_revision(root, &snapshot.commit, &snapshot.name, dest)
}

/// Open an arbitrary History revision with the same checks as a snapshot.
pub fn open_revision(root: &Path, revision: &str, name: &str, dest: &Path) -> Result<Project> {
    let root = root.canonicalize().map_err(|e| Error::io(root, e))?;
    let folder = dest.file_name().ok_or_else(|| Error::Invalid("Choose a new folder for the copy.".into()))?;
    let parent = dest.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let parent = parent.canonicalize().map_err(|e| Error::io(parent, e))?;
    if parent.starts_with(&root) || folder == MANIFEST_FILE {
        return Err(Error::Invalid("Choose a folder outside the current project.".into()));
    }
    let dest = parent.join(folder);
    let repo = gix::open(&root).map_err(vcs)?;
    let commit = history::resolve(&repo, revision)?;
    fs::create_dir(&dest).map_err(|e| Error::io(&dest, e))?;
    let result = extract(&repo, commit, &dest).and_then(|()| start(&dest, name));
    if result.is_err() {
        // Best effort cleanup. Report the underlying recovery error.
        fs::remove_dir_all(&dest).ok();
    }
    result
}

fn extract(repo: &gix::Repository, commit: gix::ObjectId, dest: &Path) -> Result<()> {
    let files = history::files_of(repo, commit)?;
    if !files.contains_key(MANIFEST_FILE) || !files.contains_key(STRUCTURE_FILE) {
        return Err(Error::Invalid("The snapshot lacks a manifest or manuscript structure.".into()));
    }
    for (path, (kind, id)) in files {
        // Earlier names point into the source project's history.
        if path == CATALOGUE || super::submission::is_record(&path) {
            continue;
        }
        if !matches!(kind, EntryKind::Blob | EntryKind::BlobExecutable)
            || relative_slash_path(Path::new(&path)).as_ref() != Some(&path)
            || path.contains(['\\', '\0'])
            || path.split('/').any(|part| part.eq_ignore_ascii_case(".git"))
        {
            return Err(Error::Invalid(format!("Unsafe file in snapshot: {path:?}")));
        }
        let blob = repo.find_blob(id).map_err(vcs)?;
        let target = dest.join(&path);
        let parent = target.parent().ok_or_else(|| Error::Invalid(path.clone()))?;
        fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        if !parent.canonicalize().map_err(|e| Error::io(parent, e))?.starts_with(dest) {
            return Err(Error::Invalid(format!("File outside the copy: {path}")));
        }
        let mut file = fs::File::create_new(&target).map_err(|e| Error::io(&target, e))?;
        file.write_all(&blob.data).and_then(|()| file.sync_all()).map_err(|e| Error::io(&target, e))?;
        #[cfg(unix)]
        if kind == EntryKind::BlobExecutable {
            use std::os::unix::fs::PermissionsExt as _;
            file.set_permissions(fs::Permissions::from_mode(0o755)).map_err(|e| Error::io(&target, e))?;
        }
    }
    Ok(())
}

fn start(dest: &Path, name: &str) -> Result<Project> {
    let path = dest.join(MANIFEST_FILE);
    let id = Uuid::new_v4();
    let manifest = set_key(&read_to_string(&path)?, "id", Some(&id.to_string().into())).map_err(Error::Invalid)?;
    write_atomic(&path, manifest.as_bytes())?;
    let project = Project::open(dest)?;
    if let Some(problem) = project.problems.first() {
        return Err(Error::parse(&problem.path, &problem.message));
    }
    let mut repo = Vcs::open_or_init(dest)?;
    let author = repo.author(&project.manifest.author);
    // Every file here was already versioned, even if limits were lowered
    // after a large file was added.
    let mut limits = project.manifest.versioning.clone();
    limits.max_file_mb = f64::MAX;
    limits.max_binaries_mb = f64::MAX;
    repo.commit_all(Some(&format!("Opened a copy of “{name}”")), &author, &limits)?;
    Ok(project)
}
